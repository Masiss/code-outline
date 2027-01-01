use super::core::JsParser;
use super::*;

impl<'a> JsParser<'a> {
    pub(super) fn type_arguments_before_call(&self) -> bool {
        if !self.at("<") {
            return false;
        }
        let mut depth = 0i32;
        let mut index = 0usize;
        while let Some(text) = self.cursor.peek_text(index) {
            match text {
                "<" => depth += 1,
                ">" => depth -= 1,
                ">>" => depth -= 2,
                ">>>" => depth -= 3,
                ";" | "{" | "}" | "=>" if depth == 0 => return false,
                _ => {}
            }
            if depth <= 0 {
                return depth == 0 && self.cursor.peek_text(index + 1) == Some("(");
            }
            index += 1;
            if index > 256 {
                return false;
            }
        }
        false
    }
    pub(super) fn build_raw_balanced_node(
        &mut self,
        budget: &mut ParseBudget,
        open: &str,
        close: &str,
        kind: NodeKindId,
        _field: FieldId,
    ) -> Option<BuiltNode> {
        if !self.at(open) {
            return None;
        }
        let angle_delta = |text: Option<&str>| -> i32 {
            if open == "<" {
                match text {
                    Some("<") => 1,
                    Some(">") => -1,
                    Some(">>") => -2,
                    Some(">>>") => -3,
                    _ => 0,
                }
            } else if text == Some(open) {
                1
            } else if text == Some(close) {
                -1
            } else {
                0
            }
        };
        if self.discard_nodes {
            let mut depth = 0i32;
            loop {
                if budget.is_halted() || self.cursor.at_eof() {
                    break;
                }
                depth += angle_delta(self.cursor.peek_text(0));
                if self.next_green_parts(budget).is_none() {
                    break;
                }
                if depth <= 0 {
                    break;
                }
            }
            if depth > 0 {
                let mut scratch = EventBuffer::new();
                self.recover_here(&mut scratch, budget, DiagnosticKind::UnclosedDelimiter);
            }
            return Some(self.make_node(budget, kind, NodeFlags::NONE, Vec::new()));
        }
        let mut children = Vec::new();
        let mut depth = 0i32;
        loop {
            if budget.is_halted() || self.cursor.at_eof() {
                break;
            }
            depth += angle_delta(self.cursor.peek_text(0));
            let Some((trivia, tok)) = self.next_green_trivia(budget) else {
                break;
            };
            trivia.append_to(&mut children);
            children.push(Self::token_child(tok));
            if depth <= 0 {
                break;
            }
        }
        if depth > 0 {
            let mut scratch = EventBuffer::new();
            self.recover_here(&mut scratch, budget, DiagnosticKind::UnclosedDelimiter);
        }
        Some(self.make_node(budget, kind, NodeFlags::NONE, children))
    }
    pub(super) fn brace_opens_return_type(&self, previous: &str) -> bool {
        if !self.at("{") {
            return false;
        }
        if !matches!(
            previous,
            ":" | "|"
                | "&"
                | "="
                | "<"
                | ","
                | "?"
                | "extends"
                | "keyof"
                | "typeof"
                | "infer"
                | "is"
                | "=>"
        ) {
            return false;
        }
        let mut depth = 1i32;
        let mut index = 1usize;
        loop {
            match self.cursor.peek_text(index) {
                Some("{") => depth += 1,
                Some("}") => {
                    depth -= 1;
                    if depth == 0 {
                        index += 1;
                        break;
                    }
                }
                None => return false,
                _ => {}
            }
            index += 1;
        }
        matches!(
            self.cursor.peek_text(index),
            Some("{" | ";" | "," | "}" | ")" | "=>")
        )
    }
}
