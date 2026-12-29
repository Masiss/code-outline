//! Lossless Go subset lexer with automatic semicolon insertion.

use super::schema::{
    TOK_COMMENT, TOK_IDENT, TOK_KEYWORD, TOK_NUMBER, TOK_PUNCT, TOK_RUNE, TOK_SEMI, TOK_STRING,
    TOK_WHITESPACE,
};
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind};
use crate::engine::lex::{LexedSource, LosslessToken};
use crate::engine::lex_incremental::{IncrementalLexer, LexStep};
use crate::engine::schema::{TOKEN_ERROR, TokenFlags};
use crate::span::Span;

const KEYWORDS: &[&str] = &[
    "package",
    "import",
    "func",
    "type",
    "struct",
    "interface",
    "var",
    "const",
    "return",
    "if",
    "else",
    "for",
    "range",
    "switch",
    "select",
    "goto",
    "case",
    "default",
    "break",
    "continue",
    "fallthrough",
    "go",
    "defer",
    "map",
    "make",
    "new",
    "chan",
];

const MULTI_PUNCT: &[&str] = &[
    "...", ":=", "+=", "-=", "*=", "/=", "%=", "==", "!=", "<-", "<=", ">=", "&&", "||", "<<=",
    ">>=", "<<", ">>", "++", "--", "&^=", "|=", "&=", "^=", "&^",
];

fn is_keyword(text: &str) -> bool {
    KEYWORDS.contains(&text)
}

fn keyword_triggers_semi(text: &str) -> bool {
    matches!(text, "break" | "continue" | "fallthrough" | "return")
}

fn punct_triggers_semi(text: &str) -> bool {
    matches!(text, ")" | "]" | "}" | "++" | "--")
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GoLexState {
    insert_semi: bool,
}

pub(super) struct GoLexer<'a> {
    source: &'a str,
    pos: usize,
    insert_semi: bool,
    diagnostics: Vec<CoreDiagnostic>,
    examined: u32,
}

