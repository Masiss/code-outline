use crate::engine::frontends::shared::outline_stream::{Token, TokenKind, TokenSource};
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

    fn string_quote_offset(&self, start: usize) -> Option<usize> {
        let bytes = self.bytes();
        let first = *bytes.get(start)?;
        if first == b'\'' || first == b'"' {
            return Some(0);
        }
        if !first.is_ascii_alphabetic() {
            return None;
        }
        for len in 1..=2usize {
            let prefix = bytes.get(start..start + len)?;
            if !prefix
                .iter()
                .all(|b| matches!(b, b'r' | b'R' | b'b' | b'B' | b'u' | b'U' | b'f' | b'F'))
            {
                return None;
            }
            if let Some(quote @ (b'\'' | b'"')) = bytes.get(start + len).copied() {
                let _ = quote;
                return Some(len);
            }
        }
        None
    }

    fn scan_string(&mut self, quote_at: usize) -> usize {
        let b = self.bytes();
        let quote = b[quote_at];
        let triple = b.get(quote_at + 1) == Some(&quote) && b.get(quote_at + 2) == Some(&quote);
        if triple {
            let mut p = quote_at + 3;
            while p + 2 < b.len() {
                if b[p] == b'\\' {
                    p = (p + 2).min(b.len());
                } else if b[p] == quote && b[p + 1] == quote && b[p + 2] == quote {
                    return p + 3;
                } else {
                    p += 1;
                }
            }
            return b.len();
        }
        let mut p = quote_at + 1;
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

    fn scan_number(&mut self) -> usize {
        let b = self.bytes();
        let mut p = self.offset + 1;
        while p < b.len() {
            let byte = b[p];
            if byte.is_ascii_alphanumeric()
                || byte == b'_'
                || byte == b'.'
                || ((byte == b'+' || byte == b'-') && matches!(b.get(p - 1), Some(b'e' | b'E')))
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
        if byte == b'#' {
            while self.offset < self.bytes().len() && self.bytes()[self.offset] != b'\n' {
                self.offset += 1;
            }
            return Token {
                kind: TokenKind::Comment,
                start,
                end: self.offset,
            };
        }
        if let Some(prefix_len) = self.string_quote_offset(start) {
            let quote_at = start + prefix_len;
            let end = self.scan_string(quote_at);
            self.offset = end;
            return Token {
                kind: TokenKind::Literal,
                start,
                end,
            };
        }
        if byte.is_ascii_digit()
            || (byte == b'.' && self.peek(start + 1).is_some_and(|b| b.is_ascii_digit()))
        {
            self.offset = self.scan_number();
            return Token {
                kind: TokenKind::Literal,
                start,
                end: self.offset,
            };
        }
        let ch = self.source[start..].chars().next().unwrap();
        if ch == '_' || is_xid_start(ch) {
            self.offset += ch.len_utf8();
            while let Some(c) = self.source[self.offset..].chars().next() {
                if c == '_' || is_xid_continue(c) {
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
    use crate::engine::frontends::shared::outline_stream::{TokenKind, TokenSource};

    #[test]
    fn python_strings_comments_and_prefixes() {
        let source = "x = rb'''def Fake():\\n'''\n# doc\nf\"value {x}\"";
        let mut lexer = Lexer::new(source);
        let mut tokens = Vec::new();
        loop {
            let token = lexer.next_token();
            if token.kind == TokenKind::Eof {
                break;
            }
            tokens.push((token.kind, source[token.start..token.end].to_owned()));
        }
        assert!(
            tokens
                .iter()
                .any(|(kind, text)| *kind == TokenKind::Comment && text == "# doc")
        );
        assert!(
            tokens
                .iter()
                .any(|(kind, text)| *kind == TokenKind::Literal && text.starts_with("rb'''"))
        );
        assert!(
            !tokens.iter().any(|(_, text)| text.contains("def Fake"))
                || tokens
                    .iter()
                    .filter(|(_, text)| text.starts_with("rb'''"))
                    .count()
                    == 1
        );
        assert!(
            tokens
                .iter()
                .filter(|(kind, _)| *kind == TokenKind::Identifier)
                .all(|(_, text)| text != "Fake")
        );
    }
}
