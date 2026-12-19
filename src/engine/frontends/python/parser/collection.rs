use super::*;

impl<'a> PyParser<'a> {
    pub(super) fn build_primary(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        if budget.is_halted() || self.cursor.at_eof() {
            return None;
        }
        let token = self.cursor.peek(0)?;
        let text = self.cursor.token_text(token);
        match token.kind {
            TOK_IDENT => {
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
                while self.cursor.peek(0).is_some_and(|t| t.kind == TOK_STRING) {
                    if let Some((t, next)) = self.next_green_trivia(budget) {
                        t.append_to(&mut children);
                        children.push(Self::token_child(next));
                    }
                }
                Some(self.make_node(budget, STRING, NodeFlags::NONE, children))
            }
            TOK_KEYWORD => match text {
                "True" | "False" | "None" => {
                    let (mut children, tok) = self.next_green_parts(budget)?;
                    children.push(Self::token_child(tok));
                    Some(self.make_node(budget, LITERAL, NodeFlags::NONE, children))
                }
                _ => {
                    let (mut children, tok) = self.next_green_parts(budget)?;
                    children.push(Self::token_child(tok));
                    Some(self.make_node(budget, IDENTIFIER, NodeFlags::NONE, children))
                }
            },
            TOK_PUNCT => match text {
                "..." => {
                    let (mut children, tok) = self.next_green_parts(budget)?;
                    children.push(Self::token_child(tok));
                    Some(self.make_node(budget, LITERAL, NodeFlags::NONE, children))
                }
                "(" => self.build_parenthesized(buffer, budget),
                "[" => self.build_list(buffer, budget),
                "{" => self.build_dictionary_or_set(buffer, budget),
                _ => {
                    let (mut children, tok) = self.next_green_parts(budget)?;
                    let span = tok.span;
                    children.push(Self::token_child(tok));
                    self.diagnostic(buffer, budget, DiagnosticKind::UnexpectedToken, span);
                    Some(self.make_node(budget, ERROR, NodeFlags::ERROR, children))
                }
            },
            _ => {
                let (mut children, tok) = self.next_green_parts(budget)?;
                let span = tok.span;
                children.push(Self::token_child(tok));
                self.diagnostic(buffer, budget, DiagnosticKind::UnexpectedToken, span);
                Some(self.make_node(budget, ERROR, NodeFlags::ERROR, children))
            }
        }
    }
    pub(super) fn build_parenthesized(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        let (mut children, open) = self.next_green_parts(budget)?;
        children.push(Self::token_child(open));
        if self.at(")") {
            let (t, close) = self.next_green_trivia(budget)?;
            t.append_to(&mut children);
            children.push(Self::token_child(close));
            return Some(self.make_node(budget, TUPLE, NodeFlags::NONE, children));
        }
        let mut is_tuple = false;
        if let Some(expr) = self.build_expression(budget, 0) {
            expr.push_to(&mut children, FIELD_VALUE);
            if self.at_comp_for() {
                let clause = self.build_comprehension_clause(buffer, budget)?;
                clause.push_to(&mut children, 0);
                if self.at(")") {
                    if let Some((t, close)) = self.next_green_trivia(budget) {
                        t.append_to(&mut children);
                        children.push(Self::token_child(close));
                    }
                } else {
                    self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
                }
                return Some(self.make_node(
                    budget,
                    GENERATOR_EXPRESSION,
                    NodeFlags::NONE,
                    children,
                ));
            }
        }
        while self.at(",") && !budget.is_halted() {
            is_tuple = true;
            let (t, comma) = self.next_green_trivia(budget)?;
            t.append_to(&mut children);
            children.push(Self::token_child(comma));
            if self.at(")") {
                break;
            }
            if let Some(expr) = self.build_expression(budget, 0) {
                expr.push_to(&mut children, FIELD_VALUE);
            }
        }
        if self.at(")") {
            if let Some((t, close)) = self.next_green_trivia(budget) {
                t.append_to(&mut children);
                children.push(Self::token_child(close));
            }
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
        }
        let kind = if is_tuple {
            TUPLE
        } else {
            PARENTHESIZED_EXPRESSION
        };
        Some(self.make_node(budget, kind, NodeFlags::NONE, children))
    }
    pub(super) fn build_list(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        let (mut children, open) = self.next_green_parts(budget)?;
        children.push(Self::token_child(open));
        let mut is_comprehension = false;
        while !budget.is_halted() && !self.cursor.at_eof() && !self.at("]") {
            if self.at("*") {
                let (t, star) = self.next_green_trivia(budget)?;
                t.append_to(&mut children);
                children.push(Self::token_child(star));
                if let Some(value) = self.build_expression(budget, 0) {
                    value.push_to(&mut children, FIELD_VALUE);
                }
            } else if let Some(value) = self.build_expression(budget, 0) {
                value.push_to(&mut children, FIELD_VALUE);
            } else {
                break;
            }
            if self.at_comp_for() {
                let clause = self.build_comprehension_clause(buffer, budget)?;
                clause.push_to(&mut children, 0);
                is_comprehension = true;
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
        let kind = if is_comprehension {
            LIST_COMPREHENSION
        } else {
            LIST
        };
        Some(self.make_node(budget, kind, NodeFlags::NONE, children))
    }
    pub(super) fn build_dictionary_or_set(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        let (mut children, open) = self.next_green_parts(budget)?;
        children.push(Self::token_child(open));
        let mut is_dict = false;
        let mut is_comprehension = false;
        while !budget.is_halted() && !self.cursor.at_eof() && !self.at("}") {
            if self.at("**") {
                is_dict = true;
                let (t, op) = self.next_green_trivia(budget)?;
                t.append_to(&mut children);
                children.push(Self::token_child(op));
                if let Some(v) = self.build_expression(budget, 0) {
                    v.push_to(&mut children, FIELD_VALUE);
                }
            } else if let Some(key) = self.build_expression(budget, 0) {
                if self.at(":") {
                    is_dict = true;
                    let (t, colon) = self.next_green_trivia(budget)?;
                    let mut pair = key.into_children(FIELD_KEY);
                    t.append_to(&mut pair);
                    pair.push(Self::token_child(colon));
                    if let Some(value) = self.build_expression(budget, 0) {
                        value.push_to(&mut pair, FIELD_VALUE);
                    }
                    let _ = budget.node();
                    crate::engine::frontends::common::finish_direct_node(
                        crate::engine::frontends::python::PAIR,
                        NodeFlags::NONE,
                        pair,
                    )
                    .push_to(&mut children, 0);
                } else {
                    key.push_to(&mut children, FIELD_VALUE);
                }
            } else {
                break;
            }
            if self.at_comp_for() {
                if let Some(clause) = self.build_comprehension_clause(buffer, budget) {
                    clause.push_to(&mut children, 0);
                }
                is_comprehension = true;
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
        if self.at("}") {
            if let Some((t, close)) = self.next_green_trivia(budget) {
                t.append_to(&mut children);
                children.push(Self::token_child(close));
            }
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
        }
        let kind = if is_comprehension {
            if is_dict {
                DICTIONARY_COMPREHENSION
            } else {
                LIST_COMPREHENSION
            }
        } else if is_dict {
            DICTIONARY
        } else {
            SET
        };
        Some(self.make_node(budget, kind, NodeFlags::NONE, children))
    }
    pub(super) fn build_comprehension_clause(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        let mut children = Vec::new();
        while (self.at("for") || self.at("if") || (self.at("async") && self.at_n(1, "for")))
            && !budget.is_halted()
        {
            if self.at("async") && self.at_n(1, "for") {
                let (t, tok) = self.next_green_trivia(budget)?;
                t.append_to(&mut children);
                children.push(Self::token_child(tok));
            }
            let is_for = self.at("for");
            let (t, kw) = self.next_green_trivia(budget)?;
            t.append_to(&mut children);
            children.push(Self::token_child(kw));
            if is_for {
                // `for` consumed; parse target until `in`.
                while !budget.is_halted() && !self.cursor.at_eof() && !self.at("in") {
                    if let Some(target) = self.build_precedence(buffer, budget, 4) {
                        target.push_to(&mut children, FIELD_TARGET);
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
                if self.at("in") {
                    let (t, in_tok) = self.next_green_trivia(budget)?;
                    t.append_to(&mut children);
                    children.push(Self::token_child(in_tok));
                }
                if let Some(iter) = self.build_or_test(buffer, budget) {
                    iter.push_to(&mut children, FIELD_ITERABLE);
                }
            } else {
                // `if` clause consumed; parse condition.
                if let Some(cond) = self.build_or_test(buffer, budget) {
                    cond.push_to(&mut children, FIELD_CONDITION);
                }
            }
        }
        if children.is_empty() {
            None
        } else {
            Some(self.make_node(budget, COMPREHENSION_CLAUSE, NodeFlags::NONE, children))
        }
    }
    pub(super) fn build_raw_balanced_node(
        &mut self,
        budget: &mut ParseBudget,
        open: &str,
        close: &str,
        kind: NodeKindId,
    ) -> Option<BuiltNode> {
        if !self.at(open) {
            return None;
        }
        let mut children = Vec::new();
        let mut depth = 0i32;
        loop {
            if budget.is_halted() || self.cursor.at_eof() {
                break;
            }
            if self.at(open) {
                depth += 1;
            } else if self.at(close) {
                depth -= 1;
            }
            let Some((t, tok)) = self.next_green_trivia(budget) else {
                break;
            };
            t.append_to(&mut children);
            children.push(Self::token_child(tok));
            if depth == 0 {
                break;
            }
        }
        Some(self.make_node(budget, kind, NodeFlags::NONE, children))
    }
}
