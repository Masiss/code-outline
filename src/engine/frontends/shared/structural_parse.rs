//! Shared structural statement/expression parser over flattened body tokens.

use super::structural::{StructuralKeyword, StructuralKinds, StructuralLanguage};
use crate::engine::schema::{NodeKindId, TokenFlags};

#[derive(Clone, Copy)]
pub(super) struct FlatToken<'a> {
    pub(super) kind: u16,
    pub(super) width: u32,
    pub(super) flags: TokenFlags,
    pub(super) text: &'a str,
}

#[derive(Clone, Debug)]
pub(super) struct Ast {
    pub kind: NodeKindId,
    pub start_flat: usize,
    pub end_flat: usize,
    pub children: Vec<Ast>,
}

#[derive(Clone, Copy)]
pub(super) struct SyntaxAtom<'a> {
    pub(super) flat: usize,
    pub(super) text: &'a str,
}

pub(super) struct StructuralParser<'a, 'l> {
    pub(super) syntax: Vec<SyntaxAtom<'a>>,
    pub(super) kinds: StructuralKinds,
    pub(super) language: &'l dyn StructuralLanguage,
}

const OPERATORS: &[&str] = &[
    ">>>=", "<<=", ">>=", "??=", "&&=", "||=", "===", "!==", "<=>", "...", "..=", "->*", ">>>",
    "++", "--", "&&", "||", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=",
    "<<", ">>", "??", "?.", "..", "->", "::", "=>", "+", "-", "*", "/", "%", "&", "|", "^", "!",
    "~", "=", "<", ">", "?", ":", ".", "(", ")", "[", "]", "{", "}", ";", ",",
];

impl<'a, 'l> StructuralParser<'a, 'l> {
    pub(super) fn new(
        _source: &'a str,
        flat: &[FlatToken<'a>],
        syntax_indices: &[usize],
        kinds: StructuralKinds,
        language: &'l dyn StructuralLanguage,
    ) -> Self {
        let syntax = syntax_indices
            .iter()
            .map(|&flat_index| SyntaxAtom {
                flat: flat_index,
                text: flat[flat_index].text,
            })
            .collect();
        Self {
            syntax,
            kinds,
            language,
        }
    }

    pub(super) fn text(&self, index: usize) -> Option<&'a str> {
        self.syntax.get(index).map(|atom| atom.text)
    }

    fn ast(&self, kind: NodeKindId, start: usize, end: usize, children: Vec<Ast>) -> Ast {
        Ast {
            kind,
            start_flat: self.syntax[start].flat,
            end_flat: self.syntax[end].flat,
            children,
        }
    }

    pub(super) fn ast_from_flat(
        &self,
        kind: NodeKindId,
        start_flat: usize,
        end_flat: usize,
        children: Vec<Ast>,
    ) -> Ast {
        Ast {
            kind,
            start_flat,
            end_flat,
            children,
        }
    }

    fn is_op_text(text: &str) -> bool {
        text.chars().all(|ch| {
            !ch.is_alphanumeric() && ch != '_' && ch != '"' && ch != '\'' && !ch.is_whitespace()
        }) && !text.is_empty()
    }

