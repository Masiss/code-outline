use super::*;

impl<'a> JsParser<'a> {
    pub(in crate::engine::frontends::javascript) fn build_expression(
        &mut self,
        budget: &mut ParseBudget,
        min_precedence: u8,
    ) -> Option<BuiltNode> {
        if budget.is_halted() || self.cursor.at_eof() {
            return None;
        }
        let mut scratch = EventBuffer::new();
        self.build_precedence(&mut scratch, budget, min_precedence)
    }
    pub(in crate::engine::frontends::javascript) fn build_precedence(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        min_precedence: u8,
    ) -> Option<BuiltNode> {
        if !budget.enter_depth() {
            return None;
        }
        let result = self.build_precedence_inner(buffer, budget, min_precedence);
        budget.leave_depth();
        result
    }
    fn build_precedence_inner(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        min_precedence: u8,
    ) -> Option<BuiltNode> {
        let mut left = self.build_prefix(buffer, budget)?;
        loop {
            if budget.is_halted() || self.cursor.at_eof() {
                break;
            }
            let Some(op_text) = self.cursor.peek_text(0) else {
                break;
            };
            // Arrow function after parenthesized params or identifier.
            if op_text == "=>" && min_precedence <= 1 {
                let mut children = left.into_children(FIELD_PARAMETERS);
                let (trivia, arrow) = self.next_green_trivia(budget)?;
                trivia.append_to(&mut children);
                children.push(Self::token_child(arrow));
                if self.at("{") {
                    if let Some(body) = self.build_raw_block_node(budget, FIELD_BODY) {
                        body.push_to(&mut children, FIELD_BODY);
                    }
                } else if let Some(body) = self.build_precedence(buffer, budget, 0) {
                    body.push_to(&mut children, FIELD_BODY);
                }
                left = self.make_node(budget, ARROW_FUNCTION, NodeFlags::NONE, children);
                continue;
            }
            let Some((precedence, right_assoc, is_assignment, is_conditional)) =
                operator_info(op_text)
            else {
                break;
            };
            if precedence < min_precedence {
                break;
            }
            // Stop expression at linebreak for ASI unless operator clearly
            // continues (operators do continue per JS semantics).
            if op_text == "?" && is_conditional {
                let (trivia, question) = self.next_green_trivia(budget)?;
                let consequent = self.build_precedence(buffer, budget, 0)?;
                let mut colon_children = Vec::new();
                if self.at(":")
                    && let Some((t, colon)) = self.next_green_trivia(budget)
                {
                    t.append_to(&mut colon_children);
                    colon_children.push(Self::token_child(colon));
                }
                let alternative = self.build_precedence(buffer, budget, precedence)?;
                let mut children = left.into_children(FIELD_CONDITION);
                trivia.append_to(&mut children);
                children.push(Self::token_child(question));
                consequent.push_to(&mut children, FIELD_CONSEQUENT);
                children.append(&mut colon_children);
                alternative.push_to(&mut children, FIELD_ALTERNATIVE);
                left = self.make_node(budget, CONDITIONAL_EXPRESSION, NodeFlags::NONE, children);
                continue;
            }
            let (trivia, op_token) = self.next_green_trivia(budget)?;
            let right = self.build_precedence(
                buffer,
                budget,
                if right_assoc {
                    precedence
                } else {
                    precedence + 1
                },
            )?;
            let mut children = left.into_children(FIELD_LEFT);
            trivia.append_to(&mut children);
            children.push(Self::token_child(op_token));
            right.push_to(&mut children, FIELD_RIGHT);
            let kind = if is_assignment {
                ASSIGNMENT_EXPRESSION
            } else {
                BINARY_EXPRESSION
            };
            left = self.make_node(budget, kind, NodeFlags::NONE, children);
        }
        Some(left)
    }
    pub(in crate::engine::frontends::javascript) fn build_prefix(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        if !budget.enter_depth() {
            return None;
        }
        let result = self.build_prefix_inner(buffer, budget);
        budget.leave_depth();
        result
    }
    fn build_prefix_inner(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        if budget.is_halted() {
            return None;
        }
        let text = self.cursor.peek_text(0)?;
        if matches!(
            text,
            "!" | "~" | "+" | "-" | "typeof" | "void" | "delete" | "await" | "yield" | "++" | "--"
        ) {
            let (mut children, op) = self.next_green_parts(budget)?;
            children.push(Self::token_child(op));
            if text == "yield"
                && self.at("*")
                && let Some(op) = self.consume_green_into(&mut children, budget)
            {
                let _ = op;
            }
            let operand = self.build_prefix(buffer, budget)?;
            operand.push_to(&mut children, FIELD_ARGUMENTS);
            let kind = if matches!(text, "++" | "--") {
                UPDATE_EXPRESSION
            } else {
                UNARY_EXPRESSION
            };
            return Some(self.make_node(budget, kind, NodeFlags::NONE, children));
        }
        self.build_postfix_and_primary(buffer, budget)
    }
    pub(in crate::engine::frontends::javascript) fn build_postfix_and_primary(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        let mut node = self.build_primary(buffer, budget)?;
        if node.kind() == ARROW_FUNCTION {
            return Some(node);
        }
        loop {
            if budget.is_halted() || self.cursor.at_eof() {
                break;
            }
            let Some(text) = self.cursor.peek_text(0) else {
                break;
            };
            match text {
                "<" if self.type_arguments_before_call() => {
                    let mut children = node.into_children(0);
                    if let Some(params) =
                        self.build_raw_balanced_node(budget, "<", ">", TYPE_PARAMETERS, 0)
                    {
                        params.push_to(&mut children, 0);
                    }
                    node = self.make_node(budget, TYPE_ANNOTATION, NodeFlags::NONE, children);
                    continue;
                }
                _ if self.cursor.peek(0).is_some_and(|t| t.kind == TOK_TEMPLATE) => {
                    let (trivia, mut template) = self.next_green_trivia(budget)?;
                    template.flags = TokenFlags(template.flags.0 & !TokenFlags::OPAQUE.0);
                    let mut children = node.into_children(FIELD_CALLEE);
                    trivia.append_to(&mut children);
                    children.push(Self::token_child(template));
                    node = self.make_node(budget, CALL_EXPRESSION, NodeFlags::NONE, children);
                }
                "(" => {
                    let (trivia, open) = self.next_green_trivia(budget)?;
                    let mut children = node.into_children(FIELD_CALLEE);
                    trivia.append_to(&mut children);
                    children.push(Self::token_child(open));
                    let mut args_children = Vec::new();
                    while !budget.is_halted() && !self.cursor.at_eof() && !self.at(")") {
                        if self.at("...") {
                            let (mut st, spread) = self.next_green_parts(budget)?;
                            let expr = self.build_precedence(buffer, budget, 0)?;
                            let mut spread_children = std::mem::take(&mut st);
                            spread_children.push(Self::token_child(spread));
                            expr.push_to(&mut spread_children, FIELD_VALUE);
                            crate::engine::frontends::common::finish_direct_node(
                                SPREAD_ELEMENT,
                                NodeFlags::NONE,
                                spread_children,
                            )
                            .push_to(&mut args_children, 0);
                        } else if let Some(arg) = self.build_precedence(buffer, budget, 0) {
                            arg.push_to(&mut args_children, 0);
                        } else {
                            break;
                        }
                        if self.at(",") {
                            let (t, comma) = self.next_green_trivia(budget)?;
                            t.append_to(&mut args_children);
                            args_children.push(Self::token_child(comma));
                            continue;
                        }
                        break;
                    }
                    let args_node = {
                        let _ = budget.node();
                        crate::engine::frontends::common::finish_direct_node(
                            ARGUMENTS,
                            NodeFlags::NONE,
                            args_children,
                        )
                    };
                    args_node.push_to(&mut children, FIELD_ARGUMENTS);
                    if self.at(")") {
                        if let Some((t, close)) = self.next_green_trivia(budget) {
                            t.append_to(&mut children);
                            children.push(Self::token_child(close));
                        }
                    } else {
                        self.recover_here(
                            &mut EventBuffer::new(),
                            budget,
                            DiagnosticKind::UnclosedDelimiter,
                        );
                        let _ = budget.tokens(1);
                        children.push(GreenChild::Token(GreenToken::new(
                            TOK_PUNCT,
                            0,
                            TokenFlags::MISSING | TokenFlags::SYNTHETIC,
                        )));
                    }
                    node = self.make_node(budget, CALL_EXPRESSION, NodeFlags::NONE, children);
                }
                "." | "?." => {
                    let (trivia, op) = self.next_green_trivia(budget)?;
                    if text == "?." && self.at("(") {
                        let mut children = node.into_children(FIELD_CALLEE);
                        trivia.append_to(&mut children);
                        children.push(Self::token_child(op));
                        let (t, open) = self.next_green_trivia(budget)?;
                        t.append_to(&mut children);
                        children.push(Self::token_child(open));
                        let mut args_children = Vec::new();
                        while !budget.is_halted() && !self.cursor.at_eof() && !self.at(")") {
                            if self.at("...") {
                                let (mut st, spread) = self.next_green_parts(budget)?;
                                let expr = self.build_precedence(buffer, budget, 0)?;
                                let mut spread_children = std::mem::take(&mut st);
                                spread_children.push(Self::token_child(spread));
                                expr.push_to(&mut spread_children, FIELD_VALUE);
                                crate::engine::frontends::common::finish_direct_node(
                                    SPREAD_ELEMENT,
                                    NodeFlags::NONE,
                                    spread_children,
                                )
                                .push_to(&mut args_children, 0);
                            } else if let Some(arg) = self.build_precedence(buffer, budget, 0) {
                                arg.push_to(&mut args_children, 0);
                            } else {
                                break;
                            }
                            if self.at(",") {
                                let (t, comma) = self.next_green_trivia(budget)?;
                                t.append_to(&mut args_children);
                                args_children.push(Self::token_child(comma));
                                continue;
                            }
                            break;
                        }
                        let args_node = {
                            let _ = budget.node();
                            crate::engine::frontends::common::finish_direct_node(
                                ARGUMENTS,
                                NodeFlags::NONE,
                                args_children,
                            )
                        };
                        args_node.push_to(&mut children, FIELD_ARGUMENTS);
                        if self.at(")") {
                            if let Some((t, close)) = self.next_green_trivia(budget) {
                                t.append_to(&mut children);
                                children.push(Self::token_child(close));
                            }
                        } else {
                            self.recover_here(
                                &mut EventBuffer::new(),
                                budget,
                                DiagnosticKind::UnclosedDelimiter,
                            );
                            let _ = budget.tokens(1);
                            children.push(GreenChild::Token(GreenToken::new(
                                TOK_PUNCT,
                                0,
                                TokenFlags::MISSING | TokenFlags::SYNTHETIC,
                            )));
                        }
                        node = self.make_node(budget, CALL_EXPRESSION, NodeFlags::NONE, children);
                        continue;
                    }
                    let mut children = node.into_children(FIELD_OBJECT);
                    trivia.append_to(&mut children);
                    children.push(Self::token_child(op));
                    if text == "?." && self.at("[") {
                        let (t, open) = self.next_green_trivia(budget)?;
                        t.append_to(&mut children);
                        children.push(Self::token_child(open));
                        if let Some(index) = self.build_precedence(buffer, budget, 0) {
                            index.push_to(&mut children, FIELD_INDEX);
                        }
                        if self.at("]") {
                            if let Some((t, close)) = self.next_green_trivia(budget) {
                                t.append_to(&mut children);
                                children.push(Self::token_child(close));
                            }
                        } else {
                            self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
                        }
                        node =
                            self.make_node(budget, SUBSCRIPT_EXPRESSION, NodeFlags::NONE, children);
                        continue;
                    }
                    if self.peek_ident_at(0) {
                        let mut prop_children = Vec::new();
                        if let Some((t, ident)) = self.next_green_trivia(budget) {
                            t.append_to(&mut prop_children);
                            prop_children.push(Self::token_child(ident));
                        }
                        let prop = crate::engine::frontends::common::finish_direct_node_with_budget(
                            IDENTIFIER,
                            NodeFlags::NONE,
                            prop_children,
                            budget,
                        );
                        prop.push_to(&mut children, FIELD_PROPERTY);
                    } else {
                        let prop = self.missing_node(budget, buffer, IDENTIFIER);
                        prop.push_to(&mut children, FIELD_PROPERTY);
                    }
                    node = self.make_node(budget, MEMBER_EXPRESSION, NodeFlags::NONE, children);
                }
                "[" => {
                    let (trivia, open) = self.next_green_trivia(budget)?;
                    let mut children = node.into_children(FIELD_OBJECT);
                    trivia.append_to(&mut children);
                    children.push(Self::token_child(open));
                    if let Some(index) = self.build_precedence(buffer, budget, 0) {
                        index.push_to(&mut children, FIELD_INDEX);
                    }
                    if self.at("]") {
                        if let Some((t, close)) = self.next_green_trivia(budget) {
                            t.append_to(&mut children);
                            children.push(Self::token_child(close));
                        }
                    } else {
                        self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
                    }
                    node = self.make_node(budget, SUBSCRIPT_EXPRESSION, NodeFlags::NONE, children);
                }
                "++" | "--" => {
                    let (trivia, op) = self.next_green_trivia(budget)?;
                    let mut children = node.into_children(FIELD_ARGUMENTS);
                    trivia.append_to(&mut children);
                    children.push(Self::token_child(op));
                    node = self.make_node(budget, UPDATE_EXPRESSION, NodeFlags::NONE, children);
                }
                "!" if self.cursor.peek_text(1) != Some("=") => {
                    let (trivia, op) = self.next_green_trivia(budget)?;
                    let mut children = node.into_children(FIELD_LEFT);
                    trivia.append_to(&mut children);
                    children.push(Self::token_child(op));
                    node = self.make_node(budget, TYPE_ANNOTATION, NodeFlags::NONE, children);
                }
                "as" | "satisfies" if self.cursor.peek(0).is_some_and(|t| t.kind == TOK_IDENT) => {
                    let (trivia, op) = self.next_green_trivia(budget)?;
                    let mut children = node.into_children(FIELD_LEFT);
                    trivia.append_to(&mut children);
                    children.push(Self::token_child(op));
                    let mut type_children = Vec::new();
                    let (mut angle, mut paren, mut bracket, mut brace) = (0i32, 0i32, 0i32, 0i32);
                    let mut last = "";
                    while let Some(next) = self.cursor.peek_text(0) {
                        let at_top = angle == 0 && paren == 0 && bracket == 0 && brace == 0;
                        if !type_children.is_empty() && at_top {
                            if matches!(
                                next,
                                "," | ";"
                                    | ")"
                                    | "]"
                                    | "}"
                                    | "?"
                                    | "="
                                    | "&&"
                                    | "||"
                                    | "??"
                                    | "+"
                                    | "-"
                                    | "*"
                                    | "/"
                                    | "%"
                                    | "=="
                                    | "==="
                                    | "!="
                                    | "!=="
                                    | "instanceof"
                                    | "in"
                            ) {
                                break;
                            }
                            if self.line_break_before()
                                && !matches!(
                                    next,
                                    "|" | "&" | "extends" | "keyof" | "typeof" | "infer"
                                )
                                && !matches!(
                                    last,
                                    "|" | "&"
                                        | "extends"
                                        | "<"
                                        | ","
                                        | ":"
                                        | "?"
                                        | "=>"
                                        | "keyof"
                                        | "typeof"
                                )
                            {
                                break;
                            }
                        }
                        last = next;
                        match next {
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
                        let (t, tok) = self.next_green_trivia(budget)?;
                        t.append_to(&mut type_children);
                        type_children.push(Self::token_child(tok));
                        if type_children.len() > 4096 {
                            break;
                        }
                    }
                    let ty = crate::engine::frontends::common::finish_direct_node(
                        TYPE_ANNOTATION,
                        NodeFlags::NONE,
                        type_children,
                    );
                    ty.push_to(&mut children, FIELD_RIGHT);
                    node = self.make_node(budget, BINARY_EXPRESSION, NodeFlags::NONE, children);
                }
                _ => break,
            }
        }
        Some(node)
    }
}

/// JS/TS infix operator precedence and associativity:
/// (precedence, right_associative, is_assignment, is_conditional).
fn operator_info(text: &str) -> Option<(u8, bool, bool, bool)> {
    let info = match text {
        "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "**=" | "&&=" | "||=" | "??=" | "&=" | "|="
        | "^=" | "<<=" | ">>=" | ">>>=" => (1, true, true, false),
        "?" => (1, true, false, true),
        "??" => (2, false, false, false),
        "||" => (3, false, false, false),
        "&&" => (4, false, false, false),
        "|" => (5, false, false, false),
        "^" => (6, false, false, false),
        "&" => (7, false, false, false),
        "==" | "!=" | "===" | "!==" => (8, false, false, false),
        "<" | ">" | "<=" | ">=" | "instanceof" | "in" => (9, false, false, false),
        "<<" | ">>" | ">>>" => (10, false, false, false),
        "+" | "-" => (11, false, false, false),
        "*" | "/" | "%" => (12, false, false, false),
        "**" => (13, true, false, false),
        _ => return None,
    };
    Some(info)
}
