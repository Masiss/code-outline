use crate::analysis::events::*;
use crate::analysis::sink::EventSink;
use crate::analysis::types::*;
use crate::frontends::js_ts::lex::template_interpolations;
use crate::frontends::js_ts::lex::token::{Token, TokenKind};

use self::scan::*;
use super::Parser;

mod primary;
mod scan;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExprShape {
    Ident,
    Member,
    Other,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ExprInfo {
    pub(crate) span: Span,
    pub(crate) shape: ExprShape,
    pub(crate) root_ident: Option<Span>,
    pub(crate) ident_span: Option<Span>,
    pub(crate) pending_ident: Option<Span>,
}

impl ExprInfo {
    pub(crate) fn other(span: Span) -> Self {
        Self {
            span,
            shape: ExprShape::Other,
            root_ident: None,
            ident_span: None,
            pending_ident: None,
        }
    }
}

impl<'a, 's, S: EventSink> Parser<'a, 's, S> {
    pub(crate) fn parse_expression(&mut self) -> ExprInfo {
        if self.halted || self.at_eof() {
            return ExprInfo::other(self.peek(0).span);
        }
        if !self.enter_depth() {
            return ExprInfo::other(self.peek(0).span);
        }
        let mut info = self.parse_assignment();
        self.flush_read(&mut info);
        self.leave_depth();
        info
    }

    pub(crate) fn flush_read(&mut self, info: &mut ExprInfo) {
        if let Some(ident) = info.pending_ident.take() {
            self.emit_reference(ident, AccessKind::Read);
        }
    }

    pub(crate) fn looks_like_destructuring_assignment(&self) -> bool {
        if self.halted || self.outline_mode {
            return false;
        }
        let start_text = token_text_at(&self.tokens, self.source, self.pos);
        if start_text == "{" || start_text == "[" {
            let close = if start_text == "{" { "}" } else { "]" };
            let Some(end) = self.find_matching_index(self.pos, start_text, close) else {
                return false;
            };
            return token_text_at(&self.tokens, self.source, end + 1) == "=";
        }
        if start_text == "(" {
            let Some(inner_idx) = self.pos.checked_add(1) else {
                return false;
            };
            let inner_text = token_text_at(&self.tokens, self.source, inner_idx);
            if inner_text != "{" && inner_text != "[" {
                return false;
            }
            let Some(close) = self.find_matching_index(self.pos, "(", ")") else {
                return false;
            };
            return token_text_at(&self.tokens, self.source, close + 1) == "=";
        }
        false
    }

    pub(crate) fn parse_assignment(&mut self) -> ExprInfo {
        if self.halted || self.at_eof() {
            return ExprInfo::other(self.peek(0).span);
        }
        if self.looks_like_destructuring_assignment() {
            let lhs_span = self.parse_assignment_pattern_target();
            if self.at_punct("=") {
                let op = self.bump();
                let rhs = self.parse_expression();
                let span = Span::new(lhs_span.start, rhs.span.end.max(op.span.end));
                self.emit_operation(
                    OperationKind::Write,
                    lhs_span,
                    TargetKind::Identifier,
                    lhs_span,
                    span,
                );
                self.emit_expression(ExpressionKind::Assignment, span);
                return ExprInfo::other(span);
            }
        }
        let mut lhs = self.parse_conditional();
        if self.halted {
            return lhs;
        }
        let Some((op_kind, op_span)) = self.assignment_operator() else {
            return lhs;
        };
        self.bump();
        if let Some(ident) = lhs.pending_ident.take() {
            let access = match op_kind {
                OperationKind::Write => AccessKind::Write,
                OperationKind::ReadWrite => AccessKind::ReadWrite,
                OperationKind::Update => AccessKind::Update,
                OperationKind::Read => AccessKind::Read,
            };
            self.emit_reference(ident, access);
            let rhs = self.parse_expression();
            let span = Span::new(lhs.span.start, rhs.span.end.max(op_span.end));
            self.emit_operation(op_kind, ident, TargetKind::Identifier, ident, span);
            self.emit_expression(ExpressionKind::Assignment, span);
            return ExprInfo::other(span);
        }
        let root = lhs
            .root_ident
            .unwrap_or_else(|| Span::new(lhs.span.start, lhs.span.start));
        self.flush_read(&mut lhs);
        let rhs = self.parse_expression();
        let span = Span::new(lhs.span.start, rhs.span.end.max(op_span.end));
        let target_kind = if lhs.shape == ExprShape::Member {
            TargetKind::Member
        } else {
            TargetKind::Identifier
        };
        self.emit_operation(op_kind, lhs.span, target_kind, root, span);
        self.emit_expression(ExpressionKind::Assignment, span);
        ExprInfo::other(span)
    }

