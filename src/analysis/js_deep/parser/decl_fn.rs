use crate::analysis::events::*;
use crate::analysis::sink::EventSink;
use crate::analysis::types::*;
use crate::frontends::js_ts::lex::token::TokenKind;

use super::Parser;

impl<'a, 's, S: EventSink> Parser<'a, 's, S> {
    pub(crate) fn parse_function_decl(&mut self, decl_ctx: bool, start_idx: usize) -> Option<Span> {
        let (decl_span, body_idx, close_idx) = self.scan_declaration_body(start_idx);
        self.pos = start_idx;
        self.eat_ident("async");
        if !self.eat_ident("function") {
            self.skip_statement_from(start_idx);
            return None;
        }
        self.eat_punct("*");
        let name_span = if self.peek(0).kind == TokenKind::Ident && !self.at_ident("extends") {
            Some(self.bump().span)
        } else {
            None
        };
        if self.outline_mode {
            if let Some(name) = name_span
                && decl_ctx
            {
                let parent = self.current_decl_parent();
                self.emit_declaration(DeclarationKind::Function, name, decl_span, parent);
            }
            self.skip_statement_from(start_idx);
            return name_span;
        }
        let function_id = self.begin_function(decl_span.start);
        let decl_id = if decl_ctx {
            name_span.map(|name| {
                let parent = self.current_decl_parent();
                self.emit_declaration(DeclarationKind::Function, name, decl_span, parent)
            })
        } else {
            None
        };
        if let Some(name) = name_span {
            self.emit_binding(
                name,
                BindingKind::Function,
                decl_span,
                decl_id,
                Some(function_id),
            );
        }
        self.emit_structure(STRUCT_FUNCTION, decl_span);
        self.emit_scope_enter(ScopeKind::Function, decl_span, Some(function_id));
        if self.at_punct("<") {
            self.skip_angle_generics();
        }
        if self.at_punct("(") {
            self.parse_parameters(Some(function_id));
        }
        if self.at_punct(":") {
            if let Some(body) = body_idx {
                self.skip_tokens_until_index(body);
            } else if let Some(semi) = close_idx {
                self.skip_tokens_until_index(semi);
            }
        }
        if let Some(body) = body_idx {
            if self.pos < body {
                self.skip_tokens_until_index(body);
            }
            self.parse_function_body(function_id, body, close_idx, decl_span.end);
        } else {
            if let Some(semi) = close_idx {
                self.skip_tokens_until_index(semi + 1);
            }
            self.finish_cfg(function_id, decl_span.end);
            self.cfg_mark(decl_span.end);
        }
        self.emit_scope_exit();
        name_span
    }

    pub(crate) fn parse_function_body(
        &mut self,
        function_id: u32,
        body_idx: usize,
        close_idx: Option<usize>,
        end_pos: u32,
    ) {
        if body_idx >= self.tokens.len() {
            self.finish_cfg(function_id, end_pos);
            return;
        }
        let open_span = self.tokens[body_idx].span;
        let close_end = close_idx.and_then(|idx| self.tokens.get(idx)).map_or_else(
            || u32::try_from(self.source.len()).unwrap_or(u32::MAX),
            |token| token.span.end,
        );
        let block_span = Span::new(open_span.start, close_end);
        self.emit_structure(STRUCT_BLOCK, block_span);
        self.pos = body_idx + 1;
        if self.caps.cfg {
            self.cfg_mark(open_span.end);
        }
        while !self.halted && !self.at_eof() && !self.at_punct("}") {
            let before = self.pos;
            self.parse_statement(false);
            if self.pos == before {
                self.bump();
            }
        }
        if self.at_punct("}") {
            self.cfg_mark(self.peek(0).span.end);
            self.bump();
        } else {
            self.diag(DiagnosticKind::UnclosedDelimiter, self.peek(0).span);
        }
        let end = if let Some(close) = close_idx {
            self.pos = self.pos.max(close + 1).min(self.tokens.len());
            self.tokens
                .get(close)
                .map_or(close_end, |token| token.span.end)
        } else {
            close_end
        };
        self.finish_cfg(function_id, end);
    }

    pub(crate) fn skip_statement_from(&mut self, start_idx: usize) {
        let (_, end_idx) = self.scan_statement_span_and_end(start_idx);
        self.pos = end_idx.min(self.tokens.len());
    }

    pub(crate) fn parse_var_statement(
        &mut self,
        decl_ctx: bool,
        consume_semicolon: bool,
    ) -> Vec<Span> {
        let start_idx = self.pos;
        let (stmt_span, end_idx) = self.scan_statement_span_and_end(start_idx);
        let keyword = self.token_text(self.peek(0));
        let kind = match keyword {
            "var" => BindingKind::Var,
            "let" => BindingKind::Let,
            _ => BindingKind::Const,
        };
        self.bump();
        let mut names = Vec::new();
        if self.outline_mode {
            self.outline_var_declarators(decl_ctx, stmt_span, kind, end_idx, &mut names);
            self.pos = end_idx.min(self.tokens.len());
            return names;
        }
        while !self.halted && !self.at_eof() && self.pos < end_idx {
            let before_pos = self.pos;
            let ctx = super::pattern::PatternContext {
                bind_kind: kind,
                external_var: decl_ctx,
                stmt_span,
                function_id: None,
            };
            let mut bound = self.parse_binding_pattern(&ctx);
            names.append(&mut bound);
            self.eat_punct("!");
            self.eat_punct("?");
            if self.at_punct(":") {
                self.skip_type_annotation_until(&["=", ",", ";"], Some(end_idx));
            }
            if self.eat_punct("=") {
                let _ = self.parse_expression();
            }
            if self.at_punct(",") {
                self.bump();
                continue;
            }
            if self.pos == before_pos {
                self.bump();
            }
            break;
        }
        if consume_semicolon {
            self.skip_semicolon();
        }
        if self.pos < end_idx && self.at_punct(";") {
            self.pos = (self.pos + 1).min(self.tokens.len());
        }
        names
    }

