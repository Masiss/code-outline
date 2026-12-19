use crate::analysis::sink::EventSink;
use crate::analysis::types::*;
use crate::frontends::js_ts::lex::token::TokenKind;

use super::super::Parser;
use super::scan::*;
use super::{ExprInfo, ExprShape};

impl<'a, 's, S: EventSink> Parser<'a, 's, S> {
    pub(crate) fn parse_heritage_expression(&mut self) -> ExprInfo {
        let mut info = self.parse_postfix();
        if self.at_punct("<")
            && let Some(after) = skip_type_args_tokens(&self.tokens, self.source, self.pos)
        {
            self.pos = after;
        }
        self.flush_read(&mut info);
        info
    }

    pub(crate) fn parse_postfix(&mut self) -> ExprInfo {
        let info = self.parse_primary();
        self.parse_postfix_from(info)
    }

    pub(crate) fn parse_postfix_from(&mut self, mut info: ExprInfo) -> ExprInfo {
        loop {
            if self.halted {
                break;
            }
            if self.at_punct("?.") {
                let optional_span = self.peek(0).span;
                let next = self.peek(1);
                if next.kind == TokenKind::Punct && self.token_text(next) == "(" {
                    self.bump();
                    info = self.finish_call(info, true);
                } else if next.kind == TokenKind::Punct && self.token_text(next) == "[" {
                    self.bump();
                    info = self.finish_index_member(info, true);
                } else if next.kind == TokenKind::Punct && self.token_text(next) == "<" {
                    self.bump(); // ?.
                    if self.skip_type_arguments_before_call().is_some() && self.at_punct("(") {
                        info = self.finish_call(info, true);
                    }
                } else {
                    self.bump();
                    info = self.finish_dot_member(info, true, optional_span);
                }
                continue;
            }
            if self.at_punct(".") {
                let dot = self.bump();
                info = self.finish_dot_member(info, false, dot.span);
                continue;
            }
            if self.at_punct("[") {
                info = self.finish_index_member(info, false);
                continue;
            }
            if self.at_punct("<") && self.skip_type_arguments_before_call().is_some() {
                continue;
            }
            if self.at_punct("(") {
                info = self.finish_call(info, false);
                continue;
            }
            if self.at_punct("!") {
                let bang = self.bump();
                info.span.end = info.span.end.max(bang.span.end);
                continue;
            }
            if self.at_punct("++") || self.at_punct("--") {
                let op = self.bump();
                let span = Span::new(info.span.start, op.span.end);
                self.apply_update(info, span);
                info = ExprInfo::other(span);
                continue;
            }
            if self.at_ident("as") || self.at_ident("satisfies") {
                let kw = self.bump();
                let after = skip_type_tokens_deep(&self.tokens, self.source, self.pos, 0);
                if after > self.pos {
                    self.pos = after;
                    info.span.end = info.span.end.max(kw.span.end).max(self.previous_end());
                } else {
                    self.skip_type_assertion();
                    info.span.end = info.span.end.max(self.previous_end());
                }
                continue;
            }
            if self.peek(0).kind == TokenKind::Template {
                // Tagged template expression: treat as a call with one argument.
                let template = self.bump();
                if self.caps.expressions {
                    self.emit_expression(ExpressionKind::Template, template.span);
                }
                let callee_kind = self.callee_kind(info);
                self.flush_read(&mut info);
                let span = Span::new(info.span.start, template.span.end);
                self.emit_call(info.span, callee_kind, span, 1, false);
                self.emit_expression(ExpressionKind::Call, span);
                self.parse_template_interpolations(template);
                info = ExprInfo::other(span);
                continue;
            }
            break;
        }
        info
    }

    pub(crate) fn callee_kind(&self, info: ExprInfo) -> CalleeKind {
        if info.shape == ExprShape::Ident {
            CalleeKind::Identifier
        } else if info.shape == ExprShape::Member {
            CalleeKind::Member
        } else {
            CalleeKind::Other
        }
    }

