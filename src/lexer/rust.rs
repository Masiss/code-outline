use super::{Token, TokenKind, TokenSource};
use memchr::{memchr, memchr2};

pub(crate) struct Lexer<'source> {
    source: &'source [u8],
    offset: usize,
}

impl<'source> Lexer<'source> {
    pub(crate) fn new(source: &'source str) -> Self {
        Self {
            source: source.as_bytes(),
            offset: 0,
        }
    }

    fn next_token(&mut self) -> Token {
        self.skip_space();
        let start = self.offset;
        let Some(&byte) = self.source.get(start) else {
            return Token {
                start,
                end: start,
                ..Token::EOF
            };
        };

        if byte == b'/' && self.source.get(start + 1) == Some(&b'/') {
            return self.line_comment();
        }
        if byte == b'/' && self.source.get(start + 1) == Some(&b'*') {
            return self.block_comment();
        }
        if let Some(end) = self.raw_string_end(start) {
            self.offset = end;
            return Self::token(TokenKind::Literal, start, end);
        }
        if let Some(end) = self.quoted_literal_end(start) {
            self.offset = end;
            return Self::token(TokenKind::Literal, start, end);
        }
        if matches!(
            (byte, self.source.get(start + 1).copied()),
            (b'-', Some(b'>')) | (b'=', Some(b'>')) | (b':', Some(b':'))
        ) {
            self.offset += 2;
            return Self::token(TokenKind::Compound, start, self.offset);
        }
        if is_ident_start_at(self.source, start) {
            self.offset = self.scan_identifier(start);
            return Self::token(TokenKind::Identifier, start, self.offset);
        }
        if byte.is_ascii_digit() {
            self.offset = self.scan_number(start);
            return Self::token(TokenKind::Literal, start, self.offset);
        }

        if byte >= 0x80 {
            self.offset += utf8_width(byte);
            return Self::token(TokenKind::Compound, start, self.offset);
        }
        self.offset += 1;
        Self::token(TokenKind::Punct(byte), start, self.offset)
    }

    fn skip_space(&mut self) {
        while let Some(&byte) = self.source.get(self.offset) {
            if byte.is_ascii_whitespace() {
                self.offset += 1;
            } else if byte >= 0x80 {
                let tail = &self.source[self.offset..];
                let width = utf8_width(byte);
                let Some(text) = std::str::from_utf8(tail.get(..width).unwrap_or(tail))
                    .ok()
                    .and_then(|value| value.chars().next())
                else {
                    break;
                };
                if !text.is_whitespace() {
                    break;
                }
                self.offset += text.len_utf8();
            } else {
                break;
            }
        }
    }

    fn line_comment(&mut self) -> Token {
        let start = self.offset;
        let third = self.source.get(start + 2).copied();
        let fourth = self.source.get(start + 3).copied();
        let kind = if third == Some(b'!') || (third == Some(b'/') && fourth != Some(b'/')) {
            TokenKind::DocComment
        } else {
            TokenKind::Comment
        };
        self.offset = memchr(b'\n', &self.source[start..])
            .map_or(self.source.len(), |relative| start + relative);
        Self::token(kind, start, self.offset)
    }

    fn block_comment(&mut self) -> Token {
        let start = self.offset;
        let doc = matches!(self.source.get(start + 2), Some(b'*' | b'!'));
        let mut depth = 1_u32;
        self.offset += 2;
        while self.offset < self.source.len() {
            let tail = &self.source[self.offset..];
            let Some(relative) = memchr2(b'/', b'*', tail) else {
                self.offset = self.source.len();
                break;
            };
            self.offset += relative;
            if self.offset + 1 >= self.source.len() {
                self.offset = self.source.len();
                break;
            }
            match (self.source[self.offset], self.source[self.offset + 1]) {
                (b'/', b'*') => {
                    depth = depth.saturating_add(1);
                    self.offset += 2;
                }
                (b'*', b'/') => {
                    depth -= 1;
                    self.offset += 2;
                    if depth == 0 {
                        break;
                    }
                }
                _ => self.offset += 1,
            }
        }
        Self::token(
            if doc {
                TokenKind::DocComment
            } else {
                TokenKind::Comment
            },
            start,
            self.offset,
        )
    }

    fn raw_string_end(&self, start: usize) -> Option<usize> {
        let bytes = self.source;
        let prefix = if bytes.get(start..start + 2) == Some(b"br")
            || bytes.get(start..start + 2) == Some(b"cr")
        {
            2
        } else if bytes.get(start) == Some(&b'r') {
            1
        } else {
            return None;
        };
        let mut quote = start + prefix;
        while bytes.get(quote) == Some(&b'#') {
            quote += 1;
        }
        if bytes.get(quote) != Some(&b'"') {
            return None;
        }
        let hashes = quote - start - prefix;
        let mut cursor = quote + 1;
        while let Some(relative) = memchr(b'"', &bytes[cursor..]) {
            let close = cursor + relative + 1;
            if bytes
                .get(close..close + hashes)
                .is_some_and(|suffix| suffix.iter().all(|byte| *byte == b'#'))
            {
                return Some(close + hashes);
            }
            cursor = close;
        }
        Some(bytes.len())
    }

