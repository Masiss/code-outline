use crate::SymbolKind;
use crate::lexer::{Cursor, Token, TokenKind, csharp::Lexer};
use crate::{Declaration, Diagnostic, DiagnosticKind, ParseResult, ScopeId, TextRange};

mod locals;
mod members;

struct Parser<'a> {
    source: &'a str,
    cursor: Cursor<Lexer<'a>>,
    result: ParseResult,
    scopes: Vec<ScopeId>,
    pending_doc: Option<(usize, usize)>,
}

impl<'a> Parser<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            cursor: Cursor::new(Lexer::new(source)),
            result: ParseResult::default(),
            scopes: Vec::new(),
            pending_doc: None,
        }
    }

    fn parse(mut self) -> ParseResult {
        self.items(false, false);
        self.result
    }

    fn items(&mut self, stop_at_brace: bool, in_type: bool) -> usize {
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                if stop_at_brace {
                    self.unclosed(token.start, token.end);
                }
                return token.end;
            }
            if self.is_punct(b'}') {
                if stop_at_brace {
                    return self.bump().end;
                }
                self.bump();
                continue;
            }
            if self.take_trivia() {
                continue;
            }
            let before = token.start;
            if in_type {
                self.member();
            } else {
                self.top_level_item();
            }
            if self.peek(0).start == before && self.peek(0).kind != TokenKind::Eof {
                self.pending_doc = None;
                self.bump();
            }
        }
    }

    fn top_level_item(&mut self) {
        self.skip_prefix();
        let start = self.peek(0).start;
        if self.is_word("global") && self.is_word_at(1, "using") {
            self.bump();
            self.skip_directive();
            return;
        }
        if self.is_word("using") {
            self.skip_directive();
            return;
        }
        if self.is_word("extern") && self.is_word_at(1, "alias") {
            self.bump();
            self.bump();
            self.skip_directive();
            return;
        }
        self.skip_modifiers();
        let keyword = self.peek(0);
        let source = self.source;
        match keyword.text(source).unwrap_or("") {
            "namespace" => self.namespace(start),
            "class" => self.type_decl(start, "class"),
            "struct" => self.type_decl(start, "struct"),
            "interface" => self.type_decl(start, "interface"),
            "enum" => self.type_decl(start, "enum"),
            "record" => self.type_decl(start, "record"),
            "delegate" => self.delegate(start),
            _ => {
                self.scan_top_level_remainder(start);
            }
        }
    }

    fn namespace(&mut self, start: usize) {
        self.bump();
        let mut name = None;
        let mut name_end = 0;
        let mut header_end = self.cursor.peek(0).start;
        while self.peek(0).kind != TokenKind::Eof && !self.is_punct(b'{') && !self.is_punct(b';') {
            let token = self.bump();
            if token.kind == TokenKind::Identifier {
                name.get_or_insert(token);
                name_end = token.end;
            }
            header_end = token.end;
        }
        let Some(first) = name else {
            self.skip_statement();
            return;
        };
        let name = Token {
            end: name_end,
            ..first
        };
        let delimiter = self.peek(0);
        if self.is_punct(b';') {
            let end = self.bump().end;
            let index = self.add(SymbolKind::Module, name, start, header_end, end, true);
            self.scopes.push(ScopeId(index as u32));
            let file_end = self.items(false, false);
            self.scopes.pop();
            self.result.declarations[index].range = TextRange::from_usize(start, file_end);
            return;
        }
        if self.is_punct(b'{') {
            let open = self.bump();
            let index = self.add(SymbolKind::Module, name, start, header_end, open.end, true);
            self.scopes.push(ScopeId(index as u32));
            let end = self.items(true, false);
            self.scopes.pop();
            self.result.declarations[index].range = TextRange::from_usize(start, end);
        } else {
            self.unclosed(delimiter.start, delimiter.end);
        }
    }

    fn type_decl(&mut self, start: usize, word: &str) {
        let keyword = self.bump();
        if word == "record" && (self.is_word("class") || self.is_word("struct")) {
            self.bump();
        }
        let name = self.peek(0);
        if name.kind != TokenKind::Identifier {
            self.skip_statement();
            return;
        }
        self.bump();
        let (header_end, delimiter) = self.header_end();
        let kind = match word {
            "enum" => SymbolKind::Enum,
            "interface" => SymbolKind::Interface,
            _ => SymbolKind::Class,
        };
        if delimiter.kind == TokenKind::Punct(b'{') {
            if word == "enum" {
                let index = self.add(kind, name, start, header_end, delimiter.end, true);
                self.scopes.push(ScopeId(index as u32));
                self.bump();
                let end = self.enum_members();
                self.scopes.pop();
                self.result.declarations[index].range = TextRange::from_usize(start, end);
            } else {
                let index = self.add(kind, name, start, header_end, delimiter.end, true);
                self.scopes.push(ScopeId(index as u32));
                self.bump();
                let end = self.items(true, true);
                self.scopes.pop();
                self.result.declarations[index].range = TextRange::from_usize(start, end);
            }
        } else if delimiter.kind == TokenKind::Punct(b';') {
            let end = self.bump().end;
            self.add(kind, name, start, header_end, end, false);
        } else if delimiter.kind == TokenKind::Eof {
            self.add(kind, name, start, header_end, delimiter.end, false);
            self.unclosed(keyword.start, delimiter.end);
        }
    }

    fn header_end(&mut self) -> (usize, Token) {
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut angles = 0usize;
        let mut end = self.cursor.peek(0).start;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                return (end, token);
            }
            if parens == 0 && brackets == 0 && angles == 0 {
                if self.is_punct(b'{') || self.is_punct(b';') {
                    return (end, token);
                }
                if self.is_punct(b'}') {
                    return (end, token);
                }
            }
            match token.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                TokenKind::Punct(b'<') => angles += 1,
                TokenKind::Punct(b'>') => angles = angles.saturating_sub(1),
                _ => {}
            }
            end = self.bump().end;
        }
    }

    fn enum_members(&mut self) -> usize {
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                self.unclosed(token.start, token.end);
                return token.end;
            }
            if self.is_punct(b'}') {
                return self.bump().end;
            }
            if self.take_trivia() {
                continue;
            }
            self.skip_attributes();
            let name = self.peek(0);
            if name.kind != TokenKind::Identifier {
                self.bump();
                continue;
            }
            self.bump();
            let mut end = name.end;
            let mut parens = 0usize;
            let mut brackets = 0usize;
            loop {
                let token = self.peek(0);
                if token.kind == TokenKind::Eof
                    || (parens == 0
                        && brackets == 0
                        && (self.is_punct(b',') || self.is_punct(b'}')))
                {
                    break;
                }
                match token.kind {
                    TokenKind::Punct(b'(') => parens += 1,
                    TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                    TokenKind::Punct(b'[') => brackets += 1,
                    TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                    _ => {}
                }
                end = self.bump().end;
            }
            self.add(SymbolKind::Value, name, name.start, end, end, false);
            if self.is_punct(b',') {
                self.bump();
            }
        }
    }

    fn delegate(&mut self, start: usize) {
        self.bump();
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut angles = 0usize;
        let mut last_name = None;
        let mut name = None;
        let mut signature_end = start;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof
                || (parens == 0 && brackets == 0 && angles == 0 && self.is_punct(b'}'))
            {
                if token.kind == TokenKind::Eof {
                    self.unclosed(start, token.end);
                }
                return;
            }
            if parens == 0 && brackets == 0 && angles == 0 && self.is_punct(b';') {
                let end = self.bump().end;
                if let Some(name) = name.or(last_name) {
                    self.add(SymbolKind::Class, name, start, signature_end, end, false);
                }
                return;
            }
            if parens == 0 && brackets == 0 && angles == 0 && self.is_punct(b'(') {
                name = last_name;
            }
            match token.kind {
                TokenKind::Identifier if parens == 0 && brackets == 0 && angles == 0 => {
                    last_name = Some(token)
                }
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                TokenKind::Punct(b'<') => angles += 1,
                TokenKind::Punct(b'>') => angles = angles.saturating_sub(1),
                _ => {}
            }
            signature_end = self.bump().end;
        }
    }

    fn skip_directive(&mut self) {
        self.pending_doc = None;
        self.skip_statement();
    }

    fn skip_modifiers(&mut self) {
        const MODIFIERS: &[&str] = &[
            "public",
            "private",
            "protected",
            "internal",
            "static",
            "abstract",
            "sealed",
            "partial",
            "readonly",
            "ref",
            "unsafe",
            "async",
            "virtual",
            "override",
            "extern",
            "new",
            "required",
            "volatile",
            "file",
            "const",
            "fixed",
            "scoped",
        ];
        loop {
            let token = self.peek(0);
            if token.kind != TokenKind::Identifier || !MODIFIERS.contains(&self.text(token)) {
                break;
            }
            self.bump();
        }
    }

    fn skip_prefix(&mut self) {
        loop {
            self.skip_attributes();
            if !self.take_trivia() {
                break;
            }
        }
    }

    fn skip_attributes(&mut self) {
        while self.is_punct(b'[') {
            self.skip_group();
        }
    }

    fn skip_statement(&mut self) {
        let mut parens = 0usize;
        let mut brackets = 0usize;
        while self.peek(0).kind != TokenKind::Eof {
            let token = self.peek(0);
            if parens == 0 && brackets == 0 {
                if self.is_punct(b';') {
                    self.bump();
                    return;
                }
                if self.is_punct(b'}') {
                    return;
                }
                if self.is_punct(b'{') {
                    self.skip_group();
                    return;
                }
            }
            match token.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                _ => {}
            }
            self.bump();
        }
    }

    fn skip_group(&mut self) -> usize {
        let open = self.peek(0);
        let close = match open.kind {
            TokenKind::Punct(b'{') => b'}',
            TokenKind::Punct(b'[') => b']',
            TokenKind::Punct(b'(') => b')',
            _ => return open.end,
        };
        self.bump();
        let mut depth = 1usize;
        let mut end = open.end;
        while depth > 0 {
            let token = self.bump();
            end = token.end;
            match token.kind {
                TokenKind::Eof => {
                    self.unclosed(open.start, token.end);
                    return token.end;
                }
                TokenKind::Punct(byte) if byte == open.kind_byte() => depth += 1,
                TokenKind::Punct(byte) if byte == close => depth -= 1,
                _ => {}
            }
        }
        end
    }

    fn add(
        &mut self,
        kind: SymbolKind,
        name: Token,
        start: usize,
        signature_end: usize,
        end: usize,
        own_scope: bool,
    ) -> usize {
        let index = self.result.declarations.len();
        let signature_end = self.trim_end(signature_end);
        self.result.declarations.push(Declaration {
            kind,
            name: TextRange::from_usize(name.start, name.end),
            range: TextRange::from_usize(start, end.max(start)),
            signature: TextRange::from_usize(start, signature_end.max(start)),
            parent_scope: self.scopes.last().copied(),
            own_scope: own_scope.then_some(ScopeId(index as u32)),
            documentation: self
                .pending_doc
                .take()
                .map(|(a, b)| TextRange::from_usize(a, b)),
        });
        index
    }

    fn take_trivia(&mut self) -> bool {
        let token = self.peek(0);
        if !matches!(token.kind, TokenKind::Comment | TokenKind::DocComment) {
            return false;
        }
        self.bump();
        if token.kind == TokenKind::DocComment {
            self.pending_doc = Some(
                self.pending_doc
                    .map_or((token.start, token.end), |(start, _)| (start, token.end)),
            );
        } else {
            self.pending_doc = None;
        }
        true
    }

    fn unclosed(&mut self, start: usize, end: usize) {
        self.result.diagnostics.push(Diagnostic {
            range: TextRange::from_usize(start, end),
            kind: DiagnosticKind::UnclosedDelimiter,
        });
    }

    fn trim_end(&self, mut end: usize) -> usize {
        while end > 0 && self.source.as_bytes()[end - 1].is_ascii_whitespace() {
            end -= 1;
        }
        end
    }

    fn peek(&mut self, index: usize) -> Token {
        self.cursor.peek(index)
    }

    fn bump(&mut self) -> Token {
        self.cursor.bump()
    }

    fn is_punct(&mut self, byte: u8) -> bool {
        self.peek(0).kind == TokenKind::Punct(byte)
    }

    fn is_punct_at(&mut self, index: usize, byte: u8) -> bool {
        self.peek(index).kind == TokenKind::Punct(byte)
    }

    fn is_word(&mut self, word: &str) -> bool {
        let token = self.peek(0);
        self.text(token) == word
    }

    fn is_word_at(&mut self, index: usize, word: &str) -> bool {
        let token = self.peek(index);
        self.text(token) == word
    }

    fn text(&self, token: Token) -> &str {
        token.text(self.source).unwrap_or("")
    }
}

impl Token {
    fn kind_byte(self) -> u8 {
        match self.kind {
            TokenKind::Punct(byte) => byte,
            _ => 0,
        }
    }
}

pub(super) fn parse(source: &str) -> ParseResult {
    Parser::new(source).parse()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