    pub(crate) fn assignment_operator(&self) -> Option<(OperationKind, Span)> {
        let token = self.peek(0);
        if token.kind != TokenKind::Punct {
            return None;
        }
        let kind = match self.token_text(token) {
            "=" => OperationKind::Write,
            "+=" | "-=" | "*=" | "/=" | "%=" | "**=" | "<<=" | ">>=" | ">>>=" | "&=" | "|="
            | "^=" | "&&=" | "||=" | "??=" => OperationKind::ReadWrite,
            _ => return None,
        };
        Some((kind, token.span))
    }

    pub(crate) fn parse_conditional(&mut self) -> ExprInfo {
        let mut cond = self.parse_binary(0);
        if self.halted {
            return cond;
        }
        if self.at_punct("?") {
            let q = self.peek(0);
            // Avoid treating optional-chaining `?.` as a ternary.
            if q.kind == TokenKind::Punct && self.token_text(q) == "?" {
                self.bump();
                self.flush_read(&mut cond);
                let _ = self.parse_expression();
                self.expect_punct(":");
                let then = self.parse_expression();
                let span = Span::new(cond.span.start, then.span.end);
                self.emit_expression(ExpressionKind::Conditional, span);
                return ExprInfo::other(span);
            }
        }
        cond
    }

    pub(crate) fn binary_operator(&self) -> Option<(u8, bool, bool, Span)> {
        let token = self.peek(0);
        let text = self.token_text(token);
        let (prec, right_assoc, logical) = match (token.kind, text) {
            (TokenKind::Punct, "**") => (13, true, false),
            (TokenKind::Punct, "*" | "/" | "%") => (11, false, false),
            (TokenKind::Punct, "+" | "-") => (10, false, false),
            (TokenKind::Punct, "<<" | ">>" | ">>>") => (9, false, false),
            (TokenKind::Punct, "<" | "<=" | ">" | ">=") => (8, false, false),
            (TokenKind::Ident, "instanceof" | "in") => (8, false, false),
            (TokenKind::Punct, "==" | "!=" | "===" | "!==") => (7, false, false),
            (TokenKind::Punct, "&") => (6, false, false),
            (TokenKind::Punct, "^") => (5, false, false),
            (TokenKind::Punct, "|") => (4, false, false),
            (TokenKind::Punct, "&&") => (3, false, true),
            (TokenKind::Punct, "||" | "??") => (2, false, true),
            _ => return None,
        };
        Some((prec, right_assoc, logical, token.span))
    }

    pub(crate) fn parse_binary(&mut self, min_prec: u8) -> ExprInfo {
        let mut left = self.parse_unary();
        loop {
            if self.halted {
                break;
            }
            let Some((prec, right_assoc, logical, _op_span)) = self.binary_operator() else {
                break;
            };
            if prec < min_prec {
                break;
            }
            self.bump();
            self.flush_read(&mut left);
            let next_min = if right_assoc { prec } else { prec + 1 };
            let mut right = self.parse_binary(next_min);
            self.flush_read(&mut right);
            let span = Span::new(left.span.start, right.span.end);
            self.emit_expression(
                if logical {
                    ExpressionKind::Logical
                } else {
                    ExpressionKind::Binary
                },
                span,
            );
            left = ExprInfo::other(span);
        }
        left
    }

    pub(crate) fn parse_unary(&mut self) -> ExprInfo {
        if self.halted || self.at_eof() {
            return ExprInfo::other(self.peek(0).span);
        }
        if !self.enter_depth() {
            return ExprInfo::other(self.peek(0).span);
        }
        let result = self.parse_unary_inner();
        self.leave_depth();
        result
    }

