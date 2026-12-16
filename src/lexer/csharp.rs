use super::{Token, TokenKind, TokenSource};
use unicode_ident::{is_xid_continue, is_xid_start};

pub(crate) struct Lexer<'a> {
    text: &'a str,
    source: &'a [u8],
    offset: usize,
}

impl<'a> Lexer<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        let bytes = source.as_bytes();
        let offset = usize::from(bytes.starts_with(&[0xef, 0xbb, 0xbf])) * 3;
        Self {
            text: source,
            source: bytes,
            offset,
        }
    }

    fn line_comment(&mut self) -> Token {
        let start = self.offset;
        self.offset += 2;
        while self.offset < self.source.len() && self.source[self.offset] != b'\n' {
            self.offset += 1;
        }
        let doc = self.source.get(start..start + 3) == Some(b"///")
            && self.source.get(start + 3) != Some(&b'/');
        Token {
            kind: if doc {
                TokenKind::DocComment
            } else {
                TokenKind::Comment
            },
            start,
            end: self.offset,
        }
    }

    fn block_comment(&mut self) -> Token {
        let start = self.offset;
        let doc = self.source.get(start..start + 3) == Some(b"/**")
            && self.source.get(start + 3) != Some(&b'*');
        self.offset += 2;
        while self.offset + 1 < self.source.len()
            && self.source.get(self.offset..self.offset + 2) != Some(b"*/")
        {
            self.offset += 1;
        }
        self.offset = (self.offset + 2).min(self.source.len());
        Token {
            kind: if doc {
                TokenKind::DocComment
            } else {
                TokenKind::Comment
            },
            start,
            end: self.offset,
        }
    }

    fn directive(&self, at: usize) -> bool {
        if self.source.get(at) != Some(&b'#') {
            return false;
        }
        let line_start = self.source[..at]
            .iter()
            .rposition(|&byte| byte == b'\n')
            .map_or(0, |newline| newline + 1);
        let prefix = &self.source[line_start..at];
        let prefix = if line_start == 0 && prefix.starts_with(&[0xef, 0xbb, 0xbf]) {
            &prefix[3..]
        } else {
            prefix
        };
        prefix
            .iter()
            .all(|byte| matches!(byte, b' ' | b'\t' | b'\r'))
    }

    fn scan_char(&self, start: usize) -> usize {
        let mut at = start + 1;
        while at < self.source.len() {
            match self.source[at] {
                b'\\' => at = (at + 2).min(self.source.len()),
                b'\'' => return at + 1,
                b'\n' => return at,
                _ => at += 1,
            }
        }
        at
    }

    fn string_prefix(&self, start: usize) -> Option<(usize, bool, bool)> {
        let mut quote = start;
        while matches!(self.source.get(quote), Some(b'$' | b'@')) {
            quote += 1;
        }
        if self.source.get(quote) != Some(&b'"') {
            return None;
        }
        let verbatim = self.source[start..quote].contains(&b'@');
        let interpolated = self.source[start..quote].contains(&b'$');
        Some((quote, verbatim, interpolated))
    }

    fn scan_string(&self, start: usize, nesting: usize) -> Option<usize> {
        let (quote, verbatim, interpolated) = self.string_prefix(start)?;
        let quote_count = self.source[quote..]
            .iter()
            .take_while(|&&byte| byte == b'"')
            .count();
        if quote_count >= 3 {
            let mut at = quote + quote_count;
            while at < self.source.len() {
                if self.source[at] == b'"' {
                    let run = self.source[at..]
                        .iter()
                        .take_while(|&&byte| byte == b'"')
                        .count();
                    if run >= quote_count {
                        return Some(at + run);
                    }
                    at += run;
                } else {
                    at += 1;
                }
            }
            return Some(self.source.len());
        }

        let mut at = quote + 1;
        while at < self.source.len() {
            match self.source[at] {
                b'"' if verbatim && self.source.get(at + 1) == Some(&b'"') => at += 2,
                b'"' => return Some(at + 1),
                b'\\' if !verbatim => at = (at + 2).min(self.source.len()),
                b'{' if interpolated && self.source.get(at + 1) == Some(&b'{') => at += 2,
                b'}' if interpolated && self.source.get(at + 1) == Some(&b'}') => at += 2,
                b'{' if interpolated => {
                    at = self.scan_interpolation(at + 1, nesting + 1);
                }
                b'\n' if !verbatim => return Some(at),
                _ => at += 1,
            }
        }
        Some(self.source.len())
    }

    fn scan_interpolation(&self, mut at: usize, nesting: usize) -> usize {
        if nesting > 64 {
            return self.source.len();
        }
        let mut depth = 1usize;
        while at < self.source.len() {
            if self.source.get(at..at + 2) == Some(b"//") {
                at += 2;
                while at < self.source.len() && self.source[at] != b'\n' {
                    at += 1;
                }
                continue;
            }
            if self.source.get(at..at + 2) == Some(b"/*") {
                at += 2;
                while at + 1 < self.source.len() && self.source.get(at..at + 2) != Some(b"*/") {
                    at += 1;
                }
                at = (at + 2).min(self.source.len());
                continue;
            }
            if self.source[at] == b'\'' {
                at = self.scan_char(at);
                continue;
            }
            if matches!(self.source[at], b'"' | b'$' | b'@')
                && let Some(end) = self.scan_string(at, nesting + 1)
            {
                at = end;
                continue;
            }
            match self.source[at] {
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return at + 1;
                    }
                }
                _ => {}
            }
            at += 1;
        }
        self.source.len()
    }

    fn identifier_end(&self, start: usize) -> Option<usize> {
        let escaped = self.source[start] == b'@';
        let mut at = start + usize::from(escaped);
        let first = self.text.get(at..)?.chars().next()?;
        if first != '_' && !is_xid_start(first) {
            return None;
        }
        at += first.len_utf8();
        while let Some(ch) = self.text.get(at..).and_then(|rest| rest.chars().next()) {
            if ch != '_' && !is_xid_continue(ch) {
                break;
            }
            at += ch.len_utf8();
        }
        Some(at)
    }

    fn next(&mut self) -> Token {
        while self
            .source
            .get(self.offset)
            .is_some_and(u8::is_ascii_whitespace)
        {
            self.offset += 1;
        }
        let start = self.offset;
        let Some(&byte) = self.source.get(start) else {
            return Token {
                kind: TokenKind::Eof,
                start,
                end: start,
            };
        };
        if self.source.get(start..start + 2) == Some(b"//") {
            return self.line_comment();
        }
        if self.source.get(start..start + 2) == Some(b"/*") {
            return self.block_comment();
        }
        if self.directive(start) {
            self.offset += 1;
            while self.offset < self.source.len() && self.source[self.offset] != b'\n' {
                self.offset += 1;
            }
            return Token {
                kind: TokenKind::Comment,
                start,
                end: self.offset,
            };
        }
        if byte == b'\'' {
            self.offset = self.scan_char(start);
            return Token {
                kind: TokenKind::Literal,
                start,
                end: self.offset,
            };
        }
        if let Some(end) = self.scan_string(start, 0) {
            self.offset = end;
            return Token {
                kind: TokenKind::Literal,
                start,
                end,
            };
        }
        if byte == b'@' {
            if let Some(end) = self.identifier_end(start) {
                self.offset = end;
                return Token {
                    kind: TokenKind::Identifier,
                    start,
                    end,
                };
            }
        } else if let Some(end) = self.identifier_end(start) {
            self.offset = end;
            return Token {
                kind: TokenKind::Identifier,
                start,
                end,
            };
        }
        if byte.is_ascii_digit() {
            self.offset += 1;
            while self
                .source
                .get(self.offset)
                .is_some_and(|next| next.is_ascii_alphanumeric() || *next == b'_')
            {
                self.offset += 1;
            }
            return Token {
                kind: TokenKind::Literal,
                start,
                end: self.offset,
            };
        }
        if byte >= 128 {
            let rest = std::str::from_utf8(&self.source[start..]).expect("source is UTF-8");
            self.offset += rest.chars().next().expect("non-empty suffix").len_utf8();
            return Token {
                kind: TokenKind::Compound,
                start,
                end: self.offset,
            };
        }
        self.offset += 1;
        let kind = if b"(){}[];:,.<>?=+-*/&|^!~".contains(&byte) {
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

impl TokenSource for Lexer<'_> {
    fn next_token(&mut self) -> Token {
        self.next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bom_comments_directives_and_escaped_identifiers_keep_original_offsets() {
        let source = "\u{feff}/// XML docs\n#if DEBUG\nclass @class {}\n#endif\n";
        let mut lexer = Lexer::new(source);
        let docs = lexer.next_token();
        assert_eq!(docs.kind, TokenKind::DocComment);
        assert_eq!(docs.start, 3);
        assert_eq!(docs.text(source), Some("/// XML docs"));
        assert_eq!(lexer.next_token().kind, TokenKind::Comment);
        assert_eq!(lexer.next_token().text(source), Some("class"));
        assert_eq!(lexer.next_token().text(source), Some("@class"));
        assert_eq!(lexer.next_token().kind, TokenKind::Punct(b'{'));
        assert_eq!(lexer.next_token().kind, TokenKind::Punct(b'}'));
        assert_eq!(lexer.next_token().kind, TokenKind::Comment);
        assert_eq!(lexer.next_token().kind, TokenKind::Eof);
    }

    #[test]
    fn strings_and_characters_are_opaque_to_outline_tokens() {
        let source = r#"'R' "normal fake class A {}" @"verb""atim" $"text {Call("nested { }", new { X = 1 })} fake class B {}" $@"{Nested("text")}" @ $"no""#;
        let mut lexer = Lexer::new(source);
        assert_eq!(lexer.next_token().kind, TokenKind::Literal);
        assert_eq!(lexer.next_token().kind, TokenKind::Literal);
        assert_eq!(lexer.next_token().kind, TokenKind::Literal);
        assert_eq!(lexer.next_token().kind, TokenKind::Literal);
        assert_eq!(lexer.next_token().kind, TokenKind::Literal);
        let escaped = lexer.next_token();
        assert_eq!(escaped.kind, TokenKind::Compound);
    }

    #[test]
    fn raw_and_interpolated_raw_strings_are_single_literals() {
        let source = "\"\"\"raw { }\"\"\" $$\"\"\"{{ fake class Nope { } }}\"\"\" class Real {}";
        let mut lexer = Lexer::new(source);
        assert_eq!(lexer.next_token().kind, TokenKind::Literal);
        assert_eq!(lexer.next_token().kind, TokenKind::Literal);
        assert_eq!(lexer.next_token().text(source), Some("class"));
        assert_eq!(lexer.next_token().text(source), Some("Real"));
    }
}
