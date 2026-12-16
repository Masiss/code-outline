use super::Parser;
use crate::lexer::{Token, TokenKind};
use crate::{ScopeId, SymbolKind, TextRange};

impl Parser<'_> {
    pub(super) fn member(&mut self) {
        self.skip_prefix();
        let start = self.peek(0).start;
        self.skip_modifiers();
        let keyword = self.peek(0);
        let source = self.source;
        match keyword.text(source).unwrap_or("") {
            "class" => {
                self.type_decl(start, "class");
                return;
            }
            "struct" => {
                self.type_decl(start, "struct");
                return;
            }
            "interface" => {
                self.type_decl(start, "interface");
                return;
            }
            "enum" => {
                self.type_decl(start, "enum");
                return;
            }
            "record" => {
                self.type_decl(start, "record");
                return;
            }
            "delegate" => {
                self.delegate(start);
                return;
            }
            "using" => {
                self.skip_directive();
                return;
            }
            _ => {}
        }
        if self.is_word("event") {
            self.bump();
        }

        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut angles = 0usize;
        let mut assignment = false;
        let mut arrow = false;
        let mut method_name = None;
        let mut operator_name: Option<Token> = None;
        let mut last_identifier = None;
        let mut field_names = Vec::new();
        let mut awaiting_declarator = true;
        let mut end = start;
        let mut arrow_start = None;
        loop {
            let token = self.peek(0);
            if token.kind == TokenKind::Eof {
                if parens > 0 || brackets > 0 {
                    self.unclosed(start, token.end);
                }
                if let Some(name) = method_name {
                    self.add(SymbolKind::Function, name, start, end, token.end, true);
                }
                return;
            }
            if parens == 0 && brackets == 0 && angles == 0 {
                if self.is_punct(b'}') {
                    return;
                }
                if self.is_punct(b';') {
                    if awaiting_declarator {
                        self.push_field_name(&mut field_names, last_identifier);
                    }
                    let end = self.bump().end;
                    let signature_end = arrow_start.unwrap_or(token.start);
                    self.emit_member(start, end, signature_end, method_name, field_names);
                    return;
                }
                if self.is_punct(b'{') {
                    if assignment || arrow {
                        end = self.skip_group();
                        continue;
                    }
                    if let Some(name) = method_name {
                        let signature_end = token.start;
                        let open = self.bump();
                        let index = self.add(
                            SymbolKind::Function,
                            name,
                            start,
                            signature_end,
                            open.end,
                            true,
                        );
                        self.scopes.push(ScopeId(index as u32));
                        let end = self.scan_local_block_body(open);
                        self.scopes.pop();
                        self.pending_doc = None;
                        self.result.declarations[index].range = TextRange::from_usize(start, end);
                        return;
                    }
                    let signature_end = token.start;
                    let mut end = self.skip_group();
                    if self.is_punct(b'=') {
                        self.bump();
                        let mut parens = 0usize;
                        let mut brackets = 0usize;
                        loop {
                            let token = self.peek(0);
                            if token.kind == TokenKind::Eof
                                || (parens == 0 && brackets == 0 && self.is_punct(b'}'))
                            {
                                break;
                            }
                            if parens == 0 && brackets == 0 && self.is_punct(b';') {
                                end = self.bump().end;
                                break;
                            }
                            if parens == 0 && brackets == 0 && self.is_punct(b'{') {
                                end = self.skip_group();
                                continue;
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
                    }
                    self.push_field_name(&mut field_names, last_identifier);
                    self.emit_member(start, end, signature_end, None, field_names);
                    return;
                }
                if self.is_punct(b'=') && self.is_punct_at(1, b'>') {
                    arrow = true;
                    arrow_start = Some(token.start);
                    self.bump();
                    end = self.bump().end;
                    continue;
                }
                if self.is_punct(b'=') {
                    assignment = true;
                    if awaiting_declarator {
                        self.push_field_name(&mut field_names, last_identifier);
                        awaiting_declarator = false;
                    }
                    end = self.bump().end;
                    continue;
                }
                if self.is_punct(b',') {
                    if awaiting_declarator {
                        self.push_field_name(&mut field_names, last_identifier);
                    }
                    last_identifier = None;
                    awaiting_declarator = true;
                    assignment = false;
                    end = self.bump().end;
                    continue;
                }
                if self.is_punct(b'(') {
                    if method_name.is_none() && !assignment && !arrow {
                        method_name = if let Some(operator) = operator_name {
                            Some(Token {
                                end: end.max(operator.end),
                                ..operator
                            })
                        } else {
                            last_identifier
                        };
                    }
                    parens += 1;
                } else if self.is_punct(b'<') {
                    angles += 1;
                } else if self.is_punct(b'[') {
                    brackets += 1;
                }
                if token.kind == TokenKind::Identifier && !assignment && !arrow {
                    last_identifier = Some(token);
                    if self.text(token) == "operator" {
                        operator_name = Some(token);
                    }
                }
            } else {
                if angles > 0 && (assignment || arrow) && self.is_punct(b';') {
                    angles = 0;
                    continue;
                }
                if assignment
                    && !arrow
                    && angles > 0
                    && self.is_punct(b',')
                    && self.peek(1).kind == TokenKind::Identifier
                    && self.is_punct_at(2, b'=')
                {
                    angles = 0;
                    continue;
                }
                match token.kind {
                    TokenKind::Punct(b'(') => parens += 1,
                    TokenKind::Punct(b')') => parens = parens.saturating_sub(1),
                    TokenKind::Punct(b'[') => brackets += 1,
                    TokenKind::Punct(b']') => brackets = brackets.saturating_sub(1),
                    TokenKind::Punct(b'<') if parens == 0 && brackets == 0 => angles += 1,
                    TokenKind::Punct(b'>') if angles > 0 => angles -= 1,
                    _ => {}
                }
            }
            end = self.bump().end;
        }
    }

    fn emit_member(
        &mut self,
        start: usize,
        end: usize,
        signature_end: usize,
        method_name: Option<Token>,
        names: Vec<Token>,
    ) {
        if let Some(name) = method_name {
            self.add(SymbolKind::Function, name, start, signature_end, end, true);
            return;
        }
        for name in names {
            self.add(SymbolKind::Value, name, start, signature_end, end, false);
        }
    }

    fn push_field_name(&self, names: &mut Vec<Token>, candidate: Option<Token>) {
        if let Some(candidate) = candidate
            && names
                .last()
                .is_none_or(|previous| previous.start != candidate.start)
        {
            names.push(candidate);
        }
    }
}