    pub(crate) fn parse_unary_inner(&mut self) -> ExprInfo {
        if self.at_punct("<")
            && let Some(info) = self.try_parse_generic_arrow()
        {
            return info;
        }
        let token = self.peek(0);
        let text = self.token_text(token);
        if token.kind == TokenKind::Punct && matches!(text, "!" | "~" | "+" | "-")
            || token.kind == TokenKind::Ident
                && matches!(text, "typeof" | "void" | "delete" | "await" | "yield")
        {
            let op = self.bump();
            if text == "yield" {
                self.eat_punct("*");
            }
            let mut operand = self.parse_unary();
            self.flush_read(&mut operand);
            let span = Span::new(op.span.start, operand.span.end.max(op.span.end));
            self.emit_expression(
                if text == "await" {
                    ExpressionKind::Await
                } else {
                    ExpressionKind::Unary
                },
                span,
            );
            return ExprInfo::other(span);
        }
        if token.kind == TokenKind::Punct && matches!(text, "++" | "--") {
            let op = self.bump();
            let operand = self.parse_unary();
            let span = Span::new(op.span.start, operand.span.end.max(op.span.end));
            self.apply_update(operand, span);
            return ExprInfo::other(span);
        }
        if token.kind == TokenKind::Ident && text == "async" {
            if self.at_ident_at(1, "function") {
                let info = self.parse_function_expression(self.pos);
                return self.parse_postfix_from(info);
            }
            if self.generic_arrow_after_async() || self.looks_like_arrow_after_async() {
                let start_idx = self.pos;
                return self.parse_arrow_function(start_idx, true);
            }
        }
        if token.kind == TokenKind::Ident && (text == "function") {
            let info = self.parse_function_expression(self.pos);
            return self.parse_postfix_from(info);
        }
        if token.kind == TokenKind::Ident && text == "class" {
            let start_idx = self.pos;
            let _ = self.parse_class_decl(false, start_idx);
            let span = Span::new(token.span.start, self.previous_end().max(token.span.end));
            self.emit_expression(ExpressionKind::Class, span);
            return self.parse_postfix_from(ExprInfo::other(span));
        }
        if self.looks_like_arrow_here() {
            let start_idx = self.pos;
            return self.parse_arrow_function(start_idx, false);
        }
        self.parse_postfix()
    }

    pub(crate) fn looks_like_arrow_after_async(&self) -> bool {
        let next = self.peek(1);
        if next.kind == TokenKind::Ident {
            return self.at_punct_at(2, "=>");
        }
        if next.kind == TokenKind::Punct && self.token_text(next) == "(" {
            let save = self.pos;
            let probe = self.probe_arrow_after_paren(self.pos + 1);
            let _ = save;
            return probe;
        }
        false
    }

    pub(crate) fn looks_like_arrow_here(&self) -> bool {
        let token = self.peek(0);
        if token.kind == TokenKind::Ident {
            return self.at_punct_at(1, "=>");
        }
        if token.kind == TokenKind::Punct && self.token_text(token) == "(" {
            return self.probe_arrow_after_paren(self.pos);
        }
        false
    }

    pub(crate) fn probe_arrow_after_paren(&self, open_idx: usize) -> bool {
        let Some(close) = self.find_matching_index(open_idx, "(", ")") else {
            return false;
        };
        let mut idx = close + 1;
        if token_text_at(&self.tokens, self.source, idx) == ":" {
            idx = skip_type_tokens_deep(&self.tokens, self.source, idx + 1, 0);
        }
        token_text_at(&self.tokens, self.source, idx) == "=>"
    }

    pub(crate) fn parse_function_expression(&mut self, start_idx: usize) -> ExprInfo {
        let (decl_span, body_idx, close_idx) = self.scan_declaration_body(start_idx);
        self.pos = start_idx;
        self.eat_ident("async");
        let _ = self.eat_ident("function");
        self.eat_punct("*");
        let name = if self.peek(0).kind == TokenKind::Ident {
            Some(self.bump().span)
        } else {
            None
        };
        let function_id = self.begin_function(decl_span.start);
        self.emit_structure(STRUCT_FUNCTION, decl_span);
        self.emit_scope_enter(ScopeKind::Function, decl_span, Some(function_id));
        if let Some(name) = name {
            self.emit_binding(
                name,
                BindingKind::Function,
                decl_span,
                None,
                Some(function_id),
            );
        }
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
            self.parse_function_body(function_id, body, close_idx, decl_span.end);
        } else {
            if let Some(semi) = close_idx {
                self.skip_tokens_until_index(semi + 1);
            }
            self.finish_cfg(function_id, decl_span.end);
        }
        self.emit_scope_exit();
        self.emit_expression(ExpressionKind::Function, decl_span);
        ExprInfo::other(decl_span)
    }

