use super::*;

impl<'a> Parser<'a> {
    pub(super) fn type_decl(&mut self, start: usize) {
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

    pub(super) fn var_decl(&mut self, start: usize) {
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
