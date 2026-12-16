use crate::SymbolKind;
use crate::lexer::{Cursor, Token, TokenKind, go::Lexer};
use crate::{Declaration, Diagnostic, DiagnosticKind, ParseResult, ScopeId, TextRange};

struct Parser<'a> {
    source: &'a str,
    cursor: Cursor<Lexer<'a>>,
    result: ParseResult,
    scopes: Vec<ScopeId>,
    pending_doc: Option<(usize, usize)>,
    last_end: usize,
    methods: Vec<(usize, String)>,
}

impl<'a> Parser<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            source,
            cursor: Cursor::new(Lexer::new(source)),
            result: ParseResult::default(),
            scopes: Vec::new(),
            pending_doc: None,
            last_end: 0,
            methods: Vec::new(),
        }
    }

    fn parse(mut self) -> ParseResult {
        self.items(false);
        self.link_methods();
        self.result
    }

    fn link_methods(&mut self) {
        for (index, receiver) in std::mem::take(&mut self.methods) {
            let scope = self
                .result
                .declarations
                .iter()
                .enumerate()
                .find(|(_, item)| {
                    item.own_scope.is_some()
                        && matches!(item.kind, SymbolKind::Class | SymbolKind::Interface)
                        && item.name.text(self.source) == Some(receiver.as_str())
                })
                .and_then(|(_, item)| item.own_scope);
            if index < self.result.declarations.len() {
                self.result.declarations[index].parent_scope = scope;
            }
        }
    }

    fn peek(&mut self, index: usize) -> Token {
        self.cursor.peek(index)
    }

    fn bump(&mut self) -> Token {
        let token = self.cursor.bump();
        self.last_end = token.end;
        token
    }

    fn text(&self, token: Token) -> &'a str {
        self.source.get(token.start..token.end).unwrap_or("")
    }

    fn word_at(&mut self, index: usize) -> &'a str {
        let source = self.source;
        let token = self.peek(index);
        source.get(token.start..token.end).unwrap_or("")
    }

    fn is_punct(&mut self, byte: u8) -> bool {
        self.peek(0).kind == TokenKind::Punct(byte)
    }

    fn is_word(&mut self, word: &str) -> bool {
        let token = self.peek(0);
        token.kind == TokenKind::Identifier && self.text(token) == word
    }

    fn trim_end(&self, mut end: usize) -> usize {
        while end > 0 && self.source.as_bytes()[end - 1].is_ascii_whitespace() {
            end -= 1;
        }
        end
    }

    fn line_break_between(&self, start: usize, end: usize) -> bool {
        self.source
            .as_bytes()
            .get(start..end)
            .is_some_and(|bytes| bytes.contains(&b'\n') || bytes.contains(&b'\r'))
    }

    fn unclosed(&mut self, start: usize, end: usize) {
        self.result.diagnostics.push(Diagnostic {
            range: TextRange::from_usize(start, end),
            kind: DiagnosticKind::UnclosedDelimiter,
        });
    }

    fn take_trivia(&mut self) -> bool {
        let token = self.peek(0);
        if !matches!(token.kind, TokenKind::Comment | TokenKind::DocComment) {
            return false;
        }
        let previous_end = self.last_end;
        self.bump();
        let trailing = previous_end > 0
            && token.start >= previous_end
            && !self.line_break_between(previous_end, token.start);
        if token.kind == TokenKind::DocComment && !trailing {
            self.pending_doc = Some(
                self.pending_doc
                    .map_or((token.start, token.end), |(start, _)| (start, token.end)),
            );
        } else {
            self.pending_doc = None;
        }
        true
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
        let end = end.max(start);
        let signature_end = self.trim_end(signature_end).min(end).max(start);
        self.result.declarations.push(Declaration {
            kind,
            name: TextRange::from_usize(name.start, name.end),
            range: TextRange::from_usize(start, end),
            signature: TextRange::from_usize(start, signature_end),
            parent_scope: self.scopes.last().copied(),
            own_scope: own_scope.then_some(ScopeId(index as u32)),
            documentation: self
                .pending_doc
                .take()
                .map(|(a, b)| TextRange::from_usize(a, b)),
        });
        index
    }

    fn items(&mut self, stop_at_brace: bool) -> usize {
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
            if self.is_punct(b';') {
                self.bump();
                continue;
            }
            if self.take_trivia() {
                continue;
            }
            let before = token.start;
            self.item();
            if self.peek(0).start == before && self.peek(0).kind != TokenKind::Eof {
                self.bump();
            }
        }
    }

    fn item(&mut self) {
        let start = self.peek(0).start;
        let word = self.word_at(0).to_owned();
        match word.as_str() {
            "package" | "import" => {
                self.skip_line_declaration();
                self.pending_doc = None;
            }
            "func" => self.function_decl(start),
            "type" => self.type_decl(start),
            "var" | "const" => self.var_decl(start),
            _ => {
                self.skip_line_declaration();
                self.pending_doc = None;
            }
        }
    }

    fn skip_line_declaration(&mut self) {
        self.skip_line_after(Token::EOF);
    }

    fn skip_line_after(&mut self, initial_previous: Token) {
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut braces = 0usize;
        let mut previous = initial_previous;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                return;
            }
            if parens == 0 && brackets == 0 && braces == 0 {
                if token.kind == TokenKind::Punct(b';') {
                    self.bump();
                    return;
                }
                if token.kind == TokenKind::Punct(b'}') {
                    return;
                }
                if previous.kind != TokenKind::Eof
                    && self.line_break_between(previous.end, token.start)
                    && parens == 0
                {
                    return;
                }
            }
            match token.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                TokenKind::Punct(b'{') => braces += 1,
                TokenKind::Punct(b'}') => braces = braces.saturating_sub(1),
                _ => {}
            }
            previous = self.bump();
        }
    }

    fn skip_group(&mut self, open: u8, close: u8) -> usize {
        let first = self.peek(0);
        if first.kind != TokenKind::Punct(open) {
            return first.end;
        }
        self.bump();
        let mut depth = 1usize;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                self.unclosed(first.start, token.end);
                return token.end;
            }
            self.bump();
            if token.kind == TokenKind::Punct(open) {
                depth += 1;
            } else if token.kind == TokenKind::Punct(close) {
                depth -= 1;
                if depth == 0 {
                    return token.end;
                }
            }
        }
    }

    fn skip_brace_body(&mut self) {
        let open = self.peek(0);
        if open.kind != TokenKind::Punct(b'{') {
            return;
        }
        self.bump();
        let mut depth = 1usize;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                self.unclosed(open.start, token.end);
                return;
            }
            self.bump();
            if token.kind == TokenKind::Punct(b'{') {
                depth += 1;
            } else if token.kind == TokenKind::Punct(b'}') {
                depth -= 1;
                if depth == 0 {
                    return;
                }
            }
        }
    }

    fn function_decl(&mut self, start: usize) {
        self.bump();
        let mut receiver = None;
        if self.is_punct(b'(') {
            receiver = Some(self.receiver_type());
        }
        let name = if self.peek(0).kind == TokenKind::Identifier {
            Some(self.bump())
        } else {
            None
        };
        if self.is_punct(b'[') {
            self.skip_group(b'[', b']');
        }
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut sig_end = name.map_or(self.last_end, |name| name.end);
        let delimiter = loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                break token;
            }
            if parens == 0 && brackets == 0 {
                if token.kind == TokenKind::Punct(b'{') {
                    let prev_is_struct = self.source.get(..token.start).and_then(|prefix| {
                        prefix
                            .trim_end()
                            .strip_suffix("struct")
                            .or_else(|| prefix.trim_end().strip_suffix("interface"))
                    });
                    if prev_is_struct.is_none()
                        && !self.line_break_between(self.last_end, token.start)
                    {
                        break token;
                    }
                }
                if token.kind == TokenKind::Punct(b';') {
                    break token;
                }
                if token.kind == TokenKind::Punct(b'}') {
                    break token;
                }
                if sig_end > name.map_or(0, |n| n.end)
                    && self.line_break_between(self.last_end, token.start)
                {
                    break token;
                }
            }
            match token.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                _ => {}
            }
            if token.kind == TokenKind::Identifier
                && matches!(self.text(token), "struct" | "interface")
                && self.peek(1).kind == TokenKind::Punct(b'{')
            {
                self.bump();
                self.skip_brace_body();
                sig_end = self.last_end;
                continue;
            }
            sig_end = self.bump().end;
        };
        let Some(name) = name else {
            if delimiter.kind == TokenKind::Punct(b'{') {
                self.skip_brace_body();
            }
            return;
        };
        if delimiter.kind == TokenKind::Punct(b'{') {
            self.skip_brace_body();
            let end = self.last_end;
            let index = self.add(SymbolKind::Function, name, start, sig_end, end, false);
            if let Some(receiver) = receiver {
                self.methods.push((index, receiver));
            }
        } else {
            let end = if delimiter.kind == TokenKind::Punct(b';') {
                self.bump().end
            } else {
                sig_end
            };
            let index = self.add(SymbolKind::Function, name, start, sig_end, end, false);
            if let Some(receiver) = receiver {
                self.methods.push((index, receiver));
            }
        }
    }

    fn receiver_type(&mut self) -> String {
        if !self.is_punct(b'(') {
            return String::new();
        }
        self.bump();
        let mut depth = 1usize;
        let mut brackets = 0usize;
        let mut last = None;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                self.unclosed(token.start, token.end);
                break;
            }
            if token.kind == TokenKind::Punct(b'(') {
                depth += 1;
            } else if token.kind == TokenKind::Punct(b')') {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    self.bump();
                    break;
                }
            } else if token.kind == TokenKind::Punct(b'[') {
                brackets += 1;
            } else if token.kind == TokenKind::Punct(b']') {
                brackets = brackets.saturating_sub(1);
            } else if token.kind == TokenKind::Identifier && brackets == 0 {
                last = Some(self.text(token).to_owned());
            }
            self.bump();
        }
        last.unwrap_or_default()
    }

    fn type_decl(&mut self, start: usize) {
        if self.peek(1).kind == TokenKind::Punct(b'(') {
            self.bump();
            self.bump();
            loop {
                let token = self.peek(0);
                if token.kind == TokenKind::Eof {
                    self.unclosed(token.start, token.end);
                    return;
                }
                if self.is_punct(b')') {
                    self.bump();
                    return;
                }
                if self.is_punct(b';') {
                    self.bump();
                    continue;
                }
                if self.take_trivia() {
                    continue;
                }
                let before = self.peek(0).start;
                let entry_start = before;
                if self.peek(0).kind != TokenKind::Identifier {
                    self.skip_line_declaration();
                } else {
                    self.type_spec(entry_start, false);
                }
                if self.peek(0).start == before && self.peek(0).kind != TokenKind::Eof {
                    self.bump();
                }
            }
        }
        self.type_spec(start, true);
    }

    fn type_spec(&mut self, start: usize, consume_type_keyword: bool) {
        if consume_type_keyword {
            self.bump();
        }
        let name = if self.peek(0).kind == TokenKind::Identifier {
            Some(self.bump())
        } else {
            None
        };
        if self.is_punct(b'[') {
            self.skip_group(b'[', b']');
        }
        if self.is_punct(b'=') {
            self.bump();
        }
        let Some(name) = name else {
            self.skip_line_declaration();
            return;
        };
        if self.is_word("struct") || self.is_word("interface") {
            let interface = self.is_word("interface");
            self.bump();
            let delimiter = if self.is_punct(b'{') {
                Some(self.bump())
            } else {
                None
            };
            let sig_end = self.last_end.max(name.end);
            if let Some(open) = delimiter {
                let kind = if interface {
                    SymbolKind::Interface
                } else {
                    SymbolKind::Class
                };
                let index = self.add(kind, name, start, sig_end, open.end, true);
                self.scopes.push(ScopeId(index as u32));
                let end = if interface {
                    self.interface_body()
                } else {
                    self.struct_body()
                };
                self.scopes.pop();
                self.result.declarations[index].range = TextRange::from_usize(start, end);
            } else {
                self.skip_line_declaration();
            }
            return;
        }
        let mut end = self.last_end;
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut braces = 0usize;
        let mut previous = name;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                break;
            }
            if parens == 0 && brackets == 0 && braces == 0 {
                if token.kind == TokenKind::Punct(b';') {
                    end = self.bump().end;
                    break;
                }
                if token.kind == TokenKind::Punct(b'}') {
                    break;
                }
                if self.line_break_between(previous.end, token.start) {
                    break;
                }
            }
            match token.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                TokenKind::Punct(b'{') => braces += 1,
                TokenKind::Punct(b'}') => braces = braces.saturating_sub(1),
                _ => {}
            }
            previous = self.bump();
            end = previous.end;
        }
        self.add(SymbolKind::Alias, name, start, end, end, false);
    }

    fn struct_body(&mut self) -> usize {
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                self.unclosed(token.start, token.end);
                return token.end;
            }
            if self.is_punct(b'}') {
                return self.bump().end;
            }
            if self.is_punct(b';') {
                self.bump();
                continue;
            }
            if self.take_trivia() {
                continue;
            }
            let before = token.start;
            self.struct_field();
            if self.peek(0).start == before && self.peek(0).kind != TokenKind::Eof {
                self.bump();
            }
        }
    }

    fn struct_field(&mut self) {
        let start = self.peek(0).start;
        if self.is_punct(b'*') {
            let mut end = self.bump().end;
            let mut last = None;
            let mut previous = self.peek(0);
            while self.peek(0).kind != TokenKind::Eof {
                let token = self.peek(0);
                if matches!(token.kind, TokenKind::Punct(b';' | b'}')) {
                    break;
                }
                if previous.kind != TokenKind::Eof
                    && self.line_break_between(previous.end, token.start)
                {
                    break;
                }
                if token.kind == TokenKind::Identifier {
                    last = Some(token);
                }
                previous = token;
                end = self.bump().end;
            }
            if let Some(name) = last {
                self.add(SymbolKind::Value, name, start, end, end, false);
            }
            return;
        }
        let first = self.peek(0);
        if first.kind != TokenKind::Identifier {
            self.skip_line_declaration();
            return;
        }
        self.bump();
        if self.is_punct(b',') {
            let mut names = vec![first];
            while self.is_punct(b',') {
                self.bump();
                if self.peek(0).kind == TokenKind::Identifier {
                    names.push(self.bump());
                }
            }
            let mut end = self.scan_type_tail();
            if end < self.last_end {
                end = self.last_end;
            }
            for name in names {
                self.add(SymbolKind::Value, name, start, end, end, false);
            }
            return;
        }
        if self.is_punct(b'.') {
            let mut last = first;
            let mut end = first.end;
            while self.is_punct(b'.') {
                self.bump();
                if self.peek(0).kind == TokenKind::Identifier {
                    last = self.bump();
                    end = last.end;
                }
            }
            if self.is_punct(b'[') {
                end = self.skip_group(b'[', b']');
            }
            let end = self.scan_type_tail().max(end);
            self.add(SymbolKind::Value, last, start, end, end, false);
            return;
        }
        let end = self.scan_type_tail();
        let end = end.max(first.end);
        self.add(SymbolKind::Value, first, start, end, end, false);
    }

    fn scan_type_tail(&mut self) -> usize {
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut braces = 0usize;
        let mut previous = Token {
            kind: TokenKind::Identifier,
            start: self.last_end,
            end: self.last_end,
        };
        let mut end = self.last_end;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                break;
            }
            if parens == 0 && brackets == 0 && braces == 0 {
                if matches!(token.kind, TokenKind::Punct(b';' | b'}' | b')')) {
                    break;
                }
                if previous.kind != TokenKind::Eof
                    && self.line_break_between(previous.end, token.start)
                {
                    break;
                }
            }
            match token.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                TokenKind::Punct(b'{') => braces += 1,
                TokenKind::Punct(b'}') => braces = braces.saturating_sub(1),
                _ => {}
            }
            previous = self.bump();
            end = previous.end;
        }
        self.trim_end(end)
    }

    fn interface_body(&mut self) -> usize {
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                self.unclosed(token.start, token.end);
                return token.end;
            }
            if self.is_punct(b'}') {
                return self.bump().end;
            }
            if self.is_punct(b';') {
                self.bump();
                continue;
            }
            if self.take_trivia() {
                continue;
            }
            let before = token.start;
            self.interface_entry();
            if self.peek(0).start == before && self.peek(0).kind != TokenKind::Eof {
                self.bump();
            }
        }
    }

    fn interface_entry(&mut self) {
        let start = self.peek(0).start;
        if self.peek(0).kind != TokenKind::Identifier {
            self.skip_line_declaration();
            return;
        }
        let name = self.bump();
        if self.is_punct(b'(') {
            let mut parens = 1usize;
            let mut brackets = 0usize;
            let mut braces = 0usize;
            let mut sig_end = self.last_end;
            self.bump();
            let delimiter = loop {
                let token = self.peek(0);
                if token.kind == TokenKind::Eof {
                    break token;
                }
                if parens == 0 && brackets == 0 && braces == 0 {
                    if matches!(token.kind, TokenKind::Punct(b';' | b'}')) {
                        break token;
                    }
                    if self.line_break_between(self.last_end, token.start) {
                        break token;
                    }
                }
                match token.kind {
                    TokenKind::Punct(b'(') => parens += 1,
                    TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                    TokenKind::Punct(b'[') => brackets += 1,
                    TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                    TokenKind::Punct(b'{') => braces += 1,
                    TokenKind::Punct(b'}') => braces = braces.saturating_sub(1),
                    _ => {}
                }
                sig_end = self.bump().end;
            };
            let end = if delimiter.kind == TokenKind::Punct(b';') {
                self.bump().end
            } else {
                sig_end
            };
            self.add(SymbolKind::Function, name, start, sig_end, end, false);
        } else {
            self.skip_line_after(name);
        }
    }

    fn var_decl(&mut self, start: usize) {
        let keyword = self.word_at(0).to_owned();
        self.bump();
        if self.is_punct(b'(') {
            self.bump();
            loop {
                let token = self.peek(0);
                if token.kind == TokenKind::Eof {
                    self.unclosed(token.start, token.end);
                    return;
                }
                if self.is_punct(b')') {
                    self.bump();
                    return;
                }
                if self.is_punct(b';') {
                    self.bump();
                    continue;
                }
                if self.take_trivia() {
                    continue;
                }
                let before = self.peek(0).start;
                self.var_spec(before, &keyword);
                if self.peek(0).start == before && self.peek(0).kind != TokenKind::Eof {
                    self.bump();
                }
            }
        }
        self.var_spec(start, &keyword);
    }

    fn var_spec(&mut self, start: usize, _keyword: &str) {
        if self.peek(0).kind != TokenKind::Identifier {
            self.skip_line_declaration();
            return;
        }
        let mut names = vec![self.bump()];
        while self.is_punct(b',') {
            self.bump();
            if self.peek(0).kind == TokenKind::Identifier {
                names.push(self.bump());
            }
        }
        let mut end = self.scan_type_tail();
        end = end.max(self.last_end);
        if names.is_empty() {
            return;
        }
        for name in names {
            self.add(SymbolKind::Value, name, start, end, end, false);
        }
    }
}

pub(super) fn parse(source: &str) -> ParseResult {
    Parser::new(source).parse()
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