    pub(super) fn operator_at(&self, pos: usize, hi: usize) -> Option<(&'static str, usize)> {
        if pos >= hi {
            return None;
        }
        let first = self.syntax[pos];
        if !Self::is_op_text(first.text) {
            return None;
        }
        let mut joined = String::from(first.text);
        let mut used = 1usize;
        let limit = hi.min(pos + 4);
        while pos + used < limit {
            let prev = self.syntax[pos + used - 1];
            let next = self.syntax[pos + used];
            if next.flat != prev.flat + 1 || !Self::is_op_text(next.text) {
                break;
            }
            joined.push_str(next.text);
            used += 1;
        }
        for operator in OPERATORS {
            if joined.starts_with(operator) {
                let mut count = 0usize;
                let mut length = 0usize;
                while count < used && length < operator.len() {
                    length += self.syntax[pos + count].text.len();
                    count += 1;
                }
                if length == operator.len() {
                    return Some((operator, count));
                }
            }
        }
        None
    }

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
                _ => self.parse_simple_statement(pos),
            };
        }
        self.parse_simple_statement(pos)
    }

    fn parse_condition(&self, pos: usize) -> Option<(Ast, usize)> {
        if pos >= self.syntax.len() {
            return None;
        }
        if self.language.parenthesized_control_headers() {
            if self.text(pos) != Some("(") {
                return None;
            }
            let close = self.find_matching(pos, "(", ")")?;
            if close == pos + 1 {
                return None;
            }
            let condition = self.parse_expr_exact(pos + 1, close)?;
            Some((condition, close + 1))
        } else {
            let brace = self.find_top_level_brace(pos)?;
            if brace == pos {
                return None;
            }
            let condition = self.parse_expr_exact(pos, brace)?;
            Some((condition, brace))
        }
    }

    fn parse_if(&self, start: usize) -> Option<(Ast, usize)> {
        let (condition, after_cond) = self.parse_condition(start + 1)?;
        let (consequence, after_consequence) = self.parse_statement(after_cond)?;
        let mut children = vec![condition, consequence];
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
        let ast = self.ast(
            self.kinds.while_statement,
            start,
            next - 1,
            vec![condition, body],
        );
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

    fn parse_return_like(&self, start: usize, kind: NodeKindId) -> Option<(Ast, usize)> {
        let boundary = self.find_statement_end(start + 1);
        let (expr_end, next) = match boundary {
            Some(semi) => (semi, semi + 1),
            None => (self.syntax.len(), self.syntax.len()),
        };
        let children = if expr_end > start + 1 {
            vec![self.parse_expr_exact(start + 1, expr_end)?]
        } else {
            Vec::new()
        };
        let ast = self.ast(kind, start, next - 1, children);
        Some((ast, next))
    }

    fn parse_break_like(&self, start: usize, kind: NodeKindId) -> Option<(Ast, usize)> {
        let next = match self.find_statement_end(start + 1) {
            Some(semi) => semi + 1,
            None => self.syntax.len(),
        };
        let ast = self.ast(kind, start, next - 1, Vec::new());
        Some((ast, next))
    }

    fn parse_simple_statement(&self, start: usize) -> Option<(Ast, usize)> {
        let semi = self.find_statement_end(start);
        let (expr_end, next) = match semi {
            Some(index) => (index, index + 1),
            None => {
                if !self.language.parenthesized_control_headers() {
                    (self.syntax.len(), self.syntax.len())
                } else {
                    return None;
                }
            }
        };
        if expr_end <= start {
            return None;
        }
        if let Some(expression) = self.parse_expr_exact(start, expr_end) {
            let ast = self.ast(
                self.kinds.expression_statement,
                start,
                next - 1,
                vec![expression],
            );
            return Some((ast, next));
        }
        if let Some(eq) = self.find_top_level_assignment(start, expr_end)
            && eq > start
            && eq + 1 < expr_end
        {
            let initializer = self.parse_expr_exact(eq + 1, expr_end)?;
            let ast = self.ast(
                self.kinds.local_declaration,
                start,
                next - 1,
                vec![initializer],
            );
            return Some((ast, next));
        }
        let tokens = expr_end.saturating_sub(start);
        if tokens >= 2 && !self.looks_like_expression_prefix(start) {
            let ast = self.ast(self.kinds.local_declaration, start, next - 1, Vec::new());
            return Some((ast, next));
        }
        None
    }

    fn looks_like_expression_prefix(&self, start: usize) -> bool {
        self.text(start).is_some_and(|text| {
            matches!(
                text,
                "(" | "[" | "!" | "~" | "-" | "+" | "++" | "--" | "*" | "&"
            )
        })
    }

    fn find_statement_end(&self, start: usize) -> Option<usize> {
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
                        return None;
                    }
                    brace -= 1;
                }
                ";" if paren == 0 && bracket == 0 && brace == 0 => return Some(pos),
                _ => {}
            }
            pos += 1;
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

    pub(super) fn find_matching(
        &self,
        open: usize,
        open_text: &str,
        close_text: &str,
    ) -> Option<usize> {
        let mut depth = 0i32;
        for pos in open..self.syntax.len() {
            let text = self.syntax[pos].text;
            if text == open_text {
                depth += 1;
            } else if text == close_text {
                depth -= 1;
                if depth == 0 {
                    return Some(pos);
                }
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