impl<'a> GoLexer<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self {
            source,
            pos: 0,
            insert_semi: false,
            diagnostics: Vec::new(),
            examined: 0,
        }
    }

    pub(super) fn tokenize(source: &'a str) -> LexedSource {
        let mut lexer = Self::new(source);
        let mut tokens = Vec::new();
        let mut diagnostics = Vec::new();
        let mut state = Vec::new();
        while let Some(step) = lexer.next_token_into(&mut state) {
            tokens.push(step.token);
            lexer.drain_diagnostics(&mut diagnostics);
        }
        lexer.drain_diagnostics(&mut diagnostics);
        LexedSource {
            tokens,
            diagnostics,
        }
    }

    fn peek(&self) -> Option<u8> {
        self.source.as_bytes().get(self.pos).copied()
    }

    fn peek_at(&self, offset: usize) -> Option<u8> {
        self.source.as_bytes().get(self.pos + offset).copied()
    }

    fn advance_char(&mut self) -> Option<char> {
        let ch = self.source.get(self.pos..)?.chars().next()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn token(&mut self, kind: u16, start: usize, flags: TokenFlags) -> LosslessToken {
        self.examined = self.examined.max(self.pos as u32);
        LosslessToken::new(kind, Span::new(start as u32, self.pos as u32), flags)
    }

    fn error(&mut self, start: usize, kind: DiagnosticKind) -> LosslessToken {
        if self.pos == start {
            self.pos = (self.pos + 1).min(self.source.len());
        }
        self.examined = self.examined.max(self.pos as u32);
        self.diagnostics.push(CoreDiagnostic::new(
            kind,
            Span::new(start as u32, self.pos as u32),
        ));
        LosslessToken::new(
            TOKEN_ERROR,
            Span::new(start as u32, self.pos as u32),
            TokenFlags::ERROR,
        )
    }

    fn scan_ident(&mut self, start: usize) -> LosslessToken {
        while let Some(ch) = self.source.get(self.pos..).and_then(|s| s.chars().next()) {
            if ch == '_' || unicode_ident::is_xid_continue(ch) || (ch as u32) >= 0x80 {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        let text = &self.source[start..self.pos];
        let after_selector_dot = {
            let mut i = start;
            let bytes = self.source.as_bytes();
            while i > 0 && matches!(bytes.get(i - 1), Some(b' ' | b'\t')) {
                i -= 1;
            }
            i > 0 && bytes.get(i - 1) == Some(&b'.')
        };
        let contextual_builtin = !after_selector_dot && matches!(text, "make" | "new") && {
            let mut i = self.pos;
            while matches!(self.source.as_bytes().get(i), Some(b' ' | b'\t')) {
                i += 1;
            }
            self.source.as_bytes().get(i) == Some(&b'(')
        };
        let kind = if is_keyword(text) && !matches!(text, "make" | "new") || contextual_builtin {
            TOK_KEYWORD
        } else {
            TOK_IDENT
        };
        let trigger = if kind == TOK_KEYWORD && !matches!(text, "make" | "new") {
            keyword_triggers_semi(text)
        } else {
            true
        };
        self.insert_semi = trigger;
        self.token(kind, start, TokenFlags::NONE)
    }

    fn scan_number(&mut self, start: usize) -> LosslessToken {
        while let Some(ch) = self.source.get(self.pos..).and_then(|s| s.chars().next()) {
            if ch.is_ascii_alphanumeric() || ch == '_' || ch == '.' {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        self.insert_semi = true;
        self.token(TOK_NUMBER, start, TokenFlags::NONE)
    }

    fn scan_interpreted_string(&mut self, start: usize, quote: u8) -> LosslessToken {
        let mut closed = false;
        while let Some(byte) = self.peek() {
            if byte == b'\\' {
                self.pos = (self.pos + 2).min(self.source.len());
                continue;
            }
            if byte == b'\n' {
                break;
            }
            self.pos += 1;
            if byte == quote {
                closed = true;
                break;
            }
        }
        if !closed {
            self.diagnostics.push(CoreDiagnostic::new(
                DiagnosticKind::LexicalError,
                Span::new(start as u32, self.pos as u32),
            ));
            self.insert_semi = true;
            return self.token(TOKEN_ERROR, start, TokenFlags::ERROR);
        }
        self.insert_semi = true;
        let kind = if quote == b'\'' { TOK_RUNE } else { TOK_STRING };
        self.token(kind, start, TokenFlags::NONE)
    }

    fn scan_raw_string(&mut self, start: usize) -> LosslessToken {
        let mut closed = false;
        while let Some(byte) = self.peek() {
            self.pos += 1;
            if byte == b'`' {
                closed = true;
                break;
            }
        }
        if !closed {
            self.diagnostics.push(CoreDiagnostic::new(
                DiagnosticKind::LexicalError,
                Span::new(start as u32, self.pos as u32),
            ));
            self.insert_semi = true;
            return self.token(TOKEN_ERROR, start, TokenFlags::ERROR);
        }
        self.insert_semi = true;
        self.token(TOK_STRING, start, TokenFlags::NONE)
    }

    fn scan_line_comment(&mut self, start: usize) -> LosslessToken {
        while let Some(byte) = self.peek() {
            if byte == b'\n' {
                break;
            }
            self.pos += 1;
        }
        self.token(TOK_COMMENT, start, TokenFlags::TRIVIA)
    }

    fn scan_block_comment(&mut self, start: usize) -> LosslessToken {
        self.pos += 2;
        let mut closed = false;
        while self.pos < self.source.len() {
            if self.peek() == Some(b'*') && self.peek_at(1) == Some(b'/') {
                self.pos += 2;
                closed = true;
                break;
            }
            self.pos += 1;
        }
        if !closed {
            self.diagnostics.push(CoreDiagnostic::new(
                DiagnosticKind::UnclosedDelimiter,
                Span::new(start as u32, self.pos as u32),
            ));
        }
        self.token(TOK_COMMENT, start, TokenFlags::TRIVIA)
    }

    fn scan_punct(&mut self, start: usize) -> LosslessToken {
        let rest = &self.source[start..];
        let mut width = 1usize;
        for punct in MULTI_PUNCT {
            if rest.starts_with(punct) {
                width = punct.len();
                break;
            }
        }
        let text = &rest[..width];
        self.pos = start + width;
        if text == ";" {
            self.insert_semi = false;
            return self.token(TOK_SEMI, start, TokenFlags::NONE);
        }
        self.insert_semi = punct_triggers_semi(text);
        self.token(TOK_PUNCT, start, TokenFlags::NONE)
    }
}

impl<'a> IncrementalLexer<'a> for GoLexer<'a> {
    type State = GoLexState;

    fn new(source: &'a str) -> Self {
        Self::new(source)
    }

    fn resume(source: &'a str, boundary: u32, state: &[u8]) -> Option<Self> {
        if state.len() != 2 || state[0] != 1 || state[1] > 1 {
            return None;
        }
        let boundary = boundary as usize;
        if boundary > source.len() || !source.is_char_boundary(boundary) {
            return None;
        }
        Some(Self {
            source,
            pos: boundary,
            insert_semi: state[1] == 1,
            diagnostics: Vec::new(),
            examined: boundary as u32,
        })
    }

    fn next_token_into(&mut self, state_out: &mut Vec<u8>) -> Option<LexStep> {
        let boundary = self.pos;
        if self.pos >= self.source.len() {
            if self.insert_semi {
                self.insert_semi = false;
                Self::encode_state(
                    &GoLexState { insert_semi: true },
                    boundary as u32,
                    state_out,
                );
                let token = LosslessToken::new(
                    TOK_SEMI,
                    Span::new(boundary as u32, boundary as u32),
                    TokenFlags::SYNTHETIC,
                );
                return Some(LexStep {
                    token,
                    boundary: boundary as u32,
                    horizon: boundary as u32,
                });
            }
            return None;
        }
        Self::encode_state(
            &GoLexState {
                insert_semi: self.insert_semi,
            },
            boundary as u32,
            state_out,
        );
        let start = self.pos;
        let token = match self.peek()? {
            b' ' | b'\t' | b'\r' | 0x0b | 0x0c => {
                while matches!(self.peek(), Some(b' ' | b'\t' | b'\r' | 0x0b | 0x0c)) {
                    self.pos += 1;
                }
                self.token(TOK_WHITESPACE, start, TokenFlags::TRIVIA)
            }
            b'\n' => {
                self.pos += 1;
                if self.insert_semi {
                    self.insert_semi = false;
                    self.token(TOK_SEMI, start, TokenFlags::NONE)
                } else {
                    self.token(TOK_WHITESPACE, start, TokenFlags::TRIVIA)
                }
            }
            b'/' if self.peek_at(1) == Some(b'/') => self.scan_line_comment(start),
            b'/' if self.peek_at(1) == Some(b'*') => self.scan_block_comment(start),
            b'"' => {
                self.pos += 1;
                self.scan_interpreted_string(start, b'"')
            }
            b'\'' => {
                self.pos += 1;
                self.scan_interpreted_string(start, b'\'')
            }
            b'`' => {
                self.pos += 1;
                self.scan_raw_string(start)
            }
            b'.' if self.peek_at(1).is_some_and(|byte| byte.is_ascii_digit()) => {
                self.scan_number(start)
            }
            byte if byte.is_ascii_digit() => self.scan_number(start),
            _ => {
                let ch = self.source.get(self.pos..).and_then(|s| s.chars().next())?;
                if ch == '_' || unicode_ident::is_xid_start(ch) || (ch as u32) >= 0x80 {
                    self.scan_ident(start)
                } else if self.source.get(start..).is_some_and(|rest| {
                    rest.starts_with(|c: char| {
                        matches!(
                            c,
                            ';' | ','
                                | '.'
                                | ':'
                                | '('
                                | ')'
                                | '['
                                | ']'
                                | '{'
                                | '}'
                                | '+'
                                | '-'
                                | '*'
                                | '/'
                                | '%'
                                | '&'
                                | '|'
                                | '^'
                                | '!'
                                | '='
                                | '<'
                                | '>'
                        )
                    })
                }) {
                    self.scan_punct(start)
                } else {
                    self.advance_char();
                    self.insert_semi = false;
                    self.error(start, DiagnosticKind::LexicalError)
                }
            }
        };
        Some(LexStep {
            token,
            boundary: start as u32,
            horizon: start as u32,
        })
    }

    fn final_state_into(&mut self, state_out: &mut Vec<u8>, boundary: u32) -> u32 {
        Self::encode_state(
            &GoLexState {
                insert_semi: self.insert_semi,
            },
            boundary,
            state_out,
        );
        self.examined.max(boundary)
    }

    fn drain_diagnostics(&mut self, out: &mut Vec<CoreDiagnostic>) {
        out.append(&mut self.diagnostics);
    }

    fn examined(&self) -> u32 {
        self.examined
    }

    fn encode_state(state: &Self::State, _boundary: u32, out: &mut Vec<u8>) {
        out.clear();
        out.push(1);
        out.push(u8::from(state.insert_semi));
    }
}