    fn outline_var_declarators(
        &mut self,
        decl_ctx: bool,
        stmt_span: Span,
        kind: BindingKind,
        end_idx: usize,
        names: &mut Vec<Span>,
    ) {
        while !self.halted && !self.at_eof() && self.pos < end_idx {
            let before = self.pos;
            let ctx = super::pattern::PatternContext {
                bind_kind: kind,
                external_var: decl_ctx,
                stmt_span,
                function_id: None,
            };
            let mut bound = self.parse_binding_pattern(&ctx);
            names.append(&mut bound);
            self.eat_punct("!");
            self.eat_punct("?");
            if self.at_punct(":") {
                self.skip_type_annotation_until(&["=", ",", ";"], Some(end_idx));
            }
            if self.eat_punct("=") {
                self.skip_expression_until_comma_or(end_idx);
            }
            if self.at_punct(",") {
                self.bump();
            } else {
                break;
            }
            if self.pos == before {
                self.bump();
            }
        }
        if self.at_punct(";") {
            self.bump();
        }
    }

    pub(crate) fn skip_expression_until_comma_or(&mut self, end_idx: usize) {
        let mut paren = 0usize;
        let mut bracket = 0usize;
        let mut brace = 0usize;
        let mut angle = 0i32;
        while !self.halted && !self.at_eof() && self.pos < end_idx {
            let token = self.peek(0);
            let text = self.token_text(token);
            if token.kind == TokenKind::Punct {
                match text {
                    "(" => paren += 1,
                    ")" => paren = paren.saturating_sub(1),
                    "[" => bracket += 1,
                    "]" => bracket = bracket.saturating_sub(1),
                    "{" => brace += 1,
                    "}" => brace = brace.saturating_sub(1),
                    "<" => angle += 1,
                    ">" => angle = (angle - 1).max(0),
                    ">>" => angle = (angle - 2).max(0),
                    ">>>" => angle = (angle - 3).max(0),
                    "," if paren == 0 && bracket == 0 && brace == 0 && angle <= 0 => return,
                    ";" if paren == 0 && bracket == 0 && brace == 0 && angle <= 0 => return,
                    _ => {}
                }
            }
            self.bump();
        }
    }

    pub(crate) fn parse_expression_statement(&mut self, _decl_ctx: bool) {
        let before = self.pos;
        let _ = self.parse_expression();
        self.skip_semicolon();
        if self.pos == before && !self.at_eof() && !self.halted {
            self.bump();
        }
    }
}

pub(crate) fn is_line_continuation(prev: &str, next: &str) -> bool {
    if crate::grammar::is_line_starter_keyword(next) {
        return false;
    }
    let prev_continues = matches!(
        prev,
        "=" | "+="
            | "-="
            | "*="
            | "/="
            | "%="
            | "**="
            | "&&="
            | "||="
            | "??="
            | "&="
            | "|="
            | "^="
            | "<<="
            | ">>="
            | ">>>="
            | ","
            | "."
            | "?."
            | ":"
            | "?"
            | "=>"
            | "+"
            | "-"
            | "*"
            | "/"
            | "%"
            | "**"
            | "&&"
            | "||"
            | "??"
            | "&"
            | "|"
            | "^"
            | "<"
            | ">"
            | "<="
            | ">="
            | "=="
            | "==="
            | "!="
            | "!=="
            | "<<"
            | ">>"
            | ">>>"
            | "("
            | "["
            | "{"
            | "!"
            | "~"
            | "@"
            | "extends"
            | "is"
            | "in"
            | "instanceof"
            | "of"
            | "keyof"
            | "typeof"
            | "infer"
            | "readonly"
            | "new"
            | "as"
            | "satisfies"
            | "unique"
            | "asserts"
            | "abstract"
    );
    let next_continues = matches!(
        next,
        "." | "?."
            | "="
            | "+="
            | "-="
            | "*="
            | "/="
            | "%="
            | "&&"
            | "||"
            | "??"
            | "?"
            | ":"
            | "=>"
            | "+"
            | "-"
            | "*"
            | "/"
            | "%"
            | "&&="
            | "||="
            | "??="
            | "&"
            | "|"
            | "^"
            | "<"
            | ">"
            | "<="
            | ">="
            | "=="
            | "==="
            | "!="
            | "!=="
            | "<<"
            | ">>"
            | ">>>"
            | "("
            | "["
            | "{"
            | ","
    );
    prev_continues || next_continues
}
