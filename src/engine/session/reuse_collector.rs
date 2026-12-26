//! Conservative top-level/interior statement reuse-candidate collection.

use super::super::frontend::{Frontend, ParsePlan};
use super::super::lex::LosslessToken;
use super::super::lex_incremental::ReusedTokenSegment;
use super::super::reuse::{
    ReuseCandidate, ReuseCandidates, ReuseDescriptor, ReuseUnitKind, node_leaf_tokens_match,
};
use super::super::schema::NodeFlags;
use super::super::source::Edit;
use super::super::tree::{GreenChild, GreenNode};
use crate::span::Span;
use std::sync::Arc;

pub(super) struct ReuseCollector<'a> {
    pub(super) frontend: &'a dyn Frontend,
    pub(super) plan: ParsePlan,
    pub(super) edit: &'a Edit,
    pub(super) new_source: &'a str,
    pub(super) new_tokens: &'a [LosslessToken],
    pub(super) segments: &'a [ReusedTokenSegment],
    pub(super) allow_top_items: bool,
    pub(super) candidates: &'a mut ReuseCandidates,
}

impl ReuseCollector<'_> {
    pub(super) fn visit_node(
        &mut self,
        node: &Arc<GreenNode>,
        old_span: Span,
        old_token_start: usize,
        parent_kind: crate::engine::schema::NodeKindId,
    ) {
        let unit = if parent_kind == self.frontend.spec().root_kind
            && node.is_top_item()
            && self.allow_top_items
        {
            Some((ReuseUnitKind::TopItem, "module_item_list"))
        } else if self
            .frontend
            .reuse_statement_parent_kinds()
            .contains(&parent_kind)
        {
            Some((ReuseUnitKind::Statement, "block_statement_list"))
        } else {
            None
        };
        let dirty = node.flags.intersects(
            NodeFlags::ERROR
                | NodeFlags::RECOVERED
                | NodeFlags::OPAQUE
                | NodeFlags::PARTIAL
                | NodeFlags::CONTEXT_SENSITIVE,
        );
        if let Some((unit, entry_continuation)) = unit
            && !dirty
            && self.try_insert(node, old_span, old_token_start, unit, entry_continuation)
        {
            // The whole subtree is reused; the parser will not descend into it.
            return;
        }
        if dirty {
            // Recovered/error nodes may hide diagnostics that are not encoded
            // in clean descendants; reparsing the whole dirty subtree keeps
            // fresh-equivalent diagnostics and recovery boundaries.
            return;
        }

        let mut token_cursor = old_token_start;
        let mut offset = old_span.start;
        for child in node.children.iter() {
            match child {
                GreenChild::Token(token) => {
                    token_cursor += 1;
                    offset = offset.saturating_add(token.width);
                }
                GreenChild::Node {
                    node: child_node, ..
                } => {
                    let child_span = Span::new(offset, offset.saturating_add(child_node.width));
                    self.visit_node(child_node, child_span, token_cursor, node.kind);
                    token_cursor += child_node.token_count as usize;
                    offset = offset.saturating_add(child_node.width);
                }
            }
        }
    }

    fn try_insert(
        &mut self,
        node: &Arc<GreenNode>,
        old_span: Span,
        old_token_start: usize,
        unit: ReuseUnitKind,
        entry_continuation: &'static str,
    ) -> bool {
        if node.width == 0
            || node.token_count == 0
            || node.flags.intersects(
                NodeFlags::ERROR
                    | NodeFlags::RECOVERED
                    | NodeFlags::OPAQUE
                    | NodeFlags::PARTIAL
                    | NodeFlags::CONTEXT_SENSITIVE,
            )
        {
            return false;
        }
        if unit == ReuseUnitKind::TopItem && !node.is_top_item() {
            return false;
        }
        // Conservative closed-interval overlap: touching either boundary can
        // change lexical/ASI/dedent/lookahead context.
        if !(self.edit.end < old_span.start || self.edit.start > old_span.end) {
            return false;
        }
        let Some(new_span) = self.edit.map_old_span(old_span) else {
            return false;
        };
        if new_span.len() != old_span.len()
            || new_span.end as usize > self.new_source.len()
            || self
                .new_source
                .get(new_span.start as usize..new_span.end as usize)
                .is_none()
        {
            return false;
        }
        let count = node.token_count as usize;
        let Some(old_end_token) = old_token_start.checked_add(count) else {
            return false;
        };
        if old_token_start >= old_end_token {
            return false;
        }

        let (new_token_start, reused_segment) = if let Some(found) =
            self.fast_segment_start(old_span, new_span, old_token_start, old_end_token)
        {
            (found, true)
        } else {
            let Some(found) = self.fallback_token_start(node, new_span) else {
                return false;
            };
            (found, false)
        };
        if new_token_start
            .checked_add(count)
            .is_none_or(|end| end > self.new_tokens.len())
        {
            return false;
        }
        if !self.frontend.reuse_boundary_safe(
            self.new_source,
            self.new_tokens,
            new_token_start + count,
            node,
        ) {
            return false;
        }
        let spec = self.frontend.spec();
        let candidate = ReuseCandidate {
            node: Arc::clone(node),
            descriptor: ReuseDescriptor {
                language_id: spec.id,
                plan: self.plan,
                unit,
                grammar_schema_version: spec.grammar_schema_version,
                node_schema_version: spec.node_schema_version,
                outline_projection_version: spec.outline_projection_version,
                frontend_contract_version: spec.frontend_contract_version,
                old_span,
                new_span,
                old_token_start,
                new_token_start,
                token_count: count,
                entry_continuation,
                entry_lexical_state: if reused_segment {
                    "reused_token_segment_entry_state"
                } else {
                    "leaf_token_sequence_verified"
                },
                accepted_node_kind: spec.node_name(node.kind).unwrap_or("unknown"),
                exit_state: match unit {
                    ReuseUnitKind::TopItem => "completed_module_item",
                    ReuseUnitKind::Statement => "completed_statement",
                },
                included_range_context: "full_physical_document",
                node_flags: node.flags,
                boundary_guarded: true,
                lookahead_guarded: true,
            },
        };
        self.candidates.insert(candidate);
        true
    }

    fn fast_segment_start(
        &self,
        old_span: Span,
        new_span: Span,
        old_token_start: usize,
        old_end_token: usize,
    ) -> Option<usize> {
        let mapped_delta = i64::from(new_span.start) - i64::from(old_span.start);
        let count = old_end_token - old_token_start;
        for segment in self.segments {
            if segment.old_start <= old_token_start && old_end_token <= segment.old_end {
                if segment.span_delta != mapped_delta {
                    continue;
                }
                let new_start = segment
                    .new_start
                    .checked_add(old_token_start - segment.old_start)?;
                if new_start + count > self.new_tokens.len() {
                    continue;
                }
                if self.new_tokens[new_start].span.start != new_span.start
                    || self.new_tokens[new_start + count - 1].span.end != new_span.end
                {
                    continue;
                }
                return Some(new_start);
            }
        }
        None
    }

    fn fallback_token_start(&self, node: &GreenNode, new_span: Span) -> Option<usize> {
        let base = self
            .new_tokens
            .partition_point(|token| token.span.start < new_span.start);
        let count = node.token_count as usize;
        let mut index = base;
        let mut tried = 0usize;
        while index < self.new_tokens.len()
            && self.new_tokens[index].span.start == new_span.start
            && tried < 64
        {
            if index + count <= self.new_tokens.len()
                && self.new_tokens[index + count - 1].span.end == new_span.end
                && node_leaf_tokens_match(
                    node,
                    self.new_tokens,
                    index,
                    new_span.start,
                    new_span.end,
                )
            {
                return Some(index);
            }
            index += 1;
            tried += 1;
        }
        None
    }
}

