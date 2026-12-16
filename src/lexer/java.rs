use super::{Token, TokenKind, TokenSource};
use unicode_ident::{is_xid_continue, is_xid_start};

pub(crate) struct Lexer<'a> {
    source: &'a str,
    offset: usize,
}

impl<'a> Lexer<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        Self { source, offset: 0 }
    }

    fn bytes(&self) -> &[u8] {
        self.source.as_bytes()
    }

    fn peek(&self, at: usize) -> Option<u8> {
        self.bytes().get(at).copied()
    }

    fn skip_whitespace(&mut self) {
        while let Some(ch) = self.source[self.offset..].chars().next() {
            if ch.is_whitespace() {
                self.offset += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn scan_quoted(&self, quote: u8) -> usize {
        let b = self.bytes();
        let mut p = self.offset + 1;
        while p < b.len() {
            match b[p] {
                b'\\' => p = (p + 2).min(b.len()),
                byte if byte == quote => return p + 1,
                b'\n' | b'\r' => return p,
                _ => p += 1,
            }
        }
        b.len()
    }

    fn scan_text_block(&self) -> usize {
        let b = self.bytes();
        let mut p = self.offset + 3;
        while p + 2 < b.len() {
            if b[p] == b'\\' {
                p = (p + 2).min(b.len());
            } else if b[p] == b'"' && b[p + 1] == b'"' && b[p + 2] == b'"' {
                return p + 3;
            } else {
                p += 1;
            }
        }
        b.len()
    }

    fn scan_number(&mut self) -> usize {
        let b = self.bytes();
        let mut p = self.offset + 1;
        while p < b.len() {
            let byte = b[p];
            if byte.is_ascii_alphanumeric()
                || byte == b'_'
                || byte == b'.'
                || ((byte == b'+' || byte == b'-')
                    && matches!(b.get(p - 1), Some(b'e' | b'E' | b'p' | b'P')))
            {
                p += 1;
            } else {
                break;
            }
        }
        p
    }
}

impl TokenSource for Lexer<'_> {
    fn next_token(&mut self) -> Token {
        self.skip_whitespace();
        let start = self.offset;
        let Some(byte) = self.peek(start) else {
            return Token {
                kind: TokenKind::Eof,
                start,
                end: start,
            };
        };
        if byte == b'/' && self.peek(start + 1) == Some(b'/') {
            while self.offset < self.bytes().len() && self.bytes()[self.offset] != b'\n' {
                self.offset += 1;
            }
            return Token {
                kind: TokenKind::Comment,
                start,
                end: self.offset,
            };
        }
        if byte == b'/' && self.peek(start + 1) == Some(b'*') {
            let doc = self.peek(start + 2) == Some(b'*') && self.peek(start + 3) != Some(b'/');
            self.offset += 2;
            while self.offset + 1 < self.bytes().len() {
                if self.bytes()[self.offset] == b'*' && self.bytes()[self.offset + 1] == b'/' {
                    self.offset += 2;
                    break;
                }
                self.offset += 1;
            }
            if self.offset + 1 >= self.bytes().len()
                && self.bytes().get(self.offset.saturating_sub(2)..self.offset) != Some(b"*/")
            {
                self.offset = self.bytes().len();
            }
            return Token {
                kind: if doc {
                    TokenKind::DocComment
                } else {
                    TokenKind::Comment
                },
                start,
                end: self.offset,
            };
        }
        if byte == b'"' && self.peek(start + 1) == Some(b'"') && self.peek(start + 2) == Some(b'"')
        {
            let end = self.scan_text_block();
            self.offset = end;
            return Token {
                kind: TokenKind::Literal,
                start,
                end,
            };
        }
        if matches!(byte, b'"' | b'\'') {
            let end = self.scan_quoted(byte);
            self.offset = end;
            return Token {
                kind: TokenKind::Literal,
                start,
                end,
            };
        }
        if byte.is_ascii_digit() {
            self.offset = self.scan_number();
            return Token {
                kind: TokenKind::Literal,
                start,
                end: self.offset,
            };
        }
        let ch = self.source[start..].chars().next().unwrap();
        if ch == '$' || ch == '_' || is_xid_start(ch) {
            self.offset += ch.len_utf8();
            while let Some(c) = self.source[self.offset..].chars().next() {
                if c == '$' || c == '_' || is_xid_continue(c) {
                    self.offset += c.len_utf8();
                } else {
                    break;
                }
            }
            return Token {
                kind: TokenKind::Identifier,
                start,
                end: self.offset,
            };
        }
        self.offset += ch.len_utf8();
        let kind = if matches!(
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
                | b'$'
        ) {
            TokenKind::Punct(byte)
        } else {
            TokenKind::Compound
        };
        Token {
            kind,
            start,
            end: self.offset,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Lexer;
    use crate::lexer::{TokenKind, TokenSource};

    #[test]
    fn java_javadoc_text_blocks_and_comments() {
        let source = "/** docs */\nclass C { String s = \"\"\"\nclass Fake {}\n\"\"\"; } // tail\n";
        let mut lexer = Lexer::new(source);
        let mut kinds = Vec::new();
        loop {
            let token = lexer.next_token();
            if token.kind == TokenKind::Eof {
                break;
            }
            kinds.push(token.kind);
        }
        assert!(kinds.contains(&TokenKind::DocComment));
        assert_eq!(
            kinds
                .iter()
                .filter(|k| **k == TokenKind::Identifier)
                .count(),
            4
        );
    }
}
