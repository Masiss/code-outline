use super::*;

pub(super) struct PyParser<'a> {
    pub(super) cursor: TokenCursor<'a>,
    pub(super) depth: u32,
    pub(super) pending_diagnostics: Vec<CoreDiagnostic>,
    pub(super) pending_recovered: bool,
    pub(super) full_syntax: bool,
    pub(super) reuse: Option<&'a mut crate::engine::frontend::ReuseCandidates>,
}

impl<'a> PyParser<'a> {
    pub(super) fn try_reuse_statement(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> bool {
        crate::engine::frontends::common::try_reuse_statement(
            &mut self.cursor,
            self.reuse.as_deref_mut(),
            buffer,
            budget,
        )
    }

    pub(super) fn open(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        kind: NodeKindId,
        field: FieldId,
        flags: NodeFlags,
    ) {
        // Trivia is emitted lazily by the next token consume; a post-pass
        // hoists leading trivia out of semantic nodes. Flushing here would
        // move trivia that follows an already-built expression before that
        // expression when the container event is opened.
        buffer.start_node(kind, field, flags);
        self.depth = self.depth.saturating_add(1);
        let _ = budget.node();
    }
    pub(super) fn close(&mut self, buffer: &mut EventBuffer) {
        buffer.finish_node();
        self.depth = self.depth.saturating_sub(1);
    }
    pub(super) fn diagnostic(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        kind: DiagnosticKind,
        span: Span,
    ) {
        let _ = buffer;
        if !budget.recovery_attempt() {
            return;
        }
        if budget.diagnostic_slot() {
            self.pending_diagnostics
                .push(CoreDiagnostic::new(kind, span));
        }
        self.pending_recovered = true;
    }
    pub(super) fn recover_here(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        kind: DiagnosticKind,
    ) {
        let span = self.cursor.current_span();
        self.diagnostic(buffer, budget, kind, span);
    }
    pub(super) fn at(&self, text: &str) -> bool {
        self.cursor.at_text(text)
    }
    pub(super) fn at_n(&self, n: usize, text: &str) -> bool {
        self.cursor.at_text_n(n, text)
    }
    pub(super) fn line_break_before(&self) -> bool {
        self.cursor.line_break_before()
    }
    pub(super) fn at_kind(&self, kind: TokenKindId) -> bool {
        self.cursor.peek(0).is_some_and(|t| t.kind == kind)
    }
    pub(super) fn at_comp_for(&self) -> bool {
        self.at("for") || (self.at("async") && self.at_n(1, "for"))
    }
    pub(super) fn consume(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<LosslessToken> {
        self.cursor.consume(buffer, budget)
    }
    pub(super) fn consume_error_node(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) {
        self.open(buffer, budget, ERROR, 0, NodeFlags::ERROR);
        self.consume(buffer, budget);
        self.recover_here(buffer, budget, DiagnosticKind::UnexpectedToken);
        self.close(buffer);
    }
    pub(super) fn parenthesized_with_bindings(&self) -> bool {
        if !self.at("(") {
            return false;
        }
        let mut depth = 0usize;
        let mut n = 0usize;
        while let Some(token) = self.cursor.peek(n) {
            let text = self.cursor.token_text(token);
            match text {
                "(" => depth += 1,
                ")" => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return false;
                    }
                }
                "as" | "," if depth == 1 => return true,
                _ => {}
            }
            n += 1;
            if n > 1_000_000 {
                return false;
            }
        }
        false
    }
    pub(super) fn is_type_alias_statement(&self) -> bool {
        self.at("type")
            && self.cursor.peek(1).is_some_and(|t| t.kind == TOK_IDENT)
            && matches!(self.cursor.peek_text(2), Some("=" | "["))
    }
    pub(super) fn is_match_statement(&self) -> bool {
        if !self.at("match") {
            return false;
        }
        let mut depth = 0i32;
        let mut n = 1usize;
        while let Some(token) = self.cursor.peek(n) {
            let Some(text) = self.cursor.peek_text(n) else {
                return false;
            };
            if n > 1
                && depth == 0
                && token
                    .flags
                    .contains(crate::engine::schema::TokenFlags::LINE_BREAK_BEFORE)
            {
                return false;
            }
            match text {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => {
                    if depth == 0 {
                        return false;
                    }
                    depth -= 1;
                }
                ":" if depth == 0 => return true,
                "=" | "." if depth == 0 && n == 1 => return false,
                ";" if depth == 0 => return false,
                _ => {}
            }
            n += 1;
            if n > 256 {
                return false;
            }
        }
        false
    }
    pub(super) fn next_green_parts(
        &mut self,
        budget: &mut ParseBudget,
    ) -> Option<(PooledChildren, LosslessToken)> {
        let mut children = PooledChildren::new();
        let token = self.cursor.consume_green_children(&mut children, budget)?;
        Some((children, token))
    }

    pub(super) fn next_green_trivia(
        &mut self,
        budget: &mut ParseBudget,
    ) -> Option<(GreenTrivia, LosslessToken)> {
        let mut trivia = GreenTrivia::new();
        let token = self.cursor.consume_green_children(&mut trivia, budget)?;
        Some((trivia, token))
    }
    pub(super) fn token_child(token: LosslessToken) -> GreenChild {
        GreenChild::Token(GreenToken::new(token.kind, token.width(), token.flags))
    }
    pub(super) fn make_node<C: Into<Vec<GreenChild>>>(
        &mut self,
        budget: &mut ParseBudget,
        kind: NodeKindId,
        flags: NodeFlags,
        children: C,
    ) -> BuiltNode {
        let _ = budget.node();
        crate::engine::frontends::common::finish_direct_node_with_budget(
            kind, flags, children, budget,
        )
    }
}
