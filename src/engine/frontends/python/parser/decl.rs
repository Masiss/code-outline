use super::*;

impl<'a> PyParser<'a> {
    pub(super) fn parse_top_level(&mut self, buffer: &mut EventBuffer, budget: &mut ParseBudget) {
        if budget.is_halted() || self.cursor.at_eof() {
            return;
        }
        if self.at_kind(TOK_INDENT) || self.at_kind(TOK_DEDENT) {
            self.open(
                buffer,
                budget,
                ERROR,
                0,
                NodeFlags::TOP_ITEM | NodeFlags::ERROR,
            );
            self.consume(buffer, budget);
            self.recover_here(buffer, budget, DiagnosticKind::UnexpectedToken);
            self.close(buffer);
            return;
        }
        self.parse_statement(buffer, budget, NodeFlags::TOP_ITEM);
    }
    pub(super) fn parse_statement(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        flags: NodeFlags,
    ) {
        if budget.is_halted() {
            return;
        }
        if budget.is_halted() || self.cursor.at_eof() {
            return;
        }
        if self.at_kind(TOK_DEDENT) || self.at_kind(TOK_INDENT) {
            return;
        }
        match self.cursor.peek_text(0).unwrap_or("") {
            "@" => self.parse_decorated(buffer, budget, flags),
            "def" => self.parse_function(buffer, budget, 0, flags),
            "async" if self.at_n(1, "def") => self.parse_function(buffer, budget, 0, flags),
            "class" => self.parse_class(buffer, budget, 0, flags),
            "if" => self.parse_if(buffer, budget, 0, flags, true),
            "for" => self.parse_for(buffer, budget, 0, flags),
            "async" if self.at_n(1, "for") => self.parse_for(buffer, budget, 0, flags),
            "while" => self.parse_while(buffer, budget, 0, flags),
            "with" => self.parse_with(buffer, budget, 0, flags),
            "async" if self.at_n(1, "with") => self.parse_with(buffer, budget, 0, flags),
            "try" => self.parse_try(buffer, budget, 0, flags),
            "match" if self.is_match_statement() => self.parse_match(buffer, budget, 0, flags),
            "type" if self.is_type_alias_statement() => {
                self.parse_simple_keyword(buffer, budget, flags)
            }
            "import" => self.parse_import(buffer, budget, flags),
            "from" => self.parse_import_from(buffer, budget, flags),
            "return" => self.parse_keyword_expr(buffer, budget, RETURN_STATEMENT, flags),
            "raise" => self.parse_keyword_expr(buffer, budget, RAISE_STATEMENT, flags),
            "pass" | "break" | "continue" | "del" | "global" | "nonlocal" | "assert" => {
                self.parse_simple_keyword(buffer, budget, flags)
            }
            ";" => {
                self.open(buffer, budget, EXPRESSION_STATEMENT, 0, flags);
                self.consume(buffer, budget);
                self.close(buffer);
            }
            _ => self.parse_simple_statement(buffer, budget, flags),
        }
    }
    pub(super) fn parse_decorated(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, DECORATED_DEFINITION, 0, flags);
        while self.at("@") && !budget.is_halted() {
            self.open(buffer, budget, DECORATOR, FIELD_DECORATOR, NodeFlags::NONE);
            self.consume(buffer, budget);
            if let Some(expr) = self.build_expression(budget, 0) {
                crate::engine::frontends::common::reuse_built_node(buffer, expr, FIELD_VALUE);
            }
            self.close(buffer);
        }
        if self.at("def") || (self.at("async") && self.at_n(1, "def")) {
            self.parse_function(buffer, budget, 0, NodeFlags::NONE);
        } else if self.at("class") {
            self.parse_class(buffer, budget, 0, NodeFlags::NONE);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        self.close(buffer);
    }
    pub(super) fn parse_function(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, FUNCTION_DEFINITION, field, flags);
        if self.at("async") {
            self.consume(buffer, budget);
        }
        if self.at("def") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        if self
            .cursor
            .peek(0)
            .is_some_and(|t| t.kind == TOK_IDENT || t.kind == TOK_KEYWORD)
        {
            self.open(buffer, budget, IDENTIFIER, FIELD_NAME, NodeFlags::NONE);
            self.consume(buffer, budget);
            self.close(buffer);
        } else {
            self.open(buffer, budget, IDENTIFIER, FIELD_NAME, NodeFlags::NONE);
            self.cursor
                .emit_missing(buffer, budget, TOK_IDENT, TokenFlags::MISSING);
            self.close(buffer);
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        if self.at("[") {
            self.consume_balanced_raw(buffer, budget, "[", "]", PARAMETERS, FIELD_PARAMETERS);
        }
        if self.at("(") {
            self.consume_balanced_raw(buffer, budget, "(", ")", PARAMETERS, FIELD_PARAMETERS);
        } else {
            self.open(
                buffer,
                budget,
                PARAMETERS,
                FIELD_PARAMETERS,
                NodeFlags::NONE,
            );
            self.cursor
                .emit_missing(buffer, budget, TOK_PUNCT, TokenFlags::MISSING);
            self.close(buffer);
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        if self.at("->") {
            self.open(buffer, budget, TYPE_ANNOTATION, FIELD_TYPE, NodeFlags::NONE);
            self.consume(buffer, budget);
            while !budget.is_halted() && !self.cursor.at_eof() && !self.at(":") {
                if self.line_break_before() {
                    break;
                }
                self.consume(buffer, budget);
            }
            self.close(buffer);
        }
        if self.at(":") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        self.parse_function_suite(buffer, budget, FIELD_BODY);
        self.close(buffer);
    }
    pub(super) fn parse_class(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, CLASS_DEFINITION, field, flags);
        self.consume(buffer, budget);
        if self
            .cursor
            .peek(0)
            .is_some_and(|t| t.kind == TOK_IDENT || t.kind == TOK_KEYWORD)
        {
            self.open(buffer, budget, IDENTIFIER, FIELD_NAME, NodeFlags::NONE);
            self.consume(buffer, budget);
            self.close(buffer);
        } else {
            self.open(buffer, budget, IDENTIFIER, FIELD_NAME, NodeFlags::NONE);
            self.cursor
                .emit_missing(buffer, budget, TOK_IDENT, TokenFlags::MISSING);
            self.close(buffer);
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        if self.at("[") {
            self.consume_balanced_raw(buffer, budget, "[", "]", PARAMETERS, FIELD_BASES);
        }
        if self.at("(") {
            self.consume_balanced_raw(buffer, budget, "(", ")", PARAMETERS, FIELD_BASES);
        }
        if self.at(":") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        if self.full_syntax {
            self.parse_suite(buffer, budget, FIELD_BODY);
        } else {
            self.parse_class_suite(buffer, budget, FIELD_BODY);
        }
        self.close(buffer);
    }
    pub(super) fn consume_opaque_suite(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) {
        if self.at_kind(TOK_INDENT) {
            let mut depth = 0i32;
            while !budget.is_halted() && !self.cursor.at_eof() {
                if self.at_kind(TOK_INDENT) {
                    depth += 1;
                    if self.consume(buffer, budget).is_none() {
                        break;
                    }
                    continue;
                }
                if self.at_kind(TOK_DEDENT) {
                    depth -= 1;
                    if self.consume(buffer, budget).is_none() {
                        break;
                    }
                    if depth == 0 {
                        break;
                    }
                    continue;
                }
                if self.consume(buffer, budget).is_none() {
                    break;
                }
            }
        } else if !self.cursor.at_eof() && !self.line_break_before() && !self.at_kind(TOK_DEDENT) {
            while !budget.is_halted()
                && !self.cursor.at_eof()
                && !self.line_break_before()
                && !self.at_kind(TOK_DEDENT)
            {
                if self.consume(buffer, budget).is_none() {
                    break;
                }
            }
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
            self.cursor
                .emit_missing(buffer, budget, TOK_IDENT, TokenFlags::MISSING);
        }
    }
    pub(super) fn parse_class_suite(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
    ) {
        if !self.at_kind(TOK_INDENT) {
            // Same-line/empty class bodies cannot be selectively descended
            // safely; mark the whole suite opaque instead of leaving it
            // unparsed without a descriptor.
            self.open(buffer, budget, OPAQUE_REGION, field, NodeFlags::OPAQUE);
            self.consume_opaque_suite(buffer, budget);
            self.close(buffer);
            return;
        }
        self.open(buffer, budget, BLOCK, field, NodeFlags::NONE);
        self.consume(buffer, budget); // Indent
        while !budget.is_halted() && !self.cursor.at_eof() && !self.at_kind(TOK_DEDENT) {
            if self.try_reuse_statement(buffer, budget) {
                continue;
            }
            match self.cursor.peek_text(0).unwrap_or("") {
                "@" => self.parse_decorated(buffer, budget, NodeFlags::NONE),
                "def" => self.parse_function(buffer, budget, 0, NodeFlags::NONE),
                "async" if self.at_n(1, "def") => {
                    self.parse_function(buffer, budget, 0, NodeFlags::NONE)
                }
                "class" => self.parse_class(buffer, budget, 0, NodeFlags::NONE),
                _ => {
                    self.open(buffer, budget, OPAQUE_REGION, 0, NodeFlags::OPAQUE);
                    let mut nested = 0i32;
                    let mut consumed = false;
                    while !budget.is_halted() && !self.cursor.at_eof() {
                        if self.at_kind(TOK_INDENT) {
                            nested += 1;
                            self.consume(buffer, budget);
                            consumed = true;
                            continue;
                        }
                        if self.at_kind(TOK_DEDENT) {
                            if nested == 0 {
                                break;
                            }
                            nested -= 1;
                            self.consume(buffer, budget);
                            consumed = true;
                            continue;
                        }
                        if consumed && nested == 0 && self.line_break_before() {
                            break;
                        }
                        if self.consume(buffer, budget).is_none() {
                            break;
                        }
                        consumed = true;
                    }
                    self.close(buffer);
                }
            }
        }
        if self.at_kind(TOK_DEDENT) {
            self.consume(buffer, budget);
        }
        self.close(buffer);
    }
    /// Declared `py.function_suite` projection cut: only a function/method
    /// suite may become opaque under Surface/Outline. Control-flow suites stay
    /// full syntax so undeclared bodies are never skipped.
    pub(super) fn parse_function_suite(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
    ) {
        if !self.full_syntax {
            self.open(buffer, budget, OPAQUE_REGION, field, NodeFlags::OPAQUE);
            self.consume_opaque_suite(buffer, budget);
            self.close(buffer);
            return;
        }
        self.parse_suite(buffer, budget, field);
    }
    pub(super) fn parse_suite(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
    ) {
        self.open(buffer, budget, BLOCK, field, NodeFlags::NONE);
        if self.at_kind(TOK_INDENT) {
            self.consume(buffer, budget);
            while !budget.is_halted() && !self.cursor.at_eof() && !self.at_kind(TOK_DEDENT) {
                if self.at_kind(TOK_INDENT) {
                    self.consume_error_node(buffer, budget);
                    continue;
                }
                if self.try_reuse_statement(buffer, budget) {
                    continue;
                }
                let before = self.cursor.source_pos();
                self.parse_statement(buffer, budget, NodeFlags::NONE);
                if self.cursor.source_pos() == before {
                    self.consume_error_node(buffer, budget);
                }
            }
            if self.at_kind(TOK_DEDENT) {
                self.consume(buffer, budget);
            }
        } else if !self.cursor.at_eof()
            && !self.line_break_before()
            && !self.at(":")
            && !self.at_kind(TOK_DEDENT)
        {
            // Same-line suite.
            while !budget.is_halted()
                && !self.cursor.at_eof()
                && !self.line_break_before()
                && !self.at_kind(TOK_DEDENT)
            {
                let before = self.cursor.source_pos();
                self.parse_statement(buffer, budget, NodeFlags::NONE);
                if self.at(";") {
                    self.consume(buffer, budget);
                }
                if self.cursor.source_pos() == before {
                    self.consume_error_node(buffer, budget);
                }
                if !self.at(";") && self.line_break_before() {
                    break;
                }
            }
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
            self.cursor
                .emit_missing(buffer, budget, TOK_IDENT, TokenFlags::MISSING);
        }
        self.close(buffer);
    }
}
