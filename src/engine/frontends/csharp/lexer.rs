//! Lossless C#-subset lexer. Declaration keywords, identifiers/literals/punct,
//! attributes/directives as trivia, ordinary/verbatim/interpolated strings and
//! comments are scanned without losing bytes.

use super::schema::{
    TOK_ATTRIBUTE, TOK_CHAR, TOK_COMMENT, TOK_DIRECTIVE, TOK_IDENT, TOK_KEYWORD, TOK_MODIFIER,
    TOK_NUMBER, TOK_PUNCT, TOK_STRING, TOK_WHITESPACE,
};
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind};
use crate::engine::lex::{LexedSource, LosslessToken};
use crate::engine::lex_incremental::{IncrementalLexer, LexStep};
use crate::engine::schema::{TOKEN_ERROR, TokenFlags};
use crate::span::Span;

const KEYWORDS: &[&str] = &[
    "using",
    "namespace",
    "class",
    "struct",
    "interface",
    "enum",
    "record",
    "delegate",
];
pub(super) const MODIFIERS: &[&str] = &[
    "public",
    "private",
    "protected",
    "internal",
    "static",
    "sealed",
    "abstract",
    "partial",
    "readonly",
    "virtual",
    "override",
    "extern",
    "unsafe",
    "async",
    "const",
    "volatile",
    "required",
    "file",
    "ref",
    "out",
    "in",
    "params",
    "new",
];
const MULTI_PUNCT: &[&str] = &[
    ">>>", "??=", "<<=", ">>=", "::", "=>", "->", "==", "!=", "<=", ">=", "&&", "||", "??", "++",
    "--", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<", ">>", "..",
];
const SINGLE_PUNCT: &[u8] = b"(){}[];,.:+-*/%&|^!?=<>~";

fn line_start_at(source: &str, pos: usize) -> bool {
    let bytes = source.as_bytes();
    let mut index = pos;
    while index > 0 {
        let byte = bytes[index - 1];
        if byte == b'\n' || byte == b'\r' {
            break;
        }
        if byte.is_ascii_whitespace() {
            index -= 1;
            continue;
        }
        if index >= 3 && bytes.get(index - 3..index) == Some(&[0xEF, 0xBB, 0xBF]) {
            index -= 3;
            continue;
        }
        return false;
    }
    true
}

pub struct CSharpLexer<'a> {
    source: &'a str,
    pos: usize,
    diagnostics: Vec<CoreDiagnostic>,
    examined: u32,
}

