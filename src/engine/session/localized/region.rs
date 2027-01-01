//! Region parsing helpers for localized incremental reconstruction.

use crate::engine::budget::{ParseBudget, ParseLimits, WorkCounters};
use crate::engine::cancel::CancelToken;
use crate::engine::diagnostics::{CoreDiagnostic, ParseStatus};
use crate::engine::document::{apply_item_status_flags, mark_top_item};
use crate::engine::frontend::{Frontend, ParsePlan};
use crate::engine::lex::LosslessToken;
use crate::engine::lex_incremental::ReusedTokenSegment;
use crate::engine::reuse::{ReuseCandidates, ReuseUnitKind};
use crate::engine::schema::NodeFlags;
use crate::engine::session::raw_tokens::{
    child_raw_token_count, child_token_count, consumed_width, raw_child_token_indices,
    raw_token_boundary_index, raw_token_count_node,
};
use crate::engine::session_state::SessionParseState;
use crate::engine::tree::{
    AmbiguityForest, GreenChild, GreenNode, GreenToken, hoist_node, split_root_leading,
};
use std::sync::Arc;

pub(super) struct RawTokenMap<'a> {
    old_tokens: &'a [LosslessToken],
    aligned_indices: Option<Vec<usize>>,
    byte_map: bool,
    raw_token_mode: bool,
}

impl<'a> RawTokenMap<'a> {
    pub(super) fn new(
        root: &GreenNode,
        old_tokens: &'a [LosslessToken],
        raw_token_mode: bool,
        old_token_count: usize,
        old_lex_document_available: bool,
    ) -> Option<Self> {
        let byte_map = raw_token_mode
            && old_lex_document_available
            && old_tokens.iter().all(|token| token.width() > 0);
        let aligned_indices = if raw_token_mode && !byte_map && old_lex_document_available {
            Some(raw_child_token_indices(&root.children, old_tokens)?)
        } else {
            if raw_token_mode && !byte_map && raw_token_count_node(root) != old_token_count {
                return None;
            }
            None
        };
        Some(Self {
            old_tokens,
            aligned_indices,
            byte_map,
            raw_token_mode,
        })
    }

    pub(super) const fn maps_raw_tokens(&self) -> bool {
        self.byte_map || self.aligned_indices.is_some()
    }

    pub(super) const fn raw_token_mode(&self) -> bool {
        self.raw_token_mode
    }

    pub(super) fn boundary(&self, index: usize, offset: u32) -> Option<usize> {
        if let Some(indices) = self.aligned_indices.as_deref() {
            indices.get(index).copied()
        } else if self.byte_map {
            raw_token_boundary_index(self.old_tokens, offset)
        } else {
            None
        }
    }
}

pub(super) struct RegionOutcome {
    pub(super) children: Vec<GreenChild>,
    pub(super) diagnostics: Vec<CoreDiagnostic>,
    pub(super) ambiguity_forests: Vec<AmbiguityForest>,
    pub(super) status: ParseStatus,
    pub(super) work: WorkCounters,
}

pub(super) fn child_position(
    children: &[GreenChild],
    raw: &RawTokenMap<'_>,
    target: usize,
) -> Option<(u32, usize)> {
    let mut offset = 0u32;
    let mut tokens = 0usize;
    for child in &children[..target] {
        offset = offset.checked_add(child.width())?;
        if !raw.maps_raw_tokens() {
            let count = if raw.raw_token_mode() {
                child_raw_token_count(child)
            } else {
                child_token_count(child)
            };
            tokens = tokens.checked_add(count)?;
        }
    }
    let tokens = if raw.maps_raw_tokens() {
        raw.boundary(target, offset)?
    } else {
        tokens
    };
    Some((offset, tokens))
}

pub(super) fn previous_node_index(children: &[GreenChild], before: usize) -> Option<usize> {
    children[..before.min(children.len())]
        .iter()
        .rposition(|child| matches!(child, GreenChild::Node { .. }))
}

pub(super) fn next_node_index(children: &[GreenChild], after: usize) -> Option<usize> {
    children[after.min(children.len())..]
        .iter()
        .position(|child| matches!(child, GreenChild::Node { .. }))
        .map(|offset| after + offset)
}

pub(super) fn node_is_dirty(child: &GreenChild) -> bool {
    let GreenChild::Node { node, .. } = child else {
        return false;
    };
    node.flags.intersects(
        NodeFlags::ERROR | NodeFlags::RECOVERED | NodeFlags::PARTIAL | NodeFlags::CONTEXT_SENSITIVE,
    )
}

pub(super) fn map_token_point(segments: &[ReusedTokenSegment], old_index: usize) -> Option<usize> {
    for segment in segments {
        if segment.old_start <= old_index
            && old_index <= segment.old_end
            && segment.old_end.saturating_sub(segment.old_start)
                == segment.new_end.saturating_sub(segment.new_start)
        {
            let offset = old_index - segment.old_start;
            let mapped = segment.new_start.checked_add(offset)?;
            if mapped <= segment.new_end {
                return Some(mapped);
            }
        }
    }
    None
}

