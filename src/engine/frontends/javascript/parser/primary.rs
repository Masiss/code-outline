use super::*;

impl<'a> JsParser<'a> {
    pub(in crate::engine::frontends::javascript) fn build_primary(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        if budget.is_halted() {
            return None;
        }
        let token = self.cursor.peek(0)?;
        let text = self.cursor.token_text(token);
        match text {
            "(" => {
                if self.paren_starts_arrow() {
                    return self.build_parenthesized_arrow(buffer, budget);
                }
                let (mut children, open) = self.next_green_parts(budget)?;
                children.push(Self::token_child(open));
                let mut first = true;
                while !budget.is_halted() && !self.cursor.at_eof() && !self.at(")") {
                    if self.at("...") {
                        let (mut t, spread) = self.next_green_parts(budget)?;
                        let expr = self.build_precedence(buffer, budget, 0)?;
                        let mut spread_children = std::mem::take(&mut t);
                        spread_children.push(Self::token_child(spread));
                        expr.push_to(&mut spread_children, FIELD_VALUE);
                        let spread_node =
                            self.direct_node(SPREAD_ELEMENT, NodeFlags::NONE, spread_children);
                        spread_node.push_to(&mut children, if first { FIELD_VALUE } else { 0 });
                        first = false;
                    } else if let Some(inner) = self.build_precedence(buffer, budget, 0) {
                        inner.push_to(&mut children, if first { FIELD_VALUE } else { 0 });
                        first = false;
                    } else {
                        break;
                    }
                    if self.at(",") {
                        if let Some((t, comma)) = self.next_green_trivia(budget) {
                            t.append_to(&mut children);
                            children.push(Self::token_child(comma));
                        }
                        continue;
                    }
                    break;
                }
                if self.at(")") {
                    if let Some((t, close)) = self.next_green_trivia(budget) {
                        t.append_to(&mut children);
                        children.push(Self::token_child(close));
                    }
                } else {
                    self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
                }
                Some(self.make_node(budget, PARENTHESIZED_EXPRESSION, NodeFlags::NONE, children))
            }
            "[" => {
                let (mut children, open) = self.next_green_parts(budget)?;
                children.push(Self::token_child(open));
                while !budget.is_halted() && !self.cursor.at_eof() && !self.at("]") {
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
                    } else if let Some(element) = self.build_precedence(buffer, budget, 0) {
                        element.push_to(&mut children, 0);
                    } else {
                        break;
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
                if self.at("]") {
                    if let Some((t, close)) = self.next_green_trivia(budget) {
                        t.append_to(&mut children);
                        children.push(Self::token_child(close));
                    }
                } else {
                    self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
                }
                Some(self.make_node(budget, ARRAY, NodeFlags::NONE, children))
            }
            "{" => self.build_object(buffer, budget),
            "function" | "async" if self.at("function") || self.at_n(1, "function") => {
                self.build_function_expression(buffer, budget)
            }
            "class" => self.build_class_expression(buffer, budget),
            "new" => {
                let (mut children, kw) = self.next_green_parts(budget)?;
                children.push(Self::token_child(kw));
                if self.at(".") {
                    let (triv, dot) = self.next_green_parts(budget)?;
                    for child in triv.into_vec() {
                        children.push(child);
                    }
                    children.push(Self::token_child(dot));
                    if self.peek_ident_at(0) {
                        let (triv2, name) = self.next_green_parts(budget)?;
                        for child in triv2.into_vec() {
                            children.push(child);
                        }
                        children.push(Self::token_child(name));
                    }
                } else {
                    let callee = self.build_postfix_and_primary(buffer, budget)?;
                    callee.push_to(&mut children, FIELD_CALLEE);
                }
                Some(self.make_node(budget, NEW_EXPRESSION, NodeFlags::NONE, children))
            }
            "=>" => {
                // handled in precedence
                let _ = buffer;
                None
            }
            _ => self.build_atom(buffer, budget, token, text),
        }
    }
    pub(in crate::engine::frontends::javascript) fn build_atom(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        token: LosslessToken,
        text: &str,
    ) -> Option<BuiltNode> {
        match token.kind {
            TOK_IDENT => {
                if text == "async" && self.at_n(1, "(") && self.paren_starts_arrow_from(1) {
                    let (mut children, async_tok) = self.next_green_parts(budget)?;
                    children.push(Self::token_child(async_tok));
                    return self.build_parenthesized_arrow_with_prefix(
                        buffer,
                        budget,
                        children.into_vec(),
                    );
                }
                if text == "async"
                    && self.typescript
                    && self.at_n(1, "<")
                    && self.paren_starts_arrow_after_angle(1)
                {
                    return self.build_async_generic_arrow(buffer, budget);
                }
                if text == "async" && self.peek_ident_at(1) && self.at_n(2, "=>") {
                    let (mut children, async_tok) = self.next_green_parts(budget)?;
                    children.push(Self::token_child(async_tok));
                    return self.build_identifier_arrow_with_prefix(
                        buffer,
                        budget,
                        children.into_vec(),
                    );
                }
                if self.peek_arrow_after_ident() {
                    let (mut children, ident) = self.next_green_parts(budget)?;
                    children.push(Self::token_child(ident));
                    let mut param_tokens = std::mem::take(&mut children);
                    let param_node = self.direct_node_with_budget(
                        IDENTIFIER,
                        NodeFlags::NONE,
                        std::mem::take(&mut param_tokens),
                        budget,
                    );
                    let (trivia, arrow) = self.next_green_trivia(budget)?;
                    let mut children = param_node.into_children(FIELD_PARAMETERS);
                    trivia.append_to(&mut children);
                    children.push(Self::token_child(arrow));
                    if self.at("{") {
                        if let Some(body) =
                            self.build_function_body_block(buffer, budget, FIELD_BODY)
                        {
                            body.push_to(&mut children, FIELD_BODY);
                        }
                    } else if let Some(body) = self.build_precedence(buffer, budget, 0) {
                        body.push_to(&mut children, FIELD_BODY);
                    }
                    return Some(self.make_node(budget, ARROW_FUNCTION, NodeFlags::NONE, children));
                }
                if matches!(
                    text,
                    "true" | "false" | "null" | "undefined" | "NaN" | "Infinity"
                ) {
                    let (mut children, tok) = self.next_green_parts(budget)?;
                    children.push(Self::token_child(tok));
                    return Some(self.make_node(budget, LITERAL, NodeFlags::NONE, children));
                }
                let (mut children, tok) = self.next_green_parts(budget)?;
                children.push(Self::token_child(tok));
                Some(self.make_node(budget, IDENTIFIER, NodeFlags::NONE, children))
            }
            TOK_NUMBER => {
                let (mut children, tok) = self.next_green_parts(budget)?;
                children.push(Self::token_child(tok));
                Some(self.make_node(budget, NUMBER, NodeFlags::NONE, children))
            }
            TOK_STRING => {
                let (mut children, tok) = self.next_green_parts(budget)?;
                children.push(Self::token_child(tok));
                Some(self.make_node(budget, STRING, NodeFlags::NONE, children))
            }
            TOK_TEMPLATE => {
                let (mut children, mut tok) = self.next_green_parts(budget)?;
                tok.flags = TokenFlags(tok.flags.0 & !TokenFlags::OPAQUE.0);
                children.push(Self::token_child(tok));
                Some(self.make_node(budget, TEMPLATE_LITERAL, NodeFlags::NONE, children))
            }
            TOK_REGEX => {
                let (mut children, tok) = self.next_green_parts(budget)?;
                children.push(Self::token_child(tok));
                Some(self.make_node(budget, REGEX, NodeFlags::NONE, children))
            }
            TOK_JSX => {
                let (mut children, tok) = self.next_green_parts(budget)?;
                let parsed = super::jsx::parse_jsx_span(self.cursor.source(), tok.span);
                if parsed.recovered {
                    self.pending_recovered = true;
                }
                for diagnostic in parsed.diagnostics {
                    if budget.diagnostic_slot() {
                        self.pending_diagnostics.push(diagnostic);
                    }
                }
                children.extend(parsed.children);
                Some(self.make_node(
                    budget,
                    JSX_ELEMENT,
                    if parsed.recovered {
                        NodeFlags::RECOVERED
                    } else {
                        NodeFlags::NONE
                    },
                    children,
                ))
            }
            _ => {
                // Unexpected token: consume as error leaf/node to guarantee
                // progress and recovery.
                let (mut children, tok) = self.next_green_parts(budget)?;
                let tok_span = tok.span;
                children.push(Self::token_child(tok));
                self.diagnostic(buffer, budget, DiagnosticKind::UnexpectedToken, tok_span, 0);
                Some(self.make_node(budget, ERROR, NodeFlags::ERROR, children))
            }
        }
    }
    pub(in crate::engine::frontends::javascript) fn peek_arrow_after_ident(&self) -> bool {
        self.cursor.peek_text(1) == Some("=>")
    }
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
        while !budget.is_halted() && !self.cursor.at_eof() {
            let text = self.cursor.peek_text(0).unwrap_or("");
            if angle == 0
                && paren == 0
                && bracket == 0
                && brace == 0
                && (matches!(text, "," | "}" | ";")
                    || (text == "{" && !self.brace_opens_return_type()))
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
                            prop_children.push(Self::token_child(name));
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
                if self.at(":") {
                    let (t, colon) = self.next_green_trivia(budget)?;
                    t.append_to(&mut prop_children);
                    prop_children.push(Self::token_child(colon));
                    if let Some(value) = self.build_precedence(buffer, budget, 0) {
                        value.push_to(&mut prop_children, FIELD_VALUE);
                    }
                } else if self.at("(") || (self.at("<") && self.typescript) {
                    // Method shorthand: keep parameter/body tokens in the tree.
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
                }
                let _ = budget.node();
                self.direct_node(PROPERTY, NodeFlags::NONE, prop_children)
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
    pub(in crate::engine::frontends::javascript) fn build_function_expression(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        let mut children = Vec::new();
        if self.at("async") {
            let (t, kw) = self.next_green_trivia(budget)?;
            t.append_to(&mut children);
            children.push(Self::token_child(kw));
        }
        if self.at("function") {
            let (t, kw) = self.next_green_trivia(budget)?;
            t.append_to(&mut children);
            children.push(Self::token_child(kw));
        }
        if self.at("*") {
            let (t, star) = self.next_green_trivia(budget)?;
            t.append_to(&mut children);
            children.push(Self::token_child(star));
        }
        if self.peek_ident_at(0) {
            let (mut t, name) = self.next_green_parts(budget)?;
            let mut nc = std::mem::take(&mut t);
            nc.push(Self::token_child(name));
            let node = self.direct_node_with_budget(IDENTIFIER, NodeFlags::NONE, nc, budget);
            node.push_to(&mut children, FIELD_NAME);
        }
        if self.at("<")
            && let Some(g) = self.build_raw_balanced_node(budget, "<", ">", TYPE_PARAMETERS, 0)
        {
            g.push_to(&mut children, 0);
        }
        if self.at("(")
            && let Some(params) =
                self.build_raw_balanced_node(budget, "(", ")", FORMAL_PARAMETERS, FIELD_PARAMETERS)
        {
            params.push_to(&mut children, FIELD_PARAMETERS);
        }
        if self.at(":") {
            let mut all = Vec::new();
            if let Some((trivia, colon)) = self.next_green_trivia(budget) {
                trivia.append_to(&mut all);
                all.push(Self::token_child(colon));
            }
            // Skip type tokens into annotation raw node
            let mut type_children = Vec::new();
            while !budget.is_halted()
                && !self.cursor.at_eof()
                && !self.at("{")
                && !self.line_break_before()
            {
                if let Some((t, tok)) = self.next_green_trivia(budget) {
                    t.append_to(&mut type_children);
                    type_children.push(Self::token_child(tok));
                } else {
                    break;
                }
            }
            self.direct_node_with_budget(IDENTIFIER, NodeFlags::NONE, type_children, budget)
                .push_to(&mut all, 0);
            self.direct_node(TYPE_ANNOTATION, NodeFlags::NONE, all)
                .push_to(&mut children, FIELD_TYPE);
        }
        if self.at("{")
            && let Some(body) = self.build_function_body_block(buffer, budget, FIELD_BODY)
        {
            body.push_to(&mut children, FIELD_BODY);
        }
        let _ = buffer;
        Some(self.make_node(budget, FUNCTION_EXPRESSION, NodeFlags::NONE, children))
    }
    pub(in crate::engine::frontends::javascript) fn build_class_expression(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        let mut children = Vec::new();
        let (t, kw) = self.next_green_trivia(budget)?;
        t.append_to(&mut children);
        children.push(Self::token_child(kw));
        if self.peek_ident_at(0) {
            let (mut t, name) = self.next_green_parts(budget)?;
            let mut nc = std::mem::take(&mut t);
            nc.push(Self::token_child(name));
            let node = self.direct_node_with_budget(IDENTIFIER, NodeFlags::NONE, nc, budget);
            node.push_to(&mut children, FIELD_NAME);
        }
        // Consume `extends` clause raw until `{`.
        while !budget.is_halted()
            && !self.cursor.at_eof()
            && !self.at("{")
            && matches!(
                self.cursor.peek_text(0),
                Some("extends" | "implements") | Some(_)
            )
        {
            if self.line_break_before() {
                break;
            }
            let (t, tok) = self.next_green_trivia(budget)?;
            t.append_to(&mut children);
            children.push(Self::token_child(tok));
        }
        if self.at("{")
            && let Some(body) =
                self.build_raw_balanced_node(budget, "{", "}", CLASS_BODY, FIELD_BODY)
        {
            body.push_to(&mut children, FIELD_BODY);
        }
        let _ = buffer;
        Some(self.make_node(budget, CLASS_EXPRESSION, NodeFlags::NONE, children))
    }
}
