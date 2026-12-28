use super::*;

impl<'a> JsParser<'a> {
    pub(super) fn parse_export_star(&mut self, buffer: &mut EventBuffer, budget: &mut ParseBudget) {
        self.consume(buffer, budget);
        if self.at("as") {
            self.consume(buffer, budget);
            if self.peek_ident_at(0) {
                self.consume(buffer, budget);
            } else {
                self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
            }
        }
        if self.at("from") {
            self.consume(buffer, budget);
            if self
                .cursor
                .peek(0)
                .is_some_and(|token| token.kind == TOK_STRING)
            {
                self.consume(buffer, budget);
            } else {
                self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
            }
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        self.consume_until_statement_end(buffer, budget);
    }

    pub(super) fn parse_export_fallback(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) {
        if self.cursor.at_eof() {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        } else if self.peek_ident_at(0) && !matches!(self.cursor.peek_text(0), Some("as")) {
            self.recover_here(buffer, budget, DiagnosticKind::UnexpectedToken);
        }
        // export default / specifier list / type export
        self.consume_until_statement_end(buffer, budget);
    }
}

impl<'a> JsParser<'a> {
    pub(super) fn parse_export_type_only(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) {
        self.consume(buffer, budget);
        if self.at("*") {
            self.parse_export_star(buffer, budget);
        } else {
            self.consume_until_statement_end(buffer, budget);
        }
    }
}