pub(super) struct RegionInput<'a> {
    pub(super) tokens: &'a [LosslessToken],
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) bytes_scanned: u64,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn parse_region(
    frontend: &dyn Frontend,
    plan: ParsePlan,
    limits: ParseLimits,
    source: &str,
    input: RegionInput<'_>,
    candidates: &mut ReuseCandidates,
    cancel: Option<&CancelToken>,
    structural_cache: &std::sync::Arc<
        std::sync::Mutex<crate::engine::budget::StructuralBlockCache>,
    >,
    mut state: Option<&mut Box<dyn SessionParseState>>,
    boundary_overrun: &mut bool,
    validation: &[CoreDiagnostic],
) -> Option<RegionOutcome> {
    let RegionInput {
        tokens,
        start,
        end,
        bytes_scanned,
    } = input;
    let spec = frontend.spec();
    let mut budget = ParseBudget::new_with_cancel(limits, source.len(), cancel.cloned());
    budget.set_structural_block_cache(std::sync::Arc::clone(structural_cache));
    if !budget.inspect(source.len() as u64) {
        return None;
    }
    budget.record_lex_bytes(bytes_scanned);
    let mut children: Vec<GreenChild> = Vec::new();
    let mut diagnostics: Vec<CoreDiagnostic> = Vec::new();
    let mut ambiguity_forests: Vec<AmbiguityForest> = Vec::new();
    let mut index = start;
    let mut status = ParseStatus::Complete;
    while index < end {
        while index < end
            && (tokens[index].is_trivia() || frontend.is_item_boundary_layout_token(tokens[index]))
        {
            if !budget.token(0) {
                return None;
            }
            let token = tokens[index];
            budget.record_reparsed_bytes(u64::from(token.width()));
            children.push(GreenChild::Token(GreenToken::new(
                token.kind,
                token.width(),
                token.flags,
            )));
            index += 1;
        }
        if budget.is_halted() {
            return None;
        }
        if index >= end {
            break;
        }
        if let Some(candidate) = candidates.take(ReuseUnitKind::TopItem, index) {
            let descriptor = candidate.descriptor;
            if descriptor.new_token_start != index
                || descriptor.token_count == 0
                || index.checked_add(descriptor.token_count)? > end
            {
                return None;
            }
            budget.record_reuse(
                1,
                u64::from(candidate.node.width),
                descriptor.token_count as u64,
            );
            children.push(GreenChild::Node {
                field: 0,
                node: candidate.node,
            });
            index += descriptor.token_count;
            continue;
        }
        let item_start = index;
        let reused_bytes_before = budget.reused_bytes();
        let reused_tokens_before = budget.reused_tokens();
        let item = if let Some(state) = state.as_mut() {
            state
                .parse_top_item(source, tokens, index, plan, &mut budget, candidates)
                .ok()?
        } else if validation.is_empty() {
            frontend
                .parse_top_item_with_reuse(source, tokens, index, plan, &mut budget, candidates)
                .ok()?
        } else {
            frontend
                .parse_top_item_for_localized(source, tokens, index, plan, &mut budget, validation)
                .ok()?
        };
        if !matches!(item.status, ParseStatus::Complete | ParseStatus::Recovered) {
            return None;
        }
        let next = item.next_token;
        if next <= item_start || next > end {
            if next > end {
                *boundary_overrun = true;
            }
            return None;
        }
        let item_tokens = (next - item_start) as u64;
        let interior_reused_tokens = budget.reused_tokens().saturating_sub(reused_tokens_before);
        budget.record_reparsed_tokens(item_tokens.saturating_sub(interior_reused_tokens));
        let item_bytes = u64::from(
            consumed_width(tokens, next).saturating_sub(consumed_width(tokens, item_start)),
        );
        let interior_reused = budget.reused_bytes().saturating_sub(reused_bytes_before);
        budget.record_reparsed_bytes(item_bytes.saturating_sub(interior_reused));
        let (prefix, normalized) = if frontend.item_trees_are_trivia_normalized() {
            split_root_leading(&item.node)
        } else {
            hoist_node(&item.node)
        };
        let node = apply_item_status_flags(mark_top_item(normalized), item.status);
        if node.width
            != consumed_width(tokens, next).saturating_sub(consumed_width(tokens, item_start))
        {
            return None;
        }
        for forest in &item.ambiguity_forests {
            forest.validate(source, spec).ok()?;
        }
        prefix.extend_into(&mut children);
        // Validation-aware generated item parsing can return the document-root
        // wrapper because the fresh fast-document path exposes its top-level
        // children directly. Restrict flattening to those generated frontends
        // so per-item frontends preserve their canonical top-item root shape.
        if frontend.localized_region_synthesizes_validation_diagnostics()
            && node.kind == spec.root_kind
        {
            for child in node.children.iter() {
                match child {
                    GreenChild::Token(token) => children.push(GreenChild::Token(*token)),
                    GreenChild::Node { field, node: inner } => {
                        children.push(GreenChild::Node {
                            field: *field,
                            node: apply_item_status_flags(
                                mark_top_item(Arc::clone(inner)),
                                item.status,
                            ),
                        });
                    }
                }
            }
        } else {
            children.push(GreenChild::Node { field: 0, node });
        }
        diagnostics.extend(item.diagnostics);
        ambiguity_forests.extend(item.ambiguity_forests);
        status = status.combine(item.status);
        index = next;
        if budget.is_halted() {
            return None;
        }
    }
    if index != end || budget.is_halted() {
        return None;
    }
    Some(RegionOutcome {
        children,
        diagnostics,
        ambiguity_forests,
        status,
        work: budget.counters(),
    })
}
