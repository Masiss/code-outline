//! Statement/control-flow parsing for the shared structural body post-pass.

use super::structural::StructuralKeyword;
use super::structural_parse::{Ast, StructuralParser};
use crate::engine::schema::NodeKindId;

impl<'a, 'l> StructuralParser<'a, 'l> {
    pub(super) fn parse_block_at(&self, open: usize) -> Option<(Ast, usize)> {
        if self.text(open) != Some("{") {
            return None;
        }
        let mut pos = open + 1;
        let mut statements = Vec::new();
        while pos < self.syntax.len() {
            if self.text(pos) == Some("}") {
                let ast = self.ast(self.kinds.block, open, pos, statements);
                return Some((ast, pos + 1));
            }
            let (statement, next) = self.parse_statement(pos)?;
            if next <= pos {
                return None;
            }
            statements.push(statement);
            pos = next;
        }
        None
    }

    fn parse_statement(&self, pos: usize) -> Option<(Ast, usize)> {
        let text = self.text(pos)?;
        if text == "{" {
            return self.parse_block_at(pos);
        }
        if text == ";" {
            let ast = self.ast(self.kinds.expression_statement, pos, pos, Vec::new());
            return Some((ast, pos + 1));
        }
        if let Some(keyword) = self.language.keyword(text) {
            return match keyword {
                StructuralKeyword::If => self.parse_if(pos),
                StructuralKeyword::While => self.parse_while(pos),
                StructuralKeyword::For => self.parse_for(pos),
                StructuralKeyword::Return => {
                    self.parse_return_like(pos, self.kinds.return_statement)
                }
                StructuralKeyword::Throw => self.parse_return_like(pos, self.kinds.throw_statement),
                StructuralKeyword::Break => self.parse_break_like(pos, self.kinds.break_statement),
                StructuralKeyword::Continue => {
                    self.parse_break_like(pos, self.kinds.continue_statement)
                }
                StructuralKeyword::Do => self
                    .kinds
                    .do_while_statement
                    .and_then(|kind| self.parse_do_while(pos, kind))
                    .or_else(|| self.parse_simple_statement(pos)),
                StructuralKeyword::Switch => self
                    .kinds
                    .switch_statement
                    .and_then(|kind| self.parse_switch(pos, kind))
                    .or_else(|| self.parse_simple_statement(pos)),
                StructuralKeyword::Try => self
                    .kinds
                    .try_statement
                    .and_then(|kind| self.parse_try(pos, kind))
                    .or_else(|| self.parse_simple_statement(pos)),
                StructuralKeyword::Loop => self
                    .kinds
                    .loop_expression
                    .and_then(|kind| self.parse_loop(pos, kind))
                    .or_else(|| self.parse_simple_statement(pos)),
                StructuralKeyword::Match => self
                    .kinds
                    .match_expression
                    .and_then(|kind| self.parse_match(pos, kind))
                    .or_else(|| self.parse_simple_statement(pos)),
                StructuralKeyword::Else => self.parse_simple_statement(pos),
            };
        }
        self.parse_simple_statement(pos)
    }

    /// Parse a control-flow header, retaining unparsed header tokens while
    /// still structuring the body when the header is not a plain expression.
    fn parse_condition(&self, pos: usize) -> Option<(Option<Ast>, usize)> {
        if pos >= self.syntax.len() {
            return None;
        }
        if self.language.parenthesized_control_headers() {
            if self.text(pos) != Some("(") {
                return None;
            }
            let close = self.find_matching(pos, "(", ")")?;
            let condition = (close > pos + 1)
                .then(|| self.parse_expr_exact(pos + 1, close))
                .flatten();
            Some((condition, close + 1))
        } else {
            let brace = self.find_top_level_brace(pos)?;
            if brace == pos {
                return None;
            }
            let condition = self.parse_expr_exact(pos, brace);
            Some((condition, brace))
        }
    }

    fn parse_if(&self, start: usize) -> Option<(Ast, usize)> {
        let (condition, after_cond) = self.parse_condition(start + 1)?;
        let (consequence, after_consequence) = self.parse_statement(after_cond)?;
        let mut children = Vec::new();
        if let Some(condition) = condition {
            children.push(condition);
        }
        children.push(consequence);
        let mut next = after_consequence;
        if self.text(next).and_then(|text| self.language.keyword(text))
            == Some(StructuralKeyword::Else)
        {
            let (alternative, after_else) = self.parse_statement(next + 1)?;
            children.push(alternative);
            next = after_else;
        }
        let ast = self.ast(self.kinds.if_statement, start, next - 1, children);
        Some((ast, next))
    }

