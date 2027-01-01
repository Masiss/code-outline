use super::*;

impl<'a> JsParser<'a> {
    pub(in crate::engine::frontends::javascript) fn parse_statement(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) {
        if budget.is_halted() {
            return;
        }
        if budget.is_halted() || self.cursor.at_eof() {
            return;
        }
        match self.cursor.peek_text(0).unwrap_or("") {
            "{" => self.parse_block(buffer, budget, 0),
            "const" if self.at_n(1, "enum") => self.parse_enum(buffer, budget, NodeFlags::NONE),
            "const" | "let" | "var" => {
                self.parse_variable_declaration(buffer, budget, 0, NodeFlags::NONE)
            }
            "function" => self.parse_function_declaration(buffer, budget, 0, NodeFlags::NONE),
            "async" if self.at_n(1, "function") => {
                self.parse_function_declaration(buffer, budget, 0, NodeFlags::NONE)
            }
            "class" | "abstract" => {
                self.parse_class_declaration(buffer, budget, 0, NodeFlags::NONE)
            }
            "interface" => self.parse_interface(buffer, budget, NodeFlags::NONE),
            "type" if self.is_type_alias_start() => {
                self.parse_type_alias(buffer, budget, NodeFlags::NONE)
            }
            "enum" => self.parse_enum(buffer, budget, NodeFlags::NONE),
            "namespace" | "module"
                if self.peek_ident_at(1)
                    || (self.typescript
                        && self.cursor.peek(1).is_some_and(|t| t.kind == TOK_STRING)) =>
            {
                self.parse_namespace(buffer, budget, NodeFlags::NONE)
            }
            "declare" if self.typescript => self.parse_declare(buffer, budget, NodeFlags::NONE),
            "export" if self.typescript => self.parse_export(buffer, budget, NodeFlags::NONE),
            "import" if self.typescript && !self.at_n(1, "(") && !self.at_n(1, ".") => {
                self.parse_import(buffer, budget, NodeFlags::NONE)
            }
            "@" => self.parse_decorated_top(buffer, budget),
            "if" => self.parse_if(buffer, budget, 0, NodeFlags::NONE),
            "for" => self.parse_for(buffer, budget, 0, NodeFlags::NONE),
            "while" => self.parse_while(buffer, budget, 0, NodeFlags::NONE),
            "do" => self.parse_do(buffer, budget, 0, NodeFlags::NONE),
            "switch" => self.parse_switch(buffer, budget, 0, NodeFlags::NONE),
            "try" => self.parse_try(buffer, budget, 0, NodeFlags::NONE),
            "return" => self.parse_return(buffer, budget, RETURN_STATEMENT, NodeFlags::NONE),
            "throw" => self.parse_return(buffer, budget, THROW_STATEMENT, NodeFlags::NONE),
            "break" | "continue" | "debugger" => self.parse_simple_keyword(buffer, budget),
            ";" => {
                self.open(buffer, budget, ERROR, 0, NodeFlags::NONE);
                self.consume(buffer, budget);
                self.close(buffer);
            }
            "}" | ")" | "]" => self.consume_error_node(buffer, budget),
            _ if self.peek_ident_at(0) && self.at_n(1, ":") => {
                self.parse_labeled_statement(buffer, budget, NodeFlags::NONE)
            }
            _ => self.parse_expression_statement(buffer, budget, NodeFlags::NONE),
        }
    }
    pub(in crate::engine::frontends::javascript) fn parse_expression_statement(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        flags: NodeFlags,
    ) {
        let suppressed = self.summary_trim_suppressed;
        if flags.contains(NodeFlags::TOP_ITEM) {
            self.summary_trim_suppressed = true;
        }
        self.open(buffer, budget, EXPRESSION_STATEMENT, 0, flags);
        let before = self.cursor.source_pos();
        let expr = self.build_expression(budget, 0);
        if let Some(node) = expr {
            crate::engine::frontends::common::reuse_built_node(buffer, node, FIELD_VALUE);
        }
        if self.at(";") {
            self.consume(buffer, budget);
        }
        if self.cursor.source_pos() == before {
            self.consume_error_node(buffer, budget);
        }
        self.close(buffer);
        self.summary_trim_suppressed = suppressed;
    }
    pub(in crate::engine::frontends::javascript) fn parse_return(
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
            && !self.at(";")
            && !self.at("}")
            && !self.line_break_before()
            && let Some(node) = self.build_expression(budget, 0)
        {
            crate::engine::frontends::common::reuse_built_node(buffer, node, FIELD_VALUE);
        }
        if self.at(";") {
            self.consume(buffer, budget);
        }
        self.close(buffer);
    }
    pub(in crate::engine::frontends::javascript) fn parse_condition_parens(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
    ) {
        self.open(
            buffer,
            budget,
            PARENTHESIZED_EXPRESSION,
            field,
            NodeFlags::NONE,
        );
        if self.at("(") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        if let Some(node) = self.build_expression(budget, 0) {
            crate::engine::frontends::common::reuse_built_node(buffer, node, FIELD_VALUE);
        }
        if self.at(")") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
        }
        self.close(buffer);
    }
    pub(in crate::engine::frontends::javascript) fn parse_if(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, IF_STATEMENT, field, flags);
        self.consume(buffer, budget);
        self.parse_condition_parens(buffer, budget, FIELD_CONDITION);
        if self.at(";") {
            self.consume(buffer, budget);
        } else {
            self.parse_body_statement(buffer, budget, FIELD_CONSEQUENT);
        }
        if self.at("else") && !budget.is_halted() {
            self.consume(buffer, budget);
            if self.at("if") {
                self.parse_if(buffer, budget, FIELD_ALTERNATIVE, NodeFlags::NONE);
            } else if self.at(";") {
                self.consume(buffer, budget);
            } else {
                self.parse_body_statement(buffer, budget, FIELD_ALTERNATIVE);
            }
        }
        self.close(buffer);
    }
    pub(in crate::engine::frontends::javascript) fn parse_body_statement(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
    ) {
        if budget.is_halted() {
            return;
        }
        if self.at("{") {
            self.parse_block(buffer, budget, field);
        } else if self.discard_nodes {
            let before = self.cursor.source_pos();
            self.parse_statement(buffer, budget);
            if self.cursor.source_pos() == before {
                self.consume_error_node(buffer, budget);
            }
        } else {
            // Wrap a single statement so the field attaches to its root.
            let before = self.cursor.source_pos();
            let mut sub = EventBuffer::new();
            let saved_depth = self.depth;
            let _ = saved_depth;
            let kind = match self.cursor.peek_text(0).unwrap_or("") {
                "if" => {
                    self.parse_if(&mut sub, budget, 0, NodeFlags::NONE);
                    true
                }
                "for" => {
                    self.parse_for(&mut sub, budget, 0, NodeFlags::NONE);
                    true
                }
                "while" => {
                    self.parse_while(&mut sub, budget, 0, NodeFlags::NONE);
                    true
                }
                "return" => {
                    self.parse_return(&mut sub, budget, RETURN_STATEMENT, NodeFlags::NONE);
                    true
                }
                "const" | "let" | "var" => {
                    self.parse_variable_declaration(&mut sub, budget, 0, NodeFlags::NONE);
                    true
                }
                _ => false,
            };
            if kind {
                if let Ok(node) = event_buffer_to_green(&sub) {
                    crate::engine::frontends::common::reuse_root_normalized_node(
                        buffer, &node, field,
                    );
                }
                for diag in sub.diagnostics() {
                    self.diagnostic(
                        buffer,
                        budget,
                        diag.kind,
                        diag.span,
                        self.cursor.source_pos(),
                    );
                }
            } else {
                // Inline expression/simple statement with a block-esque wrapper
                // carrying the field for direct children.
                self.open(buffer, budget, STATEMENT_BLOCK, field, NodeFlags::NONE);
                let before_inner = self.cursor.source_pos();
                self.parse_statement(buffer, budget);
                if self.cursor.source_pos() == before_inner {
                    self.consume_error_node(buffer, budget);
                }
                self.close(buffer);
            }
            if self.cursor.source_pos() == before {
                self.consume_error_node(buffer, budget);
            }
        }
    }
    pub(in crate::engine::frontends::javascript) fn parse_for(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, FOR_STATEMENT, field, flags);
        self.consume(buffer, budget);
        if self.at("await") {
            self.consume(buffer, budget);
        }
        if self.at("(") {
            self.parse_for_header(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        if self.at(";") {
            self.consume(buffer, budget);
        } else {
            self.parse_body_statement(buffer, budget, FIELD_BODY);
        }
        self.close(buffer);
    }

    fn parse_for_header(&mut self, buffer: &mut EventBuffer, budget: &mut ParseBudget) {
        self.open(buffer, budget, FOR_HEADER, 0, NodeFlags::NONE);
        self.consume(buffer, budget);
        if matches!(
            self.cursor.peek_text(0),
            Some("const" | "let" | "var" | "using")
        ) {
            self.parse_variable_declaration(buffer, budget, 0, NodeFlags::NONE);
        }

        let mut paren = 0i32;
        let mut bracket = 0i32;
        let mut brace = 0i32;
        while !budget.is_halted() && !self.cursor.at_eof() {
            let text = self.cursor.peek_text(0).unwrap_or("");
            if paren == 0 && bracket == 0 && brace == 0 && text == ")" {
                break;
            }
            match text {
                "(" => paren += 1,
                ")" => paren = (paren - 1).max(0),
                "[" => bracket += 1,
                "]" => bracket = (bracket - 1).max(0),
                "{" => brace += 1,
                "}" => brace = (brace - 1).max(0),
                _ => {}
            }
            if self.consume(buffer, budget).is_none() {
                break;
            }
        }
        if self.at(")") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
        }
        self.close(buffer);
    }

    pub(in crate::engine::frontends::javascript) fn parse_while(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, WHILE_STATEMENT, field, flags);
        self.consume(buffer, budget);
        self.parse_condition_parens(buffer, budget, FIELD_CONDITION);
        if self.at(";") {
            self.consume(buffer, budget);
        } else {
            self.parse_body_statement(buffer, budget, FIELD_BODY);
        }
        self.close(buffer);
    }
    pub(in crate::engine::frontends::javascript) fn parse_do(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, DO_STATEMENT, field, flags);
        self.consume(buffer, budget);
        if self.at(";") {
            self.consume(buffer, budget);
        } else {
            self.parse_body_statement(buffer, budget, FIELD_BODY);
        }
        if self.at("while") {
            self.consume(buffer, budget);
            self.parse_condition_parens(buffer, budget, FIELD_CONDITION);
        }
        if self.at(";") {
            self.consume(buffer, budget);
        }
        self.close(buffer);
    }
    pub(in crate::engine::frontends::javascript) fn parse_switch(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, SWITCH_STATEMENT, field, flags);
        self.consume(buffer, budget);
        self.parse_condition_parens(buffer, budget, FIELD_CONDITION);
        if self.at("{") {
            self.consume_balanced_raw(buffer, budget, "{", "}", STATEMENT_BLOCK, FIELD_BODY);
        }
        self.close(buffer);
    }
    pub(in crate::engine::frontends::javascript) fn parse_try(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, TRY_STATEMENT, field, flags);
        self.consume(buffer, budget);
        self.parse_block(buffer, budget, FIELD_BODY);
        if self.at("catch") {
            self.consume(buffer, budget);
            if self.at("(") {
                self.consume_balanced_raw(
                    buffer,
                    budget,
                    "(",
                    ")",
                    FORMAL_PARAMETERS,
                    FIELD_PARAMETERS,
                );
            }
            self.parse_block(buffer, budget, FIELD_HANDLER);
        }
        if self.at("finally") {
            self.consume(buffer, budget);
            self.parse_block(buffer, budget, FIELD_FINALIZER);
        }
        self.close(buffer);
    }
}
