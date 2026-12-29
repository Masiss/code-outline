use super::*;

impl<'a> PyParser<'a> {
    pub(super) fn parse_condition_and_colon(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) {
        if let Some(condition) = self.build_tuple_expression(budget) {
            crate::engine::frontends::common::reuse_built_node(buffer, condition, FIELD_CONDITION);
        }
        if self.at(":") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
    }
    pub(super) fn parse_if(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
        first: bool,
    ) {
        self.open(buffer, budget, IF_STATEMENT, field, flags);
        self.consume(buffer, budget);
        let _ = first;
        self.parse_condition_and_colon(buffer, budget);
        self.parse_suite(buffer, budget, FIELD_BODY);
        if self.at("elif") && !budget.is_halted() {
            self.parse_if(buffer, budget, FIELD_ALTERNATIVE, NodeFlags::NONE, false);
        } else if self.at("else") && !budget.is_halted() {
            self.open(
                buffer,
                budget,
                ELSE_CLAUSE,
                FIELD_ALTERNATIVE,
                NodeFlags::NONE,
            );
            self.consume(buffer, budget);
            if self.at(":") {
                self.consume(buffer, budget);
            } else {
                self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
            }
            self.parse_suite(buffer, budget, FIELD_BODY);
            self.close(buffer);
        }
        self.close(buffer);
    }
    pub(super) fn parse_for(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, FOR_STATEMENT, field, flags);
        if self.at("async") {
            self.consume(buffer, budget);
        }
        self.consume(buffer, budget); // for
        if let Some(target) = self.build_tuple_expression_prec(budget, 4) {
            crate::engine::frontends::common::reuse_built_node(buffer, target, FIELD_TARGET);
        }
        if self.at("in") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        if let Some(iter) = self.build_tuple_expression(budget) {
            crate::engine::frontends::common::reuse_built_node(buffer, iter, FIELD_ITERABLE);
        }
        if self.at(":") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        self.parse_suite(buffer, budget, FIELD_BODY);
        if self.at("else") && !budget.is_halted() {
            self.open(
                buffer,
                budget,
                ELSE_CLAUSE,
                FIELD_ALTERNATIVE,
                NodeFlags::NONE,
            );
            self.consume(buffer, budget);
            if self.at(":") {
                self.consume(buffer, budget);
            }
            self.parse_suite(buffer, budget, FIELD_BODY);
            self.close(buffer);
        }
        self.close(buffer);
    }
    pub(super) fn parse_while(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, WHILE_STATEMENT, field, flags);
        self.consume(buffer, budget);
        self.parse_condition_and_colon(buffer, budget);
        self.parse_suite(buffer, budget, FIELD_BODY);
        if self.at("else") && !budget.is_halted() {
            self.open(
                buffer,
                budget,
                ELSE_CLAUSE,
                FIELD_ALTERNATIVE,
                NodeFlags::NONE,
            );
            self.consume(buffer, budget);
            if self.at(":") {
                self.consume(buffer, budget);
            }
            self.parse_suite(buffer, budget, FIELD_BODY);
            self.close(buffer);
        }
        self.close(buffer);
    }
    pub(super) fn parse_with(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, WITH_STATEMENT, field, flags);
        if self.at("async") {
            self.consume(buffer, budget);
        }
        self.consume(buffer, budget);
        while !budget.is_halted() && !self.cursor.at_eof() && !self.at(":") {
            if self.at("as") {
                self.consume(buffer, budget);
                if let Some(alias) = self.build_expression(budget, 4) {
                    crate::engine::frontends::common::reuse_built_node(buffer, alias, FIELD_ALIAS);
                }
            } else {
                if self.at("(") && self.parenthesized_with_bindings() {
                    self.consume_balanced_raw(
                        buffer,
                        budget,
                        "(",
                        ")",
                        PARENTHESIZED_EXPRESSION,
                        FIELD_VALUE,
                    );
                } else if let Some(expr) = self.build_expression(budget, 0) {
                    crate::engine::frontends::common::reuse_built_node(buffer, expr, FIELD_VALUE);
                } else {
                    self.consume_error_node(buffer, budget);
                }
                if self.at("as") {
                    self.consume(buffer, budget);
                    if let Some(alias) = self.build_expression(budget, 4) {
                        crate::engine::frontends::common::reuse_built_node(
                            buffer,
                            alias,
                            FIELD_ALIAS,
                        );
                    }
                }
            }
            if self.at(",") {
                self.consume(buffer, budget);
                continue;
            }
            break;
        }
        if self.at(":") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        self.parse_suite(buffer, budget, FIELD_BODY);
        self.close(buffer);
    }
    pub(super) fn parse_try(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, TRY_STATEMENT, field, flags);
        self.consume(buffer, budget);
        if self.at(":") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        self.parse_suite(buffer, budget, FIELD_BODY);
        while (self.at("except") || self.at("except*")) && !budget.is_halted() {
            self.open(
                buffer,
                budget,
                EXCEPT_CLAUSE,
                FIELD_ALTERNATIVE,
                NodeFlags::NONE,
            );
            self.consume(buffer, budget);
            if !self.at(":")
                && let Some(expr) = self.build_tuple_expression(budget)
            {
                crate::engine::frontends::common::reuse_built_node(buffer, expr, FIELD_CONDITION);
            }
            if self.at("as") {
                self.consume(buffer, budget);
                if self.cursor.peek(0).is_some_and(|t| t.kind == TOK_IDENT) {
                    self.open(buffer, budget, IDENTIFIER, FIELD_ALIAS, NodeFlags::NONE);
                    self.consume(buffer, budget);
                    self.close(buffer);
                }
            }
            if self.at(":") {
                self.consume(buffer, budget);
            }
            self.parse_suite(buffer, budget, FIELD_BODY);
            self.close(buffer);
        }
        if self.at("else") && !budget.is_halted() {
            self.open(
                buffer,
                budget,
                ELSE_CLAUSE,
                FIELD_ALTERNATIVE,
                NodeFlags::NONE,
            );
            self.consume(buffer, budget);
            if self.at(":") {
                self.consume(buffer, budget);
            }
            self.parse_suite(buffer, budget, FIELD_BODY);
            self.close(buffer);
        }
        if self.at("finally") && !budget.is_halted() {
            self.open(
                buffer,
                budget,
                FINALLY_CLAUSE,
                FIELD_ALTERNATIVE,
                NodeFlags::NONE,
            );
            self.consume(buffer, budget);
            if self.at(":") {
                self.consume(buffer, budget);
            }
            self.parse_suite(buffer, budget, FIELD_BODY);
            self.close(buffer);
        }
        self.close(buffer);
    }
    pub(super) fn parse_match(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, MATCH_STATEMENT, field, flags);
        self.consume(buffer, budget);
        self.parse_condition_and_colon(buffer, budget);
        // Reuse suite-like block but parse case clauses.
        self.open(buffer, budget, BLOCK, FIELD_BODY, NodeFlags::NONE);
        if self.at_kind(TOK_INDENT) {
            self.consume(buffer, budget);
            while !budget.is_halted() && !self.cursor.at_eof() && !self.at_kind(TOK_DEDENT) {
                if self.at("case") {
                    self.open(buffer, budget, CASE_CLAUSE, 0, NodeFlags::NONE);
                    self.consume(buffer, budget);
                    let mut pattern_depth = 0i32;
                    while !budget.is_halted()
                        && !self.cursor.at_eof()
                        && !(self.at(":") && pattern_depth == 0)
                    {
                        if self.at("(") || self.at("[") || self.at("{") {
                            pattern_depth += 1;
                        } else if self.at(")") || self.at("]") || self.at("}") {
                            pattern_depth = (pattern_depth - 1).max(0);
                        }
                        self.consume(buffer, budget);
                    }
                    if self.at(":") {
                        self.consume(buffer, budget);
                    }
                    self.parse_suite(buffer, budget, FIELD_BODY);
                    self.close(buffer);
                } else {
                    let before = self.cursor.source_pos();
                    self.parse_statement(buffer, budget, NodeFlags::NONE);
                    if self.cursor.source_pos() == before {
                        self.consume_error_node(buffer, budget);
                    }
                }
            }
            if self.at_kind(TOK_DEDENT) {
                self.consume(buffer, budget);
            }
        }
        self.close(buffer);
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
        if budget.is_halted() || self.cursor.at_eof() || self.line_break_before() || self.at(";") {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        while !budget.is_halted()
            && !self.cursor.at_eof()
            && !self.line_break_before()
            && !self.at(";")
        {
            if self.at("(") {
                self.consume_balanced_raw(buffer, budget, "(", ")", PARAMETERS, FIELD_SOURCE);
            } else {
                self.consume(buffer, budget);
            }
        }
        if self.at(";") && !self.line_break_before() {
            self.consume(buffer, budget);
        }
        self.close(buffer);
    }
    pub(super) fn parse_import_from(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, IMPORT_FROM_STATEMENT, 0, flags);
        self.consume(buffer, budget);
        while self.at(".") || self.at("...") {
            self.consume(buffer, budget);
        }
        if self.cursor.peek(0).is_some_and(|t| t.kind == TOK_IDENT) {
            self.open(buffer, budget, IDENTIFIER, FIELD_SOURCE, NodeFlags::NONE);
            self.consume(buffer, budget);
            self.close(buffer);
            while self.at(".") {
                self.consume(buffer, budget);
                if self.cursor.peek(0).is_some_and(|t| t.kind == TOK_IDENT) {
                    self.consume(buffer, budget);
                }
            }
        }
        if self.at("import") {
            self.consume(buffer, budget);
            if self.at("(") {
                self.consume_balanced_raw(buffer, budget, "(", ")", PARAMETERS, 0);
            } else {
                while !budget.is_halted()
                    && !self.cursor.at_eof()
                    && !self.line_break_before()
                    && !self.at(";")
                {
                    self.consume(buffer, budget);
                }
            }
        } else if !budget.is_halted() {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        if self.at(";") && !self.line_break_before() {
            self.consume(buffer, budget);
        }
        self.close(buffer);
    }
    pub(super) fn parse_keyword_expr(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        kind: NodeKindId,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, kind, 0, flags);
        self.consume(buffer, budget);
        if !budget.is_halted()
            && !self.cursor.at_eof()
            && !self.line_break_before()
            && !self.at(";")
            && !self.at_kind(TOK_DEDENT)
            && let Some(expr) = self.build_tuple_expression(budget)
        {
            crate::engine::frontends::common::reuse_built_node(buffer, expr, FIELD_VALUE);
        }
        if kind == RAISE_STATEMENT && self.at("from") {
            self.consume(buffer, budget);
            if !budget.is_halted()
                && !self.cursor.at_eof()
                && !self.line_break_before()
                && let Some(expr) = self.build_tuple_expression(budget)
            {
                crate::engine::frontends::common::reuse_built_node(buffer, expr, FIELD_VALUE);
            }
        }
        if self.at(";") && !self.line_break_before() {
            self.consume(buffer, budget);
        }
        self.close(buffer);
    }
    pub(super) fn parse_simple_keyword(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, SIMPLE_STATEMENT, 0, flags);
        if !budget.is_halted() && !self.cursor.at_eof() {
            self.consume(buffer, budget);
        }
        while !budget.is_halted()
            && !self.cursor.at_eof()
            && !self.line_break_before()
            && !self.at(";")
            && !self.at_kind(TOK_DEDENT)
        {
            if self.at("(") || self.at("[") || self.at("{") {
                let open = self.cursor.peek_text(0).unwrap_or("(");
                let close = match open {
                    "(" => ")",
                    "[" => "]",
                    _ => "}",
                };
                self.consume_balanced_raw(buffer, budget, open, close, PARENTHESIZED_EXPRESSION, 0);
            } else {
                self.consume(buffer, budget);
            }
        }
        if self.at(";") && !self.line_break_before() {
            self.consume(buffer, budget);
        }
        self.close(buffer);
    }
    pub(super) fn parse_simple_statement(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, EXPRESSION_STATEMENT, 0, flags);
        if self.at_kind(TOK_IDENT) && self.cursor.peek_text(1) == Some(":=") {
            self.recover_here(buffer, budget, DiagnosticKind::UnexpectedToken);
            while !budget.is_halted()
                && !self.cursor.at_eof()
                && !self.line_break_before()
                && !self.at(";")
            {
                if self.consume(buffer, budget).is_none() {
                    break;
                }
            }
            if self.at(";") && !self.line_break_before() {
                self.consume(buffer, budget);
            }
            self.close(buffer);
            return;
        }
        let Some(left) = self.build_tuple_expression(budget) else {
            self.recover_here(buffer, budget, DiagnosticKind::UnexpectedToken);
            self.close(buffer);
            return;
        };
        let op_text = self.cursor.peek_text(0).unwrap_or("");
        let augmented = matches!(
            op_text,
            "+=" | "-="
                | "*="
                | "/="
                | "//="
                | "%="
                | "**="
                | "&="
                | "|="
                | "^="
                | ">>="
                | "<<="
                | "@="
        );
        let annotated = op_text == ":";
        if op_text == "=" || augmented || annotated {
            let kind = if augmented {
                AUGMENTED_ASSIGNMENT
            } else {
                ASSIGNMENT
            };
            self.open(buffer, budget, kind, 0, NodeFlags::NONE);
            crate::engine::frontends::common::reuse_built_node(buffer, left, FIELD_TARGET);
            if annotated {
                self.open(buffer, budget, TYPE_ANNOTATION, FIELD_TYPE, NodeFlags::NONE);
                self.consume(buffer, budget);
                let mut type_depth = 0i32;
                while !budget.is_halted() && !self.cursor.at_eof() {
                    if type_depth == 0 && (self.at("=") || self.line_break_before() || self.at(";"))
                    {
                        break;
                    }
                    if self.at("(") || self.at("[") || self.at("{") {
                        type_depth += 1;
                    } else if self.at(")") || self.at("]") || self.at("}") {
                        type_depth = (type_depth - 1).max(0);
                    }
                    self.consume(buffer, budget);
                }
                self.close(buffer);
            } else {
                self.consume(buffer, budget);
            }
            let has_initializer = !annotated || self.at("=");
            if annotated && self.at("=") {
                self.consume(buffer, budget);
            }
            if has_initializer {
                if let Some(right) = self.build_tuple_expression(budget) {
                    crate::engine::frontends::common::reuse_built_node(buffer, right, FIELD_VALUE);
                }
                while self.at("=") && !budget.is_halted() {
                    self.consume(buffer, budget);
                    if let Some(next) = self.build_tuple_expression(budget) {
                        crate::engine::frontends::common::reuse_built_node(
                            buffer,
                            next,
                            FIELD_VALUE,
                        );
                    }
                }
            }
            self.close(buffer);
        } else {
            crate::engine::frontends::common::reuse_built_node(buffer, left, FIELD_VALUE);
        }
        if self.at(";") && !self.line_break_before() {
            self.consume(buffer, budget);
        }
        self.close(buffer);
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
}
