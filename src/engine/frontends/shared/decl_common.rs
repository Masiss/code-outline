//! Shared lossless lexer for generated declaration-subset frontends (C, C++,
//! Java). Language modules supply only keyword/modifier sets and syntax
//! feature toggles; token kinds, trivia handling, incremental checkpoints and
//! literal scanning stay in one place.

use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind};
use crate::engine::lex::{LexedSource, LosslessToken};
use crate::engine::lex_incremental::{IncrementalLexer, LexStep};
use crate::engine::schema::{TOKEN_ERROR, TokenFlags, TokenKindId, TokenKindSpec};
use crate::span::Span;
use std::marker::PhantomData;

pub const TOK_IDENT: TokenKindId = 16;
pub const TOK_KEYWORD: TokenKindId = 17;
pub const TOK_NUMBER: TokenKindId = 18;
pub const TOK_STRING: TokenKindId = 19;
pub const TOK_CHAR: TokenKindId = 20;
pub const TOK_PUNCT: TokenKindId = 21;
pub const TOK_COMMENT: TokenKindId = 22;
pub const TOK_WHITESPACE: TokenKindId = 23;
pub const TOK_DIRECTIVE: TokenKindId = 24;
pub const TOK_ANNOTATION: TokenKindId = 25;
pub const TOK_MODIFIER: TokenKindId = 26;

