//! Lossless Rust-subset lexer. Attributes, visibility/field modifiers and
//! balanced macro invocations are explicit lexical tokens; nested block
//! comments and raw/byte strings are scanned losslessly.

use super::schema::{
    TOK_ATTRIBUTE, TOK_CHAR, TOK_COMMENT, TOK_IDENT, TOK_KEYWORD, TOK_LIFETIME, TOK_MACRO,
    TOK_MODIFIER, TOK_NUMBER, TOK_PUNCT, TOK_STRING, TOK_WHITESPACE,
};
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind};
use crate::engine::lex::{LexedSource, LosslessToken};
use crate::engine::lex_incremental::{IncrementalLexer, LexStep};
use crate::engine::schema::{TOKEN_ERROR, TokenFlags};
use crate::span::Span;

const KEYWORDS: &[&str] = &[
    "use", "mod", "fn", "struct", "enum", "trait", "impl", "type", "const", "static", "let", "as",
    "where", "dyn", "async", "await", "unsafe", "extern", "if", "else", "match", "loop", "while",
    "for", "in", "return", "break", "continue", "true", "false", "self", "union",
];
const MODIFIERS: &[&str] = &["pub", "mut", "ref", "move"];
const MULTI_PUNCT: &[&str] = &[
    "::", "->", "=>", "==", "!=", ">=", "<=", "&&", "||", "+=", "-=", "*=", "/=", "<<", "..",
];
const SINGLE_PUNCT: &[u8] = b"(){}[];,.:+-*/%&|^!?=<>@";

fn is_keyword(text: &str) -> bool {
    KEYWORDS.contains(&text)
}

fn is_ident_start(ch: char) -> bool {
    ch == '_' || ch.is_ascii_alphabetic() || (!ch.is_ascii() && unicode_ident::is_xid_start(ch))
}

fn is_ident_continue(ch: char) -> bool {
    ch == '_'
        || ch.is_ascii_alphanumeric()
        || (!ch.is_ascii() && unicode_ident::is_xid_continue(ch))
}

pub struct RustLexer<'a> {
    source: &'a str,
    pos: usize,
    diagnostics: Vec<CoreDiagnostic>,
    examined: u32,
}

impl<'a> RustLexer<'a> {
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

    fn token(&mut self, kind: u16, start: usize, flags: TokenFlags) -> LosslessToken {
        self.examined = self.examined.max(self.pos as u32);
        LosslessToken::new(kind, Span::new(start as u32, self.pos as u32), flags)
    }

