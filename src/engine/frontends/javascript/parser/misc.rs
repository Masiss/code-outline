use super::*;

impl<'a> JsParser<'a> {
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
