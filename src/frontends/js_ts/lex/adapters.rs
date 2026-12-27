//! Adapters from the canonical lexical stream to execution-mode token views.
//!
//! Both adapters consume the same [`Scanner`] and observe one lexical
//! semantics. They differ only in storage/layout and in the grammar token ABI
//! that existing execution paths consume.

#[cfg(feature = "analysis")]
#[cfg(feature = "analysis")]
use super::diagnostic::{DiagnosticFact, DiagnosticKind};
#[cfg(feature = "analysis")]
use super::engine::LexDiagnosticKind;
#[cfg(feature = "analysis")]
use super::engine::{LexemeKind, Scanner};
#[cfg(feature = "analysis")]
use super::token::{LexOutput, Token, TokenKind};
#[cfg(feature = "analysis")]
use crate::span::Span;

/// Buffered token view used by the deep fact execution engine.
#[cfg(feature = "analysis")]
#[must_use]
pub fn tokenize_deep(source: &str) -> LexOutput {
    let mut scanner = Scanner::new(source);
    let mut tokens = Vec::new();
    let mut pending_line_break = false;
    while let Some(lexeme) = scanner.next_lexeme() {
        match lexeme.kind {
            LexemeKind::Comment | LexemeKind::DocComment => {
                pending_line_break |= lexeme.line_break_before || lexeme.line_break_within;
            }
            LexemeKind::Punct => {
                tokens.push(Token {
                    kind: TokenKind::Punct,
                    span: lexeme.span,
                    line_break_before: pending_line_break || lexeme.line_break_before,
                });
                pending_line_break = false;
            }
            LexemeKind::Ident => {
                tokens.push(Token {
                    kind: TokenKind::Ident,
                    span: lexeme.span,
                    line_break_before: pending_line_break || lexeme.line_break_before,
                });
                pending_line_break = false;
            }
            LexemeKind::Number => {
                tokens.push(Token {
                    kind: TokenKind::Number,
                    span: lexeme.span,
                    line_break_before: pending_line_break || lexeme.line_break_before,
                });
                pending_line_break = false;
            }
            LexemeKind::String => {
                tokens.push(Token {
                    kind: TokenKind::String,
                    span: lexeme.span,
                    line_break_before: pending_line_break || lexeme.line_break_before,
                });
                pending_line_break = false;
            }
            LexemeKind::Template => {
                tokens.push(Token {
                    kind: TokenKind::Template,
                    span: lexeme.span,
                    line_break_before: pending_line_break || lexeme.line_break_before,
                });
                pending_line_break = false;
            }
            LexemeKind::Regex => {
                tokens.push(Token {
                    kind: TokenKind::Regex,
                    span: lexeme.span,
                    line_break_before: pending_line_break || lexeme.line_break_before,
                });
                pending_line_break = false;
            }
            LexemeKind::Jsx => {
                tokens.push(Token {
                    kind: TokenKind::Jsx,
                    span: lexeme.span,
                    line_break_before: pending_line_break || lexeme.line_break_before,
                });
                pending_line_break = false;
            }
            LexemeKind::Eof => {}
        }
    }
    let len = u32::try_from(source.len()).unwrap_or(u32::MAX);
    tokens.push(Token {
        kind: TokenKind::Eof,
        span: Span::new(len, len),
        line_break_before: pending_line_break || scanner.pending_line_break(),
    });
    let mut diagnostics = Vec::new();
    scanner.visit_diagnostics(|diag| {
        diagnostics.push(DiagnosticFact {
            kind: match diag.kind {
                LexDiagnosticKind::UnclosedDelimiter => DiagnosticKind::UnclosedDelimiter,
                LexDiagnosticKind::UnexpectedToken => DiagnosticKind::UnexpectedToken,
            },
            span: diag.span,
        });
    });
    LexOutput {
        tokens,
        diagnostics,
    }
}

#[cfg(all(test, feature = "analysis"))]
use crate::lexer::{Token as OutlineToken, TokenKind as OutlineTokenKind, TokenSource};

