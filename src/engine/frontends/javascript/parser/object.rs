use super::*;

impl<'a> JsParser<'a> {
    fn consume_object_method_return_type(
        &mut self,
        prop_children: &mut Vec<GreenChild>,
        budget: &mut ParseBudget,
    ) {
        if !self.at(":") || budget.is_halted() {
            return;
        }
        let mut angle = 0i32;
        let mut paren = 0i32;
        let mut bracket = 0i32;
        let mut brace = 0i32;
        let mut previous = "";
        while !budget.is_halted() && !self.cursor.at_eof() {
            let text = self.cursor.peek_text(0).unwrap_or("");
            if angle == 0
                && paren == 0
                && bracket == 0
                && brace == 0
                && (matches!(text, "," | "}" | ";")
                    || (text == "{" && !self.brace_opens_return_type(previous)))
            {
                break;
            }
            match text {
                "<" => angle += 1,
                ">" => angle = (angle - 1).max(0),
                ">>" => angle = (angle - 2).max(0),
                ">>>" => angle = (angle - 3).max(0),
                "(" => paren += 1,
                ")" => paren = (paren - 1).max(0),
                "[" => bracket += 1,
                "]" => bracket = (bracket - 1).max(0),
                "{" => brace += 1,
                "}" => brace = (brace - 1).max(0),
                _ => {}
            }
            let Some((trivia, token)) = self.next_green_trivia(budget) else {
                break;
            };
            trivia.append_to(prop_children);
            prop_children.push(Self::token_child(token));
            previous = text;
        }
    }
    pub(in crate::engine::frontends::javascript) fn build_object(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        let (mut children, open) = self.next_green_parts(budget)?;
        children.push(Self::token_child(open));
        while !budget.is_halted() && !self.cursor.at_eof() && !self.at("}") {
            if self.at(",") {
                if let Some((t, comma)) = self.next_green_trivia(budget) {
                    t.append_to(&mut children);
                    children.push(Self::token_child(comma));
                }
                continue;
            }
            if self.at("...") {
                let (mut t, spread) = self.next_green_parts(budget)?;
                let expr = self.build_precedence(buffer, budget, 0)?;
                let mut spread_children = std::mem::take(&mut t);
                spread_children.push(Self::token_child(spread));
                expr.push_to(&mut spread_children, FIELD_VALUE);
                self.direct_node(SPREAD_ELEMENT, NodeFlags::NONE, spread_children)
                    .push_to(&mut children, 0);
            } else {
                let mut prop_children = Vec::new();
                let Some(key_tok) = self.cursor.peek(0) else {
                    break;
                };
                let key_text = self.cursor.token_text(key_tok);
                let computed_key = key_text == "[";
                let method_prefix = matches!(key_text, "async" | "get" | "set" | "*")
                    && !self.at_n(1, ":")
                    && !self.at_n(1, ",")
                    && !self.at_n(1, "}")
                    && !self.at_n(1, "(");
                if method_prefix {
                    let (t, prefix) = self.next_green_trivia(budget)?;
                    t.append_to(&mut prop_children);
                    prop_children.push(Self::token_child(prefix));
                    if self.at("*") {
                        let (t, star) = self.next_green_trivia(budget)?;
                        t.append_to(&mut prop_children);
                        prop_children.push(Self::token_child(star));
                    }
                    if !self.at("(") {
                        if self.at("[") {
                            let (t, open) = self.next_green_trivia(budget)?;
                            t.append_to(&mut prop_children);
                            prop_children.push(Self::token_child(open));
                            if let Some(key) = self.build_precedence(buffer, budget, 0) {
                                key.push_to(&mut prop_children, FIELD_KEY);
                            }
                            if self.at("]") {
                                let (t, close) = self.next_green_trivia(budget)?;
                                t.append_to(&mut prop_children);
                                prop_children.push(Self::token_child(close));
                            }
                        } else if self.cursor.peek(0).is_some() {
                            let (t, name) = self.next_green_trivia(budget)?;
                            t.append_to(&mut prop_children);
                            let name_kind = match name.kind {
                                TOK_STRING => STRING,
                                TOK_NUMBER => NUMBER,
                                _ => IDENTIFIER,
                            };
                            self.direct_node_with_budget(
                                name_kind,
                                NodeFlags::NONE,
                                vec![Self::token_child(name)],
                                budget,
                            )
                            .push_to(&mut prop_children, FIELD_NAME);
                        }
                    }
                    if self.at("<")
                        && let Some(type_params) =
                            self.build_raw_balanced_node(budget, "<", ">", TYPE_PARAMETERS, 0)
                    {
                        type_params.push_to(&mut prop_children, 0);
                    }
                    if self.at("(")
                        && let Some(params) = self.build_raw_balanced_node(
                            budget,
                            "(",
                            ")",
                            FORMAL_PARAMETERS,
                            FIELD_PARAMETERS,
                        )
                    {
                        params.push_to(&mut prop_children, FIELD_PARAMETERS);
                    }
                    self.consume_object_method_return_type(&mut prop_children, budget);
                    if self.at("{")
                        && let Some(body) =
                            self.build_function_body_block(buffer, budget, FIELD_BODY)
                    {
                        body.push_to(&mut prop_children, FIELD_BODY);
                    }
                    let _ = budget.node();
                    self.direct_node(METHOD_DEFINITION, NodeFlags::NONE, prop_children)
                        .push_to(&mut children, 0);
                    if self.at(",") {
                        if let Some((t, comma)) = self.next_green_trivia(budget) {
                            t.append_to(&mut children);
                            children.push(Self::token_child(comma));
                        }
                    } else {
                        break;
                    }
                    continue;
                }
                if key_text == "[" {
                    let (t, open) = self.next_green_trivia(budget)?;
                    t.append_to(&mut prop_children);
                    prop_children.push(Self::token_child(open));
                    if let Some(key) = self.build_precedence(buffer, budget, 0) {
                        key.push_to(&mut prop_children, FIELD_KEY);
                    }
                    if self.at("]")
                        && let Some((t, close)) = self.next_green_trivia(budget)
                    {
                        t.append_to(&mut prop_children);
                        prop_children.push(Self::token_child(close));
                    }
                } else {
                    let (t, key) = self.next_green_trivia(budget)?;
                    t.append_to(&mut prop_children);
                    prop_children.push(Self::token_child(key));
                }
                let member_kind = if self.at(":") {
                    let (t, colon) = self.next_green_trivia(budget)?;
                    t.append_to(&mut prop_children);
                    prop_children.push(Self::token_child(colon));
                    if let Some(value) = self.build_precedence(buffer, budget, 0) {
                        value.push_to(&mut prop_children, FIELD_VALUE);
                    }
                    PROPERTY
                } else if self.at("(") || (self.at("<") && self.typescript) {
                    // Keep method shorthand aligned with async, accessor and
                    // generator object members in the lossless tree.
                    if !computed_key && let Some(GreenChild::Token(name)) = prop_children.pop() {
                        let name_kind = match name.kind {
                            TOK_STRING => STRING,
                            TOK_NUMBER => NUMBER,
                            _ => IDENTIFIER,
                        };
                        self.direct_node_with_budget(
                            name_kind,
                            NodeFlags::NONE,
                            vec![GreenChild::Token(name)],
                            budget,
                        )
                        .push_to(&mut prop_children, FIELD_NAME);
                    }
                    if self.at("<")
                        && let Some(type_params) =
                            self.build_raw_balanced_node(budget, "<", ">", TYPE_PARAMETERS, 0)
                    {
                        type_params.push_to(&mut prop_children, 0);
                    }
                    if let Some(params) = self.build_raw_balanced_node(
                        budget,
                        "(",
                        ")",
                        FORMAL_PARAMETERS,
                        FIELD_PARAMETERS,
                    ) {
                        params.push_to(&mut prop_children, FIELD_PARAMETERS);
                    }
                    self.consume_object_method_return_type(&mut prop_children, budget);
                    if self.at("{")
                        && let Some(body) =
                            self.build_function_body_block(buffer, budget, FIELD_BODY)
                    {
                        body.push_to(&mut prop_children, FIELD_BODY);
                    }
                    METHOD_DEFINITION
                } else {
                    PROPERTY
                };
                let _ = budget.node();
                self.direct_node(member_kind, NodeFlags::NONE, prop_children)
                    .push_to(&mut children, 0);
            }
            if self.at(",") {
                if let Some((t, comma)) = self.next_green_trivia(budget) {
                    t.append_to(&mut children);
                    children.push(Self::token_child(comma));
                }
            } else {
                break;
            }
        }
        if self.at("}") {
            if let Some((t, close)) = self.next_green_trivia(budget) {
                t.append_to(&mut children);
                children.push(Self::token_child(close));
            }
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
        }
        Some(self.make_node(budget, OBJECT, NodeFlags::NONE, children))
    }
}