    pub(crate) fn finish_dot_member(
        &mut self,
        mut base: ExprInfo,
        optional: bool,
        _dot_span: Span,
    ) -> ExprInfo {
        let root_before_flush = base.root_ident.or(base.pending_ident).unwrap_or(base.span);
        self.flush_read(&mut base);
        let prop = self.peek(0);
        let property_span = match prop.kind {
            TokenKind::Ident => {
                self.bump();
                prop.span
            }
            TokenKind::String => {
                self.bump();
                prop.span
            }
            TokenKind::Punct if self.token_text(prop) == "#" => {
                self.bump();
                let ident = self.peek(0);
                if ident.kind == TokenKind::Ident {
                    self.bump();
                    Span::new(prop.span.start, ident.span.end)
                } else {
                    prop.span
                }
            }
            _ => {
                self.diag(DiagnosticKind::UnexpectedToken, prop.span);
                prop.span
            }
        };
        let span = Span::new(base.span.start, property_span.end.max(base.span.end));
        self.emit_member(base.span, property_span, span, optional);
        self.emit_expression(ExpressionKind::Member, span);
        ExprInfo {
            span,
            shape: ExprShape::Member,
            root_ident: Some(root_before_flush),
            ident_span: None,
            pending_ident: None,
        }
    }

    pub(crate) fn finish_index_member(&mut self, mut base: ExprInfo, optional: bool) -> ExprInfo {
        let root_before_flush = base.root_ident.or(base.pending_ident).unwrap_or(base.span);
        self.flush_read(&mut base);
        self.bump(); // [
        let prop = self.parse_expression();
        let close = if self.at_punct("]") {
            self.bump().span
        } else {
            self.diag(DiagnosticKind::UnclosedDelimiter, self.peek(0).span);
            prop.span
        };
        let span = Span::new(base.span.start, close.end.max(base.span.end));
        self.emit_member(base.span, prop.span, span, optional);
        self.emit_expression(ExpressionKind::Member, span);
        ExprInfo {
            span,
            shape: ExprShape::Member,
            root_ident: Some(root_before_flush),
            ident_span: None,
            pending_ident: None,
        }
    }

    pub(crate) fn finish_call(&mut self, mut callee: ExprInfo, optional: bool) -> ExprInfo {
        let callee_kind = self.callee_kind(callee);
        let callee_span = callee.span;
        self.flush_read(&mut callee);
        self.bump(); // (
        let open = self.previous_end();
        let mut arg_count = 0u32;
        while !self.halted && !self.at_eof() && !self.at_punct(")") {
            let before = self.pos;
            if self.eat_punct(",") {
                continue;
            }
            self.eat_punct("...");
            let arg = self.parse_expression();
            let _ = arg;
            arg_count = arg_count.saturating_add(1);
            if self.at_punct(",") {
                self.bump();
            }
            if self.pos == before {
                self.bump();
            }
        }
        let close = if self.at_punct(")") {
            self.bump().span
        } else {
            self.diag(DiagnosticKind::UnclosedDelimiter, self.peek(0).span);
            Span::new(open, open)
        };
        let span = Span::new(callee_span.start, close.end.max(callee_span.end));
        self.emit_call(callee_span, callee_kind, span, arg_count, false);
        self.emit_expression(ExpressionKind::Call, span);
        if optional {
            // Optional calls still resolve to a call fact; no special field in
            // this minimal CallFact beyond the callee/member optional evidence.
        }
        ExprInfo::other(span)
    }

