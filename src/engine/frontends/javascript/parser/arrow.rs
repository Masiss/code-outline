use super::*;

impl<'a> JsParser<'a> {
    pub(super) fn paren_starts_arrow(&self) -> bool {
        self.paren_starts_arrow_from(0)
    }
    pub(super) fn paren_starts_arrow_from(&self, start: usize) -> bool {
        if self.cursor.peek_text(start) != Some("(") {
            return false;
        }
        let mut depth = 0i32;
        let mut index = start;
        while let Some(text) = self.cursor.peek_text(index) {
            match text {
                "(" => depth += 1,
                ")" => {
                    depth -= 1;
                    if depth == 0 {
                        index += 1;
                        break;
                    }
                }
                _ => {}
            }
            index += 1;
            if index > 2048 {
                return false;
            }
        }
        match self.cursor.peek_text(index) {
            Some("=>") => return true,
            Some(":") => {}
            _ => return false,
        }
        index += 1;
        let (mut angle, mut paren, mut bracket, mut brace) = (0i32, 0i32, 0i32, 0i32);
        while let Some(text) = self.cursor.peek_text(index) {
            match text {
                "=>" if angle == 0 && paren == 0 && bracket == 0 && brace == 0 => return true,
                ";" | "=" | "," if angle == 0 && paren == 0 && bracket == 0 && brace == 0 => {
                    return false;
                }
                "<" => angle += 1,
                ">" => angle = (angle - 1).max(0),
                ">>" => angle = (angle - 2).max(0),
                ">>>" => angle = (angle - 3).max(0),
                "(" => paren += 1,
                ")" => {
                    if paren == 0 {
                        return false;
                    }
                    paren -= 1;
                }
                "[" => bracket += 1,
                "]" => bracket = (bracket - 1).max(0),
                "{" => brace += 1,
                "}" => {
                    if brace == 0 {
                        return false;
                    }
                    brace -= 1;
                }
                _ => {}
            }
            index += 1;
            if index > 4096 {
                return false;
            }
        }
        false
    }
    pub(super) fn paren_starts_arrow_after_angle(&self, start: usize) -> bool {
        if self.cursor.peek_text(start) != Some("<") {
            return false;
        }
        let mut depth = 0i32;
        let mut index = start;
        while let Some(text) = self.cursor.peek_text(index) {
            match text {
                "<" => depth += 1,
                ">" => depth -= 1,
                ">>" => depth -= 2,
                ">>>" => depth -= 3,
                _ => {}
            }
            index += 1;
            if depth <= 0 {
                return self.paren_starts_arrow_from(index);
            }
            if index > 2048 {
                return false;
            }
        }
        false
    }
    pub(super) fn build_generic_arrow(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        let angle = self.build_raw_balanced_node(budget, "<", ">", TYPE_PARAMETERS, 0)?;
        let mut children = Vec::new();
        angle.push_to(&mut children, 0);
        self.build_parenthesized_arrow_with_prefix(buffer, budget, children)
    }
    pub(super) fn build_async_generic_arrow(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        let (mut children, async_tok) = self.next_green_parts(budget)?;
        children.push(Self::token_child(async_tok));
        let angle = self.build_raw_balanced_node(budget, "<", ">", TYPE_PARAMETERS, 0)?;
        angle.push_to(&mut children, 0);
        self.build_parenthesized_arrow_with_prefix(buffer, budget, children.into_vec())
    }
    pub(super) fn build_return_type_direct(
        &mut self,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        let mut children = Vec::new();
        let (mut angle, mut paren, mut bracket, mut brace) = (0i32, 0i32, 0i32, 0i32);
        let mut guard = 0usize;
        while let Some(text) = self.cursor.peek_text(0) {
            if text == "=>" && angle == 0 && paren == 0 && bracket == 0 && brace == 0 {
                break;
            }
            guard += 1;
            if guard > 4096 {
                break;
            }
            let (trivia, tok) = self.next_green_trivia(budget)?;
            trivia.append_to(&mut children);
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
            children.push(Self::token_child(tok));
        }
        Some(self.make_node(budget, TYPE_ANNOTATION, NodeFlags::NONE, children))
    }
    pub(super) fn build_identifier_arrow_with_prefix(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        mut children: Vec<GreenChild>,
    ) -> Option<BuiltNode> {
        let (mut param_children, ident) = self.next_green_parts(budget)?;
        param_children.push(Self::token_child(ident));
        let param_node = self.direct_node_with_budget(
            IDENTIFIER,
            NodeFlags::NONE,
            std::mem::take(&mut param_children),
            budget,
        );
        param_node.push_to(&mut children, FIELD_PARAMETERS);
        let (trivia, arrow) = self.next_green_trivia(budget)?;
        trivia.append_to(&mut children);
        children.push(Self::token_child(arrow));
        if self.at("{") {
            if let Some(body) = self.build_function_body_block(buffer, budget, FIELD_BODY) {
                body.push_to(&mut children, FIELD_BODY);
            }
        } else if let Some(body) = self.build_precedence(buffer, budget, 0) {
            body.push_to(&mut children, FIELD_BODY);
        }
        Some(self.make_node(budget, ARROW_FUNCTION, NodeFlags::NONE, children))
    }

    pub(super) fn build_parenthesized_arrow(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<BuiltNode> {
        self.build_parenthesized_arrow_with_prefix(buffer, budget, Vec::new())
    }
    pub(super) fn build_parenthesized_arrow_with_prefix(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        mut children: Vec<GreenChild>,
    ) -> Option<BuiltNode> {
        let params =
            self.build_raw_balanced_node(budget, "(", ")", FORMAL_PARAMETERS, FIELD_PARAMETERS)?;
        params.push_to(&mut children, FIELD_PARAMETERS);
        if self.at(":") {
            let ret = self.build_return_type_direct(budget)?;
            ret.push_to(&mut children, FIELD_TYPE);
        }
        if !self.at("=>") {
            return None;
        }
        let (trivia, arrow) = self.next_green_trivia(budget)?;
        trivia.append_to(&mut children);
        children.push(Self::token_child(arrow));
        if self.at("{") {
            if let Some(body) = self.build_function_body_block(buffer, budget, FIELD_BODY) {
                body.push_to(&mut children, FIELD_BODY);
            }
        } else if let Some(body) = self.build_precedence(buffer, budget, 0) {
            body.push_to(&mut children, FIELD_BODY);
        }
        Some(self.make_node(budget, ARROW_FUNCTION, NodeFlags::NONE, children))
    }
}
