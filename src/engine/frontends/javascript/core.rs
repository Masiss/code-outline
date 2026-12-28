use super::*;

pub(super) struct JsParser<'a> {
    pub(super) cursor: TokenCursor<'a>,
    pub(super) depth: u32,
    pub(super) pending_diagnostics: Vec<CoreDiagnostic>,
    pub(super) pending_recovered: bool,
    pub(super) full_syntax: bool,
    pub(super) summary: bool,
    pub(super) summary_trim_suppressed: bool,
    pub(super) discard_nodes: bool,
    pub(super) typescript: bool,
    pub(super) reuse: Option<&'a mut crate::engine::frontend::ReuseCandidates>,
}

impl<'a> JsParser<'a> {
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
    pub(super) fn consume_opaque_group(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        open: &str,
        close: &str,
    ) {
        if self.at(open) {
            self.consume(buffer, budget);
        }
        let mut depth = 1i32;
        while !budget.is_halted() && !self.cursor.at_eof() && depth > 0 {
            if self.at(open) {
                depth += 1;
            } else if self.at(close) {
                depth -= 1;
            }
            if self.consume(buffer, budget).is_none() {
                break;
            }
        }
        if depth > 0 {
            self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
        }
    }
    pub(super) fn diagnostic(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        kind: DiagnosticKind,
        span: Span,
        position: usize,
    ) {
        let _ = (buffer, position);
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
        self.diagnostic(buffer, budget, kind, span, self.cursor.source_pos());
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
    pub(super) fn consume(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<LosslessToken> {
        self.cursor
            .consume_clearing_opaque_kind(buffer, budget, TOK_TEMPLATE)
    }
    pub(super) fn peek_ident_at(&self, n: usize) -> bool {
        self.cursor
            .peek(n)
            .is_some_and(|token| token.kind == TOK_IDENT)
    }
    pub(super) fn peek_is_keyword(&self, text: &str) -> bool {
        self.at(text)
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
    pub(super) fn next_green_parts(
        &mut self,
        budget: &mut ParseBudget,
    ) -> Option<(PooledChildren, LosslessToken)> {
        if self.discard_nodes {
            let token = self.cursor.consume_discard(budget)?;
            return Some((PooledChildren::new(), token));
        }
        let mut children = PooledChildren::new();
        let token = self.cursor.consume_green_children(&mut children, budget)?;
        Some((children, token))
    }

    pub(super) fn next_green_trivia(
        &mut self,
        budget: &mut ParseBudget,
    ) -> Option<(GreenTrivia, LosslessToken)> {
        if self.discard_nodes {
            let token = self.cursor.consume_discard(budget)?;
            return Some((GreenTrivia::new(), token));
        }
        let mut trivia = GreenTrivia::new();
        let token = self.cursor.consume_green_children(&mut trivia, budget)?;
        Some((trivia, token))
    }
    pub(super) fn make_node<C: Into<Vec<GreenChild>>>(
        &mut self,
        budget: &mut ParseBudget,
        kind: NodeKindId,
        flags: NodeFlags,
        children: C,
    ) -> BuiltNode {
        let _ = budget.node();
        if self.discard_nodes {
            return BuiltNode::discard(kind);
        }
        let trim = self.summary
            && !self.typescript
            && !self.summary_trim_suppressed
            && !matches!(
                kind,
                super::ARROW_FUNCTION
                    | super::FUNCTION_EXPRESSION
                    | super::CLASS_EXPRESSION
                    | super::OBJECT_PATTERN
                    | super::ARRAY_PATTERN
                    | super::SPREAD_ELEMENT
            );
        if trim {
            crate::engine::frontends::common::finish_direct_node_summary_with_budget(
                kind, flags, children, budget,
            )
        } else {
            crate::engine::frontends::common::finish_direct_node_with_budget(
                kind, flags, children, budget,
            )
        }
    }
    pub(super) fn direct_node<C: Into<Vec<GreenChild>>>(
        &self,
        kind: NodeKindId,
        flags: NodeFlags,
        children: C,
    ) -> BuiltNode {
        if self.discard_nodes {
            BuiltNode::discard(kind)
        } else {
            crate::engine::frontends::common::finish_direct_node(kind, flags, children)
        }
    }

    pub(super) fn direct_node_with_budget<C: Into<Vec<GreenChild>>>(
        &self,
        kind: NodeKindId,
        flags: NodeFlags,
        children: C,
        budget: &mut ParseBudget,
    ) -> BuiltNode {
        if self.discard_nodes {
            BuiltNode::discard(kind)
        } else {
            crate::engine::frontends::common::finish_direct_node_with_budget(
                kind, flags, children, budget,
            )
        }
    }

    pub(super) fn token_child(token: LosslessToken) -> GreenChild {
        let mut flags = token.flags;
        if token.kind == TOK_TEMPLATE {
            flags = TokenFlags(flags.0 & !TokenFlags::OPAQUE.0);
        }
        GreenChild::Token(GreenToken::new(token.kind, token.width(), flags))
    }
    pub(super) fn missing_node(
        &mut self,
        budget: &mut ParseBudget,
        buffer: &mut EventBuffer,
        kind: NodeKindId,
    ) -> BuiltNode {
        self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        let _ = budget.step();
        let child = GreenChild::Token(GreenToken::new(
            TOK_IDENT,
            0,
            TokenFlags::MISSING | TokenFlags::SYNTHETIC,
        ));
        self.make_node(budget, kind, NodeFlags::RECOVERED, vec![child])
    }
    pub(super) fn consume_green_into(
        &mut self,
        children: &mut Vec<GreenChild>,
        budget: &mut ParseBudget,
    ) -> Option<LosslessToken> {
        let (trivia, token) = self.next_green_trivia(budget)?;
        trivia.append_to(children);
        children.push(Self::token_child(token));
        Some(token)
    }
    pub(super) fn parse_error_top(&mut self, buffer: &mut EventBuffer, budget: &mut ParseBudget) {
        self.open(
            buffer,
            budget,
            ERROR,
            0,
            NodeFlags::TOP_ITEM | NodeFlags::ERROR,
        );
        let start_pos = self.cursor.source_pos();
        self.consume(buffer, budget);
        while !budget.is_halted()
            && !self.cursor.at_eof()
            && self.cursor.source_pos() == start_pos + 1
            && !self.line_break_before()
            && !self.at("}")
            && !self.at(";")
        {
            self.consume(buffer, budget);
            if self.cursor.source_pos() > start_pos + 8 {
                break;
            }
        }
        self.recover_here(buffer, budget, DiagnosticKind::UnexpectedToken);
        self.close(buffer);
    }
    pub(super) fn parse_import(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, IMPORT_STATEMENT, 0, flags);
        self.consume(buffer, budget);
        self.consume_until_statement_end(buffer, budget);
        self.close(buffer);
    }
    pub(super) fn consume_until_statement_end(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) {
        let mut paren = 0i32;
        let mut brace = 0i32;
        let mut bracket = 0i32;
        let mut consumed = 0usize;
        while !budget.is_halted() && !self.cursor.at_eof() {
            if self.at(";") && paren == 0 && brace == 0 && bracket == 0 {
                self.consume(buffer, budget);
                break;
            }
            if consumed > 0 && self.line_break_before() && paren == 0 && brace == 0 && bracket == 0
            {
                break;
            }
            if self.at("(") {
                paren += 1;
            } else if self.at(")") {
                paren -= 1;
            } else if self.at("{") {
                brace += 1;
            } else if self.at("}") {
                if brace == 0 {
                    break;
                }
                brace -= 1;
            } else if self.at("[") {
                bracket += 1;
            } else if self.at("]") {
                if bracket == 0 {
                    break;
                }
                bracket -= 1;
            }
            if self.consume(buffer, budget).is_some() {
                consumed += 1;
            } else {
                break;
            }
        }
        if paren > 0 || brace > 0 || bracket > 0 {
            self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
        }
    }
    pub(super) fn parse_decorator(&mut self, buffer: &mut EventBuffer, budget: &mut ParseBudget) {
        self.open(buffer, budget, DECORATOR, FIELD_DECORATOR, NodeFlags::NONE);
        self.consume(buffer, budget);
        let mut consumed = 0usize;
        while !budget.is_halted()
            && !self.cursor.at_eof()
            && !self.line_break_before()
            && !self.at("@")
            && !self.at("class")
            && !self.at("function")
            && !(consumed > 0
                && matches!(
                    self.cursor.peek_text(0),
                    Some(
                        "get"
                            | "set"
                            | "public"
                            | "private"
                            | "protected"
                            | "static"
                            | "readonly"
                            | "abstract"
                            | "async"
                            | "override"
                    )
                ))
        {
            if self.at("(") {
                self.consume_balanced_raw(buffer, budget, "(", ")", PARENTHESIZED_EXPRESSION, 0);
                break;
            }
            if self.consume(buffer, budget).is_some() {
                consumed += 1;
            } else {
                break;
            }
        }
        self.close(buffer);
    }
    pub(super) fn parse_interface(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, INTERFACE_DECLARATION, 0, flags);
        self.consume(buffer, budget);
        if self.peek_ident_at(0) {
            self.parse_identifier_node(buffer, budget, FIELD_NAME);
        }
        if self.at("<") {
            self.consume_type_angle_group(buffer, budget);
        }
        if self.at("extends") {
            self.consume(buffer, budget);
            while !budget.is_halted() && !self.cursor.at_eof() && !self.at("{") {
                self.consume(buffer, budget);
            }
        }
        if self.at("{") {
            self.consume_balanced_raw(buffer, budget, "{", "}", CLASS_BODY, FIELD_BODY);
        }
        self.close(buffer);
    }
    pub(super) fn parse_type_alias(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, TYPE_ALIAS_DECLARATION, 0, flags);
        self.consume(buffer, budget);
        if self.peek_ident_at(0) {
            self.parse_identifier_node(buffer, budget, FIELD_NAME);
        }
        if self.at("<") {
            self.consume_type_angle_group(buffer, budget);
        }
        if self.at("=") {
            self.consume(buffer, budget);
            self.consume_type_until_boundary(buffer, budget);
        }
        if self.at(";") {
            self.consume(buffer, budget);
        }
        self.close(buffer);
    }
    pub(super) fn is_type_alias_start(&self) -> bool {
        self.at("type") && self.peek_ident_at(1) && (self.at_n(2, "=") || self.at_n(2, "<"))
    }
    pub(super) fn parse_enum(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, ENUM_DECLARATION, 0, flags);
        self.consume(buffer, budget);
        if self.peek_ident_at(0) {
            self.parse_identifier_node(buffer, budget, FIELD_NAME);
        }
        if self.at("{") {
            self.consume_balanced_raw(buffer, budget, "{", "}", CLASS_BODY, FIELD_BODY);
        }
        self.close(buffer);
    }
    pub(super) fn parse_identifier_node(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
    ) {
        self.open(buffer, budget, IDENTIFIER, field, NodeFlags::NONE);
        self.consume(buffer, budget);
        self.close(buffer);
    }
    pub(super) fn parse_simple_keyword(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) {
        self.open(buffer, budget, EXPRESSION_STATEMENT, 0, NodeFlags::NONE);
        self.consume(buffer, budget);
        if !self.line_break_before() && self.peek_ident_at(0) {
            self.consume(buffer, budget);
        }
        if self.at(";") {
            self.consume(buffer, budget);
        }
        self.close(buffer);
    }
    pub(super) fn type_arguments_before_call(&self) -> bool {
        if !self.at("<") {
            return false;
        }
        let mut depth = 0i32;
        let mut index = 0usize;
        while let Some(text) = self.cursor.peek_text(index) {
            match text {
                "<" => depth += 1,
                ">" => depth -= 1,
                ">>" => depth -= 2,
                ">>>" => depth -= 3,
                ";" | "{" | "}" | "=>" if depth == 0 => return false,
                _ => {}
            }
            if depth <= 0 {
                return depth == 0 && self.cursor.peek_text(index + 1) == Some("(");
            }
            index += 1;
            if index > 256 {
                return false;
            }
        }
        false
    }
    pub(super) fn consume_balanced_raw(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        open: &str,
        close: &str,
        kind: NodeKindId,
        field: FieldId,
    ) {
        self.open(buffer, budget, kind, field, NodeFlags::NONE);
        if self.at(open) {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        let mut depth = 1i32;
        while !budget.is_halted() && !self.cursor.at_eof() && depth > 0 {
            if self.at(open) {
                depth += 1;
            } else if self.at(close) {
                depth -= 1;
            }
            if self.consume(buffer, budget).is_none() {
                break;
            }
        }
        if depth > 0 {
            self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
        }
        self.close(buffer);
    }
    pub(super) fn build_raw_block_node(
        &mut self,
        budget: &mut ParseBudget,
        field: FieldId,
    ) -> Option<BuiltNode> {
        self.build_raw_balanced_node(budget, "{", "}", STATEMENT_BLOCK, field)
    }
    pub(super) fn build_raw_balanced_node(
        &mut self,
        budget: &mut ParseBudget,
        open: &str,
        close: &str,
        kind: NodeKindId,
        _field: FieldId,
    ) -> Option<BuiltNode> {
        if !self.at(open) {
            return None;
        }
        let angle_delta = |text: Option<&str>| -> i32 {
            if open == "<" {
                match text {
                    Some("<") => 1,
                    Some(">") => -1,
                    Some(">>") => -2,
                    Some(">>>") => -3,
                    _ => 0,
                }
            } else if text == Some(open) {
                1
            } else if text == Some(close) {
                -1
            } else {
                0
            }
        };
        if self.discard_nodes {
            let mut depth = 0i32;
            loop {
                if budget.is_halted() || self.cursor.at_eof() {
                    break;
                }
                depth += angle_delta(self.cursor.peek_text(0));
                if self.next_green_parts(budget).is_none() {
                    break;
                }
                if depth <= 0 {
                    break;
                }
            }
            if depth > 0 {
                let mut scratch = EventBuffer::new();
                self.recover_here(&mut scratch, budget, DiagnosticKind::UnclosedDelimiter);
            }
            return Some(self.make_node(budget, kind, NodeFlags::NONE, Vec::new()));
        }
        let mut children = Vec::new();
        let mut depth = 0i32;
        loop {
            if budget.is_halted() || self.cursor.at_eof() {
                break;
            }
            depth += angle_delta(self.cursor.peek_text(0));
            let Some((trivia, tok)) = self.next_green_trivia(budget) else {
                break;
            };
            trivia.append_to(&mut children);
            children.push(Self::token_child(tok));
            if depth <= 0 {
                break;
            }
        }
        if depth > 0 {
            let mut scratch = EventBuffer::new();
            self.recover_here(&mut scratch, budget, DiagnosticKind::UnclosedDelimiter);
        }
        Some(self.make_node(budget, kind, NodeFlags::NONE, children))
    }
}
