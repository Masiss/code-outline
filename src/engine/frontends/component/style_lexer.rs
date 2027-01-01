//! Lossless tokenization for the shared CSS-family component style subset.

use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind};
use crate::engine::lex::{LexedSource, LosslessToken};
use crate::engine::schema::{TokenFlags, TokenKindId, TokenKindSpec};
use crate::span::Span;

pub(crate) const CSS_WHITESPACE: TokenKindId = 16;
pub(crate) const CSS_COMMENT: TokenKindId = 17;
pub(crate) const CSS_WORD: TokenKindId = 18;
pub(crate) const CSS_STRING: TokenKindId = 19;
pub(crate) const CSS_PUNCT: TokenKindId = 20;

pub(super) static TOKEN_KINDS: [TokenKindSpec; 5] = [
    t(CSS_WHITESPACE, "whitespace", true),
    t(CSS_COMMENT, "comment", true),
    t(CSS_WORD, "word", false),
    t(CSS_STRING, "string", false),
    t(CSS_PUNCT, "punct", false),
];

const fn t(id: TokenKindId, name: &'static str, trivia: bool) -> TokenKindSpec {
    TokenKindSpec {
        id,
        name: std::borrow::Cow::Borrowed(name),
        is_trivia: trivia,
    }
}

pub(super) fn tokenize_style(source: &str) -> LexedSource {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut diagnostics = Vec::new();
    let mut pos = 0usize;
    while pos < bytes.len() {
        let start = pos;
        let byte = bytes[pos];
        if byte.is_ascii_whitespace() {
            while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                pos += 1;
            }
            tokens.push(LosslessToken::new(
                CSS_WHITESPACE,
                Span::new(start as u32, pos as u32),
                TokenFlags::TRIVIA,
            ));
            continue;
        }
        if byte == b'/' && bytes.get(pos + 1) == Some(&b'*') {
            pos += 2;
            while pos + 1 < bytes.len() && !(bytes[pos] == b'*' && bytes[pos + 1] == b'/') {
                pos += 1;
            }
            let closed = pos + 1 < bytes.len();
            pos = if closed { pos + 2 } else { bytes.len() };
            let mut flags = TokenFlags::TRIVIA;
            if !closed {
                flags |= TokenFlags::ERROR;
                diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::UnclosedDelimiter,
                    Span::new(start as u32, pos as u32),
                ));
            }
            tokens.push(LosslessToken::new(
                CSS_COMMENT,
                Span::new(start as u32, pos as u32),
                flags,
            ));
            continue;
        }
        let previous = start
            .checked_sub(1)
            .and_then(|index| bytes.get(index).copied());
        if byte == b'/'
            && bytes.get(pos + 1) == Some(&b'/')
            && !matches!(previous, Some(b':' | b'('))
        {
            while pos < bytes.len() && !matches!(bytes[pos], b'\n' | b'\r') {
                pos += 1;
            }
            tokens.push(LosslessToken::new(
                CSS_COMMENT,
                Span::new(start as u32, pos as u32),
                TokenFlags::TRIVIA,
            ));
            continue;
        }
        if byte == b'"' || byte == b'\'' {
            let quote = byte;
            pos += 1;
            let mut closed = false;
            while pos < bytes.len() {
                let current = bytes[pos];
                if current == b'\\' {
                    pos = (pos + 2).min(bytes.len());
                    continue;
                }
                if current == quote {
                    pos += 1;
                    closed = true;
                    break;
                }
                if matches!(current, b'\n' | b'\r') {
                    break;
                }
                pos += 1;
            }
            let mut flags = TokenFlags::NONE;
            if !closed {
                flags |= TokenFlags::ERROR;
                diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::LexicalError,
                    Span::new(start as u32, pos as u32),
                ));
            }
            tokens.push(LosslessToken::new(
                CSS_STRING,
                Span::new(start as u32, pos as u32),
                flags,
            ));
            continue;
        }
        if matches!(
            byte,
            b'{' | b'}' | b';' | b':' | b'(' | b')' | b'[' | b']' | b','
        ) {
            pos += 1;
            tokens.push(LosslessToken::new(
                CSS_PUNCT,
                Span::new(start as u32, pos as u32),
                TokenFlags::NONE,
            ));
            continue;
        }
        while pos < bytes.len() {
            let current = bytes[pos];
            if current.is_ascii_whitespace()
                || matches!(
                    current,
                    b'"' | b'\'' | b'{' | b'}' | b';' | b':' | b'(' | b')' | b'[' | b']' | b','
                )
            {
                break;
            }
            if current == b'/' && matches!(bytes.get(pos + 1), Some(b'*' | b'/')) {
                break;
            }
            pos += 1;
        }
        if pos == start {
            pos += 1;
        }
        tokens.push(LosslessToken::new(
            CSS_WORD,
            Span::new(start as u32, pos as u32),
            TokenFlags::NONE,
        ));
    }
    LexedSource {
        tokens,
        diagnostics,
    }
}