impl super::IncrementalSession {
    pub(super) fn collect_reuse_candidates(
        &self,
        edit: &Edit,
        new_source: &str,
        old_token_count: usize,
        new_tokens: &[LosslessToken],
        segments: &[ReusedTokenSegment],
        candidates: &mut ReuseCandidates,
    ) {
        // Tree leaves include zero-width MISSING recovery tokens that are not
        // in the lexer token stream. Only collect when the old tree consumed
        // exactly the lexer token stream so token indices align with leaves.
        if self.tree.root.token_count as usize != old_token_count {
            return;
        }
        let spec = self.frontend.spec();
        let mut collector = ReuseCollector {
            frontend: self.frontend,
            plan: self.plan,
            edit,
            new_source,
            new_tokens,
            segments,
            allow_top_items: self.status == crate::engine::diagnostics::ParseStatus::Complete,
            candidates,
        };
        let mut token_cursor = 0usize;
        let mut offset = 0u32;
        for child in self.tree.root.children.iter() {
            match child {
                GreenChild::Token(token) => {
                    token_cursor += 1;
                    offset = offset.saturating_add(token.width);
                }
                GreenChild::Node { node, .. } => {
                    let old_span = Span::new(offset, offset.saturating_add(node.width));
                    collector.visit_node(node, old_span, token_cursor, spec.root_kind);
                    token_cursor += node.token_count as usize;
                    offset = offset.saturating_add(node.width);
                }
            }
        }
    }
}
