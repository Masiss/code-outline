use super::{Token, TokenKind, TokenSource};

#[derive(Default)]
pub(crate) struct LineCache {
    scanned: usize,
    line_start: usize,
}

impl LineCache {
    fn line_start_before(&mut self, source: &[u8], position: usize) -> usize {
        let position = position.min(source.len());
        if position >= self.scanned {
            let mut cursor = self.scanned;
            while cursor < position {
                if source[cursor] == b'\n' {
                    self.line_start = cursor + 1;
                }
                cursor += 1;
            }
            self.scanned = position;
            self.line_start
        } else {
            source[..position]
                .iter()
                .rposition(|&byte| byte == b'\n')
                .map_or(0, |index| index + 1)
        }
    }
}

pub(crate) fn preceding_doc_range(
    source: &str,
    start: usize,
    lines: &mut LineCache,
) -> Option<(usize, usize)> {
    let b = source.as_bytes();
    let start = start.min(b.len());
    let mut pos = start;
    let mut doc_start = None;
    let mut doc_end = 0usize;
    loop {
        let mut q = pos;
        while q > 0 && b[q - 1].is_ascii_whitespace() {
            q -= 1;
        }
        if q == 0 {
            break;
        }
        if q >= 2 && &b[q - 2..q] == b"*/" {
            let mut open = None;
            let mut k = q - 2;
            loop {
                if k >= 2 && b[k - 2] == b'/' && b[k - 1] == b'*' {
                    open = Some(k - 2);
                    break;
                }
                if k == 0 {
                    break;
                }
                k -= 1;
            }
            let Some(open) = open else { break };
            if doc_end == 0 {
                doc_end = q;
            }
            doc_start = Some(open);
            pos = open;
            continue;
        }
        let line_start = lines.line_start_before(b, q);
        let mut trimmed = line_start;
        while trimmed < q && b[trimmed].is_ascii_whitespace() {
            trimmed += 1;
        }
        if b.get(trimmed..trimmed + 2) == Some(b"//") {
            if doc_end == 0 {
                doc_end = q;
            }
            doc_start = Some(trimmed);
            pos = line_start;
            continue;
        }
        break;
    }
    doc_start.map(|start| (start, doc_end))
}