    pub(crate) fn parse_primary(&mut self) -> ExprInfo {
        let token = self.peek(0);
        if token.kind == TokenKind::Eof || self.halted {
            return ExprInfo::other(token.span);
        }
        match token.kind {
            TokenKind::Number | TokenKind::String | TokenKind::Regex => {
                self.bump();
                self.emit_expression(ExpressionKind::Literal, token.span);
                ExprInfo::other(token.span)
            }
            TokenKind::Template => {
                self.bump();
                self.emit_expression(ExpressionKind::Template, token.span);
                self.parse_template_interpolations(token);
                ExprInfo::other(token.span)
            }
            TokenKind::Ident => self.parse_identifier_primary(token),
            TokenKind::Punct if self.token_text(token) == "(" => self.parse_paren_or_arrow(),
            TokenKind::Punct if self.token_text(token) == "[" => self.parse_array_literal(),
            TokenKind::Punct if self.token_text(token) == "{" => self.parse_object_literal(),
            TokenKind::Punct if self.token_text(token) == "..." => {
                let op = self.bump();
                let mut inner = self.parse_expression();
                self.flush_read(&mut inner);
                let span = Span::new(op.span.start, inner.span.end);
                self.emit_expression(ExpressionKind::Spread, span);
                ExprInfo::other(span)
            }
            TokenKind::Punct if matches!(self.token_text(token), "<") => {
                let start_pos = token.span.start;
                if let Some(after) = skip_type_args_tokens(&self.tokens, self.source, self.pos)
                    && after > self.pos + 2
                    && self
                        .tokens
                        .get(after)
                        .is_some_and(|next| next.kind != TokenKind::Eof)
                {
                    self.pos = after;
                    let mut inner = self.parse_unary();
                    let span = Span::new(start_pos, inner.span.end.max(self.previous_end()));
                    inner.span = span;
                    return inner;
                }
                // Unsupported JSX/token primary: bounded recovery.
                self.diag(DiagnosticKind::UnexpectedToken, token.span);
                self.skip_balanced_jsx_or_angle();
                let span = Span::new(token.span.start, self.previous_end().max(token.span.end));
                ExprInfo::other(span)
            }
            _ => {
                self.diag(DiagnosticKind::UnexpectedToken, token.span);
                self.bump();
                ExprInfo::other(token.span)
            }
        }
    }

    pub(crate) fn parse_identifier_primary(
        &mut self,
        token: crate::frontends::js_ts::lex::Token,
    ) -> ExprInfo {
        let text = self.token_text(token);
        match text {
            "new" => self.parse_new_expression(),
            "function" => self.parse_function_expression(self.pos),
            "class" => {
                let start_idx = self.pos;
                let _ = self.parse_class_decl(false, start_idx);
                let span = Span::new(token.span.start, self.previous_end().max(token.span.end));
                self.emit_expression(ExpressionKind::Class, span);
                ExprInfo::other(span)
            }
            "import" if self.at_punct_at(1, "(") => {
                self.bump();
                self.emit_expression(ExpressionKind::Identifier, token.span);
                ExprInfo::other(token.span)
            }
            "import" if self.at_punct_at(1, ".") => {
                self.bump();
                self.bump();
                let end = if self.peek(0).kind == TokenKind::Ident {
                    self.bump().span.end
                } else {
                    token.span.end
                };
                ExprInfo::other(Span::new(token.span.start, end))
            }
            "true" | "false" | "null" | "this" | "super" => {
                self.bump();
                self.emit_expression(ExpressionKind::Literal, token.span);
                ExprInfo::other(token.span)
            }
            _ => {
                self.bump();
                self.emit_expression(ExpressionKind::Identifier, token.span);
                ExprInfo {
                    span: token.span,
                    shape: ExprShape::Ident,
                    root_ident: Some(token.span),
                    ident_span: Some(token.span),
                    pending_ident: Some(token.span),
                }
            }
        }
    }

