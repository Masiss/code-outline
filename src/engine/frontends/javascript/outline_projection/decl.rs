use super::*;
use crate::span::Span;

impl<'a> Parser<'a> {
    pub(super) fn class_decl(&mut self, start: usize) {
        self.bump();
        let name = if self.peek(0).kind == TokenKind::Identifier
            && !matches!(self.word_at(0), "extends" | "implements")
        {
            Some(self.bump())
        } else {
            None
        };
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut sig_end = name.map_or(start, |name| name.end);
        let delimiter = loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof
                || (parens == 0
                    && brackets == 0
                    && matches!(token.kind, TokenKind::Punct(b'{' | b';' | b'}')))
            {
                break token;
            }
            match token.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                TokenKind::Punct(b'<') if parens == 0 && brackets == 0 => {
                    self.skip_angles();
                    sig_end = self.last_end;
                    continue;
                }
                _ => {}
            }
            self.bump();
            sig_end = self.last_end;
        };
        let Some(name) = name else {
            if delimiter.kind == TokenKind::Punct(b'{') {
                self.skip_brace_body();
            } else if delimiter.kind == TokenKind::Punct(b';') {
                self.bump();
            }
            return;
        };
        if delimiter.kind == TokenKind::Punct(b'{') {
            self.bump();
            let index = self.result.declarations.len();
            self.add(
                DeclarationFactKind::Class,
                name,
                start,
                sig_end,
                self.last_end,
                true,
            );
            self.scopes.push(index as u32);
            let end = self.members(false);
            self.scopes.pop();
            self.result.declarations[index].range = Span::new(start as u32, end as u32);
        } else if delimiter.kind == TokenKind::Punct(b';') {
            let end = self.bump().end;
            self.add(DeclarationFactKind::Class, name, start, sig_end, end, false);
        } else {
            self.add(
                DeclarationFactKind::Class,
                name,
                start,
                sig_end,
                delimiter.end,
                false,
            );
        }
    }

    pub(super) fn interface_decl(&mut self, start: usize) {
        self.bump();
        let name = if self.peek(0).kind == TokenKind::Identifier {
            Some(self.bump())
        } else {
            None
        };
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut sig_end = name.map_or(start, |name| name.end);
        let delimiter = loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof
                || (parens == 0
                    && brackets == 0
                    && matches!(token.kind, TokenKind::Punct(b'{' | b';' | b'}')))
            {
                break token;
            }
            match token.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                TokenKind::Punct(b'<') if parens == 0 && brackets == 0 => {
                    self.skip_angles();
                    sig_end = self.last_end;
                    continue;
                }
                _ => {}
            }
            self.bump();
            sig_end = self.last_end;
        };
        let Some(name) = name else {
            if delimiter.kind == TokenKind::Punct(b'{') {
                self.skip_brace_body();
            } else if delimiter.kind == TokenKind::Punct(b';') {
                self.bump();
            }
            return;
        };
        if delimiter.kind == TokenKind::Punct(b'{') {
            self.bump();
            let index = self.result.declarations.len();
            self.add(
                DeclarationFactKind::Interface,
                name,
                start,
                sig_end,
                self.last_end,
                true,
            );
            self.scopes.push(index as u32);
            let end = self.members(true);
            self.scopes.pop();
            self.result.declarations[index].range = Span::new(start as u32, end as u32);
        } else {
            let end = if delimiter.kind == TokenKind::Punct(b';') {
                self.bump().end
            } else {
                delimiter.end
            };
            self.add(
                DeclarationFactKind::Interface,
                name,
                start,
                sig_end,
                end,
                false,
            );
        }
    }

    pub(super) fn enum_decl(&mut self, start: usize) {
        self.bump();
        let name = if self.peek(0).kind == TokenKind::Identifier {
            Some(self.bump())
        } else {
            None
        };
        let delimiter = loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof
                || matches!(token.kind, TokenKind::Punct(b'{' | b';' | b'}'))
            {
                break token;
            }
            self.bump();
        };
        let Some(name) = name else {
            if delimiter.kind == TokenKind::Punct(b'{') {
                self.skip_brace_body();
            }
            return;
        };
        let sig_end = self.last_end.max(name.end);
        if delimiter.kind == TokenKind::Punct(b'{') {
            self.bump();
            let index = self.result.declarations.len();
            self.add(
                DeclarationFactKind::Enum,
                name,
                start,
                sig_end,
                self.last_end,
                true,
            );
            self.scopes.push(index as u32);
            let end = self.enum_members();
            self.scopes.pop();
            self.result.declarations[index].range = Span::new(start as u32, end as u32);
        } else {
            let end = if delimiter.kind == TokenKind::Punct(b';') {
                self.bump().end
            } else {
                delimiter.end
            };
            self.add(DeclarationFactKind::Enum, name, start, sig_end, end, false);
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
            let name = self.peek(0);
            if name.kind != TokenKind::Identifier && name.kind != TokenKind::Literal {
                self.bump();
                continue;
            }
            self.bump();
            let mut end = name.end;
            let mut parens = 0usize;
            let mut brackets = 0usize;
            let mut braces = 0usize;
            loop {
                let next = self.peek(0);
                if next.kind == TokenKind::Eof
                    || (parens == 0
                        && brackets == 0
                        && braces == 0
                        && matches!(next.kind, TokenKind::Punct(b',' | b'}')))
                {
                    break;
                }
                match next.kind {
                    TokenKind::Punct(b'(') => parens += 1,
                    TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                    TokenKind::Punct(b'[') => brackets += 1,
                    TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                    TokenKind::Punct(b'{') => braces += 1,
                    TokenKind::Punct(b'}') => braces = braces.saturating_sub(1),
                    _ => {}
                }
                end = self.bump().end;
            }
            self.add(
                DeclarationFactKind::Value,
                name,
                name.start,
                end,
                end,
                false,
            );
            if self.is_punct(b',') {
                self.bump();
            }
        }
    }

    pub(super) fn type_alias(&mut self, start: usize) {
        self.bump();
        let name = if self.peek(0).kind == TokenKind::Identifier {
            Some(self.bump())
        } else {
            None
        };
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut braces = 0usize;
        let mut angles = 0usize;
        let mut previous = Token::EOF;
        let mut end = self.last_end;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                break;
            }
            if parens == 0 && brackets == 0 && braces == 0 && angles == 0 {
                if token.kind == TokenKind::Punct(b';') {
                    end = self.bump().end;
                    break;
                }
                if token.kind == TokenKind::Punct(b'}') {
                    break;
                }
                if previous.kind != TokenKind::Eof
                    && self.line_break_between(previous.end, token.start)
                    && self.is_statement_starter(token)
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
                TokenKind::Punct(b'<') => angles += 1,
                TokenKind::Punct(b'>') => angles = angles.saturating_sub(1),
                _ => {}
            }
            previous = self.bump();
            end = previous.end;
        }
        if let Some(name) = name {
            self.add(DeclarationFactKind::Alias, name, start, end, end, false);
        }
    }

    pub(super) fn module_decl(&mut self, start: usize) {
        self.bump();
        let mut name_token: Option<Token> = None;
        let mut header_end = self.last_end;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof
                || matches!(token.kind, TokenKind::Punct(b'{' | b';' | b'}'))
            {
                break;
            }
            if token.kind == TokenKind::Identifier || token.kind == TokenKind::Literal {
                if let Some(first) = name_token {
                    name_token = Some(Token {
                        kind: TokenKind::Identifier,
                        start: first.start,
                        end: token.end,
                    });
                } else {
                    name_token = Some(token);
                }
            }
            header_end = self.bump().end;
        }
        let Some(name) = name_token else {
            self.skip_statement();
            return;
        };
        if self.is_punct(b'{') {
            let open = self.bump();
            let index = self.result.declarations.len();
            self.add(
                DeclarationFactKind::Module,
                name,
                start,
                header_end.max(open.start),
                open.end,
                true,
            );
            self.scopes.push(index as u32);
            let end = self.items(true);
            self.scopes.pop();
            self.result.declarations[index].range = Span::new(start as u32, end as u32);
        } else if self.is_punct(b';') {
            let end = self.bump().end;
            self.add(
                DeclarationFactKind::Module,
                name,
                start,
                header_end,
                end,
                false,
            );
        } else {
            self.add(
                DeclarationFactKind::Module,
                name,
                start,
                header_end,
                self.last_end,
                false,
            );
        }
    }

    pub(super) fn skip_angles(&mut self) {
        if !self.is_punct(b'<') {
            return;
        }
        let open = self.bump();
        let mut depth = 1usize;
        while depth > 0 {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                self.unclosed(open.start, token.end);
                return;
            }
            self.bump();
            match token.kind {
                TokenKind::Punct(b'<') => depth += 1,
                TokenKind::Punct(b'>') => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
}
