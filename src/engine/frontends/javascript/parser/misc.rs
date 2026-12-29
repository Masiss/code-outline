use super::*;

impl<'a> JsParser<'a> {
    pub(in crate::engine::frontends::javascript) fn parse_decorated_top(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) {
        self.open(
            buffer,
            budget,
            DECORATED_DECLARATION,
            0,
            NodeFlags::TOP_ITEM,
        );
        while self.at("@") && !budget.is_halted() {
            self.parse_decorator(buffer, budget);
        }
        if self.at("class") || self.at("abstract") {
            self.parse_class_declaration(buffer, budget, 0, NodeFlags::NONE);
        } else if self.at("function") || (self.at("async") && self.at_n(1, "function")) {
            self.parse_function_declaration(buffer, budget, 0, NodeFlags::NONE);
        } else if self.at("export") {
            self.parse_export(buffer, budget, NodeFlags::NONE);
        } else if self.at("import") {
            self.parse_import(buffer, budget, NodeFlags::NONE);
        } else if self.at("interface") {
            self.parse_interface(buffer, budget, NodeFlags::NONE);
        } else if self.cursor.at_eof() || self.line_break_before() {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        } else {
            self.parse_expression_statement(buffer, budget, NodeFlags::NONE);
        }
        self.close(buffer);
    }

    pub(in crate::engine::frontends::javascript) fn parse_labeled_statement(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, LABELED_STATEMENT, 0, flags);
        self.parse_identifier_node(buffer, budget, FIELD_NAME);
        if self.at(":") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        if !budget.is_halted() && !self.cursor.at_eof() {
            self.parse_statement(buffer, budget);
        }
        self.close(buffer);
    }
    pub(in crate::engine::frontends::javascript) fn parse_anonymous_function_declaration(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
    ) {
        self.parse_function_declaration_inner(buffer, budget, field, flags, true);
    }
}