pub static TOKEN_KINDS: [TokenKindSpec; 11] = [
    TokenKindSpec {
        id: TOK_IDENT,
        name: std::borrow::Cow::Borrowed("ident"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_KEYWORD,
        name: std::borrow::Cow::Borrowed("keyword"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_NUMBER,
        name: std::borrow::Cow::Borrowed("number"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_STRING,
        name: std::borrow::Cow::Borrowed("string"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_CHAR,
        name: std::borrow::Cow::Borrowed("char"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_PUNCT,
        name: std::borrow::Cow::Borrowed("punct"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_COMMENT,
        name: std::borrow::Cow::Borrowed("comment"),
        is_trivia: true,
    },
    TokenKindSpec {
        id: TOK_WHITESPACE,
        name: std::borrow::Cow::Borrowed("whitespace"),
        is_trivia: true,
    },
    TokenKindSpec {
        id: TOK_DIRECTIVE,
        name: std::borrow::Cow::Borrowed("directive"),
        is_trivia: true,
    },
    TokenKindSpec {
        id: TOK_ANNOTATION,
        name: std::borrow::Cow::Borrowed("annotation"),
        is_trivia: true,
    },
    TokenKindSpec {
        id: TOK_MODIFIER,
        name: std::borrow::Cow::Borrowed("modifier"),
        is_trivia: true,
    },
];
/// Language-specific lexical policy consumed by the shared lexer. Only syntax
/// feature switches and keyword categories are language-owned.
pub trait DeclLexerLanguage: Send + Sync + 'static {
    /// Structural keywords emitted as `keyword` syntax tokens.
    const KEYWORDS: &'static [&'static str];
    /// Declaration modifiers/directives lexed as lossless trivia.
    const MODIFIERS: &'static [&'static str];
    const PREPROCESSOR: bool;
    const SKIP_PREPROCESSOR_ALTERNATE_BRANCH: bool = true;
    const ANNOTATIONS: bool;
    const CPP_RAW_STRINGS: bool;
    const JAVA_TEXT_BLOCKS: bool;
    /// Recognize C++ `public:`/`private:`/`protected:` labels as lossless
    /// trivia (including the colon) so member bodies stay aligned.
    const CPP_ACCESS_LABELS: bool = false;
    /// Fold a C++ \`operator\` symbolic name into one identifier token.
    const CPP_OPERATOR_NAMES: bool = false;
    /// Treat bare uppercase macro-directive lines (e.g. FMT_BEGIN_NAMESPACE)
    /// as lossless modifier trivia.
    const CPP_BARE_MACRO_TRIVIA: bool = false;
    /// Treat `template` followed by a macro/declaration (not `<`, class-like)
    /// as lossless modifier trivia.
    const CPP_TEMPLATE_MODIFIER: bool = false;
    /// Fold a C macro-decorated name like \`PREFIX(name)\` before \`(\`.
    const C_FOLD_FUNCTION_MACRO: bool = false;
}
pub struct DeclLexer<'a, L: DeclLexerLanguage> {
    source: &'a str,
    pos: usize,
    diagnostics: Vec<CoreDiagnostic>,
    examined: u32,
    marker: PhantomData<fn() -> L>,
}
impl<'a, L: DeclLexerLanguage> DeclLexer<'a, L> {
    pub fn new(source: &'a str) -> Self {
        Self {
            source,
            pos: 0,
            diagnostics: Vec::new(),
            examined: 0,
            marker: PhantomData,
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
    fn token(&mut self, kind: TokenKindId, start: usize, flags: TokenFlags) -> LosslessToken {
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
    fn scan_quoted(&mut self, quote: u8, multiline: bool) -> bool {
        while let Some(byte) = self.peek() {
            if byte == b'\\' {
                self.pos = (self.pos + 2).min(self.source.len());
                continue;
            }
            if byte == quote {
                self.pos += 1;
                return true;
            }
            if byte == b'\n' && !multiline {
                return false;
            }
            let ch = self.source[self.pos..].chars().next().unwrap();
            self.pos += ch.len_utf8();
        }
        false
    }
    fn scan_raw_string(&mut self, prefix_len: usize) -> bool {
        // `prefix_len` ends at the opening quote of `R"delim(...)delim"`.
        let quote = self.pos + prefix_len - 1;
        let Some(rest) = self.source.get(quote + 1..) else {
            return false;
        };
        let Some(open) = rest.find('(') else {
            return false;
        };
        let delimiter = &rest[..open];
        if delimiter
            .chars()
            .any(|c| c.is_whitespace() || c == ')' || c == '\\')
        {
            return false;
        }
        let body_start = quote + 1 + open + 1;
        let terminator = format!("){delimiter}\"");
        let Some(offset) = self.source[body_start..].find(&terminator) else {
            self.pos = self.source.len();
            return false;
        };
        self.pos = body_start + offset + terminator.len();
        true
    }
    fn scan_balanced_parens(&mut self) -> bool {
        let mut depth = 0i32;
        while self.pos < self.source.len() {
            let byte = self.peek().unwrap();
            match byte {
                b'(' => {
                    depth += 1;
                    self.pos += 1;
                }
                b')' => {
                    depth -= 1;
                    self.pos += 1;
                    if depth == 0 {
                        return true;
                    }
                }
                b'"' => {
                    self.pos += 1;
                    self.scan_quoted(b'"', true);
                }
                b'\'' => {
                    self.pos += 1;
                    self.scan_quoted(b'\'', false);
                }
                b'/' if self.peek_at(1) == Some(b'/') => {
                    while self.peek().is_some_and(|b| b != b'\n') {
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
                _ => {
                    let ch = self.source[self.pos..].chars().next().unwrap();
                    self.pos += ch.len_utf8();
                }
            }
        }
        false
    }
    fn scan_annotation(&mut self) -> bool {
        // Current byte is `@`.
        self.pos += 1;
        let Some(ch) = self.source.get(self.pos..).and_then(|s| s.chars().next()) else {
            return false;
        };
        if ch != '_' && !ch.is_alphabetic() {
            return false;
        }
        while let Some(ch) = self.source.get(self.pos..).and_then(|s| s.chars().next()) {
            if ch == '_' || ch.is_alphanumeric() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
        while self.peek() == Some(b'.') {
            let dot = self.pos;
            self.pos += 1;
            let Some(ch) = self.source.get(self.pos..).and_then(|s| s.chars().next()) else {
                self.pos = dot;
                break;
            };
            if ch != '_' && !ch.is_alphabetic() {
                self.pos = dot;
                break;
            }
            while let Some(ch) = self.source.get(self.pos..).and_then(|s| s.chars().next()) {
                if ch == '_' || ch.is_alphanumeric() {
                    self.pos += ch.len_utf8();
                } else {
                    break;
                }
            }
        }
        if self.peek() == Some(b'(') {
            return self.scan_balanced_parens();
        }
        true
    }

    fn scan_number(&mut self) {
        let mut last = 0u8;
        while let Some(byte) = self.peek() {
            match byte {
                b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'\'' | b'.' => {
                    if byte == b'.' && self.peek_at(1) == Some(b'.') {
                        break;
                    }
                    last = byte;
                    self.pos += 1;
                }
                b'+' | b'-' if matches!(last, b'e' | b'E' | b'p' | b'P') => {
                    self.pos += 1;
                    last = 0;
                }
                _ => break,
            }
        }
    }
}

impl<'a, L: DeclLexerLanguage> IncrementalLexer<'a> for DeclLexer<'a, L> {
    type State = ();

    fn new(source: &'a str) -> Self {
        Self::new(source)
    }

    fn resume(source: &'a str, boundary: u32, state: &[u8]) -> Option<Self> {
        if !state.is_empty() {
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
            marker: PhantomData,
        })
    }

    fn next_token_into(&mut self, state_out: &mut Vec<u8>) -> Option<LexStep> {
        state_out.clear();
        if self.pos >= self.source.len() {
            return None;
        }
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
            while let Some(b) = self.peek() {
                if b == b'\n' || b == b'\r' {
                    break;
                }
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
        } else if L::PREPROCESSOR
            && byte == b'#'
            && super::decl_scan::at_line_start(self.source, self.pos)
        {
            let (mut end, skip_alternate) = super::decl_scan::directive_end(self.source, self.pos);
            if skip_alternate && L::SKIP_PREPROCESSOR_ALTERNATE_BRANCH {
                end = super::decl_scan::skip_alternate_branch(self.source, end);
            }
            self.pos = end;
            self.token(TOK_DIRECTIVE, start, TokenFlags::TRIVIA)
        } else if L::ANNOTATIONS && byte == b'@' {
            let interface_keyword = self
                .source
                .get(start..start + "@interface".len())
                .is_some_and(|text| text == "@interface")
                && self
                    .source
                    .get(start + "@interface".len()..)
                    .and_then(|rest| rest.chars().next())
                    .is_none_or(|ch| ch != '_' && !ch.is_alphanumeric());
            if interface_keyword {
                self.pos = start + "@interface".len();
                self.token(TOK_KEYWORD, start, TokenFlags::NONE)
            } else if self.scan_annotation() {
                self.token(TOK_ANNOTATION, start, TokenFlags::TRIVIA)
            } else {
                self.pos = start + 1;
                self.token(TOK_PUNCT, start, TokenFlags::NONE)
            }
        } else if L::JAVA_TEXT_BLOCKS
            && self.source.as_bytes().get(start..start + 3) == Some(b"\"\"\"")
        {
            self.pos += 3;
            let mut closed = false;
            while self.pos < self.source.len() {
                if self.source.as_bytes().get(self.pos..self.pos + 3) == Some(b"\"\"\"") {
                    self.pos += 3;
                    closed = true;
                    break;
                }
                let ch = self.source[self.pos..].chars().next().unwrap();
                self.pos += ch.len_utf8();
            }
            if closed {
                self.token(TOK_STRING, start, TokenFlags::NONE)
            } else {
                self.error(start, DiagnosticKind::LexicalError)
            }
        } else if L::CPP_RAW_STRINGS && {
            let rest = &self.source[start..];
            rest.starts_with("R\"")
                || rest.starts_with("LR\"")
                || rest.starts_with("uR\"")
                || rest.starts_with("UR\"")
                || rest.starts_with("u8R\"")
        } {
            let rest = &self.source[start..];
            let prefix_len = if rest.starts_with("u8R\"") {
                4
            } else if rest.starts_with("LR\"")
                || rest.starts_with("uR\"")
                || rest.starts_with("UR\"")
            {
                3
            } else {
                2
            };
            if self.scan_raw_string(prefix_len) {
                self.pos = self.pos.max(start + prefix_len);
                self.token(TOK_STRING, start, TokenFlags::NONE)
            } else {
                self.pos = self.source.len();
                self.error(start, DiagnosticKind::LexicalError)
            }
        } else if byte == b'"' {
            self.pos += 1;
            if self.scan_quoted(b'"', true) {
                self.token(TOK_STRING, start, TokenFlags::NONE)
            } else {
                self.error(start, DiagnosticKind::LexicalError)
            }
        } else if byte == b'\'' {
            self.pos += 1;
            if self.scan_quoted(b'\'', false) {
                self.token(TOK_CHAR, start, TokenFlags::NONE)
            } else {
                self.error(start, DiagnosticKind::LexicalError)
            }
        } else if byte.is_ascii_digit()
            || (byte == b'.' && self.peek_at(1).is_some_and(|b| b.is_ascii_digit()))
        {
            self.scan_number();
            self.token(TOK_NUMBER, start, TokenFlags::NONE)
        } else if self
            .source
            .get(self.pos..)
            .and_then(|s| s.chars().next())
            .is_some_and(|c| c == '_' || c.is_alphabetic())
        {
            while let Some(ch) = self.source.get(self.pos..).and_then(|s| s.chars().next()) {
                if ch == '_' || ch.is_alphanumeric() {
                    self.pos += ch.len_utf8();
                } else {
                    break;
                }
            }
            if L::C_FOLD_FUNCTION_MACRO {
                self.pos = super::decl_scan::fold_function_macro_end(self.source, self.pos);
            }
            if L::CPP_OPERATOR_NAMES {
                self.pos = super::decl_cpp::operator_name_end(self.source, start, self.pos);
            }
            self.pos = super::decl_cpp::non_sealed_modifier_end(
                self.source,
                start,
                self.pos,
                L::MODIFIERS.contains(&"non-sealed"),
            );
            let word = &self.source[start..self.pos];
            let access_label = L::CPP_ACCESS_LABELS
                && matches!(word, "public" | "private" | "protected")
                && self.peek() == Some(b':');
            if access_label {
                self.pos += 1;
            }
            let (next_pos, bare_macro_line) = super::decl_cpp::apply_bare_macro_line(
                self.source,
                start,
                self.pos,
                L::CPP_BARE_MACRO_TRIVIA,
            );
            self.pos = next_pos;
            let template_modifier = L::CPP_TEMPLATE_MODIFIER
                && super::decl_cpp::template_macro_modifier(self.source, self.pos, word);
            let kind = if bare_macro_line
                || access_label
                || template_modifier
                || L::MODIFIERS.contains(&word)
            {
                TOK_MODIFIER
            } else if L::KEYWORDS.contains(&word) {
                TOK_KEYWORD
            } else {
                TOK_IDENT
            };
            let flags = if kind == TOK_MODIFIER {
                TokenFlags::TRIVIA
            } else {
                TokenFlags::NONE
            };
            if kind == TOK_MODIFIER && word == "__attribute__" {
                self.pos = super::decl_scan::attribute_group_end(self.source, self.pos);
            }
            self.token(kind, start, flags)
        } else if byte == b'\\' && matches!(self.peek_at(1), Some(b'\n' | b'\r')) {
            self.pos = super::decl_scan::line_continuation_end(self.source, self.pos);
            self.token(TOK_WHITESPACE, start, TokenFlags::TRIVIA)
        } else if byte.is_ascii() {
            if L::CPP_OPERATOR_NAMES
                && byte == b'['
                && let Some(end) = super::decl_cpp::cpp_attribute_end(self.source, start)
            {
                self.pos = end;
                self.token(TOK_MODIFIER, start, TokenFlags::TRIVIA)
            } else if L::CPP_OPERATOR_NAMES
                && b"~!%^&*+=|?:<>/-".contains(&byte)
                && super::decl_scan::preceded_by_operator_word(self.source, start)
            {
                while let Some(symbol) = self.peek() {
                    if !b"~!%^&*+=|?:<>/-".contains(&symbol) {
                        break;
                    }
                    self.pos += 1;
                }
                self.token(TOK_IDENT, start, TokenFlags::NONE)
            } else if L::CPP_OPERATOR_NAMES
                && let Some(end) = super::decl_cpp::cpp_multi_punct_end(self.source, start)
            {
                self.pos = end;
                self.token(TOK_PUNCT, start, TokenFlags::NONE)
            } else {
                self.pos += 1;
                self.token(TOK_PUNCT, start, TokenFlags::NONE)
            }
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
