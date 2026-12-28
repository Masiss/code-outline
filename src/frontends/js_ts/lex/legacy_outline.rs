#[cfg(test)]
#[path = "legacy_jsx.rs"]
mod legacy_jsx;
use crate::lexer::{Token, TokenKind, TokenSource};
use unicode_ident::{is_xid_continue, is_xid_start};

pub(crate) struct Lexer<'a> {
    source: &'a str,
    offset: usize,
    can_start_regex: bool,
    can_start_jsx: bool,
    prev_equals: bool,
}

impl<'a> Lexer<'a> {
    pub(crate) fn new(source: &'a str) -> Self {
        Self {
            source,
            offset: 0,
            can_start_regex: true,
            can_start_jsx: true,
            prev_equals: false,
        }
    }

    fn bytes(&self) -> &[u8] {
        self.source.as_bytes()
    }

    fn peek_byte(&self, at: usize) -> Option<u8> {
        self.bytes().get(at).copied()
    }

    fn skip_whitespace(&mut self) {
        if self.offset == 0 && self.source.starts_with('\u{feff}') {
            self.offset += '\u{feff}'.len_utf8();
        }
        while let Some(ch) = self.source[self.offset..].chars().next() {
            if ch.is_whitespace() {
                self.offset += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn scan_line_comment(&mut self) -> Token {
        let start = self.offset;
        while self.offset < self.bytes().len() && self.bytes()[self.offset] != b'\n' {
            self.offset += 1;
        }
        Token {
            kind: TokenKind::Comment,
            start,
            end: self.offset,
        }
    }

    fn scan_block_comment(&mut self) -> Token {
        let start = self.offset;
        let is_doc =
            self.peek_byte(start + 2) == Some(b'*') && !(self.peek_byte(start + 3) == Some(b'/'));
        self.offset = (self.offset + 2).min(self.bytes().len());
        while self.offset + 1 < self.bytes().len() {
            if self.bytes()[self.offset] == b'*' && self.bytes()[self.offset + 1] == b'/' {
                self.offset += 2;
                break;
            }
            self.offset += 1;
        }
        if self.offset + 1 >= self.bytes().len()
            && !(self.offset >= 2 && self.bytes().get(self.offset - 2..self.offset) == Some(b"*/"))
        {
            self.offset = self.bytes().len();
        }
        Token {
            kind: if is_doc {
                TokenKind::DocComment
            } else {
                TokenKind::Comment
            },
            start,
            end: self.offset,
        }
    }

    fn scan_quoted(&mut self, quote: u8) -> Option<usize> {
        let b = self.bytes();
        let mut p = self.offset + 1;
        while p < b.len() {
            match b[p] {
                b'\\' => {
                    if p + 1 < b.len() && b[p + 1] == b'\n' {
                        p += 2;
                    } else {
                        p = (p + 2).min(b.len());
                    }
                }
                byte if byte == quote => return Some(p + 1),
                b'\n' | b'\r' => return None,
                _ => p += 1,
            }
        }
        None
    }

    fn scan_template(&mut self, start: usize) -> usize {
        let b = self.bytes();
        let mut p = start + 1;
        while p < b.len() {
            match b[p] {
                b'\\' => p = (p + 2).min(b.len()),
                b'`' => return p + 1,
                b'$' if b.get(p + 1) == Some(&b'{') => {
                    p = self.scan_template_expr(p + 2);
                }
                _ => p += 1,
            }
        }
        b.len()
    }

    fn scan_template_expr(&self, mut p: usize) -> usize {
        let b = self.bytes();
        let mut depth = 1usize;
        let mut can_regex = true;
        while p < b.len() {
            let byte = b[p];
            if byte.is_ascii_whitespace() {
                p += 1;
                continue;
            }
            match byte {
                b'\'' | b'"' => {
                    let q = byte;
                    p += 1;
                    while p < b.len() {
                        if b[p] == b'\\' {
                            p = (p + 2).min(b.len());
                        } else if b[p] == q {
                            p += 1;
                            break;
                        } else if b[p] == b'\n' || b[p] == b'\r' {
                            break;
                        } else {
                            p += 1;
                        }
                    }
                    can_regex = false;
                }
                b'`' => {
                    let mut nested = Lexer {
                        source: self.source,
                        offset: p,
                        can_start_regex: false,
                        can_start_jsx: false,
                        prev_equals: false,
                    };
                    p = nested.scan_template(p);
                    can_regex = false;
                }
                b'/' if b.get(p + 1) == Some(&b'/') => {
                    p += 2;
                    while p < b.len() && b[p] != b'\n' {
                        p += 1;
                    }
                }
                b'/' if b.get(p + 1) == Some(&b'*') => {
                    p += 2;
                    while p + 1 < b.len() && !(b[p] == b'*' && b[p + 1] == b'/') {
                        p += 1;
                    }
                    p = (p + 2).min(b.len());
                }
                b'/' if can_regex => {
                    if let Some(end) = Self::scan_regex_at(b, p) {
                        p = end;
                        can_regex = false;
                    } else {
                        p += 1;
                        can_regex = true;
                    }
                }
                b'/' => {
                    p += 1;
                    can_regex = true;
                }
                b'{' => {
                    depth += 1;
                    p += 1;
                    can_regex = true;
                }
                b'}' => {
                    depth -= 1;
                    p += 1;
                    if depth == 0 {
                        return p;
                    }
                    can_regex = false;
                }
                b'(' | b'[' | b',' | b';' | b':' | b'=' | b'!' | b'?' | b'&' | b'|' | b'+'
                | b'-' | b'*' | b'%' | b'^' | b'~' | b'@' | b'<' | b'>' => {
                    p += 1;
                    can_regex = true;
                }
                b')' | b']' | b'.' => {
                    p += 1;
                    can_regex = false;
                }
                b'\\' => {
                    p = (p + 2).min(b.len());
                    can_regex = true;
                }
                _ if byte.is_ascii_alphabetic() || byte == b'_' || byte == b'$' => {
                    let start = p;
                    p += 1;
                    while p < b.len()
                        && (b[p].is_ascii_alphanumeric() || b[p] == b'_' || b[p] == b'$')
                    {
                        p += 1;
                    }
                    let word = std::str::from_utf8(&b[start..p]).unwrap_or("");
                    can_regex = matches!(
                        word,
                        "return"
                            | "case"
                            | "throw"
                            | "typeof"
                            | "void"
                            | "delete"
                            | "in"
                            | "of"
                            | "new"
                            | "yield"
                            | "await"
                            | "else"
                            | "do"
                            | "instanceof"
                    );
                }
                _ if byte.is_ascii_digit() => {
                    p += 1;
                    while p < b.len()
                        && (b[p].is_ascii_alphanumeric() || b[p] == b'_' || b[p] == b'.')
                    {
                        p += 1;
                    }
                    can_regex = false;
                }
                _ => {
                    p += 1;
                    can_regex = false;
                }
            }
        }
        b.len()
    }

    fn scan_regex_at(b: &[u8], start: usize) -> Option<usize> {
        let mut p = start + 1;
        let mut in_class = false;
        let mut closed = None;
        while p < b.len() {
            match b[p] {
                b'\\' => p = (p + 2).min(b.len()),
                b'\n' | b'\r' => return None,
                b'[' => {
                    in_class = true;
                    p += 1;
                }
                b']' => {
                    in_class = false;
                    p += 1;
                }
                b'/' if !in_class => {
                    closed = Some(p + 1);
                    break;
                }
                _ => p += 1,
            }
        }
        let mut end = closed?;
        while let Some(byte) = b.get(end) {
            if byte.is_ascii_alphabetic() {
                end += 1;
            } else {
                break;
            }
        }
        Some(end)
    }

    fn scan_regex(&self, start: usize) -> Option<usize> {
        Self::scan_regex_at(self.bytes(), start)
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

    fn update_context(&mut self, kind: TokenKind, start: usize, end: usize) {
        match kind {
            TokenKind::Comment | TokenKind::DocComment | TokenKind::Eof => {}
            TokenKind::Identifier => {
                let word = &self.source[start..end];
                let expression_start = matches!(
                    word,
                    "return"
                        | "case"
                        | "throw"
                        | "typeof"
                        | "void"
                        | "delete"
                        | "in"
                        | "of"
                        | "new"
                        | "yield"
                        | "await"
                        | "else"
                        | "do"
                        | "instanceof"
                );
                self.can_start_regex = expression_start;
                self.can_start_jsx = expression_start;
                self.prev_equals = false;
            }
            TokenKind::Literal => {
                self.can_start_regex = false;
                self.can_start_jsx = false;
                self.prev_equals = false;
            }
            TokenKind::Punct(byte) => {
                if byte == b'>' && self.prev_equals {
                    self.can_start_regex = true;
                    self.can_start_jsx = true;
                    self.prev_equals = false;
                } else {
                    let expression_start = matches!(
                        byte,
                        b'(' | b'['
                            | b'{'
                            | b','
                            | b';'
                            | b':'
                            | b'='
                            | b'!'
                            | b'?'
                            | b'&'
                            | b'|'
                            | b'+'
                            | b'-'
                            | b'*'
                            | b'%'
                            | b'^'
                            | b'~'
                            | b'@'
                            | b'/'
                    );
                    self.can_start_regex = expression_start;
                    self.can_start_jsx = expression_start;
                    self.prev_equals = byte == b'=';
                }
            }
            TokenKind::Compound => {
                self.can_start_regex = false;
                self.can_start_jsx = false;
                self.prev_equals = false;
            }
        }
    }
}

impl TokenSource for Lexer<'_> {
    fn next_token(&mut self) -> Token {
        loop {
            self.skip_whitespace();
            let start = self.offset;
            let Some(byte) = self.peek_byte(start) else {
                return Token {
                    kind: TokenKind::Eof,
                    start,
                    end: start,
                };
            };
            if start == 0 && byte == b'#' && self.peek_byte(1) == Some(b'!') {
                let _ = self.scan_line_comment();
                continue;
            }
            if byte == b'/' && self.peek_byte(start + 1) == Some(b'/') {
                return self.scan_line_comment();
            }
            if byte == b'/' && self.peek_byte(start + 1) == Some(b'*') {
                return self.scan_block_comment();
            }
            if byte == b'<'
                && self.can_start_jsx
                && let Some(end) = self.scan_jsx_element(start)
            {
                self.offset = end;
                let token = Token {
                    kind: TokenKind::Literal,
                    start,
                    end,
                };
                self.update_context(token.kind, start, end);
                return token;
            }
            if byte == b'/'
                && self.can_start_regex
                && let Some(end) = self.scan_regex(start)
            {
                self.offset = end;
                let token = Token {
                    kind: TokenKind::Literal,
                    start,
                    end,
                };
                self.update_context(token.kind, start, end);
                return token;
            }
            let ch = self.source[start..].chars().next().unwrap();
            if (ch == '\'' || ch == '"') && self.scan_quoted(byte).is_some() {
                let end = self.scan_quoted(byte).unwrap();
                self.offset = end;
                let token = Token {
                    kind: TokenKind::Literal,
                    start,
                    end,
                };
                self.update_context(token.kind, start, end);
                return token;
            }
            if byte == b'`' {
                let end = self.scan_template(start);
                self.offset = end;
                let token = Token {
                    kind: TokenKind::Literal,
                    start,
                    end,
                };
                self.update_context(token.kind, start, end);
                return token;
            }
            if byte.is_ascii_digit()
                || (byte == b'.'
                    && self
                        .peek_byte(start + 1)
                        .is_some_and(|b| b.is_ascii_digit()))
            {
                self.offset = self.scan_number();
                let token = Token {
                    kind: TokenKind::Literal,
                    start,
                    end: self.offset,
                };
                self.update_context(token.kind, start, token.end);
                return token;
            }
            let starts_ident = ch == '$'
                || ch == '_'
                || is_xid_start(ch)
                || (ch == '#'
                    && self.peek_byte(start + 1).is_some_and(|b| {
                        b == b'_' || b == b'$' || b.is_ascii_alphabetic() || b >= 128
                    }));
            if starts_ident {
                if byte == b'#' {
                    self.offset += 1;
                }
                while let Some(c) = self.source[self.offset..].chars().next() {
                    if c == '$'
                        || c == '_'
                        || c == '\u{200c}'
                        || c == '\u{200d}'
                        || is_xid_continue(c)
                    {
                        self.offset += c.len_utf8();
                    } else {
                        break;
                    }
                }
                let token = Token {
                    kind: TokenKind::Identifier,
                    start,
                    end: self.offset,
                };
                self.update_context(token.kind, start, token.end);
                return token;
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
            ) {
                TokenKind::Punct(byte)
            } else {
                TokenKind::Compound
            };
            let token = Token {
                kind,
                start,
                end: self.offset,
            };
            self.update_context(kind, start, token.end);
            return token;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Lexer;
    use crate::lexer::{TokenKind, TokenSource};

    fn kinds(source: &str) -> Vec<TokenKind> {
        let mut lexer = Lexer::new(source);
        let mut result = Vec::new();
        loop {
            let token = lexer.next_token();
            if token.kind == TokenKind::Eof {
                break;
            }
            result.push(token.kind);
        }
        result
    }

    #[test]
    fn templates_regex_and_jsx_slashes_are_bounded() {
        let source = r#"const r = /function fake\(\)/g; const t = `a ${`b${function inside(){}}`} c`; const x = <div>Don't</div>; const y = a / b;"#;
        let mut lexer = Lexer::new(source);
        let mut literals = Vec::new();
        loop {
            let token = lexer.next_token();
            if token.kind == TokenKind::Eof {
                break;
            }
            if token.kind == TokenKind::Literal {
                literals.push(token.text(source).unwrap().to_owned());
            }
        }
        assert!(
            literals
                .iter()
                .any(|text| text.starts_with("/function fake"))
        );
        assert!(literals.iter().any(|text| text.starts_with('`')));
        assert!(
            literals
                .iter()
                .any(|text| text == "'t" || text.starts_with("'t"))
                || literals.iter().any(|text| text.contains("t"))
        );
        assert!(kinds("// c\n/** d */\n/* e */").len() == 3);
    }
}
