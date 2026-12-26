use super::*;

impl<'a> JsParser<'a> {
    pub(in crate::engine::frontends::javascript) fn parse_declare(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, NAMESPACE_DECLARATION, 0, flags);
        self.consume(buffer, budget);
        match self.cursor.peek_text(0).unwrap_or("") {
            "global" => {
                self.consume(buffer, budget);
                if self.at("{") {
                    self.parse_block(buffer, budget, FIELD_BODY);
                }
            }
            "module" => {
                self.consume(buffer, budget);
                while !budget.is_halted() && !self.cursor.at_eof() && !self.at("{") && !self.at(";")
                {
                    self.consume(buffer, budget);
                }
                if self.at("{") {
                    self.parse_block(buffer, budget, FIELD_BODY);
                } else if self.at(";") {
                    self.consume(buffer, budget);
                }
            }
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
            "namespace" if self.peek_ident_at(1) => {
                self.parse_namespace(buffer, budget, NodeFlags::NONE)
            }
            _ => {
                if self.at(";") {
                    self.consume(buffer, budget);
                }
            }
        }
        self.close(buffer);
    }
}