    pub(crate) fn parse_new_expression(&mut self) -> ExprInfo {
        let new_tok = self.bump(); // new
        if self.at_punct(".") && self.peek(1).kind == TokenKind::Ident {
            self.bump();
            let end = self.bump().span.end;
            return ExprInfo::other(Span::new(new_tok.span.start, end));
        }
        let mut callee = if self.at_ident("new") {
            self.parse_new_expression()
        } else {
            self.parse_primary_no_new()
        };
        let mut type_args_end = None;
        // New expressions can have a member chain before constructor args.
        loop {
            if self.at_punct(".") {
                let dot = self.bump();
                callee = self.finish_dot_member(callee, false, dot.span);
            } else if self.at_punct("[") {
                callee = self.finish_index_member(callee, false);
            } else if self.at_punct("<") {
                if let Some(close) = self.skip_type_arguments_before_call() {
                    type_args_end = Some(close.end);
                } else {
                    break;
                }
            } else {
                break;
            }
        }
        let callee_kind = self.callee_kind(callee);
        let callee_span = callee.span;
        self.flush_read(&mut callee);
        let mut arg_count = 0u32;
        let mut end = type_args_end
            .unwrap_or(callee_span.end)
            .max(callee_span.end);
        if self.at_punct("(") {
            self.bump();
            while !self.halted && !self.at_eof() && !self.at_punct(")") {
                let before = self.pos;
                if self.eat_punct(",") {
                    continue;
                }
                self.eat_punct("...");
                let _ = self.parse_expression();
                arg_count = arg_count.saturating_add(1);
                if self.at_punct(",") {
                    self.bump();
                }
                if self.pos == before {
                    self.bump();
                }
            }
            if self.at_punct(")") {
                end = self.bump().span.end;
            } else {
                self.diag(DiagnosticKind::UnclosedDelimiter, self.peek(0).span);
            }
        }
        let span = Span::new(new_tok.span.start, end.max(new_tok.span.end));
        self.emit_call(callee_span, callee_kind, span, arg_count, true);
        self.emit_expression(ExpressionKind::New, span);
        ExprInfo::other(span)
    }

    pub(crate) fn parse_primary_no_new(&mut self) -> ExprInfo {
        let token = self.peek(0);
        if token.kind == TokenKind::Ident && self.token_text(token) != "new" {
            return self.parse_identifier_primary(token);
        }
        if token.kind == TokenKind::String
            || token.kind == TokenKind::Number
            || token.kind == TokenKind::Regex
        {
            self.bump();
            self.emit_expression(ExpressionKind::Literal, token.span);
            return ExprInfo::other(token.span);
        }
        if token.kind == TokenKind::Punct && self.token_text(token) == "(" {
            return self.parse_paren_or_arrow();
        }
        if token.kind == TokenKind::Punct && self.token_text(token) == "[" {
            return self.parse_array_literal();
        }
        self.parse_primary()
    }

    pub(crate) fn parse_paren_or_arrow(&mut self) -> ExprInfo {
        let open = self.peek(0);
        if self.probe_arrow_after_paren(self.pos) {
            let start_idx = self.pos;
            return self.parse_arrow_function(start_idx, false);
        }
        self.bump(); // (
        let mut inner = if self.at_punct(")") {
            ExprInfo::other(open.span)
        } else {
            let mut first = self.parse_expression();
            while self.eat_punct(",") {
                if self.at_punct(")") {
                    break;
                }
                let mut next = self.parse_expression();
                self.flush_read(&mut next);
                first.span.end = next.span.end;
                first.shape = ExprShape::Other;
                first.root_ident = None;
                first.pending_ident = None;
            }
            first
        };
        let close = if self.at_punct(")") {
            self.bump().span
        } else {
            self.diag(DiagnosticKind::UnclosedDelimiter, self.peek(0).span);
            inner.span
        };
        inner.span = Span::new(open.span.start, close.end.max(inner.span.end));
        inner
    }

    pub(crate) fn parse_array_literal(&mut self) -> ExprInfo {
        let open = self.bump(); // [
        while !self.halted && !self.at_eof() && !self.at_punct("]") {
            let before = self.pos;
            if self.eat_punct(",") {
                continue;
            }
            if self.eat_punct("...") {
                let mut spread = self.parse_expression();
                self.flush_read(&mut spread);
            } else {
                let _ = self.parse_expression();
            }
            if self.at_punct(",") {
                self.bump();
            }
            if self.pos == before {
                self.bump();
            }
        }
        let close = if self.at_punct("]") {
            self.bump().span
        } else {
            self.diag(DiagnosticKind::UnclosedDelimiter, self.peek(0).span);
            Span::new(open.span.end, self.previous_end())
        };
        let span = Span::new(open.span.start, close.end.max(open.span.end));
        self.emit_expression(ExpressionKind::Array, span);
        ExprInfo::other(span)
    }

