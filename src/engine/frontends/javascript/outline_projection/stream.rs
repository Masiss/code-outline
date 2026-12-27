//! Streaming token adapter over the canonical JS/TS lexical scanner.

use crate::engine::js_lex::{LexemeKind, Scanner};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TokenKind {
    Identifier,
    Literal,
    Comment,
    DocComment,
    Punct(u8),
    Compound,
    Eof,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Token {
    pub(crate) kind: TokenKind,
    pub(crate) start: usize,
    pub(crate) end: usize,
}
impl Token {
    pub(crate) const EOF: Self = Self {
        kind: TokenKind::Eof,
        start: 0,
        end: 0,
    };
}
pub(crate) trait TokenSource {
    fn next_token(&mut self) -> Token;
}
pub(crate) struct Cursor<S: TokenSource> {
    source: S,
    buffered: [Option<Token>; 4],
    head: usize,
    len: usize,
}
impl<S: TokenSource> Cursor<S> {
    pub(crate) fn new(source: S) -> Self {
        Self {
            source,
            buffered: [None; 4],
            head: 0,
            len: 0,
        }
    }
    pub(crate) fn peek(&mut self, index: usize) -> Token {
        let target = index.min(3);
        while self.len <= target {
            let token = self.source.next_token();
            let slot = (self.head + self.len) % 4;
            self.buffered[slot] = Some(token);
            self.len += 1;
            if token.kind == TokenKind::Eof {
                break;
            }
        }
        if target < self.len {
            self.buffered[(self.head + target) % 4].unwrap_or(Token::EOF)
        } else {
            self.buffered[(self.head + self.len - 1) % 4].unwrap_or(Token::EOF)
        }
    }
    pub(crate) fn bump(&mut self) -> Token {
        let token = self.peek(0);
        if token.kind != TokenKind::Eof {
            self.buffered[self.head] = None;
            self.head = (self.head + 1) % 4;
            self.len -= 1;
        }
        token
    }
}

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