    fn parse_while(&self, start: usize) -> Option<(Ast, usize)> {
        let (condition, after_cond) = self.parse_condition(start + 1)?;
        let (body, next) = self.parse_statement(after_cond)?;
        let mut children = Vec::new();
        if let Some(condition) = condition {
            children.push(condition);
        }
        children.push(body);
        let ast = self.ast(self.kinds.while_statement, start, next - 1, children);
        Some((ast, next))
    }

    fn parse_for(&self, start: usize) -> Option<(Ast, usize)> {
        if self.language.parenthesized_control_headers() {
            if self.text(start + 1) != Some("(") {
                return None;
            }
            let close = self.find_matching(start + 1, "(", ")")?;
            let (body, next) = self.parse_statement(close + 1)?;
            let ast = self.ast(self.kinds.for_statement, start, next - 1, vec![body]);
            Some((ast, next))
        } else {
            let brace = self.find_top_level_brace(start + 1)?;
            let (body, next) = self.parse_statement(brace)?;
            let ast = self.ast(self.kinds.for_statement, start, next - 1, vec![body]);
            Some((ast, next))
        }
    }

    fn parse_do_while(&self, start: usize, kind: NodeKindId) -> Option<(Ast, usize)> {
        let (body, after_body) = self.parse_statement(start + 1)?;
        if self
            .text(after_body)
            .and_then(|text| self.language.keyword(text))
            != Some(StructuralKeyword::While)
        {
            return None;
        }
        let (condition, after_cond) = self.parse_condition(after_body + 1)?;
        let mut next = after_cond;
        if self.text(next) == Some(";") {
            next += 1;
        }
        let mut children = vec![body];
        if let Some(condition) = condition {
            children.push(condition);
        }
        let ast = self.ast(kind, start, next - 1, children);
        Some((ast, next))
    }

    fn parse_switch(&self, start: usize, kind: NodeKindId) -> Option<(Ast, usize)> {
        let case_kind = self.kinds.case_clause?;
        let (condition, open) = self.parse_condition(start + 1)?;
        if self.text(open) != Some("{") {
            return None;
        }
        let close = self.find_matching(open, "{", "}")?;
        let mut children = Vec::new();
        if let Some(condition) = condition {
            children.push(condition);
        }
        let mut pos = open + 1;
        while pos < close {
            let label = self.text(pos)?;
            if !matches!(label, "case" | "default") {
                let (statement, next) = self.parse_statement(pos)?;
                if next <= pos {
                    return None;
                }
                children.push(statement);
                pos = next;
                continue;
            }
            let label_start = pos;
            let colon = self.find_case_colon(pos, close)?;
            let mut statements = Vec::new();
            let mut cursor = colon + 1;
            while cursor < close && !matches!(self.text(cursor), Some("case" | "default")) {
                let (statement, next) = self.parse_statement(cursor)?;
                if next <= cursor {
                    return None;
                }
                statements.push(statement);
                cursor = next;
            }
            let end = if cursor > colon + 1 {
                cursor - 1
            } else {
                colon
            };
            let clause = self.ast(case_kind, label_start, end, statements);
            children.push(clause);
            pos = cursor;
        }
        let ast = self.ast(kind, start, close, children);
        Some((ast, close + 1))
    }

    fn parse_try(&self, start: usize, kind: NodeKindId) -> Option<(Ast, usize)> {
        let catch_kind = self.kinds.catch_clause?;
        let open = self.find_top_level_brace(start + 1)?;
        let (try_block, mut next) = self.parse_statement(open)?;
        let mut children = vec![try_block];
        loop {
            match self.text(next) {
                Some("catch") => {
                    let catch_start = next;
                    let block_open = self.find_top_level_brace(next + 1)?;
                    let (block, after) = self.parse_statement(block_open)?;
                    let clause = self.ast(catch_kind, catch_start, after - 1, vec![block]);
                    children.push(clause);
                    next = after;
                }
                Some("finally") => {
                    let block_open = self.find_top_level_brace(next + 1)?;
                    let (block, after) = self.parse_statement(block_open)?;
                    children.push(block);
                    next = after;
                }
                _ => break,
            }
        }
        let ast = self.ast(kind, start, next - 1, children);
        Some((ast, next))
    }

