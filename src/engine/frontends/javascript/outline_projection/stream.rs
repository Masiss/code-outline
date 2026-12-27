//! Streaming token adapter over the canonical JS/TS lexical scanner.

use crate::engine::js_lex::{LexemeKind, Scanner};

use crate::engine::frontends::shared::outline_stream::TokenSource;
pub(crate) use crate::engine::frontends::shared::outline_stream::{Cursor, Token, TokenKind};

/// Streaming outline token adapter. It walks the canonical scanner lazily and
/// splits grouped operators into the single-character token ABI consumed by
/// the outline streaming walker. No token vector is materialized.
pub(crate) struct OutlineTokenSource<'a> {
    source: &'a str,
    scanner: Scanner<'a>,
    pending: [Token; 4],
    pending_len: usize,
    pending_idx: usize,
    eof: bool,
}

impl<'a> OutlineTokenSource<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        Self {
            source,
            scanner: Scanner::new(source),
            pending: [Token::EOF; 4],
            pending_len: 0,
            pending_idx: 0,
            eof: false,
        }
    }

    #[inline]
    fn push(&mut self, kind: TokenKind, start: usize, end: usize) {
        if self.pending_len < self.pending.len() {
            self.pending[self.pending_len] = Token { kind, start, end };
            self.pending_len += 1;
        }
    }
}

impl TokenSource for OutlineTokenSource<'_> {
    #[inline]
    fn next_token(&mut self) -> Token {
        if self.pending_idx < self.pending_len {
            let token = self.pending[self.pending_idx];
            self.pending_idx += 1;
            return token;
        }
        if self.eof {
            return Token::EOF;
        }
        let Some(lexeme) = self.scanner.next_lexeme() else {
            self.eof = true;
            return Token {
                kind: TokenKind::Eof,
                start: self.source.len(),
                end: self.source.len(),
            };
        };
        let start = lexeme.span.start as usize;
        let end = lexeme.span.end as usize;
        match lexeme.kind {
            LexemeKind::Ident => Token {
                kind: TokenKind::Identifier,
                start,
                end,
            },
            LexemeKind::Number
            | LexemeKind::String
            | LexemeKind::Template
            | LexemeKind::Regex
            | LexemeKind::Jsx => Token {
                kind: TokenKind::Literal,
                start,
                end,
            },
            LexemeKind::Comment => Token {
                kind: TokenKind::Comment,
                start,
                end,
            },
            LexemeKind::DocComment => Token {
                kind: TokenKind::DocComment,
                start,
                end,
            },
            LexemeKind::Punct => {
                let bytes = self.source.as_bytes();
                if end == start + 1 && bytes[start].is_ascii() {
                    let byte = bytes[start];
                    let kind = if outline_punct_byte(byte) {
                        TokenKind::Punct(byte)
                    } else {
                        TokenKind::Compound
                    };
                    return Token { kind, start, end };
                }
                self.pending_len = 0;
                self.pending_idx = 0;
                for (offset, ch) in self.source[start..end].char_indices() {
                    let token_start = start + offset;
                    let token_end = token_start + ch.len_utf8();
                    let kind = if ch.is_ascii() && outline_punct_byte(ch as u8) {
                        TokenKind::Punct(ch as u8)
                    } else {
                        TokenKind::Compound
                    };
                    self.push(kind, token_start, token_end);
                }
                self.pending_idx = 1;
                self.pending[0]
            }
            LexemeKind::Eof => Token::EOF,
        }
    }
}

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
