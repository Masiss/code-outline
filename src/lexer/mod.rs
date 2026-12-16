pub(super) mod cpp;
pub(super) mod csharp;
pub(super) mod go;
pub(super) mod java;
pub(super) mod js;
pub(super) mod python;
pub(super) mod rust;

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
    pub(crate) fn text(self, source: &str) -> Option<&str> {
        source.get(self.start..self.end)
    }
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
#[cfg(test)]
mod tests {
    use super::*;
    struct Source(usize);
    impl TokenSource for Source {
        fn next_token(&mut self) -> Token {
            let n = self.0;
            self.0 += 1;
            if n < 2 {
                Token {
                    kind: TokenKind::Punct(b'a' + n as u8),
                    start: n,
                    end: n + 1,
                }
            } else {
                Token {
                    kind: TokenKind::Eof,
                    start: n,
                    end: n,
                }
            }
        }
    }
    #[test]
    fn cursor_lookahead_and_bump() {
        let mut c = Cursor::new(Source(0));
        assert_eq!(c.peek(1).kind, TokenKind::Punct(b'b'));
        assert_eq!(c.bump().kind, TokenKind::Punct(b'a'));
        assert_eq!(c.bump().kind, TokenKind::Punct(b'b'));
        assert_eq!(c.peek(0).kind, TokenKind::Eof);
    }
}

#[cfg(test)]
mod rust_tests {
    use super::{TokenKind, TokenSource, rust::Lexer};
    #[test]
    fn four_slash_line_comment_is_not_an_outer_doc_comment() {
        let mut lexer = Lexer::new("/// outer\n//// ordinary\n//! inner\n");
        assert_eq!(lexer.next_token().kind, TokenKind::DocComment);
        assert_eq!(lexer.next_token().kind, TokenKind::Comment);
        assert_eq!(lexer.next_token().kind, TokenKind::DocComment);
    }
}

#[cfg(test)]
mod cpp_tests {
    use super::{TokenKind, TokenSource, cpp::Lexer};
    #[test]
    fn cpp_literals_are_opaque() {
        let mut l = Lexer::new("R\"x(fake { } )x\" u8\"fake\"");
        assert_eq!(l.next_token().kind, TokenKind::Literal);
        assert_eq!(l.next_token().kind, TokenKind::Literal);
    }
}

// Shared cursor owns lookahead only; sources retain language-specific lexing.