    pub(crate) fn parse_arrow_function(&mut self, start_idx: usize, is_async: bool) -> ExprInfo {
        let start_pos = self.tokens.get(start_idx).map_or(0, |t| t.span.start);
        if is_async {
            self.pos = start_idx;
            self.eat_ident("async");
        }
        if self.at_punct("<")
            && let Some(after) = skip_type_args_tokens(&self.tokens, self.source, self.pos)
        {
            self.pos = after;
        }
        let arrow_start = self.peek(0).span.start;
        let arrow_line_probe = self.probe_arrow_body_span(self.pos);
        let scope_span = arrow_line_probe.unwrap_or(Span::new(start_pos, arrow_start));
        let function_id = self.begin_function(scope_span.start);
        self.emit_structure(STRUCT_FUNCTION, scope_span);
        self.emit_scope_enter(ScopeKind::Function, scope_span, Some(function_id));
        if self.peek(0).kind == TokenKind::Ident {
            let ctx = super::pattern::PatternContext {
                bind_kind: BindingKind::Param,
                external_var: false,
                stmt_span: self.peek(0).span,
                function_id: Some(function_id),
            };
            let _ = self.parse_binding_pattern(&ctx);
            if !self.at_punct("=>") {
                self.diag(DiagnosticKind::UnexpectedToken, self.peek(0).span);
            }
            self.eat_punct("=>");
        } else if self.at_punct("(") {
            self.parse_parameters(Some(function_id));
            if self.at_punct(":") {
                let after = skip_type_tokens_deep(&self.tokens, self.source, self.pos + 1, 0);
                if after > self.pos {
                    self.pos = after;
                }
            }
            if !self.at_punct("=>") {
                self.diag(DiagnosticKind::UnexpectedToken, self.peek(0).span);
            }
            self.eat_punct("=>");
        }
        if self.at_punct("{") {
            let body_idx = self.pos;
            let close_idx = self.find_matching_index(body_idx, "{", "}");
            let end_pos = close_idx.and_then(|idx| self.tokens.get(idx)).map_or_else(
                || u32::try_from(self.source.len()).unwrap_or(u32::MAX),
                |token| token.span.end,
            );
            if let Some(cfg) = self.cfg_mut() {
                // Scope span was provisional for block bodies; use body end
                // when updating CFG marks. ScopeFact span is emitted early by
                // design (streaming resolution), so it stays anchored at arrow
                // start..body opening; deterministic and valid.
                let _ = cfg;
            }
            self.parse_function_body(function_id, body_idx, close_idx, end_pos);
            self.emit_scope_exit();
            let span = Span::new(start_pos, end_pos.max(arrow_start));
            self.emit_expression(ExpressionKind::Arrow, span);
            ExprInfo::other(span)
        } else {
            let mut body = self.parse_expression();
            self.flush_read(&mut body);
            let end_pos = body.span.end;
            self.finish_cfg(function_id, end_pos);
            self.emit_scope_exit();
            let span = Span::new(start_pos, end_pos);
            self.emit_expression(ExpressionKind::Arrow, span);
            ExprInfo::other(span)
        }
    }