    fn parse_loop(&self, start: usize, kind: NodeKindId) -> Option<(Ast, usize)> {
        let (body, next) = self.parse_statement(start + 1)?;
        let ast = self.ast(kind, start, next - 1, vec![body]);
        Some((ast, next))
    }

    fn parse_match(&self, start: usize, kind: NodeKindId) -> Option<(Ast, usize)> {
        let arm_kind = self.kinds.match_arm?;
        let open = self.find_top_level_brace(start + 1)?;
        let scrutinee = (open > start + 1)
            .then(|| self.parse_expr_exact(start + 1, open))
            .flatten();
        let close = self.find_matching(open, "{", "}")?;
        let mut children = Vec::new();
        if let Some(scrutinee) = scrutinee {
            children.push(scrutinee);
        }
        let mut pos = open + 1;
        while pos < close {
            let (arm, next) = self.parse_match_arm(pos, close, arm_kind)?;
            if next <= pos {
                return None;
            }
            children.push(arm);
            pos = next;
        }
        let ast = self.ast(kind, start, close, children);
        Some((ast, close + 1))
    }

    fn parse_match_arm(
        &self,
        start: usize,
        limit: usize,
        arm_kind: NodeKindId,
    ) -> Option<(Ast, usize)> {
        let (arrow, consumed) = self.find_match_arrow(start, limit)?;
        let value_start = arrow + consumed;
        if value_start >= limit {
            return None;
        }
        if self.text(value_start) == Some("{") {
            let (value, after) = self.parse_statement(value_start)?;
            let mut next = after;
            if self.text(next) == Some(",") {
                next += 1;
            }
            let arm = self.ast(arm_kind, start, next - 1, vec![value]);
            return Some((arm, next));
        }
        let end = self
            .find_top_level_comma(value_start, limit)
            .unwrap_or(limit);
        let value = self.parse_expr_exact(value_start, end);
        let next = if end < limit && self.text(end) == Some(",") {
            end + 1
        } else {
            end
        };
        let children = value.into_iter().collect();
        let arm = self.ast(arm_kind, start, next - 1, children);
        Some((arm, next))
    }

    fn parse_return_like(&self, start: usize, kind: NodeKindId) -> Option<(Ast, usize)> {
        let (expr_end, next) = self.statement_boundary(start + 1)?;
        let value = (expr_end > start + 1)
            .then(|| self.parse_expr_exact(start + 1, expr_end))
            .flatten();
        let ast = self.ast(
            kind,
            start,
            next.saturating_sub(1),
            value.into_iter().collect(),
        );
        Some((ast, next))
    }

    fn parse_break_like(&self, start: usize, kind: NodeKindId) -> Option<(Ast, usize)> {
        let (_, next) = self.statement_boundary(start + 1)?;
        let ast = self.ast(kind, start, next.saturating_sub(1), Vec::new());
        Some((ast, next))
    }

    fn parse_simple_statement(&self, start: usize) -> Option<(Ast, usize)> {
        let (expr_end, next) = self.statement_boundary(start)?;
        if expr_end <= start {
            return None;
        }
        if let Some(expression) = self.parse_expr_exact(start, expr_end) {
            let ast = self.ast(
                self.kinds.expression_statement,
                start,
                next.saturating_sub(1),
                vec![expression],
            );
            return Some((ast, next));
        }
        if let Some(eq) = self.find_top_level_assignment(start, expr_end)
            && eq > start
            && eq + 1 < expr_end
        {
            let initializer = self.parse_expr_exact(eq + 1, expr_end);
            let ast = self.ast(
                self.kinds.local_declaration,
                start,
                next.saturating_sub(1),
                initializer.into_iter().collect(),
            );
            return Some((ast, next));
        }
        let tokens = expr_end.saturating_sub(start);
        let kind = if tokens >= 2 && !self.looks_like_expression_prefix(start) {
            self.kinds.local_declaration
        } else {
            self.kinds.expression_statement
        };
        let ast = self.ast(kind, start, next.saturating_sub(1), Vec::new());
        Some((ast, next))
    }

