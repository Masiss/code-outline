//! Shared expression parser for the structural body post-pass.

use super::structural_parse::{Ast, StructuralParser};

impl<'a, 'l> StructuralParser<'a, 'l> {
    pub(super) fn parse_expr_exact(&self, start: usize, end: usize) -> Option<Ast> {
        if start >= end {
            return None;
        }
        let mut cursor = ExprCursor {
            parser: self,
            pos: start,
            hi: end,
        };
        let expression = cursor.parse_assignment()?;
        if cursor.pos == end {
            Some(expression)
        } else {
            None
        }
    }

    pub(super) fn parse_comma_list(&self, start: usize, end: usize) -> Option<Vec<Ast>> {
        let mut values = Vec::new();
        let mut pos = start;
        while pos < end {
            let mut cursor = ExprCursor {
                parser: self,
                pos,
                hi: end,
            };
            let expression = cursor.parse_assignment()?;
            values.push(expression);
            pos = cursor.pos;
            if pos < end {
                if self.text(pos) != Some(",") {
                    return None;
                }
                pos += 1;
            }
        }
        Some(values)
    }
}

pub(super) struct ExprCursor<'p, 'a, 'l> {
    pub(super) parser: &'p StructuralParser<'a, 'l>,
    pub(super) pos: usize,
    pub(super) hi: usize,
}