    pub(crate) fn probe_arrow_body_span(&self, from_idx: usize) -> Option<Span> {
        let start = self.tokens.get(from_idx)?.span.start;
        let mut idx = from_idx;
        let mut angle = 0i32;
        let mut paren = 0usize;
        let mut bracket = 0usize;
        let mut brace = 0usize;
        while idx < self.tokens.len() {
            let token = self.tokens[idx];
            if token.kind == TokenKind::Eof {
                return None;
            }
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
                    _ => {}
                }
                if text == "=>" && paren == 0 && bracket == 0 && brace == 0 && angle <= 0 {
                    let next = self.tokens.get(idx + 1)?;
                    if next.kind == TokenKind::Punct && self.token_text(*next) == "{" {
                        let close = self.find_matching_index(idx + 1, "{", "}")?;
                        let end = self.tokens.get(close)?.span.end;
                        return Some(Span::new(start, end));
                    }
                    return Some(Span::new(start, token.span.end));
                }
            }
            idx += 1;
        }
        None
    }

    pub(crate) fn apply_update(&mut self, mut operand: ExprInfo, span: Span) {
        if let Some(ident) = operand.pending_ident.take() {
            self.emit_reference(ident, AccessKind::Update);
            self.emit_operation(
                OperationKind::Update,
                ident,
                TargetKind::Identifier,
                ident,
                span,
            );
        } else {
            let root = operand
                .root_ident
                .unwrap_or_else(|| Span::new(operand.span.start, operand.span.start));
            self.flush_read(&mut operand);
            let target_kind = if operand.shape == ExprShape::Member {
                TargetKind::Member
            } else {
                TargetKind::Identifier
            };
            self.emit_operation(OperationKind::Update, operand.span, target_kind, root, span);
        }
        self.emit_expression(ExpressionKind::Update, span);
    }

    pub(crate) fn skip_type_arguments_before_call(&mut self) -> Option<Span> {
        if !self.at_punct("<") {
            return None;
        }
        if let Some(prev) = self.pos.checked_sub(1).and_then(|i| self.tokens.get(i))
            && prev.span.end != self.peek(0).span.start
        {
            return None;
        }
        let mut idx = self.pos;
        let mut depth = 0i32;
        let mut steps = 0usize;
        while idx < self.tokens.len() && steps < 512 {
            let token = self.tokens[idx];
            if token.kind == TokenKind::Eof {
                return None;
            }
            if token.kind == TokenKind::Punct {
                match self.token_text(token) {
                    "<" => depth += 1,
                    ">" => depth -= 1,
                    ">>" => depth -= 2,
                    ">>>" => depth -= 3,
                    _ => {}
                }
                if depth <= 0 {
                    if depth != 0 {
                        return None;
                    }
                    let next = self.tokens.get(idx + 1)?;
                    if next.kind == TokenKind::Eof {
                        return None;
                    }
                    let next_text = self.token_text(*next);
                    let valid_follow = (next.kind == TokenKind::Punct
                        && matches!(
                            next_text,
                            "(" | "."
                                | "["
                                | "?."
                                | ","
                                | ")"
                                | "]"
                                | "}"
                                | ";"
                                | ":"
                                | "?"
                                | "="
                                | "=>"
                                | "&&"
                                | "||"
                                | "??"
                        ))
                        || next.kind == TokenKind::Template;
                    if !valid_follow {
                        return None;
                    }
                    self.pos = idx + 1;
                    return Some(token.span);
                }
            }
            idx += 1;
            steps += 1;
        }
        None
    }

    pub(crate) fn parse_template_interpolations(&mut self, token: Token) {
        let interpolations = template_interpolations(self.source, token.span);
        if interpolations.is_empty() || self.outline_mode {
            return;
        }
        if !self.enter_depth() {
            return;
        }
        let saved_tokens = std::mem::take(&mut self.tokens);
        let saved_pos = self.pos;
        for span in interpolations {
            let start = span.start as usize;
            let end = (span.end as usize).min(self.source.len());
            if start >= end
                || !self.source.is_char_boundary(start)
                || !self.source.is_char_boundary(end)
            {
                continue;
            }
            let slice = &self.source[start..end];
            let mut lex = crate::frontends::js_ts::lex::tokenize_deep(slice);
            let shift = span.start;
            for t in &mut lex.tokens {
                t.span = Span::new(
                    t.span.start.saturating_add(shift),
                    t.span.end.saturating_add(shift),
                );
            }
            for d in lex.diagnostics {
                self.diag_shifted(d.kind, d.span, shift);
            }
            self.tokens = lex.tokens;
            self.pos = 0;
            if self.halted || self.at_eof() {
                continue;
            }
            let _ = self.parse_expression();
        }
        self.tokens = saved_tokens;
        self.pos = saved_pos;
        self.leave_depth();
    }

    pub(crate) fn diag_shifted(&mut self, kind: DiagnosticKind, span: Span, shift: u32) {
        self.diag(
            kind,
            Span::new(
                span.start.saturating_add(shift),
                span.end.saturating_add(shift),
            ),
        );
    }
}