impl<'a> CSharpLexer<'a> {
    pub fn new(source: &'a str) -> Self {
        Self {
            source,
            pos: 0,
            diagnostics: Vec::new(),
            examined: 0,
        }
    }
    pub fn tokenize(source: &'a str) -> LexedSource {
        let mut lexer = Self::new(source);
        let mut tokens = Vec::new();
        let mut state = Vec::new();
        while let Some(step) = lexer.next_token_into(&mut state) {
            tokens.push(step.token);
        }
        LexedSource {
            tokens,
            diagnostics: lexer.diagnostics,
        }
    }
    fn peek(&self) -> Option<u8> {
        self.source.as_bytes().get(self.pos).copied()
    }
    fn peek_at(&self, offset: usize) -> Option<u8> {
        self.source.as_bytes().get(self.pos + offset).copied()
    }
    fn at_line_start(&self) -> bool {
        line_start_at(self.source, self.pos)
    }
    fn token(&mut self, kind: u16, start: usize, flags: TokenFlags) -> LosslessToken {
        self.examined = self.examined.max(self.pos as u32);
        LosslessToken::new(kind, Span::new(start as u32, self.pos as u32), flags)
    }
    fn error(&mut self, start: usize, kind: DiagnosticKind) -> LosslessToken {
        if self.pos == start {
            let w = self
                .source
                .get(self.pos..)
                .and_then(|s| s.chars().next())
                .map_or(1, char::len_utf8);
            self.pos = (self.pos + w).min(self.source.len());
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
    fn scan_string(&mut self, quote: u8, verbatim: bool) {
        while let Some(byte) = self.peek() {
            if verbatim {
                if byte == b'"' {
                    if self.peek_at(1) == Some(b'"') {
                        self.pos += 2;
                        continue;
                    }
                    self.pos += 1;
                    break;
                }
                self.pos += 1;
            } else {
                if byte == b'\\' {
                    self.pos = (self.pos + 2).min(self.source.len());
                    continue;
                }
                self.pos += 1;
                if byte == quote {
                    break;
                }
            }
        }
    }
    fn scan_balanced_bracket(&mut self) -> bool {
        let mut depth = 0i32;
        while self.pos < self.source.len() {
            let byte = self.peek().unwrap();
            match byte {
                b'[' => {
                    depth += 1;
                    self.pos += 1;
                }
                b']' => {
                    depth -= 1;
                    self.pos += 1;
                    if depth == 0 {
                        return true;
                    }
                }
                b'"' => {
                    self.pos += 1;
                    self.scan_string(b'"', false);
                }
                b'/' if self.peek_at(1) == Some(b'/') => {
                    while self.peek().is_some_and(|b| b != b'\n') {
                        self.pos += 1;
                    }
                }
                _ => self.pos += 1,
            }
        }
        false
    }
}

impl<'a> IncrementalLexer<'a> for CSharpLexer<'a> {
    type State = bool;
    fn new(source: &'a str) -> Self {
        Self::new(source)
    }
    fn resume(source: &'a str, boundary: u32, state: &[u8]) -> Option<Self> {
        if state.len() != 2 || state[0] != 1 || state[1] > 1 {
            return None;
        }
        let b = boundary as usize;
        if b > source.len() || !source.is_char_boundary(b) {
            return None;
        }
        Some(Self {
            source,
            pos: b,
            diagnostics: Vec::new(),
            examined: boundary,
        })
    }
    fn next_token_into(&mut self, state_out: &mut Vec<u8>) -> Option<LexStep> {
        state_out.clear();
        if self.pos >= self.source.len() {
            return None;
        }
        state_out.push(1);
        state_out.push(u8::from(self.at_line_start()));
        let start = self.pos;
        let byte = self.peek()?;
        let token = if byte.is_ascii_whitespace() {
            while self.peek().is_some_and(|b| b.is_ascii_whitespace()) {
                self.pos += 1;
            }
            self.token(TOK_WHITESPACE, start, TokenFlags::TRIVIA)
        } else if byte == 0xEF
            && self.source.as_bytes().get(start..start + 3) == Some(&[0xEF, 0xBB, 0xBF])
        {
            self.pos += 3;
            self.token(TOK_WHITESPACE, start, TokenFlags::TRIVIA)
        } else if byte == b'/' && self.peek_at(1) == Some(b'/') {
            while self.peek().is_some_and(|b| b != b'\n') {
                self.pos += 1;
            }
            self.token(TOK_COMMENT, start, TokenFlags::TRIVIA)
        } else if byte == b'/' && self.peek_at(1) == Some(b'*') {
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
            if closed {
                self.token(TOK_COMMENT, start, TokenFlags::TRIVIA)
            } else {
                self.diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::UnclosedDelimiter,
                    Span::new(start as u32, self.pos as u32),
                ));
                self.token(TOKEN_ERROR, start, TokenFlags::ERROR)
            }
        } else if byte == b'#' && self.at_line_start() {
            while self.peek().is_some_and(|b| b != b'\n') {
                self.pos += 1;
            }
            let line_end = self.pos;
            let rest = self.source[start + 1..line_end].trim_start_matches([' ', '\t']);
            let word = &rest[..rest.bytes().take_while(u8::is_ascii_alphabetic).count()];
            if matches!(word, "else" | "elif") {
                self.pos = crate::engine::frontends::shared::decl_scan::skip_alternate_branch(
                    self.source,
                    line_end,
                );
            }
            self.token(TOK_DIRECTIVE, start, TokenFlags::TRIVIA)
        } else if byte == b'[' && self.at_line_start() {
            if self.scan_balanced_bracket() {
                self.token(TOK_ATTRIBUTE, start, TokenFlags::TRIVIA)
            } else {
                self.error(start, DiagnosticKind::UnclosedDelimiter)
            }
        } else if byte == b'@' && self.peek_at(1) == Some(b'"') {
            self.pos += 2;
            self.scan_string(b'"', true);
            self.token(TOK_STRING, start, TokenFlags::NONE)
        } else if byte == b'$' && self.peek_at(1) == Some(b'"') {
            self.pos += 2;
            self.scan_string(b'"', false);
            self.token(TOK_STRING, start, TokenFlags::NONE)
        } else if byte == b'$' && self.peek_at(1) == Some(b'@') && self.peek_at(2) == Some(b'"') {
            self.pos += 3;
            self.scan_string(b'"', true);
            self.token(TOK_STRING, start, TokenFlags::NONE)
        } else if byte == b'"' {
            if self.source.as_bytes().get(start..start + 3) == Some(b"\"\"\"") {
                self.pos += 3;
                while self.pos < self.source.len()
                    && self.source.as_bytes().get(self.pos..self.pos + 3) != Some(b"\"\"\"")
                {
                    self.pos += 1;
                }
                if self.pos < self.source.len() {
                    self.pos += 3;
                    self.token(TOK_STRING, start, TokenFlags::NONE)
                } else {
                    self.error(start, DiagnosticKind::LexicalError)
                }
            } else {
                self.pos += 1;
                self.scan_string(b'"', false);
                self.token(TOK_STRING, start, TokenFlags::NONE)
            }
        } else if byte == b'\'' {
            self.pos += 1;
            if self.peek() == Some(b'\\') {
                self.pos = (self.pos + 2).min(self.source.len());
            } else if self.pos < self.source.len() {
                let ch = self.source[self.pos..].chars().next().unwrap();
                self.pos += ch.len_utf8();
            }
            if self.peek() == Some(b'\'') {
                self.pos += 1;
            }
            self.token(TOK_CHAR, start, TokenFlags::NONE)
        } else if byte == b'@'
            && self
                .source
                .get(self.pos + 1..)
                .and_then(|s| s.chars().next())
                .is_some_and(|c| c == '_' || c.is_alphabetic())
        {
            self.pos += 1;
            while self
                .source
                .get(self.pos..)
                .and_then(|s| s.chars().next())
                .is_some_and(|c| c == '_' || c.is_alphanumeric())
            {
                let ch = self.source[self.pos..].chars().next().unwrap();
                self.pos += ch.len_utf8();
            }
            self.token(TOK_IDENT, start, TokenFlags::NONE)
        } else if byte.is_ascii_digit() {
            while let Some(ch) = self.source.get(self.pos..).and_then(|s| s.chars().next()) {
                if ch.is_ascii_alphanumeric()
                    || ch == '_'
                    || (ch == '.' && self.peek_at(1) != Some(b'.'))
                {
                    self.pos += ch.len_utf8();
                } else {
                    break;
                }
            }
            self.token(TOK_NUMBER, start, TokenFlags::NONE)
        } else if self
            .source
            .get(self.pos..)
            .and_then(|s| s.chars().next())
            .is_some_and(|c| c == '_' || c.is_alphabetic())
        {
            while self
                .source
                .get(self.pos..)
                .and_then(|s| s.chars().next())
                .is_some_and(|c| c == '_' || c.is_alphanumeric())
            {
                let ch = self.source[self.pos..].chars().next().unwrap();
                self.pos += ch.len_utf8();
            }
            let word = &self.source[start..self.pos];
            if MODIFIERS.contains(&word) {
                self.token(TOK_MODIFIER, start, TokenFlags::TRIVIA)
            } else {
                let kind = if KEYWORDS.contains(&word) {
                    TOK_KEYWORD
                } else {
                    TOK_IDENT
                };
                self.token(kind, start, TokenFlags::NONE)
            }
        } else if SINGLE_PUNCT.contains(&byte) || byte == b'@' || byte == b'$' || byte == b'#' {
            let rest = &self.source[start..];
            let mut width = 1;
            for p in MULTI_PUNCT {
                if rest.starts_with(p) {
                    width = p.len();
                    break;
                }
            }
            self.pos = start + width;
            self.token(TOK_PUNCT, start, TokenFlags::NONE)
        } else {
            self.error(start, DiagnosticKind::LexicalError)
        };
        self.examined = self.examined.max(self.pos as u32);
        Some(LexStep {
            token,
            boundary: start as u32,
            horizon: start as u32,
        })
    }
    fn final_state_into(&mut self, state_out: &mut Vec<u8>, boundary: u32) -> u32 {
        state_out.clear();
        state_out.push(1);
        state_out.push(u8::from(line_start_at(self.source, boundary as usize)));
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
        out.push(u8::from(*state));
    }
}
