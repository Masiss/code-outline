use super::*;

impl<'a> JsParser<'a> {
    /// Full-syntax function/method/arrow bodies parse nested statements into
    /// the CoreTree so nested declarations and queries are visible; summary
    /// and projected plans retain the compact raw-block path.
    pub(super) fn build_function_body_block(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        field: FieldId,
    ) -> Option<BuiltNode> {
        if !self.full_syntax || self.summary {
            return self.build_raw_block_node(budget, field);
        }
        let mut scratch = EventBuffer::new();
        let before = self.cursor.source_pos();
        self.parse_function_body(&mut scratch, budget, field);
        if self.cursor.source_pos() == before {
            return None;
        }
        let node = crate::engine::events::event_buffer_to_green(&scratch).ok()?;
        let _ = buffer;
        Some(BuiltNode::from_parts(
            crate::engine::tree::Leading::None,
            node,
        ))
    }
}
