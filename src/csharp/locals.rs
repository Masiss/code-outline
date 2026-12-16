use super::Parser;
use crate::lexer::{Token, TokenKind};
use crate::{ScopeId, SymbolKind, TextRange};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Delimiter {
    Paren,
    Equals,
    Block,
    Semicolon,
    CloseBrace,
    Eof,
}

impl Parser<'_> {
    /// Consume a C# block body whose opening `{` has already been consumed.
    /// Emits local function declarations found in the block (and nested blocks).
    pub(super) fn scan_local_block_body(&mut self, open: Token) -> usize {
        self.pending_doc = None;
        loop {
            while self.take_trivia() {}
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                self.unclosed(open.start, token.end);
                self.pending_doc = None;
                return token.end;
            }
            if self.is_punct(b'}') {
                let end = self.bump().end;
                self.pending_doc = None;
                return end;
            }
            if self.is_punct(b';') {
                self.bump();
                self.pending_doc = None;
                continue;
            }
            while self.is_punct(b'[') {
                self.skip_group();
                while self.take_trivia() {}
            }
            if self.peek(0).kind == TokenKind::Eof {
                self.pending_doc = None;
                return self.bump().end;
            }
            if self.is_punct(b'}') {
                let end = self.bump().end;
                self.pending_doc = None;
                return end;
            }
            let (prefix, delimiter) = self.collect_statement_prefix();
            if delimiter == Delimiter::Paren
                && let Some((start, name)) = self.local_function_prefix(&prefix)
            {
                let prefix_end = prefix.last().map_or(name.end, |token| token.end);
                self.parse_local_function(start, name, prefix_end);
                continue;
            }
            self.pending_doc = None;
            match delimiter {
                Delimiter::Eof => return self.peek(0).end,
                Delimiter::CloseBrace => {
                    if self.is_punct(b'}') {
                        let end = self.bump().end;
                        self.pending_doc = None;
                        return end;
                    }
                }
                Delimiter::Paren | Delimiter::Equals | Delimiter::Block | Delimiter::Semicolon => {
                    self.skip_statement_tail();
                }
            }
        }
    }

    pub(super) fn scan_top_level_remainder(&mut self, declaration_start: usize) {
        let (prefix, delimiter) = self.collect_statement_prefix();
        if delimiter == Delimiter::Paren
            && let Some((_start, name)) = self.local_function_prefix(&prefix)
        {
            let prefix_end = prefix.last().map_or(name.end, |token| token.end);
            self.parse_local_function(declaration_start, name, prefix_end);
            return;
        }
        self.pending_doc = None;
        match delimiter {
            Delimiter::Eof | Delimiter::CloseBrace => {}
            Delimiter::Paren | Delimiter::Equals | Delimiter::Block | Delimiter::Semicolon => {
                self.skip_statement_tail();
            }
        }
    }

    fn collect_statement_prefix(&mut self) -> (Vec<Token>, Delimiter) {
        let mut prefix = Vec::new();
        let mut brackets = 0usize;
        let delimiter = loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                break Delimiter::Eof;
            }
            if matches!(token.kind, TokenKind::Comment | TokenKind::DocComment) {
                self.bump();
                continue;
            }
            if brackets == 0 {
                if token.kind == TokenKind::Punct(b'(') {
                    if prefix
                        .iter()
                        .all(|token| is_local_modifier(self.text(*token)))
                    {
                        let mut depth = 0usize;
                        loop {
                            let group_token = self.peek(0);
                            if group_token.kind == TokenKind::Eof {
                                break;
                            }
                            if matches!(
                                group_token.kind,
                                TokenKind::Comment | TokenKind::DocComment
                            ) {
                                self.bump();
                                continue;
                            }
                            let token = self.bump();
                            prefix.push(token);
                            match token.kind {
                                TokenKind::Punct(b'(') => depth += 1,
                                TokenKind::Punct(b')') => {
                                    depth = depth.saturating_sub(1);
                                    if depth == 0 {
                                        break;
                                    }
                                }
                                _ => {}
                            }
                        }
                        continue;
                    }
                    break Delimiter::Paren;
                }
                if token.kind == TokenKind::Punct(b'=') {
                    break Delimiter::Equals;
                }
                if token.kind == TokenKind::Punct(b'{') {
                    break Delimiter::Block;
                }
                if token.kind == TokenKind::Punct(b';') {
                    break Delimiter::Semicolon;
                }
                if token.kind == TokenKind::Punct(b'}') {
                    break Delimiter::CloseBrace;
                }
            }
            if token.kind == TokenKind::Punct(b'[') {
                brackets += 1;
            } else if token.kind == TokenKind::Punct(b']') {
                brackets = brackets.saturating_sub(1);
            }
            prefix.push(self.bump());
        };
        (prefix, delimiter)
    }

    fn local_function_prefix(&self, prefix: &[Token]) -> Option<(usize, Token)> {
        if prefix.is_empty() {
            return None;
        }
        let name_index = if prefix.last()?.kind == TokenKind::Identifier {
            prefix.len() - 1
        } else if prefix.last()?.kind == TokenKind::Punct(b'>') {
            let mut depth = 0usize;
            let mut found = None;
            for index in (0..prefix.len()).rev() {
                match prefix[index].kind {
                    TokenKind::Punct(b'>') => depth += 1,
                    TokenKind::Punct(b'<') => {
                        depth = depth.saturating_sub(1);
                        if depth == 0 {
                            if index > 0 && prefix[index - 1].kind == TokenKind::Identifier {
                                found = Some(index - 1);
                            }
                            break;
                        }
                    }
                    _ => {}
                }
            }
            found?
        } else {
            return None;
        };
        let name = prefix[name_index];
        if name.kind != TokenKind::Identifier {
            return None;
        }
        let name_text = self.text(name);
        if !name_text.starts_with('@') && is_forbidden_prefix_keyword(name_text) {
            return None;
        }
        let mut type_start = 0usize;
        while type_start < name_index && is_local_modifier(self.text(prefix[type_start])) {
            type_start += 1;
        }
        if type_start >= name_index {
            return None;
        }
        let type_tokens = &prefix[type_start..name_index];
        let last_type = type_tokens.last()?;
        if !matches!(
            last_type.kind,
            TokenKind::Identifier | TokenKind::Punct(b']' | b')' | b'?' | b'*' | b'>')
        ) {
            return None;
        }
        let mut has_type_identifier = false;
        let mut paren_depth = 0usize;
        for token in type_tokens {
            match token.kind {
                TokenKind::Identifier => {
                    let text = self.text(*token);
                    if is_forbidden_prefix_keyword(text) {
                        return None;
                    }
                    has_type_identifier = true;
                }
                TokenKind::Punct(b'(') => paren_depth += 1,
                TokenKind::Punct(b')') => {
                    if paren_depth == 0 {
                        return None;
                    }
                    paren_depth -= 1;
                }
                TokenKind::Punct(b'.' | b'?' | b'*' | b'[' | b']' | b'<' | b'>' | b',' | b':') => {}
                _ => return None,
            }
        }
        if !has_type_identifier || paren_depth != 0 {
            return None;
        }
        Some((prefix[0].start, name))
    }

    fn parse_local_function(&mut self, start: usize, name: Token, prefix_end: usize) {
        let mut header_end = prefix_end;
        if self.is_punct(b'(') {
            let open = self.bump();
            let mut depth = 1usize;
            header_end = header_end.max(open.end);
            while depth > 0 {
                let token = self.peek(0);
                if token.kind == TokenKind::Eof {
                    self.unclosed(open.start, token.end);
                    self.add(
                        SymbolKind::Function,
                        name,
                        start,
                        header_end,
                        token.end,
                        true,
                    );
                    self.pending_doc = None;
                    return;
                }
                if matches!(token.kind, TokenKind::Comment | TokenKind::DocComment) {
                    self.bump();
                    continue;
                }
                match token.kind {
                    TokenKind::Punct(b'(') => {
                        depth += 1;
                        header_end = self.bump().end;
                    }
                    TokenKind::Punct(b')') => {
                        depth -= 1;
                        header_end = self.bump().end;
                    }
                    _ => {
                        header_end = self.bump().end;
                    }
                }
            }
        }
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof
                || matches!(token.kind, TokenKind::Punct(b';' | b'{' | b'}'))
                || (token.kind == TokenKind::Punct(b'=') && self.is_punct_at(1, b'>'))
            {
                break;
            }
            if matches!(token.kind, TokenKind::Comment | TokenKind::DocComment) {
                self.bump();
                continue;
            }
            header_end = self.bump().end;
        }
        let delimiter = self.peek(0);
        if delimiter.kind == TokenKind::Punct(b'{') {
            let open = self.bump();
            let index = self.add(
                SymbolKind::Function,
                name,
                start,
                header_end,
                open.end,
                true,
            );
            self.scopes.push(ScopeId(index as u32));
            let end = self.scan_local_block_body(open);
            self.scopes.pop();
            self.pending_doc = None;
            self.result.declarations[index].range = TextRange::from_usize(start, end);
        } else if delimiter.kind == TokenKind::Punct(b'=') && self.is_punct_at(1, b'>') {
            let arrow = self.bump();
            let tail = self.bump();
            let index = self.add(
                SymbolKind::Function,
                name,
                start,
                header_end,
                tail.end.max(arrow.end),
                true,
            );
            self.scopes.push(ScopeId(index as u32));
            let end = self.skip_statement_tail().unwrap_or(tail.end);
            self.scopes.pop();
            self.pending_doc = None;
            self.result.declarations[index].range = TextRange::from_usize(start, end);
        } else if delimiter.kind == TokenKind::Punct(b';') {
            let end = self.bump().end;
            self.add(SymbolKind::Function, name, start, header_end, end, true);
            self.pending_doc = None;
        } else {
            self.add(
                SymbolKind::Function,
                name,
                start,
                header_end,
                header_end.max(name.end),
                true,
            );
            self.pending_doc = None;
        }
    }

    /// Skip the remainder of a non-local-function statement, recursing into
    /// nested blocks so local functions declared in them are still found.
    fn skip_statement_tail(&mut self) -> Option<usize> {
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut end = None;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                self.pending_doc = None;
                return end;
            }
            if matches!(token.kind, TokenKind::Comment | TokenKind::DocComment) {
                self.bump();
                continue;
            }
            if token.kind == TokenKind::Punct(b'}') && parens == 0 && brackets == 0 {
                self.pending_doc = None;
                return end;
            }
            if token.kind == TokenKind::Punct(b';') && parens == 0 && brackets == 0 {
                let end = self.bump().end;
                self.pending_doc = None;
                return Some(end);
            }
            if token.kind == TokenKind::Punct(b'{') {
                let open = self.bump();
                end = Some(self.scan_local_block_body(open));
                if parens == 0 && brackets == 0 {
                    self.pending_doc = None;
                    return end;
                }
                continue;
            }
            match token.kind {
                TokenKind::Punct(b'(') => parens += 1,
                TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                TokenKind::Punct(b'[') => brackets += 1,
                TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                _ => {}
            }
            end = Some(self.bump().end);
        }
    }
}

fn is_local_modifier(text: &str) -> bool {
    matches!(
        text,
        "static" | "async" | "unsafe" | "extern" | "ref" | "readonly" | "scoped"
    )
}

fn is_forbidden_prefix_keyword(text: &str) -> bool {
    matches!(
        text,
        "if" | "else"
            | "for"
            | "foreach"
            | "while"
            | "do"
            | "switch"
            | "case"
            | "default"
            | "try"
            | "catch"
            | "finally"
            | "using"
            | "lock"
            | "fixed"
            | "checked"
            | "unchecked"
            | "return"
            | "throw"
            | "await"
            | "yield"
            | "new"
            | "break"
            | "continue"
            | "goto"
            | "nameof"
            | "typeof"
            | "sizeof"
            | "true"
            | "false"
            | "null"
            | "base"
            | "this"
            | "where"
            | "select"
            | "from"
            | "orderby"
            | "let"
            | "join"
            | "into"
            | "equals"
            | "on"
            | "by"
            | "ascending"
            | "descending"
            | "group"
    )
}