impl<'p, 'a, 'l> ExprCursor<'p, 'a, 'l> {
    fn text(&self) -> Option<&'a str> {
        if self.pos < self.hi {
            self.parser.text(self.pos)
        } else {
            None
        }
    }

    fn op(&self) -> Option<(&'static str, usize)> {
        self.parser.operator_at(self.pos, self.hi)
    }

    pub(super) fn parse_assignment(&mut self) -> Option<Ast> {
        let left = self.parse_conditional()?;
        if let Some((operator, consumed)) = self.op()
            && matches!(
                operator,
                "=" | "+="
                    | "-="
                    | "*="
                    | "/="
                    | "%="
                    | "&="
                    | "|="
                    | "^="
                    | "<<="
                    | ">>="
                    | "??="
                    | "&&="
                    | "||="
            )
        {
            self.pos += consumed;
            let right = self.parse_assignment()?;
            let end_flat = right.end_flat;
            return Some(self.parser.ast_from_flat(
                self.parser.kinds.assignment_expression,
                left.start_flat,
                end_flat,
                vec![left, right],
            ));
        }
        Some(left)
    }

    fn parse_conditional(&mut self) -> Option<Ast> {
        let condition = self.parse_binary(0)?;
        if self.parser.language.supports_ternary()
            && self.text() == Some("?")
            && !matches!(self.parser.text(self.pos + 1), Some("." | "?"))
        {
            self.pos += 1;
            let then_expr = self.parse_assignment()?;
            if self.text() != Some(":") {
                return None;
            }
            self.pos += 1;
            let else_expr = self.parse_conditional()?;
            let end_flat = else_expr.end_flat;
            return Some(self.parser.ast_from_flat(
                self.parser.kinds.conditional_expression,
                condition.start_flat,
                end_flat,
                vec![condition, then_expr, else_expr],
            ));
        }
        Some(condition)
    }

    fn binary_precedence(operator: &str) -> Option<(u8, bool)> {
        let value = match operator {
            "||" => (3, false),
            "&&" => (4, false),
            "|" => (5, false),
            "^" => (6, false),
            "&" => (7, false),
            "==" | "!=" | "===" | "!==" => (8, false),
            "<" | ">" | "<=" | ">=" | "<=>" => (9, false),
            "<<" | ">>" | ">>>" => (10, false),
            "+" | "-" => (11, false),
            "*" | "/" | "%" => (12, false),
            "??" => (2, true),
            _ => return None,
        };
        Some(value)
    }

    fn parse_binary(&mut self, min_precedence: u8) -> Option<Ast> {
        let mut left = self.parse_unary()?;
        while let Some((operator, consumed)) = self.op() {
            let Some((precedence, right_associative)) = Self::binary_precedence(operator) else {
                break;
            };
            if precedence < min_precedence {
                break;
            }
            self.pos += consumed;
            let next_min = if right_associative {
                precedence
            } else {
                precedence + 1
            };
            let right = self.parse_binary(next_min)?;
            let end_flat = right.end_flat;
            left = self.parser.ast_from_flat(
                self.parser.kinds.binary_expression,
                left.start_flat,
                end_flat,
                vec![left, right],
            );
        }
        Some(left)
    }

    fn parse_unary(&mut self) -> Option<Ast> {
        let prefix = if let Some((operator, consumed)) = self.op() {
            if matches!(operator, "!" | "~" | "-" | "+" | "*" | "&" | "++" | "--") {
                Some((self.parser.syntax[self.pos].flat, consumed))
            } else {
                None
            }
        } else if matches!(self.text(), Some("new" | "await" | "typeof" | "sizeof")) {
            Some((self.parser.syntax[self.pos].flat, 1))
        } else {
            None
        };
        if let Some((start_flat, consumed)) = prefix {
            self.pos += consumed;
            let operand = self.parse_unary()?;
            let end_flat = operand.end_flat;
            return Some(self.parser.ast_from_flat(
                self.parser.kinds.unary_expression,
                start_flat,
                end_flat,
                vec![operand],
            ));
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Option<Ast> {
        let mut expression = self.parse_primary()?;
        let mut generic: Option<Ast> = None;
        loop {
            if self.text() == Some("(") {
                let open = self.pos;
                let close = self.parser.find_matching(open, "(", ")")?;
                if close >= self.hi {
                    return None;
                }
                let start_flat = expression.start_flat;
                let mut children = vec![expression];
                if let Some(generic) = generic.take() {
                    children.push(generic);
                }
                children.extend(self.parser.parse_comma_list(open + 1, close)?);
                let end_flat = self.parser.syntax[close].flat;
                expression = self.parser.ast_from_flat(
                    self.parser.kinds.call_expression,
                    start_flat,
                    end_flat,
                    children,
                );
                self.pos = close + 1;
                continue;
            }
            if self.text() == Some("[") {
                let open = self.pos;
                let close = self.parser.find_matching(open, "[", "]")?;
                if close >= self.hi {
                    return None;
                }
                let index = self.parser.parse_expr_exact(open + 1, close)?;
                let end_flat = self.parser.syntax[close].flat;
                let start_flat = expression.start_flat;
                let mut children = vec![expression];
                if let Some(generic) = generic.take() {
                    children.push(generic);
                }
                children.push(index);
                expression = self.parser.ast_from_flat(
                    self.parser.kinds.index_expression,
                    start_flat,
                    end_flat,
                    children,
                );
                self.pos = close + 1;
                continue;
            }
            if self.parser.language.supports_generic_arguments()
                && self.text() == Some("<")
                && self.pos > 0
                && self.parser.syntax[self.pos].flat == self.parser.syntax[self.pos - 1].flat + 1
                && generic.is_none()
                && let Some(kind) = self.parser.kinds.generic_arguments
                && let Some((arguments, after)) = self.parse_generic_arguments(self.pos, kind)
                && self.generic_postfix_follows(after)
            {
                generic = Some(arguments);
                self.pos = after;
                continue;
            }
            let Some((operator, consumed)) = self.op() else {
                break;
            };
            if operator == "::"
                && self.parser.language.supports_generic_arguments()
                && self.parser.text(self.pos + consumed) == Some("<")
                && generic.is_none()
                && let Some(kind) = self.parser.kinds.generic_arguments
                && let Some((arguments, after)) =
                    self.parse_generic_arguments(self.pos + consumed, kind)
                && self.generic_postfix_follows(after)
            {
                generic = Some(arguments);
                self.pos = after;
                continue;
            }
            match operator {
                "." | "->" | "::" | "?." => {
                    self.pos += consumed;
                    let mut post_generic = None;
                    if self.parser.language.supports_generic_arguments()
                        && self.text() == Some("<")
                        && self.pos > 0
                        && self.parser.syntax[self.pos].flat
                            == self.parser.syntax[self.pos - 1].flat + 1
                        && let Some(kind) = self.parser.kinds.generic_arguments
                        && let Some((arguments, after)) =
                            self.parse_generic_arguments(self.pos, kind)
                    {
                        post_generic = Some(arguments);
                        self.pos = after;
                    }
                    let property = self.parse_primary()?;
                    let end_flat = property.end_flat;
                    let start_flat = expression.start_flat;
                    let mut children = vec![expression];
                    if let Some(generic) = generic.take() {
                        children.push(generic);
                    }
                    if let Some(post_generic) = post_generic {
                        children.push(post_generic);
                    }
                    children.push(property);
                    expression = self.parser.ast_from_flat(
                        self.parser.kinds.member_expression,
                        start_flat,
                        end_flat,
                        children,
                    );
                }
                "++" | "--" => {
                    let end_flat = self.parser.syntax[self.pos + consumed - 1].flat;
                    let start_flat = expression.start_flat;
                    expression = self.parser.ast_from_flat(
                        self.parser.kinds.unary_expression,
                        start_flat,
                        end_flat,
                        vec![expression],
                    );
                    self.pos += consumed;
                }
                "?" if !self.parser.language.supports_ternary() => {
                    let end_flat = self.parser.syntax[self.pos].flat;
                    let start_flat = expression.start_flat;
                    let kind = self
                        .parser
                        .kinds
                        .try_expression
                        .unwrap_or(self.parser.kinds.unary_expression);
                    expression =
                        self.parser
                            .ast_from_flat(kind, start_flat, end_flat, vec![expression]);
                    self.pos += 1;
                }
                _ => break,
            }
        }
        Some(expression)
    }

    fn generic_postfix_follows(&self, pos: usize) -> bool {
        matches!(
            self.parser.text(pos),
            Some("(" | "[" | "." | ":" | "::" | "->" | "?.")
        )
    }

    fn parse_generic_arguments(
        &self,
        start: usize,
        kind: crate::engine::schema::NodeKindId,
    ) -> Option<(Ast, usize)> {
        if self.parser.text(start) != Some("<") || start >= self.hi {
            return None;
        }
        let mut depth = 0i32;
        let mut close = None;
        for pos in start..self.hi {
            let text = self.parser.syntax[pos].text;
            if matches!(
                text,
                ";" | "{"
                    | "}"
                    | "="
                    | "=="
                    | "!="
                    | "<="
                    | ">="
                    | "&&"
                    | "||"
                    | "+"
                    | "-"
                    | "/"
                    | "%"
                    | "=>"
                    | "->"
            ) {
                return None;
            }
            if text.chars().all(|ch| ch == '<' || ch == '>') {
                for ch in text.chars() {
                    if ch == '<' {
                        depth += 1;
                    } else {
                        depth -= 1;
                        if depth < 0 {
                            return None;
                        }
                        if depth == 0 {
                            close = Some(pos);
                            break;
                        }
                    }
                }
                if close.is_some() {
                    break;
                }
                continue;
            }
            if matches!(
                text,
                "(" | ")" | "[" | "]" | "," | "." | ":" | "::" | "?" | "&" | "*"
            ) {
                continue;
            }
            let first = text.chars().next()?;
            if first.is_alphanumeric() || matches!(first, '_' | '\'' | '"') {
                continue;
            }
            return None;
        }
        let close = close?;
        if close <= start + 1 {
            return None;
        }
        let ast = self.parser.ast_from_flat(
            kind,
            self.parser.syntax[start].flat,
            self.parser.syntax[close].flat,
            Vec::new(),
        );
        Some((ast, close + 1))
    }

    fn cast_operand_follows(&self, pos: usize) -> bool {
        let Some(text) = self.parser.text(pos) else {
            return false;
        };
        if matches!(
            text,
            "!" | "~" | "++" | "--" | "new" | "await" | "typeof" | "sizeof"
        ) {
            return true;
        }
        let Some(first) = text.chars().next() else {
            return false;
        };
        first == '_'
            || first.is_alphabetic()
            || first.is_ascii_digit()
            || matches!(first, '"' | '\'')
            || (first == '.' && text.chars().nth(1).is_some_and(|c| c.is_ascii_digit()))
    }

    fn looks_like_type_range(&self, start: usize, end: usize) -> bool {
        if start >= end {
            return false;
        }
        let mut angles = 0i32;
        let mut brackets = 0i32;
        let mut parens = 0i32;
        for pos in start..end {
            let text = self.parser.syntax[pos].text;
            if matches!(
                text,
                ";" | "="
                    | "?"
                    | ":"
                    | "!"
                    | "&&"
                    | "||"
                    | "=="
                    | "!="
                    | "+"
                    | "-"
                    | "/"
                    | "%"
                    | "|"
                    | "^"
                    | ","
                    | "++"
                    | "--"
            ) {
                return false;
            }
            match text {
                "<" => angles += 1,
                ">" => {
                    if angles == 0 {
                        return false;
                    }
                    angles -= 1;
                }
                "[" => brackets += 1,
                "]" => brackets -= 1,
                "(" => parens += 1,
                ")" => parens -= 1,
                _ => {}
            }
        }
        angles == 0 && brackets == 0 && parens == 0
    }

    fn parse_primary(&mut self) -> Option<Ast> {
        if let Some(ast) = super::structural_lambda::try_parse_lambda(self) {
            return Some(ast);
        }
        let text = self.text()?;
        if self
            .parser
            .language
            .is_macro_invocation(self.parser.syntax[self.pos].kind)
            && let Some(kind) = self.parser.kinds.macro_invocation
        {
            let flat = self.parser.syntax[self.pos].flat;
            let ast = self.parser.ast_from_flat(kind, flat, flat, Vec::new());
            self.pos += 1;
            return Some(ast);
        }
        if text == "(" {
            let open = self.pos;
            let close = self.parser.find_matching(open, "(", ")")?;
            if close >= self.hi || close == open + 1 {
                return None;
            }
            let inner = self.parser.parse_expr_exact(open + 1, close);
            let cast_kind = self
                .parser
                .kinds
                .cast_expression
                .filter(|_| self.parser.language.supports_prefix_cast());
            if let Some(cast_kind) = cast_kind
                && self.cast_operand_follows(close + 1)
                && (inner.is_some() || self.looks_like_type_range(open + 1, close))
            {
                let mut cursor = ExprCursor {
                    parser: self.parser,
                    pos: close + 1,
                    hi: self.hi,
                };
                let operand = cursor.parse_unary()?;
                let ast = self.parser.ast_from_flat(
                    cast_kind,
                    self.parser.syntax[open].flat,
                    operand.end_flat,
                    vec![operand],
                );
                self.pos = cursor.pos;
                return Some(ast);
            }
            let inner = inner?;
            let ast = self.parser.ast_from_flat(
                self.parser.kinds.parenthesized,
                self.parser.syntax[open].flat,
                self.parser.syntax[close].flat,
                vec![inner],
            );
            self.pos = close + 1;
            return Some(ast);
        }
        if text == "[" {
            let open = self.pos;
            let close = self.parser.find_matching(open, "[", "]")?;
            if close >= self.hi {
                return None;
            }
            let values = self.parser.parse_comma_list(open + 1, close)?;
            let ast = self.parser.ast_from_flat(
                self.parser.kinds.array,
                self.parser.syntax[open].flat,
                self.parser.syntax[close].flat,
                values,
            );
            self.pos = close + 1;
            return Some(ast);
        }
        if let Some((operator, consumed)) = self.op() {
            if matches!(operator, "(" | "[" | "{" | ")" | "]" | "}" | ";" | ",") {
                return None;
            }
            let _ = consumed;
        }
        let flat = self.parser.syntax[self.pos].flat;
        let first = text.chars().next()?;
        let kind = if matches!(first, '"' | '\'' | '`') {
            self.parser.kinds.string
        } else if first.is_ascii_digit()
            || (first == '.' && text.chars().nth(1).is_some_and(|ch| ch.is_ascii_digit()))
        {
            self.parser.kinds.number
        } else if first == '_' || first.is_alphabetic() {
            self.parser.kinds.identifier
        } else {
            return None;
        };
        let ast = self.parser.ast_from_flat(kind, flat, flat, Vec::new());
        self.pos += 1;
        Some(ast)
    }
}