    fn looks_like_expression_prefix(&self, start: usize) -> bool {
        self.text(start).is_some_and(|text| {
            matches!(
                text,
                "(" | "[" | "!" | "~" | "-" | "+" | "++" | "--" | "*" | "&"
            )
        })
    }

    /// Return (expression end, next statement index). A statement ends at the
    /// next top-level `;`, or before the enclosing block's closing `}` for
    /// semicolon-free languages.
    fn statement_boundary(&self, start: usize) -> Option<(usize, usize)> {
        let mut paren = 0i32;
        let mut bracket = 0i32;
        let mut brace = 0i32;
        let mut pos = start;
        while pos < self.syntax.len() {
            let text = self.syntax[pos].text;
            match text {
                "(" => paren += 1,
                ")" => paren -= 1,
                "[" => bracket += 1,
                "]" => bracket -= 1,
                "{" => brace += 1,
                "}" => {
                    if paren == 0 && bracket == 0 && brace == 0 {
                        return Some((pos, pos));
                    }
                    brace -= 1;
                }
                ";" if paren == 0 && bracket == 0 && brace == 0 => {
                    return Some((pos, pos + 1));
                }
                _ => {}
            }
            pos += 1;
        }
        Some((self.syntax.len(), self.syntax.len()))
    }

    fn find_case_colon(&self, start: usize, limit: usize) -> Option<usize> {
        let mut paren = 0i32;
        let mut bracket = 0i32;
        let mut brace = 0i32;
        let mut ternary = 0i32;
        for pos in start..limit {
            match self.syntax[pos].text {
                "(" => paren += 1,
                ")" => paren -= 1,
                "[" => bracket += 1,
                "]" => bracket -= 1,
                "{" => brace += 1,
                "}" => brace -= 1,
                "?" if !matches!(self.text(pos + 1), Some("." | "?")) => ternary += 1,
                ":" if paren == 0 && bracket == 0 && brace == 0 => {
                    if ternary > 0 {
                        ternary -= 1;
                    } else {
                        return Some(pos);
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn find_match_arrow(&self, start: usize, limit: usize) -> Option<(usize, usize)> {
        let mut paren = 0i32;
        let mut bracket = 0i32;
        let mut brace = 0i32;
        let mut pos = start;
        while pos < limit {
            if paren == 0
                && bracket == 0
                && brace == 0
                && let Some((operator, consumed)) = self.operator_at(pos, limit)
                && operator == "=>"
            {
                return Some((pos, consumed));
            }
            match self.syntax[pos].text {
                "(" => paren += 1,
                ")" => paren -= 1,
                "[" => bracket += 1,
                "]" => bracket -= 1,
                "{" => brace += 1,
                "}" => brace -= 1,
                _ => {}
            }
            pos += 1;
        }
        None
    }

    fn find_top_level_comma(&self, start: usize, limit: usize) -> Option<usize> {
        let mut paren = 0i32;
        let mut bracket = 0i32;
        let mut brace = 0i32;
        for pos in start..limit {
            match self.syntax[pos].text {
                "(" => paren += 1,
                ")" => paren -= 1,
                "[" => bracket += 1,
                "]" => bracket -= 1,
                "{" => brace += 1,
                "}" => brace -= 1,
                "," if paren == 0 && bracket == 0 && brace == 0 => return Some(pos),
                _ => {}
            }
        }
        None
    }

    fn find_top_level_assignment(&self, start: usize, end: usize) -> Option<usize> {
        let mut depth = 0i32;
        let mut pos = start;
        while pos < end {
            if let Some((operator, consumed)) = self.operator_at(pos, end) {
                if depth == 0 && operator == "=" {
                    return Some(pos);
                }
                for token in &self.syntax[pos..pos + consumed] {
                    match token.text {
                        "(" | "[" | "{" => depth += 1,
                        ")" | "]" | "}" => depth -= 1,
                        _ => {}
                    }
                }
                pos += consumed;
            } else {
                pos += 1;
            }
        }
        None
    }

    fn find_top_level_brace(&self, start: usize) -> Option<usize> {
        let mut paren = 0i32;
        let mut bracket = 0i32;
        for pos in start..self.syntax.len() {
            match self.syntax[pos].text {
                "(" => paren += 1,
                ")" => paren -= 1,
                "[" => bracket += 1,
                "]" => bracket -= 1,
                "{" if paren == 0 && bracket == 0 => return Some(pos),
                _ => {}
            }
        }
        None
    }
}
