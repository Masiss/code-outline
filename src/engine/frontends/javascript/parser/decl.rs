use super::*;

impl<'a> JsParser<'a> {
    pub(in crate::engine::frontends::javascript) fn parse_top_level(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) {
        if budget.is_halted() || self.cursor.at_eof() {
            return;
        }
        let text = self.cursor.peek_text(0).unwrap_or("");
        match text {
            "function" => self.parse_function_declaration(buffer, budget, 0, NodeFlags::TOP_ITEM),
            "async" if self.at_n(1, "function") => {
                self.parse_function_declaration(buffer, budget, 0, NodeFlags::TOP_ITEM)
            }
            "class" | "abstract" => {
                self.parse_class_declaration(buffer, budget, 0, NodeFlags::TOP_ITEM)
            }
            "const" | "let" | "var" => {
                self.parse_variable_declaration(buffer, budget, 0, NodeFlags::TOP_ITEM)
            }
            "import" if !self.at_n(1, "(") && !self.at_n(1, ".") => {
                self.parse_import(buffer, budget, NodeFlags::TOP_ITEM)
            }
            "export" => self.parse_export(buffer, budget, NodeFlags::TOP_ITEM),
            "declare" => self.parse_declare(buffer, budget, NodeFlags::TOP_ITEM),
            "interface" => self.parse_interface(buffer, budget, NodeFlags::TOP_ITEM),
            "type" if self.is_type_alias_start() => {
                self.parse_type_alias(buffer, budget, NodeFlags::TOP_ITEM)
            }
            "enum" => self.parse_enum(buffer, budget, NodeFlags::TOP_ITEM),
            "namespace" | "module" if self.peek_ident_at(1) => {
                self.parse_namespace(buffer, budget, NodeFlags::TOP_ITEM)
            }
            "@" => self.parse_decorated_top(buffer, budget),
            ";" => {
                self.open(buffer, budget, ERROR, 0, NodeFlags::TOP_ITEM);
                self.consume(buffer, budget);
                self.recover_here(buffer, budget, DiagnosticKind::UnexpectedToken);
                self.close(buffer);
            }
            "}" | ")" | "]" => self.parse_error_top(buffer, budget),
            _ => {
                if self.peek_ident_at(0) && self.at_n(1, ":") {
                    self.parse_labeled_statement(buffer, budget, NodeFlags::TOP_ITEM);
                } else if self.peek_is_keyword("if") {
                    self.parse_if(buffer, budget, 0, NodeFlags::TOP_ITEM);
                } else if self.peek_is_keyword("for") {
                    self.parse_for(buffer, budget, 0, NodeFlags::TOP_ITEM);
                } else if self.peek_is_keyword("while") {
                    self.parse_while(buffer, budget, 0, NodeFlags::TOP_ITEM);
                } else if self.peek_is_keyword("do") {
                    self.parse_do(buffer, budget, 0, NodeFlags::TOP_ITEM);
                } else if self.peek_is_keyword("switch") {
                    self.parse_switch(buffer, budget, 0, NodeFlags::TOP_ITEM);
                } else if self.peek_is_keyword("try") {
                    self.parse_try(buffer, budget, 0, NodeFlags::TOP_ITEM);
                } else if self.at("{") {
                    self.parse_block(buffer, budget, 0);
                } else if self.peek_is_keyword("return") {
                    self.parse_return(buffer, budget, RETURN_STATEMENT, NodeFlags::TOP_ITEM);
                } else if self.peek_is_keyword("throw") {
                    self.parse_return(buffer, budget, THROW_STATEMENT, NodeFlags::TOP_ITEM);
                } else if matches!(
                    self.cursor.peek_text(0),
                    Some("break" | "continue" | "debugger")
                ) {
                    self.parse_simple_keyword(buffer, budget);
                } else {
                    self.parse_expression_statement(buffer, budget, NodeFlags::TOP_ITEM);
                }
            }
        }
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
        } else if self.at("interface") {
            self.parse_interface(buffer, budget, NodeFlags::NONE);
        } else if self.cursor.at_eof() || self.line_break_before() {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        } else {
            self.parse_expression_statement(buffer, budget, NodeFlags::NONE);
        }
        self.close(buffer);
    }
    pub(in crate::engine::frontends::javascript) fn parse_export(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, EXPORT_STATEMENT, 0, flags);
        self.consume(buffer, budget);
        if !budget.is_halted() {
            match self.cursor.peek_text(0).unwrap_or("") {
                "function" => self.parse_function_declaration(buffer, budget, 0, NodeFlags::NONE),
                "async" if self.at_n(1, "function") => {
                    self.parse_function_declaration(buffer, budget, 0, NodeFlags::NONE)
                }
                "class" | "abstract" => {
                    self.parse_class_declaration(buffer, budget, 0, NodeFlags::NONE)
                }
                "const" | "let" | "var" => {
                    self.parse_variable_declaration(buffer, budget, 0, NodeFlags::NONE)
                }
                "interface" => self.parse_interface(buffer, budget, NodeFlags::NONE),
                "declare" => self.parse_declare(buffer, budget, NodeFlags::NONE),
                "type" if self.is_type_alias_start() => {
                    self.parse_type_alias(buffer, budget, NodeFlags::NONE)
                }
                "type" => self.parse_export_type_only(buffer, budget),
                "enum" => self.parse_enum(buffer, budget, NodeFlags::NONE),
                "default" => {
                    self.consume(buffer, budget);
                    let anonymous = self.at("class") && !self.peek_ident_at(1);
                    if anonymous {
                        if let Some(node) = self.build_expression(budget, 0) {
                            crate::engine::frontends::common::reuse_built_node(
                                buffer,
                                node,
                                FIELD_VALUE,
                            );
                        }
                        if self.at(";") {
                            self.consume(buffer, budget);
                        }
                    } else {
                        match self.cursor.peek_text(0).unwrap_or("") {
                            "function" if self.peek_ident_at(1) => {
                                self.parse_function_declaration(buffer, budget, 0, NodeFlags::NONE)
                            }
                            "function" => self.parse_anonymous_function_declaration(
                                buffer,
                                budget,
                                0,
                                NodeFlags::NONE,
                            ),
                            "async" if self.at_n(1, "function") && self.peek_ident_at(2) => {
                                self.parse_function_declaration(buffer, budget, 0, NodeFlags::NONE)
                            }
                            "async" if self.at_n(1, "function") => self
                                .parse_anonymous_function_declaration(
                                    buffer,
                                    budget,
                                    0,
                                    NodeFlags::NONE,
                                ),
                            "class" | "abstract" => {
                                self.parse_class_declaration(buffer, budget, 0, NodeFlags::NONE)
                            }
                            _ => {
                                if let Some(node) = self.build_expression(budget, 0) {
                                    crate::engine::frontends::common::reuse_built_node(
                                        buffer,
                                        node,
                                        FIELD_VALUE,
                                    );
                                }
                                if self.at(";") {
                                    self.consume(buffer, budget);
                                }
                            }
                        }
                    }
                }
                "namespace" | "module" if self.peek_ident_at(1) => {
                    self.parse_namespace(buffer, budget, NodeFlags::NONE)
                }
                "import" => self.parse_import(buffer, budget, NodeFlags::NONE),
                "*" => self.parse_export_star(buffer, budget),
                _ => self.parse_export_fallback(buffer, budget),
            }
        }
        self.close(buffer);
    }
    pub(in crate::engine::frontends::javascript) fn parse_function_declaration(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
    ) {
        self.parse_function_declaration_inner(buffer, budget, field, flags, false);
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
    fn parse_function_declaration_inner(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
        allow_anonymous: bool,
    ) {
        self.open(buffer, budget, FUNCTION_DECLARATION, field, flags);
        if self.at("async") {
            self.consume(buffer, budget);
        }
        if self.at("function") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        if self.at("*") {
            self.consume(buffer, budget);
        }
        // generator/name
        if self.peek_ident_at(0) {
            self.parse_identifier_node(buffer, budget, FIELD_NAME);
        } else if !(allow_anonymous && (self.at("(") || self.at("<"))) {
            self.open(buffer, budget, IDENTIFIER, FIELD_NAME, NodeFlags::NONE);
            self.cursor
                .emit_missing(buffer, budget, TOK_IDENT, TokenFlags::MISSING);
            self.close(buffer);
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        if self.at("<") {
            self.consume_type_angle_group(buffer, budget);
        }
        self.parse_parameters(buffer, budget);
        if self.at(":") {
            self.parse_type_annotation(buffer, budget, FIELD_TYPE);
        }
        if self.at("{") {
            self.parse_function_body(buffer, budget, FIELD_BODY);
        } else if self.at(";") {
            self.consume(buffer, budget);
        } else if self.typescript
            && (self.cursor.at_eof() || self.at("}") || self.line_break_before())
        {
            // Ambient/bodyless TypeScript function declaration.
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
            if !budget.is_halted() && !self.cursor.at_eof() {
                self.parse_block_or_recover(buffer, budget, FIELD_BODY);
            }
        }
        self.close(buffer);
    }
    pub(in crate::engine::frontends::javascript) fn parse_class_declaration(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, CLASS_DECLARATION, field, flags);
        if self.at("abstract") {
            self.consume(buffer, budget);
        }
        if self.at("class") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        if self.peek_ident_at(0) {
            self.parse_identifier_node(buffer, budget, FIELD_NAME);
        } else {
            self.open(buffer, budget, IDENTIFIER, FIELD_NAME, NodeFlags::NONE);
            self.cursor
                .emit_missing(buffer, budget, TOK_IDENT, TokenFlags::MISSING);
            self.close(buffer);
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        if self.at("<") {
            self.consume_type_angle_group(buffer, budget);
        }
        if self.at("extends") {
            self.consume(buffer, budget);
            if let Some(node) = self.build_postfix_and_primary(buffer, budget) {
                crate::engine::frontends::common::reuse_built_node(buffer, node, FIELD_SUPERCLASS);
            }
            if self.at("<") {
                self.consume_type_angle_group(buffer, budget);
            }
        }
        if self.at("implements") {
            self.consume(buffer, budget);
            while !budget.is_halted()
                && !self.cursor.at_eof()
                && !self.at("{")
                && !self.line_break_before()
            {
                self.consume(buffer, budget);
            }
        }
        self.open(buffer, budget, CLASS_BODY, FIELD_BODY, NodeFlags::NONE);
        if self.at("{") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        while !budget.is_halted() && !self.cursor.at_eof() && !self.at("}") {
            if self.at(";") {
                self.consume(buffer, budget);
                continue;
            }
            while self.at("@") && !budget.is_halted() && !self.cursor.at_eof() {
                let before = self.cursor.source_pos();
                self.parse_decorator(buffer, budget);
                if self.cursor.source_pos() == before {
                    break;
                }
            }
            if self.at("}") {
                break;
            }
            let before = self.cursor.source_pos();
            self.parse_class_member(buffer, budget);
            if self.cursor.source_pos() == before {
                self.consume_error_node(buffer, budget);
            }
        }
        if self.at("}") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
        }
        self.close(buffer);
        self.close(buffer);
    }
    pub(in crate::engine::frontends::javascript) fn parse_class_member(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) {
        // Method or field. Heuristic: scan ahead modulo static modifier.
        let mut method = false;
        let mut modifier = 0usize;
        if matches!(
            self.cursor.peek_text(0),
            Some(
                "public"
                    | "private"
                    | "protected"
                    | "static"
                    | "readonly"
                    | "abstract"
                    | "async"
                    | "get"
                    | "set"
                    | "override"
                    | "declare"
            )
        ) {
            modifier = 1;
        }
        if self.at_n(modifier, "constructor") || self.at_n(modifier, "(") {
            method = true;
        } else {
            // Find matching ')' after a possible '<' group; simple lookahead:
            let mut n = modifier;
            let mut angle = 0i32;
            while let Some(text) = self.cursor.peek_text(n) {
                match text {
                    "(" if angle == 0 => {
                        method = true;
                        break;
                    }
                    "<" => angle += 1,
                    ">" => angle = (angle - 1).max(0),
                    ">>" => angle = (angle - 2).max(0),
                    ">>>" => angle = (angle - 3).max(0),
                    "=" | ";" | "{" if angle == 0 => break,
                    "=" | ";" | "{" if angle > 0 => {}
                    _ => {}
                }
                if matches!(text, "=" | ";" | "{") && angle == 0 {
                    break;
                }
                n += 1;
                if n > modifier + 64 {
                    break;
                }
            }
        }
        if method {
            self.open(buffer, budget, METHOD_DEFINITION, 0, NodeFlags::NONE);
            while matches!(
                self.cursor.peek_text(0),
                Some(
                    "public"
                        | "private"
                        | "protected"
                        | "static"
                        | "readonly"
                        | "abstract"
                        | "async"
                        | "get"
                        | "set"
                        | "override"
                        | "declare"
                )
            ) {
                self.consume(buffer, budget);
            }
            if self.at("*") {
                self.consume(buffer, budget);
            }
            if self.peek_ident_at(0) {
                self.parse_identifier_node(buffer, budget, FIELD_NAME);
            } else if matches!(
                self.cursor.peek(0).map(|t| t.kind),
                Some(TOK_STRING | TOK_NUMBER)
            ) {
                self.consume(buffer, budget);
            } else if self.at("[") {
                self.consume_balanced_raw(buffer, budget, "[", "]", ARRAY, FIELD_NAME);
            }
            if self.at("?") || self.at("!") {
                self.consume(buffer, budget);
            }
            if self.at("<") {
                self.consume_type_angle_group(buffer, budget);
            }
            if self.at("(") {
                self.parse_parameters(buffer, budget);
            }
            if self.at(":") {
                self.parse_type_annotation(buffer, budget, FIELD_TYPE);
            }
            if self.at("{") {
                self.parse_function_body(buffer, budget, FIELD_BODY);
            } else if self.at(";") {
                self.consume(buffer, budget);
            }
            self.close(buffer);
        } else {
            self.open(buffer, budget, FIELD_DEFINITION, 0, NodeFlags::NONE);
            while matches!(
                self.cursor.peek_text(0),
                Some(
                    "public"
                        | "private"
                        | "protected"
                        | "static"
                        | "readonly"
                        | "abstract"
                        | "override"
                        | "declare"
                )
            ) {
                self.consume(buffer, budget);
            }
            if self.peek_ident_at(0) {
                self.parse_identifier_node(buffer, budget, FIELD_NAME);
            } else if self.at("[") {
                self.consume_balanced_raw(buffer, budget, "[", "]", ARRAY, FIELD_NAME);
            } else if matches!(
                self.cursor.peek(0).map(|t| t.kind),
                Some(TOK_STRING | TOK_NUMBER)
            ) {
                self.consume(buffer, budget);
            }
            if self.at("?") || self.at("!") {
                self.consume(buffer, budget);
            }
            if self.at(":") {
                self.parse_type_annotation(buffer, budget, FIELD_TYPE);
            }
            if self.at("=") {
                self.consume(buffer, budget);
                if let Some(node) = self.build_expression(budget, 0) {
                    crate::engine::frontends::common::reuse_built_node(buffer, node, FIELD_VALUE);
                }
            }
            if self.at(";") {
                self.consume(buffer, budget);
            }
            self.close(buffer);
        }
    }
    pub(in crate::engine::frontends::javascript) fn parse_namespace(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, NAMESPACE_DECLARATION, 0, flags);
        self.consume(buffer, budget);
        if self.peek_ident_at(0) {
            self.parse_identifier_node(buffer, budget, FIELD_NAME);
        }
        while self.at(".") && !budget.is_halted() {
            self.consume(buffer, budget);
            if self.peek_ident_at(0) {
                self.parse_identifier_node(buffer, budget, 0);
            }
        }
        if self.at("{") {
            self.parse_block(buffer, budget, FIELD_BODY);
        }
        self.close(buffer);
    }
    pub(in crate::engine::frontends::javascript) fn parse_variable_declaration(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
        flags: NodeFlags,
    ) {
        self.open(buffer, budget, VARIABLE_DECLARATION, field, flags);
        if matches!(
            self.cursor.peek_text(0),
            Some("const" | "let" | "var" | "using")
        ) {
            self.consume(buffer, budget);
        }
        loop {
            if budget.is_halted() || self.cursor.at_eof() {
                break;
            }
            self.open(buffer, budget, VARIABLE_DECLARATOR, 0, NodeFlags::NONE);
            self.parse_binding_pattern(buffer, budget, FIELD_NAME);
            if self.typescript && self.at("!") {
                self.consume(buffer, budget);
            }
            if self.at(":") {
                self.parse_type_annotation(buffer, budget, FIELD_TYPE);
            }
            if self.at("=") {
                self.consume(buffer, budget);
                if let Some(node) = self.build_expression(budget, 0) {
                    crate::engine::frontends::common::reuse_built_node(buffer, node, FIELD_VALUE);
                } else if self.cursor.at_eof() {
                    self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
                }
            }
            self.close(buffer);
            if self.at(",") {
                self.consume(buffer, budget);
                continue;
            }
            break;
        }
        if self.at(";") {
            self.consume(buffer, budget);
        }
        self.close(buffer);
    }
    pub(in crate::engine::frontends::javascript) fn parse_binding_pattern(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
    ) {
        if self.at("{") {
            self.open(buffer, budget, OBJECT_PATTERN, field, NodeFlags::NONE);
            self.consume(buffer, budget);
            while !budget.is_halted() && !self.cursor.at_eof() && !self.at("}") {
                if self.at("...") {
                    self.open(buffer, budget, SPREAD_ELEMENT, 0, NodeFlags::NONE);
                    self.consume(buffer, budget);
                    self.parse_binding_pattern(buffer, budget, 0);
                    self.close(buffer);
                } else {
                    if self.at("[") {
                        self.consume_balanced_raw(buffer, budget, "[", "]", ARRAY, 0);
                    } else if self.peek_ident_at(0)
                        || matches!(
                            self.cursor.peek(0).map(|t| t.kind),
                            Some(TOK_STRING | TOK_NUMBER)
                        )
                    {
                        self.consume(buffer, budget);
                    }
                    if self.at(":") {
                        self.consume(buffer, budget);
                        self.parse_binding_pattern(buffer, budget, FIELD_VALUE);
                    }
                    if self.at("=") {
                        self.consume(buffer, budget);
                        if let Some(node) = self.build_expression(budget, 0) {
                            crate::engine::frontends::common::reuse_built_node(
                                buffer,
                                node,
                                FIELD_VALUE,
                            );
                        }
                    }
                }
                if self.at(",") {
                    self.consume(buffer, budget);
                } else {
                    break;
                }
            }
            if self.at("}") {
                self.consume(buffer, budget);
            } else {
                self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
            }
            self.close(buffer);
        } else if self.at("[") {
            self.open(buffer, budget, ARRAY_PATTERN, field, NodeFlags::NONE);
            self.consume(buffer, budget);
            while !budget.is_halted() && !self.cursor.at_eof() && !self.at("]") {
                if self.at(",") {
                    self.consume(buffer, budget);
                    continue;
                }
                if self.at("...") {
                    self.open(buffer, budget, SPREAD_ELEMENT, 0, NodeFlags::NONE);
                    self.consume(buffer, budget);
                    self.parse_binding_pattern(buffer, budget, 0);
                    self.close(buffer);
                } else {
                    self.parse_binding_pattern(buffer, budget, 0);
                }
                if self.at("=") {
                    self.consume(buffer, budget);
                    if let Some(node) = self.build_expression(budget, 0) {
                        crate::engine::frontends::common::reuse_built_node(
                            buffer,
                            node,
                            FIELD_VALUE,
                        );
                    }
                }
                if self.at(",") {
                    self.consume(buffer, budget);
                    continue;
                }
                break;
            }
            if self.at("]") {
                self.consume(buffer, budget);
            } else {
                self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
            }
            self.close(buffer);
        } else if self.peek_ident_at(0) {
            self.parse_identifier_node(buffer, budget, field);
        } else {
            self.open(buffer, budget, IDENTIFIER, field, NodeFlags::NONE);
            self.cursor
                .emit_missing(buffer, budget, TOK_IDENT, TokenFlags::MISSING);
            self.close(buffer);
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
            if !self.cursor.at_eof() && !self.line_break_before() {
                self.consume(buffer, budget);
            }
        }
    }
    pub(in crate::engine::frontends::javascript) fn parse_parameters(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) {
        self.open(
            buffer,
            budget,
            FORMAL_PARAMETERS,
            FIELD_PARAMETERS,
            NodeFlags::NONE,
        );
        if self.at("(") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        while !budget.is_halted() && !self.cursor.at_eof() && !self.at(")") {
            while matches!(
                self.cursor.peek_text(0),
                Some("public" | "private" | "protected" | "readonly" | "override")
            ) {
                self.consume(buffer, budget);
            }
            if self.at("...") {
                self.open(buffer, budget, SPREAD_ELEMENT, 0, NodeFlags::NONE);
                self.consume(buffer, budget);
                self.parse_binding_pattern(buffer, budget, 0);
                self.close(buffer);
            } else {
                self.parse_binding_pattern(buffer, budget, 0);
            }
            if self.at("?") || self.at("!") {
                self.consume(buffer, budget);
            }
            if self.at(":") {
                self.parse_type_annotation(buffer, budget, FIELD_TYPE);
            }
            if self.at("=") {
                self.consume(buffer, budget);
                if let Some(node) = self.build_expression(budget, 0) {
                    crate::engine::frontends::common::reuse_built_node(buffer, node, FIELD_VALUE);
                }
            }
            if self.at(",") {
                self.consume(buffer, budget);
                continue;
            }
            break;
        }
        if self.at(")") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
        }
        self.close(buffer);
    }
    /// Declared `js.function_body` projection cut: only function and method
    /// bodies may become opaque under Surface/Outline. Control-flow blocks,
    /// namespaces, and object literals remain full syntax.
    pub(in crate::engine::frontends::javascript) fn parse_function_body(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
    ) {
        if !self.full_syntax {
            self.open(buffer, budget, OPAQUE_REGION, field, NodeFlags::OPAQUE);
            if self.at("{") {
                self.consume_opaque_group(buffer, budget, "{", "}");
            } else {
                self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
            }
            self.close(buffer);
            return;
        }
        if self.summary && !self.discard_nodes {
            let start = self.cursor.source_pos();
            self.discard_nodes = true;
            buffer.begin_summary_collapse();
            self.parse_block(buffer, budget, field);
            buffer.end_summary_collapse();
            self.discard_nodes = false;
            let end = self.cursor.source_pos();
            let width = self.cursor.width_between(start, end);
            let token_count = u32::try_from(end.saturating_sub(start)).unwrap_or(u32::MAX);
            buffer.collapsed_node(STATEMENT_BLOCK, field, NodeFlags::NONE, width, token_count);
            return;
        }
        self.parse_block(buffer, budget, field);
    }
    pub(in crate::engine::frontends::javascript) fn parse_block(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
    ) {
        self.open(buffer, budget, STATEMENT_BLOCK, field, NodeFlags::NONE);
        if self.at("{") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        while !budget.is_halted() && !self.cursor.at_eof() && !self.at("}") {
            if self.try_reuse_statement(buffer, budget) {
                continue;
            }
            let before = self.cursor.source_pos();
            self.parse_statement(buffer, budget);
            if self.cursor.source_pos() == before {
                self.consume_error_node(buffer, budget);
            }
        }
        if self.at("}") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
        }
        self.close(buffer);
    }
    pub(in crate::engine::frontends::javascript) fn parse_block_or_recover(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
    ) {
        self.open(buffer, budget, STATEMENT_BLOCK, field, NodeFlags::NONE);
        self.close(buffer);
    }
}