    pub(crate) fn parse_object_literal(&mut self) -> ExprInfo {
        let open = self.bump(); // {
        while !self.halted && !self.at_eof() && !self.at_punct("}") {
            let before = self.pos;
            if self.eat_punct(",") {
                continue;
            }
            if self.eat_punct("...") {
                let mut spread = self.parse_expression();
                self.flush_read(&mut spread);
            } else {
                self.parse_object_property();
            }
            if self.at_punct(",") {
                self.bump();
            }
            if self.pos == before {
                self.bump();
            }
        }
        let close = if self.at_punct("}") {
            self.bump().span
        } else {
            self.diag(DiagnosticKind::UnclosedDelimiter, self.peek(0).span);
            Span::new(open.span.end, self.previous_end())
        };
        let span = Span::new(open.span.start, close.end.max(open.span.end));
        self.emit_expression(ExpressionKind::Object, span);
        ExprInfo::other(span)
    }

    pub(crate) fn parse_object_property(&mut self) {
        while self.at_ident("get") || self.at_ident("set") || self.at_ident("async") {
            let next = self.peek(1);
            if next.kind == TokenKind::Punct
                && matches!(self.token_text(next), ":" | "," | "}" | "(")
            {
                break;
            }
            if self.at_ident("async")
                && (next.kind == TokenKind::Ident
                    || next.kind == TokenKind::Punct && matches!(self.token_text(next), "*" | "["))
            {
                self.bump();
                continue;
            }
            if (self.at_ident("get") || self.at_ident("set"))
                && (next.kind == TokenKind::Ident || next.kind == TokenKind::String)
            {
                self.bump();
                continue;
            }
            break;
        }
        self.eat_punct("*");
        if self.at_punct("[") {
            self.bump();
            let _ = self.parse_expression();
            self.eat_punct("]");
            if self.eat_punct(":") {
                let _ = self.parse_expression();
            } else if self.at_punct("(") {
                self.parse_object_method();
            }
            return;
        }
        let token = self.peek(0);
        match token.kind {
            TokenKind::Ident | TokenKind::String | TokenKind::Number => {
                let key = self.bump();
                if self.eat_punct(":") {
                    let _ = self.parse_expression();
                } else if self.at_punct("(") || self.at_punct("<") {
                    self.parse_object_method();
                } else if self.at_punct("=") {
                    self.bump();
                    let _ = self.parse_expression();
                    if token.kind == TokenKind::Ident {
                        self.emit_reference(key.span, AccessKind::Read);
                    }
                } else if token.kind == TokenKind::Ident {
                    self.emit_reference(key.span, AccessKind::Read);
                }
            }
            _ => {
                self.diag(DiagnosticKind::UnexpectedToken, token.span);
                self.bump();
            }
        }
    }

    pub(crate) fn parse_object_method(&mut self) {
        let start_idx = self.pos;
        let (span, body_idx, close_idx) = self.scan_declaration_body(start_idx);
        let function_id = self.begin_function(span.start);
        self.emit_scope_enter(ScopeKind::Function, span, Some(function_id));
        if self.at_punct("<") {
            self.skip_angle_generics();
        }
        if self.at_punct("(") {
            self.parse_parameters(Some(function_id));
        }
        if let Some(body) = body_idx {
            if self.pos < body {
                self.skip_tokens_until_index(body);
            }
            self.parse_function_body(function_id, body, close_idx, span.end);
        } else {
            if let Some(semi) = close_idx {
                self.skip_tokens_until_index(semi + 1);
            }
            self.finish_cfg(function_id, span.end);
        }
        self.emit_scope_exit();
    }