/// Streaming outline token adapter. It walks the canonical scanner lazily and
/// splits grouped operators into the single-character token ABI consumed by
/// the outline streaming walker. No token vector is materialized.
#[cfg(all(test, feature = "analysis"))]
#[cfg(all(test, feature = "analysis"))]
pub(crate) struct OutlineTokenSource<'a> {
    source: &'a str,
    scanner: Scanner<'a>,
    pending: [OutlineToken; 4],
    pending_len: usize,
    pending_idx: usize,
    eof: bool,
}

#[cfg(all(test, feature = "analysis"))]
#[cfg(all(test, feature = "analysis"))]
impl<'a> OutlineTokenSource<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        Self {
            source,
            scanner: Scanner::new(source),
            pending: [OutlineToken::EOF; 4],
            pending_len: 0,
            pending_idx: 0,
            eof: false,
        }
    }

    #[inline]
    fn push(&mut self, kind: OutlineTokenKind, start: usize, end: usize) {
        if self.pending_len < self.pending.len() {
            self.pending[self.pending_len] = OutlineToken { kind, start, end };
            self.pending_len += 1;
        }
    }
}

#[cfg(all(test, feature = "analysis"))]
#[cfg(all(test, feature = "analysis"))]
impl TokenSource for OutlineTokenSource<'_> {
    #[inline]
    fn next_token(&mut self) -> OutlineToken {
        if self.pending_idx < self.pending_len {
            let token = self.pending[self.pending_idx];
            self.pending_idx += 1;
            return token;
        }
        if self.eof {
            return OutlineToken::EOF;
        }
        let Some(lexeme) = self.scanner.next_lexeme() else {
            self.eof = true;
            return OutlineToken {
                kind: OutlineTokenKind::Eof,
                start: self.source.len(),
                end: self.source.len(),
            };
        };
        let start = lexeme.span.start as usize;
        let end = lexeme.span.end as usize;
        match lexeme.kind {
            LexemeKind::Ident => OutlineToken {
                kind: OutlineTokenKind::Identifier,
                start,
                end,
            },
            LexemeKind::Number
            | LexemeKind::String
            | LexemeKind::Template
            | LexemeKind::Regex
            | LexemeKind::Jsx => OutlineToken {
                kind: OutlineTokenKind::Literal,
                start,
                end,
            },
            LexemeKind::Comment => OutlineToken {
                kind: OutlineTokenKind::Comment,
                start,
                end,
            },
            LexemeKind::DocComment => OutlineToken {
                kind: OutlineTokenKind::DocComment,
                start,
                end,
            },
            LexemeKind::Punct => {
                let bytes = self.source.as_bytes();
                if end == start + 1 && bytes[start].is_ascii() {
                    let byte = bytes[start];
                    let kind = if outline_punct_byte(byte) {
                        OutlineTokenKind::Punct(byte)
                    } else {
                        OutlineTokenKind::Compound
                    };
                    return OutlineToken { kind, start, end };
                }
                self.pending_len = 0;
                self.pending_idx = 0;
                for (offset, ch) in self.source[start..end].char_indices() {
                    let token_start = start + offset;
                    let token_end = token_start + ch.len_utf8();
                    let kind = if ch.is_ascii() && outline_punct_byte(ch as u8) {
                        OutlineTokenKind::Punct(ch as u8)
                    } else {
                        OutlineTokenKind::Compound
                    };
                    self.push(kind, token_start, token_end);
                }
                self.pending_idx = 1;
                self.pending[0]
            }
            LexemeKind::Eof => OutlineToken::EOF,
        }
    }
}

#[cfg(all(test, feature = "analysis"))]
#[cfg(all(test, feature = "analysis"))]
fn outline_punct_byte(byte: u8) -> bool {
    matches!(
        byte,
        b'(' | b')'
            | b'{'
            | b'}'
            | b'['
            | b']'
            | b';'
            | b','
            | b':'
            | b'.'
            | b'<'
            | b'>'
            | b'='
            | b'*'
            | b'&'
            | b'|'
            | b'+'
            | b'-'
            | b'!'
            | b'?'
            | b'~'
            | b'%'
            | b'^'
            | b'/'
            | b'@'
            | b'#'
    )
}
