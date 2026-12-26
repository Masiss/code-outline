use super::*;

impl<'a> PyParser<'a> {
    pub(super) fn build_expression(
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
    pub(super) fn build_or_test(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        let mut left = self.build_precedence(buffer, budget, 2)?;
        while self.at("or") && !budget.is_halted() {
            let (trivia, op) = self.next_green_trivia(budget)?;
            let right = self.build_precedence(buffer, budget, 2)?;
            let mut children = left.into_children(FIELD_LEFT);
            trivia.append_to(&mut children);
            children.push(Self::token_child(op));
            right.push_to(&mut children, FIELD_RIGHT);
            left = self.make_node(budget, BINARY_OPERATOR, NodeFlags::NONE, children);
        }
        Some(left)
    }
    pub(super) fn build_tuple_expression(&mut self, budget: &mut ParseBudget) -> Option<BuiltNode> {
        self.build_tuple_expression_prec(budget, 0)
    }
    pub(super) fn build_tuple_expression_prec(
        &mut self,
        budget: &mut ParseBudget,
        precedence: u8,
    ) -> Option<BuiltNode> {
        let first = self.build_expression(budget, precedence)?;
        if !self.at(",") {
            return Some(first);
        }
        let mut children = first.into_children(0);
        while self.at(",") && !budget.is_halted() {
            let (trivia, comma) = self.next_green_trivia(budget)?;
            trivia.append_to(&mut children);
            children.push(Self::token_child(comma));
            if self.line_break_before()
                || self.at_kind(TOK_DEDENT)
                || self.at_kind(TOK_INDENT)
                || matches!(
                    self.cursor.peek_text(0),
                    Some(
                        ")" | "]"
                            | "}"
                            | ":"
                            | ";"
                            | "="
                            | "+="
                            | "-="
                            | "*="
                            | "/="
                            | "//="
                            | "%="
                            | "**="
                            | "&="
                            | "|="
                            | "^="
                            | ">>="
                            | "<<="
                            | "@="
                            | "for"
                            | "in"
                    )
                )
            {
                break;
            }
            if let Some(next) = self.build_expression(budget, precedence) {
                next.push_to(&mut children, 0);
            } else {
                break;
            }
        }
        Some(self.make_node(budget, TUPLE, NodeFlags::NONE, children))
    }
    pub(super) fn build_precedence(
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
            if budget.is_halted() || self.cursor.at_eof() || self.line_break_before() {
                break;
            }
            let Some(op_text) = self.cursor.peek_text(0) else {
                break;
            };
            // Python conditional expression: `a if cond else b`.
            if op_text == "if" && min_precedence <= 1 {
                let (trivia, if_tok) = self.next_green_trivia(budget)?;
                let condition = self.build_precedence(buffer, budget, 1)?;
                let mut else_children = Vec::new();
                if self.at("else") {
                    if let Some((t, else_tok)) = self.next_green_trivia(budget) {
                        t.append_to(&mut else_children);
                        else_children.push(Self::token_child(else_tok));
                    }
                } else {
                    self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
                }
                let alternative = self.build_precedence(buffer, budget, 1)?;
                let mut ordered = left.into_children(FIELD_CONSEQUENT);
                trivia.append_to(&mut ordered);
                ordered.push(Self::token_child(if_tok));
                condition.push_to(&mut ordered, FIELD_CONDITION);
                ordered.append(&mut else_children);
                alternative.push_to(&mut ordered, FIELD_ALTERNATIVE);
                left = self.make_node(budget, CONDITIONAL_EXPRESSION, NodeFlags::NONE, ordered);
                continue;
            }
            // Walrus assignment expression: `name := value`.
            if op_text == ":=" && min_precedence == 0 {
                let (op_trivia, op_tok) = self.next_green_trivia(budget)?;
                let right = self.build_precedence(buffer, budget, 0)?;
                let mut children = left.into_children(FIELD_TARGET);
                op_trivia.append_to(&mut children);
                children.push(Self::token_child(op_tok));
                right.push_to(&mut children, FIELD_VALUE);
                left = self.make_node(budget, ASSIGNMENT_EXPRESSION, NodeFlags::NONE, children);
                continue;
            }
            // Compound comparisons: `not in`, `is not`.
            let (precedence, right_assoc, comp_count) = match operator_info(op_text) {
                Some(info) => info,
                None => break,
            };
            if precedence < min_precedence {
                break;
            }
            let next_text = if matches!(op_text, "not" | "is") {
                self.cursor.peek_text(1)
            } else {
                None
            };
            if op_text == "not" && next_text != Some("in") {
                break;
            }
            if op_text == "is" && next_text == Some("in") {
                break;
            }
            let op_count = if (op_text == "not" && next_text == Some("in"))
                || (op_text == "is" && next_text == Some("not"))
            {
                2
            } else {
                1
            };
            let right_min = if right_assoc {
                precedence
            } else {
                precedence + 1
            };
            let mut children = left.into_children(FIELD_LEFT);
            for _ in 0..op_count {
                let (t, tok) = self.next_green_trivia(budget)?;
                t.append_to(&mut children);
                children.push(Self::token_child(tok));
            }
            let right = self.build_precedence(buffer, budget, right_min)?;
            right.push_to(&mut children, FIELD_RIGHT);
            let _ = comp_count;
            left = self.make_node(budget, BINARY_OPERATOR, NodeFlags::NONE, children);
        }
        Some(left)
    }
    pub(super) fn build_prefix(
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
        if budget.is_halted() || self.cursor.at_eof() {
            return None;
        }
        let text = self.cursor.peek_text(0)?;
        match text {
            "not" | "+" | "-" | "~" => {
                let (mut children, op) = self.next_green_parts(budget)?;
                children.push(Self::token_child(op));
                let operand = self.build_precedence(buffer, budget, 11)?;
                operand.push_to(&mut children, FIELD_VALUE);
                return Some(self.make_node(budget, UNARY_OPERATOR, NodeFlags::NONE, children));
            }
            "*" | "**" => {
                let (mut children, op) = self.next_green_parts(budget)?;
                children.push(Self::token_child(op));
                let operand = self.build_precedence(buffer, budget, 10)?;
                operand.push_to(&mut children, FIELD_VALUE);
                return Some(self.make_node(budget, UNARY_OPERATOR, NodeFlags::NONE, children));
            }
            "await" => {
                let (mut children, op) = self.next_green_parts(budget)?;
                children.push(Self::token_child(op));
                let operand = self.build_precedence(buffer, budget, 10)?;
                operand.push_to(&mut children, FIELD_VALUE);
                return Some(self.make_node(budget, AWAIT_EXPRESSION, NodeFlags::NONE, children));
            }
            "lambda" => {
                let (mut children, kw) = self.next_green_parts(budget)?;
                children.push(Self::token_child(kw));
                if !self.at(":") {
                    let mut params = Vec::new();
                    while !budget.is_halted() && !self.cursor.at_eof() && !self.at(":") {
                        if self.at("(") || self.at("[") || self.at("{") {
                            let open = self.cursor.peek_text(0).unwrap_or("(");
                            let close = match open {
                                "(" => ")",
                                "[" => "]",
                                _ => "}",
                            };
                            let node = self.build_raw_balanced_node(
                                budget,
                                open,
                                close,
                                PARENTHESIZED_EXPRESSION,
                            )?;
                            node.push_to(&mut params, 0);
                        } else {
                            let (t, tok) = self.next_green_trivia(budget)?;
                            t.append_to(&mut params);
                            params.push(Self::token_child(tok));
                        }
                    }
                    if !params.is_empty() {
                        crate::engine::frontends::common::finish_direct_node(
                            PARAMETERS,
                            NodeFlags::NONE,
                            params,
                        )
                        .push_to(&mut children, FIELD_PARAMETERS);
                    }
                }
                if self.at(":") {
                    let (t, colon) = self.next_green_trivia(budget)?;
                    t.append_to(&mut children);
                    children.push(Self::token_child(colon));
                }
                if let Some(body) = self.build_precedence(buffer, budget, 0) {
                    body.push_to(&mut children, FIELD_BODY);
                }
                return Some(self.make_node(budget, LAMBDA, NodeFlags::NONE, children));
            }
            "yield" => {
                let (mut children, kw) = self.next_green_parts(budget)?;
                children.push(Self::token_child(kw));
                if self.at("from") {
                    let (t, from) = self.next_green_trivia(budget)?;
                    t.append_to(&mut children);
                    children.push(Self::token_child(from));
                }
                if !self.line_break_before()
                    && !self.at(")")
                    && !self.at("]")
                    && let Some(value) = self.build_expression(budget, 0)
                {
                    value.push_to(&mut children, FIELD_VALUE);
                }
                return Some(self.make_node(budget, LITERAL, NodeFlags::NONE, children));
            }
            _ => {}
        }
        self.build_postfix_and_primary(buffer, budget)
    }
    pub(super) fn build_postfix_and_primary(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        let mut node = self.build_primary(buffer, budget)?;
        loop {
            if budget.is_halted() || self.cursor.at_eof() || self.line_break_before() {
                break;
            }
            if self.at("(") {
                let (mut children, open) = self.next_green_parts(budget)?;
                let mut call_children = node.into_children(FIELD_FUNCTION);
                call_children.append(&mut children);
                call_children.push(Self::token_child(open));
                let mut args_children = Vec::new();
                while !budget.is_halted() && !self.cursor.at_eof() && !self.at(")") {
                    if self.at(",") {
                        let (t, comma) = self.next_green_trivia(budget)?;
                        t.append_to(&mut args_children);
                        args_children.push(Self::token_child(comma));
                        continue;
                    }
                    if self.at("*") || self.at("**") {
                        let (t, star) = self.next_green_trivia(budget)?;
                        t.append_to(&mut args_children);
                        args_children.push(Self::token_child(star));
                        if let Some(value) = self.build_precedence(buffer, budget, 0) {
                            value.push_to(&mut args_children, FIELD_VALUE);
                        }
                    } else if self
                        .cursor
                        .peek(0)
                        .is_some_and(|t| matches!(t.kind, TOK_IDENT | TOK_KEYWORD))
                        && self.at_n(1, "=")
                    {
                        let mut kw_children = Vec::new();
                        let ident = self.build_primary(buffer, budget);
                        if let Some(ident) = ident {
                            ident.push_to(&mut kw_children, FIELD_NAME);
                        }
                        let (t, eq) = self.next_green_trivia(budget)?;
                        t.append_to(&mut kw_children);
                        kw_children.push(Self::token_child(eq));
                        if let Some(value) = self.build_precedence(buffer, budget, 0) {
                            value.push_to(&mut kw_children, FIELD_VALUE);
                        }
                        let _ = budget.node();
                        crate::engine::frontends::common::finish_direct_node(
                            KEYWORD_ARGUMENT,
                            NodeFlags::NONE,
                            kw_children,
                        )
                        .push_to(&mut args_children, 0);
                    } else if let Some(arg) = self.build_precedence(buffer, budget, 0) {
                        arg.push_to(&mut args_children, 0);
                        if self.at_comp_for() {
                            if let Some(clause) = self.build_comprehension_clause(buffer, budget) {
                                clause.push_to(&mut args_children, 0);
                            }
                            break;
                        }
                    } else {
                        break;
                    }
                    if self.at(",") {
                        let (t, comma) = self.next_green_trivia(budget)?;
                        t.append_to(&mut args_children);
                        args_children.push(Self::token_child(comma));
                    } else {
                        break;
                    }
                }
                let _ = budget.node();
                let args_node = crate::engine::frontends::common::finish_direct_node(
                    crate::engine::frontends::python::PARAMETERS,
                    NodeFlags::NONE,
                    args_children,
                );
                args_node.push_to(&mut call_children, FIELD_ARGUMENTS);
                if self.at(")") {
                    if let Some((t, close)) = self.next_green_trivia(budget) {
                        t.append_to(&mut call_children);
                        call_children.push(Self::token_child(close));
                    }
                } else {
                    self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
                }
                node = self.make_node(budget, CALL, NodeFlags::NONE, call_children);
            } else if self.at(".") {
                let (trivia, dot) = self.next_green_trivia(budget)?;
                let mut children = node.into_children(FIELD_OBJECT);
                trivia.append_to(&mut children);
                children.push(Self::token_child(dot));
                if self
                    .cursor
                    .peek(0)
                    .is_some_and(|t| matches!(t.kind, TOK_IDENT | TOK_KEYWORD))
                {
                    let (mut t, ident) = self.next_green_parts(budget)?;
                    let mut ic = std::mem::take(&mut t);
                    ic.push(Self::token_child(ident));
                    let attr = crate::engine::frontends::common::finish_direct_node_with_budget(
                        IDENTIFIER,
                        NodeFlags::NONE,
                        ic,
                        budget,
                    );
                    attr.push_to(&mut children, FIELD_ATTRIBUTE);
                } else {
                    self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
                }
                node = self.make_node(budget, ATTRIBUTE, NodeFlags::NONE, children);
            } else if self.at("[") {
                let (trivia, open) = self.next_green_trivia(budget)?;
                let mut children = node.into_children(FIELD_OBJECT);
                trivia.append_to(&mut children);
                children.push(Self::token_child(open));
                while !budget.is_halted() && !self.cursor.at_eof() && !self.at("]") {
                    if let Some(index) = self.build_slice_or_expression(buffer, budget) {
                        index.push_to(&mut children, FIELD_INDEX);
                    } else {
                        break;
                    }
                    if self.at(",") {
                        let (t, comma) = self.next_green_trivia(budget)?;
                        t.append_to(&mut children);
                        children.push(Self::token_child(comma));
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
                node = self.make_node(budget, SUBSCRIPT, NodeFlags::NONE, children);
            } else {
                break;
            }
        }
        Some(node)
    }
    pub(super) fn build_slice_or_expression(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        let mut is_slice = false;
        let mut children = Vec::new();
        if !self.at(":")
            && !self.at("]")
            && !self.at(",")
            && let Some(first) = self.build_expression(budget, 0)
        {
            if self.at(":") {
                is_slice = true;
            }
            first.push_to(&mut children, FIELD_VALUE);
        }
        while self.at(":") && !budget.is_halted() {
            is_slice = true;
            let (t, colon) = self.next_green_trivia(budget)?;
            t.append_to(&mut children);
            children.push(Self::token_child(colon));
            if self.at("]") || self.at(":") || self.at(",") {
                continue;
            }
            if let Some(next) = self.build_expression(budget, 0) {
                next.push_to(&mut children, FIELD_VALUE);
            }
        }
        let _ = buffer;
        if is_slice {
            Some(self.make_node(budget, SLICE, NodeFlags::NONE, children))
        } else {
            let mut prefix = crate::engine::tree::Leading::None;
            let mut node = None;
            for child in children {
                match child {
                    GreenChild::Token(token) if node.is_none() => {
                        prefix.push(GreenChild::Token(token));
                    }
                    GreenChild::Node {
                        node: child_node, ..
                    } => {
                        node = Some(child_node);
                    }
                    _ => {}
                }
            }
            node.map(|node| BuiltNode::from_parts(prefix, node))
        }
    }
}

fn operator_info(text: &str) -> Option<(u8, bool, u8)> {
    let info = match text {
        "or" => (1, false, 1),
        "and" => (2, false, 1),
        "<" | ">" | "==" | "!=" | "<=" | ">=" | "in" | "not" | "is" => (3, false, 1),
        "if" => (0, false, 0),
        "|" => (4, false, 1),
        "^" => (5, false, 1),
        "&" => (6, false, 1),
        "<<" | ">>" => (7, false, 1),
        "+" | "-" => (8, false, 1),
        "*" | "/" | "//" | "%" | "@" => (9, false, 1),
        "**" => (10, true, 1),
        _ => return None,
    };
    Some(info)
}