    pub(crate) fn skip_type_assertion(&mut self) {
        let mut paren = 0usize;
        let mut bracket = 0usize;
        let mut brace = 0usize;
        let mut angle = 0i32;
        while !self.halted && !self.at_eof() {
            let token = self.peek(0);
            let text = self.token_text(token);
            if token.kind == TokenKind::Punct {
                if paren == 0
                    && bracket == 0
                    && brace == 0
                    && angle <= 0
                    && matches!(
                        text,
                        ";" | ","
                            | ")"
                            | "]"
                            | "}"
                            | "="
                            | "?"
                            | ":"
                            | "+"
                            | "-"
                            | "*"
                            | "/"
                            | "%"
                            | "&&"
                            | "||"
                            | "??"
                            | "=="
                            | "==="
                            | "!="
                            | "!=="
                            | "<="
                            | ">="
                            | "&&="
                            | "||="
                            | "??="
                            | "+="
                            | "-="
                            | "*="
                            | "/="
                            | "%="
                            | "&="
                            | "|="
                            | "^="
                            | ">"
                            | ">>"
                            | ">>>"
                            | "**"
                            | "?."
                    )
                {
                    return;
                }
                match text {
                    "(" => paren += 1,
                    ")" => {
                        if paren == 0 {
                            return;
                        }
                        paren -= 1;
                    }
                    "[" => bracket += 1,
                    "]" => {
                        if bracket == 0 {
                            return;
                        }
                        bracket -= 1;
                    }
                    "{" => brace += 1,
                    "}" => {
                        if brace == 0 {
                            return;
                        }
                        brace -= 1;
                    }
                    "<" => angle += 1,
                    ">" => {
                        if angle > 0 {
                            angle -= 1;
                        } else {
                            return;
                        }
                    }
                    ">>" => {
                        if angle >= 2 {
                            angle -= 2;
                        } else {
                            return;
                        }
                    }
                    ">>>" => {
                        if angle >= 3 {
                            angle -= 3;
                        } else {
                            return;
                        }
                    }
                    _ => {}
                }
            } else if token.kind == TokenKind::Ident
                && paren == 0
                && bracket == 0
                && brace == 0
                && angle <= 0
                && matches!(text, "as" | "satisfies" | "in" | "instanceof" | "of")
            {
                return;
            }
            self.bump();
        }
    }

    pub(crate) fn try_parse_generic_arrow(&mut self) -> Option<ExprInfo> {
        if !self.at_punct("<") {
            return None;
        }
        let start_idx = self.pos;
        let after = skip_type_args_tokens(&self.tokens, self.source, self.pos)?;
        if token_text_at(&self.tokens, self.source, after) != "("
            || !self.probe_arrow_after_paren(after)
        {
            return None;
        }
        Some(self.parse_arrow_function(start_idx, false))
    }

    pub(crate) fn generic_arrow_after_async(&self) -> bool {
        if !self.at_ident("async") || !self.at_punct_at(1, "<") {
            return false;
        }
        let Some(after) = skip_type_args_tokens(&self.tokens, self.source, self.pos + 1) else {
            return false;
        };
        token_text_at(&self.tokens, self.source, after) == "("
            && self.probe_arrow_after_paren(after)
    }

    pub(crate) fn skip_balanced_jsx_or_angle(&mut self) {
        if !self.at_punct("<") {
            return;
        }
        let start = self.peek(0).span.start;
        let mut depth = 0i32;
        let mut steps = 0usize;
        while !self.halted && !self.at_eof() && steps < 4096 {
            let token = self.peek(0);
            let text = self.token_text(token);
            if token.kind == TokenKind::Punct {
                if text == "<" {
                    depth += 1;
                } else if text == ">" {
                    depth -= 1;
                    self.bump();
                    if depth <= 0 {
                        return;
                    }
                    steps += 1;
                    continue;
                } else if text == "{" {
                    self.skip_group("{", "}");
                    steps += 1;
                    continue;
                }
            }
            self.bump();
            steps += 1;
        }
        let _ = start;
    }
}