    fn error(&mut self, start: usize, kind: DiagnosticKind) -> LosslessToken {
        if self.pos == start {
            let width = self
                .source
                .get(self.pos..)
                .and_then(|s| s.chars().next())
                .map_or(1, char::len_utf8);
            self.pos = (self.pos + width).min(self.source.len());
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

    fn skip_ws(&mut self) {
        while let Some(byte) = self.peek() {
            if byte.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn macro_token_at(&mut self, start: usize, open_at: usize) -> LosslessToken {
        self.pos = open_at;
        let open = self.peek().unwrap();
        if self.scan_balanced(open) {
            return self.token(TOK_MACRO, start, TokenFlags::NONE);
        }
        self.diagnostics.push(CoreDiagnostic::new(
            DiagnosticKind::UnclosedDelimiter,
            Span::new(start as u32, self.pos as u32),
        ));
        self.token(TOKEN_ERROR, start, TokenFlags::ERROR)
    }

    fn scan_balanced(&mut self, open: u8) -> bool {
        let mut stack = vec![open];
        self.pos += 1;
        while let Some(byte) = self.peek() {
            if let Some(pos) = super::lexer_path::raw_string_end(self.source, self.pos) {
                self.pos = pos;
                continue;
            }
            match byte {
                b'/' if self.peek_at(1) == Some(b'/') => {
                    while let Some(b) = self.peek() {
                        if b == b'\n' {
                            break;
                        }
                        self.pos += 1;
                    }
                }
                b'/' if self.peek_at(1) == Some(b'*') => {
                    self.pos += 2;
                    while self.pos < self.source.len()
                        && !(self.peek() == Some(b'*') && self.peek_at(1) == Some(b'/'))
                    {
                        self.pos += 1;
                    }
                    if self.pos < self.source.len() {
                        self.pos += 2;
                    }
                }
                b'"' => {
                    self.pos += 1;
                    self.scan_string_body(b'"');
                }
                b'\'' => {
                    if self.looks_like_lifetime_at(self.pos) {
                        self.pos += 1;
                        while self
                            .source
                            .get(self.pos..)
                            .and_then(|s| s.chars().next())
                            .is_some_and(is_ident_continue)
                        {
                            self.pos += self
                                .source
                                .get(self.pos..)
                                .and_then(|s| s.chars().next())
                                .map_or(0, char::len_utf8);
                        }
                    } else {
                        self.pos += 1;
                        self.scan_string_body(b'\'');
                    }
                }
                b'(' | b'[' | b'{' => {
                    stack.push(byte);
                    self.pos += 1;
                }
                b')' | b']' | b'}' => {
                    let want = match byte {
                        b')' => b'(',
                        b']' => b'[',
                        _ => b'{',
                    };
                    if stack.last() == Some(&want) {
                        stack.pop();
                        self.pos += 1;
                        if stack.is_empty() {
                            return true;
                        }
                    } else {
                        self.pos += 1;
                    }
                }
                _ => self.pos += 1,
            }
        }
        false
    }

    fn looks_like_lifetime_at(&self, quote: usize) -> bool {
        let Some(rest) = self.source.get(quote + 1..) else {
            return false;
        };
        let Some(ch) = rest.chars().next() else {
            return false;
        };
        if !is_ident_start(ch) {
            return false;
        }
        let mut it = rest.chars();
        it.next();
        let next = it.next();
        next != Some('\'')
    }

    fn scan_string_body(&mut self, quote: u8) {
        while let Some(byte) = self.peek() {
            if byte == b'\\' {
                self.pos = (self.pos + 2).min(self.source.len());
            } else {
                self.pos += 1;
                if byte == quote {
                    break;
                }
            }
        }
    }

    fn scan_ident_or_macro(&mut self, start: usize) -> LosslessToken {
        let mut end = self.pos;
        while let Some(ch) = self.source.get(end..).and_then(|s| s.chars().next()) {
            if is_ident_continue(ch) {
                end += ch.len_utf8();
            } else {
                break;
            }
        }
        let word = &self.source[start..end];
        // Raw strings r#"..."#, raw byte strings br#"..."#, and raw identifiers.
        if matches!(word, "r" | "br")
            && matches!(self.source.as_bytes().get(end), Some(b'#' | b'"'))
        {
            let mut p = end;
            let mut hashes = 0usize;
            while self.source.as_bytes().get(p) == Some(&b'#') {
                p += 1;
                hashes += 1;
            }
            if self.source.as_bytes().get(p) == Some(&b'"') {
                self.pos = p + 1;
                while self.pos < self.source.len() {
                    if self.peek() == Some(b'"')
                        && self
                            .source
                            .as_bytes()
                            .get(self.pos + 1..self.pos + 1 + hashes)
                            .is_some_and(|x| x.iter().all(|b| *b == b'#'))
                    {
                        self.pos += 1 + hashes;
                        return self.token(TOK_STRING, start, TokenFlags::NONE);
                    }
                    self.pos += 1;
                }
                return self.error(start, DiagnosticKind::LexicalError);
            }
            if word == "r"
                && self
                    .source
                    .get(p..)
                    .and_then(|s| s.chars().next())
                    .is_some_and(|ch| ch == '_' || unicode_ident::is_xid_start(ch))
            {
                while self
                    .source
                    .get(p..)
                    .and_then(|s| s.chars().next())
                    .is_some_and(is_ident_continue)
                {
                    let ch = self.source[p..].chars().next().unwrap();
                    p += ch.len_utf8();
                }
                if let Some(open_at) = super::lexer_path::raw_ident_macro_open(
                    self.source,
                    p,
                    is_ident_start,
                    is_ident_continue,
                ) {
                    return self.macro_token_at(start, open_at);
                }
                self.pos = p;
                return self.token(TOK_IDENT, start, TokenFlags::NONE);
            }
        }
        // Path-qualified macro invocation: foo::bar!{...}.
        if let Some(open_at) =
            super::lexer_path::path_macro_open(self.source, end, is_ident_start, is_ident_continue)
        {
            return self.macro_token_at(start, open_at);
        }
        self.pos = end;
        // Balanced macro invocation: ident!{...}, ident!(...), ident![...].
        let after_ident = self.pos;
        if self.peek() == Some(b'!') {
            let mut p = after_ident + 1;
            if word == "macro_rules" {
                while self
                    .source
                    .as_bytes()
                    .get(p)
                    .is_some_and(u8::is_ascii_whitespace)
                {
                    p += 1;
                }
                while self
                    .source
                    .get(p..)
                    .and_then(|s| s.chars().next())
                    .is_some_and(is_ident_continue)
                {
                    let ch = self.source[p..].chars().next().unwrap();
                    p += ch.len_utf8();
                }
            }
            while self
                .source
                .as_bytes()
                .get(p)
                .is_some_and(u8::is_ascii_whitespace)
            {
                p += 1;
            }
            if self
                .source
                .as_bytes()
                .get(p)
                .is_some_and(|b| matches!(b, b'(' | b'[' | b'{'))
            {
                self.pos = p;
                let open = self.peek().unwrap();
                if self.scan_balanced(open) {
                    return self.token(TOK_MACRO, start, TokenFlags::NONE);
                }
                self.diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::UnclosedDelimiter,
                    Span::new(start as u32, self.pos as u32),
                ));
                return self.token(TOKEN_ERROR, start, TokenFlags::ERROR);
            }
        }
        if MODIFIERS.contains(&word) {
            // pub(crate)/pub(super)/pub(in path) are one modifier trivia token.
            if word == "pub" && self.peek() == Some(b'(') && !self.scan_balanced(b'(') {
                self.diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::UnclosedDelimiter,
                    Span::new(start as u32, self.pos as u32),
                ));
                return self.token(TOKEN_ERROR, start, TokenFlags::ERROR);
            }
            return self.token(TOK_MODIFIER, start, TokenFlags::TRIVIA);
        }
        let kind = if is_keyword(word) {
            TOK_KEYWORD
        } else {
            TOK_IDENT
        };
        self.token(kind, start, TokenFlags::NONE)
    }