    fn quoted_literal_end(&self, start: usize) -> Option<usize> {
        let bytes = self.source;
        let (quote_at, quote) = if matches!(bytes.get(start), Some(b'b' | b'c'))
            && matches!(bytes.get(start + 1), Some(b'\'' | b'"'))
        {
            (start + 1, bytes[start + 1])
        } else if matches!(bytes.get(start), Some(b'"' | b'\'')) {
            (start, bytes[start])
        } else {
            return None;
        };
        if quote == b'\'' {
            return self
                .char_literal_end(quote_at)
                .map(|end| end.max(start + 1));
        }
        let mut cursor = quote_at + 1;
        while let Some(relative) = memchr2(b'\\', quote, &bytes[cursor..]) {
            cursor += relative;
            match bytes[cursor] {
                value if value == quote => return Some(cursor + 1),
                b'\\' => cursor = (cursor + 2).min(bytes.len()),
                _ => unreachable!("memchr2 only returns a quote or escape"),
            }
        }
        Some(bytes.len())
    }

    fn char_literal_end(&self, quote_at: usize) -> Option<usize> {
        let bytes = self.source;
        let mut cursor = quote_at + 1;
        match bytes.get(cursor).copied()? {
            b'\\' => {
                cursor += 1;
                match bytes.get(cursor).copied()? {
                    b'u' if bytes.get(cursor + 1) == Some(&b'{') => {
                        cursor += 2;
                        cursor = cursor.checked_add(memchr(b'}', &bytes[cursor..])?)? + 1;
                    }
                    b'x' => {
                        cursor += 1;
                        cursor = cursor.checked_add(2)?;
                    }
                    _ => cursor += 1,
                }
            }
            b'\n' | b'\r' | b'\'' => return None,
            first if first >= 0x80 => cursor += utf8_width(first),
            _ => cursor += 1,
        }
        (bytes.get(cursor) == Some(&b'\'')).then_some(cursor + 1)
    }

    fn scan_identifier(&self, start: usize) -> usize {
        let mut cursor = start;
        if self.source.get(start..start + 2) == Some(b"r#")
            && is_ident_start_at(self.source, start + 2)
        {
            cursor += 2;
        }
        if let Some(width) = ident_width(self.source, cursor, true) {
            cursor += width;
        }
        while let Some(width) = ident_width(self.source, cursor, false) {
            cursor += width;
        }
        cursor
    }

    fn scan_number(&self, start: usize) -> usize {
        let mut cursor = start + 1;
        while let Some(&byte) = self.source.get(cursor) {
            if byte.is_ascii_alphanumeric() || byte == b'_' {
                cursor += 1;
            } else {
                break;
            }
        }
        cursor
    }

    const fn token(kind: TokenKind, start: usize, end: usize) -> Token {
        Token { kind, start, end }
    }
}

fn char_at(source: &[u8], offset: usize) -> Option<char> {
    let first = *source.get(offset)?;
    let width = utf8_width(first);
    let bytes = source.get(offset..offset + width)?;
    std::str::from_utf8(bytes).ok()?.chars().next()
}

fn is_ident_start_at(source: &[u8], offset: usize) -> bool {
    source.get(offset).is_some_and(|byte| {
        if byte.is_ascii() {
            *byte == b'_' || byte.is_ascii_alphabetic()
        } else {
            char_at(source, offset).is_some_and(unicode_ident::is_xid_start)
        }
    })
}

fn ident_width(source: &[u8], offset: usize, first: bool) -> Option<usize> {
    let byte = *source.get(offset)?;
    if byte.is_ascii() {
        let accepted = if first {
            byte == b'_' || byte.is_ascii_alphabetic()
        } else {
            byte == b'_' || byte.is_ascii_alphanumeric()
        };
        return accepted.then_some(1);
    }
    let character = char_at(source, offset)?;
    let accepted = if first {
        unicode_ident::is_xid_start(character)
    } else {
        unicode_ident::is_xid_continue(character)
    };
    accepted.then_some(character.len_utf8())
}

const fn utf8_width(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first < 0xE0 {
        2
    } else if first < 0xF0 {
        3
    } else {
        4
    }
}

impl TokenSource for Lexer<'_> {
    fn next_token(&mut self) -> Token {
        Lexer::next_token(self)
    }
}

#[cfg(test)]
mod unicode_identifier_tests {
    use super::{Lexer, TokenKind};

    #[test]
    fn unicode_identifier_boundaries_are_exact() {
        let source = "fn αβ_1(x: i32) {}\n";
        let mut lexer = Lexer::new(source);
        let mut kinds = Vec::new();
        let mut spans = Vec::new();
        loop {
            let token = lexer.next_token();
            kinds.push(token.kind);
            spans.push((token.start, token.end));
            if token.kind == TokenKind::Eof {
                break;
            }
        }
        assert!(
            spans
                .iter()
                .any(|&(start, end)| &source[start..end] == "αβ_1")
        );
        assert!(kinds.contains(&TokenKind::Identifier));
    }
}

#[cfg(test)]
mod malformed_comment_tests {
    use super::{Lexer, TokenKind};

    #[test]
    fn unterminated_block_comment_at_eof_does_not_panic() {
        for source in ["/*", "/*/", "/**", "/* comment /", "/* comment *"] {
            let mut lexer = Lexer::new(source);
            let token = lexer.next_token();
            assert!(matches!(
                token.kind,
                TokenKind::Comment | TokenKind::DocComment
            ));
            assert_eq!(token.end, source.len());
            assert_eq!(lexer.next_token().kind, TokenKind::Eof);
        }
    }
}
