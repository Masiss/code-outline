use super::core::JsParser;
use super::*;

impl<'a> JsParser<'a> {
    pub(super) fn consume_type_angle_group(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) {
        self.open(buffer, budget, TYPE_PARAMETERS, 0, NodeFlags::NONE);
        if self.at("<") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
            self.close(buffer);
            return;
        }
        let mut depth = 1i32;
        while !budget.is_halted() && !self.cursor.at_eof() && depth > 0 {
            let text = self.cursor.peek_text(0).unwrap_or("");
            let (step, decrement) = match text {
                "<" => (1, 0),
                "<<" => (1, 0),
                ">" => (0, 1),
                ">>" => (0, 2),
                ">>>" => (0, 3),
                _ => (0, 0),
            };
            if self.consume(buffer, budget).is_none() {
                break;
            }
            depth += step - decrement;
        }
        if depth > 0 {
            self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
        }
        self.close(buffer);
    }
    pub(super) fn parse_type_annotation(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
    ) {
        self.open(buffer, budget, TYPE_ANNOTATION, field, NodeFlags::NONE);
        self.consume(buffer, budget);
        self.consume_type_until_boundary(buffer, budget);
        self.close(buffer);
    }

    pub(in crate::engine::frontends::javascript) fn parse_member_body(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        kind: NodeKindId,
        field: FieldId,
    ) {
        self.open(buffer, budget, kind, field, NodeFlags::NONE);
        if self.at("{") {
            self.consume(buffer, budget);
        } else {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
        while !budget.is_halted() && !self.cursor.at_eof() && !self.at("}") {
            if self.at(";") || self.at(",") {
                self.consume(buffer, budget);
                continue;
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
    }

    pub(super) fn consume_type_until_boundary(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) {
        let mut angle = 0i32;
        let mut paren = 0i32;
        let mut bracket = 0i32;
        let mut brace = 0i32;
        let mut consumed = 0usize;
        let mut last = "";
        let mut pending_conditional = false;
        while !budget.is_halted() && !self.cursor.at_eof() {
            let next = self.cursor.peek_text(0).unwrap_or("");
            let at_top = angle == 0 && paren == 0 && bracket == 0 && brace == 0;
            if consumed > 0 && at_top {
                if matches!(next, "," | ";" | "=" | ")" | "]" | "}") {
                    break;
                }
                if self.line_break_before() {
                    let continues = matches!(
                        next,
                        "|" | "&" | "?" | ":" | "extends" | "keyof" | "typeof" | "infer" | "is"
                    ) || matches!(
                        last,
                        "|" | "&"
                            | "?"
                            | ":"
                            | "extends"
                            | "="
                            | "<"
                            | ","
                            | "("
                            | "["
                            | "=>"
                            | "keyof"
                            | "typeof"
                            | "infer"
                    );
                    if !continues {
                        break;
                    }
                }
            }
            if at_top && matches!(next, "extends" | "?") {
                pending_conditional = next == "extends";
            }
            let type_literal_context = !at_top
                || consumed == 0
                || matches!(
                    last,
                    ":" | "="
                        | "|"
                        | "&"
                        | "<"
                        | ","
                        | "("
                        | "["
                        | "?"
                        | "extends"
                        | "=>"
                        | "keyof"
                        | "typeof"
                        | "infer"
                        | "is"
                );
            if self.typescript && next == "{" && type_literal_context {
                self.parse_member_body(buffer, budget, TYPE_LITERAL, 0);
                consumed += 1;
                last = "}";
                continue;
            }
            if at_top
                && next == "{"
                && consumed > 0
                && !matches!(
                    last,
                    ":" | "="
                        | "|"
                        | "&"
                        | "<"
                        | ","
                        | "("
                        | "["
                        | "?"
                        | "extends"
                        | "=>"
                        | "keyof"
                        | "typeof"
                        | "infer"
                        | "is"
                )
            {
                break;
            }
            if matches!(next, ";" | "=") && at_top {
                break;
            }
            last = next;
            match next {
                "<" => angle += 1,
                ">" => angle = (angle - 1).max(0),
                ">>" => angle = (angle - 2).max(0),
                ">>>" => angle = (angle - 3).max(0),
                "(" => paren += 1,
                ")" => {
                    if paren == 0 {
                        break;
                    }
                    paren -= 1;
                }
                "[" => bracket += 1,
                "]" => {
                    if bracket == 0 {
                        break;
                    }
                    bracket -= 1;
                }
                "{" => brace += 1,
                "}" => {
                    if brace == 0 {
                        break;
                    }
                    brace -= 1;
                }
                _ => {}
            }
            if self.consume(buffer, budget).is_none() {
                break;
            }
            consumed += 1;
        }
        if angle > 0 || paren > 0 || bracket > 0 || brace > 0 {
            self.recover_here(buffer, budget, DiagnosticKind::UnclosedDelimiter);
        } else if consumed == 0
            || pending_conditional
            || (consumed > 0
                && self.cursor.at_eof()
                && matches!(
                    last,
                    "|" | "&"
                        | "?"
                        | ":"
                        | "extends"
                        | "="
                        | "<"
                        | ","
                        | "("
                        | "["
                        | "=>"
                        | "keyof"
                        | "typeof"
                        | "infer"
                ))
        {
            self.recover_here(buffer, budget, DiagnosticKind::MissingToken);
        }
    }
}