    fn scan_number(&mut self, start: usize) -> LosslessToken {
        let mut last_dot = false;
        while let Some(ch) = self.source.get(self.pos..).and_then(|s| s.chars().next()) {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                self.pos += ch.len_utf8();
                last_dot = false;
            } else if ch == '.'
                && !last_dot
                && self.peek_at(1) != Some(b'.')
                && !self.peek_at(1).is_some_and(|b| b.is_ascii_alphabetic())
            {
                self.pos += 1;
                last_dot = true;
            } else {
                break;
            }
        }
        self.token(TOK_NUMBER, start, TokenFlags::NONE)
    }

    fn scan_punct(&mut self, start: usize) -> LosslessToken {
        let rest = &self.source[start..];
        let mut width = 1;
        if rest.starts_with("<<=") || rest.starts_with("..=") {
            width = 3;
        } else {
            for p in MULTI_PUNCT {
                if rest.starts_with(p) {
                    width = p.len();
                    break;
                }
            }
        }
        self.pos = start + width;
        self.token(TOK_PUNCT, start, TokenFlags::NONE)
    }
}

impl<'a> IncrementalLexer<'a> for RustLexer<'a> {
    type State = ();

    fn new(source: &'a str) -> Self {
        Self::new(source)
    }

    fn resume(source: &'a str, boundary: u32, state: &[u8]) -> Option<Self> {
        if !state.is_empty() {
            return None;
        }
        let boundary = boundary as usize;
        if boundary > source.len() || !source.is_char_boundary(boundary) {
            return None;
        }
        Some(Self {
            source,
            pos: boundary,
            diagnostics: Vec::new(),
            examined: boundary as u32,
        })
    }

    fn next_token_into(&mut self, state_out: &mut Vec<u8>) -> Option<LexStep> {
        state_out.clear();
        if self.pos >= self.source.len() {
            return None;
        }
        let start = self.pos;
        let byte = self.peek()?;
        let prefix_trivia = if self.pos == 0
            && byte == b'#'
            && let Some(end) = super::lexer_path::shebang_end(self.source)
        {
            Some(end)
        } else {
            super::lexer_path::frontmatter_end(self.source, self.pos)
        };
        let token = if let Some(end) = prefix_trivia {
            self.pos = end;
            self.token(TOK_WHITESPACE, start, TokenFlags::TRIVIA)
        } else if byte.is_ascii_whitespace() {
            self.skip_ws();
            self.token(TOK_WHITESPACE, start, TokenFlags::TRIVIA)
        } else if byte == b'/' && self.peek_at(1) == Some(b'/') {
            self.pos += 2;
            while let Some(b) = self.peek() {
                if b == b'\n' {
                    break;
                }
                self.pos += 1;
            }
            self.token(TOK_COMMENT, start, TokenFlags::TRIVIA)
        } else if byte == b'/' && self.peek_at(1) == Some(b'*') {
            self.pos += 2;
            let mut depth = 1usize;
            while self.pos < self.source.len() && depth > 0 {
                if self.peek() == Some(b'/') && self.peek_at(1) == Some(b'*') {
                    depth += 1;
                    self.pos += 2;
                } else if self.peek() == Some(b'*') && self.peek_at(1) == Some(b'/') {
                    depth -= 1;
                    self.pos += 2;
                } else {
                    self.pos += 1;
                }
            }
            if depth != 0 {
                self.diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::UnclosedDelimiter,
                    Span::new(start as u32, self.pos as u32),
                ));
                self.token(TOKEN_ERROR, start, TokenFlags::ERROR)
            } else {
                self.token(TOK_COMMENT, start, TokenFlags::TRIVIA)
            }
        } else if byte == b'#' {
            self.pos += 1;
            if self.peek() == Some(b'!') {
                self.pos += 1;
            }
            while self.peek().is_some_and(|b| b.is_ascii_whitespace()) {
                self.pos += 1;
            }
            if self.peek() == Some(b'[') && self.scan_balanced(b'[') {
                self.token(TOK_ATTRIBUTE, start, TokenFlags::TRIVIA)
            } else {
                self.error(start, DiagnosticKind::LexicalError)
            }
        } else if byte == b'"' {
            self.pos += 1;
            self.scan_string_body(b'"');
            self.token(TOK_STRING, start, TokenFlags::NONE)
        } else if byte == b'b' && self.peek_at(1) == Some(b'"') {
            self.pos += 2;
            self.scan_string_body(b'"');
            self.token(TOK_STRING, start, TokenFlags::NONE)
        } else if byte == b'b' && self.peek_at(1) == Some(b'r') {
            let hash_start = start + 2;
            let mut p = hash_start;
            while self.source.as_bytes().get(p) == Some(&b'#') {
                p += 1;
            }
            let hashes = p - hash_start;
            if self.source.as_bytes().get(p) == Some(&b'"') {
                self.pos = p + 1;
                let mut closed = false;
                while self.pos < self.source.len() {
                    if self.peek() == Some(b'"')
                        && self
                            .source
                            .as_bytes()
                            .get(self.pos + 1..self.pos + 1 + hashes)
                            .is_some_and(|x| x.iter().all(|b| *b == b'#'))
                    {
                        self.pos += 1 + hashes;
                        closed = true;
                        break;
                    }
                    self.pos += 1;
                }
                if closed {
                    self.token(TOK_STRING, start, TokenFlags::NONE)
                } else {
                    self.error(start, DiagnosticKind::LexicalError)
                }
            } else {
                self.pos = start + 2;
                self.scan_ident_or_macro(start)
            }
        } else if byte == b'\'' {
            self.pos += 1;
            if self.looks_like_lifetime_at(start) {
                while self
                    .source
                    .get(self.pos..)
                    .and_then(|s| s.chars().next())
                    .is_some_and(is_ident_continue)
                {
                    let ch = self.source[self.pos..].chars().next().unwrap();
                    self.pos += ch.len_utf8();
                }
                self.token(TOK_LIFETIME, start, TokenFlags::NONE)
            } else {
                self.scan_string_body(b'\'');
                self.token(TOK_CHAR, start, TokenFlags::NONE)
            }
        } else if byte.is_ascii_digit() {
            self.scan_number(start)
        } else if self
            .source
            .get(self.pos..)
            .and_then(|s| s.chars().next())
            .is_some_and(is_ident_start)
        {
            self.scan_ident_or_macro(start)
        } else if SINGLE_PUNCT.contains(&byte) {
            self.scan_punct(start)
        } else {
            if let Some(ch) = self.source.get(self.pos..).and_then(|s| s.chars().next()) {
                self.pos += ch.len_utf8();
            }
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
        self.examined.max(boundary)
    }

    fn drain_diagnostics(&mut self, out: &mut Vec<CoreDiagnostic>) {
        out.append(&mut self.diagnostics);
    }

    fn examined(&self) -> u32 {
        self.examined
    }

    fn encode_state(_state: &Self::State, _boundary: u32, out: &mut Vec<u8>) {
        out.clear();
    }
}