pub(crate) struct Lexer<'a> {
    source: &'a [u8],
    offset: usize,
}
impl<'a> Lexer<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        Self {
            source: source.as_bytes(),
            offset: 0,
        }
    }

    fn is_line_start(&self, pos: usize) -> bool {
        self.source[..pos]
            .iter()
            .rev()
            .take_while(|&&b| b != b'\n')
            .all(u8::is_ascii_whitespace)
    }

    fn consume_directive(&mut self, start: usize) {
        let mut end = start;
        while end < self.source.len() {
            let newline = self.source[end] == b'\n';
            let escaped = end > 0 && self.source[end - 1] == b'\\';
            end += 1;
            if newline && !escaped {
                break;
            }
        }
        self.offset = end;
    }

    fn skip_trivia(&mut self) {
        loop {
            while self
                .source
                .get(self.offset)
                .is_some_and(u8::is_ascii_whitespace)
            {
                self.offset += 1
            }
            if self.source.get(self.offset..self.offset + 2) == Some(b"//") {
                self.offset += 2;
                while self.offset < self.source.len() && self.source[self.offset] != b'\n' {
                    if self.source[self.offset] == b'\\'
                        && self.source.get(self.offset + 1) == Some(&b'\n')
                    {
                        self.offset += 2
                    } else {
                        self.offset += 1
                    }
                }
                continue;
            }
            if self.source.get(self.offset..self.offset + 2) == Some(b"/*") {
                self.offset += 2;
                while self.offset + 1 < self.source.len()
                    && self.source.get(self.offset..self.offset + 2) != Some(b"*/")
                {
                    self.offset += 1
                }
                self.offset = (self.offset + 2).min(self.source.len());
                continue;
            }
            break;
        }
    }
    fn prefixed_quote(&self, start: usize) -> Option<(usize, u8, bool)> {
        let b = self.source;
        for prefix in [
            &b"u8R"[..],
            b"uR",
            b"UR",
            b"LR",
            b"R",
            b"u8",
            b"u",
            b"U",
            b"L",
            b"",
        ] {
            if b.get(start..start + prefix.len()) == Some(prefix) {
                let q = start + prefix.len();
                if let Some(&quote @ (b'"' | b'\'')) = b.get(q) {
                    let raw = prefix.ends_with(b"R");
                    if raw && quote != b'"' {
                        continue;
                    }
                    return Some((q, quote, raw));
                }
            }
        }
        None
    }
    fn scan_literal(&mut self, quote_at: usize, quote: u8, raw: bool) -> usize {
        let b = self.source;
        if raw {
            let delimiter_start = quote_at + 1;
            let Some(rel) = b[delimiter_start..].iter().position(|&x| x == b'(') else {
                return b.len();
            };
            let open = delimiter_start + rel;
            if rel > 16 {
                return open + 1;
            }
            let delim = &b[delimiter_start..open];
            let mut p = open + 1;
            while p < b.len() {
                if b[p] == b')'
                    && b.get(p + 1..p + 1 + delim.len()) == Some(delim)
                    && b.get(p + 1 + delim.len()) == Some(&b'"')
                {
                    return p + 2 + delim.len();
                }
                p += 1
            }
            return b.len();
        }
        let mut p = quote_at + 1;
        while p < b.len() {
            if b[p] == b'\\' {
                p = (p + 2).min(b.len())
            } else if b[p] == quote {
                return p + 1;
            } else {
                p += 1
            }
        }
        b.len()
    }
}
impl TokenSource for Lexer<'_> {
    fn next_token(&mut self) -> Token {
        loop {
            self.skip_trivia();
            let start = self.offset;
            let Some(&byte) = self.source.get(start) else {
                return Token {
                    kind: TokenKind::Eof,
                    start,
                    end: start,
                };
            };
            if byte == b'#' && self.is_line_start(start) {
                self.consume_directive(start);
                continue;
            }
            if let Some((quote_at, quote, raw)) = self.prefixed_quote(start) {
                self.offset = self.scan_literal(quote_at, quote, raw);
                return Token {
                    kind: TokenKind::Literal,
                    start,
                    end: self.offset,
                };
            }
            if byte.is_ascii_alphabetic() || byte == b'_' || byte >= 128 {
                self.offset += 1;
                while self
                    .source
                    .get(self.offset)
                    .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b >= 128)
                {
                    self.offset += 1
                }
                return Token {
                    kind: TokenKind::Identifier,
                    start,
                    end: self.offset,
                };
            }
            if byte.is_ascii_digit() {
                self.offset += 1;
                while let Some(&b) = self.source.get(self.offset) {
                    if b == b'\''
                        && self
                            .source
                            .get(self.offset + 1)
                            .is_some_and(|next| next.is_ascii_alphanumeric() || *next == b'_')
                    {
                        self.offset += 2;
                    } else if b.is_ascii_alphanumeric() || b == b'_' {
                        self.offset += 1;
                    } else {
                        break;
                    }
                }
                return Token {
                    kind: TokenKind::Literal,
                    start,
                    end: self.offset,
                };
            }
            self.offset += 1;
            let kind = if matches!(
                byte,
                b'(' | b')'
                    | b'{'
                    | b'}'
                    | b'['
                    | b']'
                    | b';'
                    | b':'
                    | b','
                    | b'<'
                    | b'>'
                    | b'='
                    | b'*'
                    | b'&'
                    | b'~'
            ) {
                TokenKind::Punct(byte)
            } else {
                TokenKind::Compound
            };
            return Token {
                kind,
                start,
                end: self.offset,
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raw_string_prefix_does_not_consume_character_literal() {
        let mut lex = Lexer::new("R'c'");
        assert_eq!(lex.next_token().kind, TokenKind::Identifier);
        assert_eq!(lex.next_token().kind, TokenKind::Literal);
        assert_eq!(lex.next_token().kind, TokenKind::Eof);
    }

    #[test]
    fn literals_with_fake_declarations_are_single_tokens() {
        for (index, text) in [
            r####"R"tag(struct Fake { })tag""####,
            r####"u8R"tag2(class Fake {})tag2""####,
            r####"u8"struct Fake {}""####,
            r####"L'{'"####,
        ]
        .into_iter()
        .enumerate()
        {
            let mut lex = Lexer::new(text);
            assert_eq!(
                lex.next_token().kind,
                TokenKind::Literal,
                "fixture {index}: {text:?}"
            );
            assert_eq!(
                lex.next_token().kind,
                TokenKind::Eof,
                "fixture {index}: {text:?}"
            );
        }
    }
}
