//! Localized incremental root reconstruction for edits bounded to a contiguous
//! old top-level region. Unchanged prefix/suffix root children are reused
//! directly when reused token segments prove unchanged token spans; only the
//! affected token region is parsed. Any uncertainty returns `None` so the
//! caller falls back to the general full-driver path.

use std::sync::Arc;

use crate::engine::budget::{ParseBudget, ParseLimits, WorkCounters};
use crate::engine::cancel::CancelToken;
use crate::engine::diagnostics::{CoreDiagnostic, ParseStatus, normalize_diagnostics};
use crate::engine::document::{apply_item_status_flags, mark_top_item};
use crate::engine::frontend::{
    CoreParseResult, Frontend, OpaqueRegion, ParsePlan, SourceSegment, collect_opaque_regions,
};
use crate::engine::lex::LosslessToken;
use crate::engine::lex_incremental::ReusedTokenSegment;
use crate::engine::reuse::{ReuseCandidates, ReuseUnitKind};
use crate::engine::schema::NodeFlags;
use crate::engine::session::IncrementalSession;
use crate::engine::session::raw_tokens::{
    child_raw_token_count, child_token_count, consumed_width, filter_region_lexed_diagnostics,
    raw_token_count_node, shift_span,
};
use crate::engine::session::reuse_collector::ReuseCollector;
use crate::engine::session_state::SessionParseState;
use crate::engine::source::Edit;
use crate::engine::tree::{
    AmbiguityForest, CoreTree, GreenChild, GreenNode, GreenToken, hoist_node, split_root_leading,
};
use crate::span::Span;

struct RegionOutcome {
    children: Vec<GreenChild>,
    diagnostics: Vec<CoreDiagnostic>,
    ambiguity_forests: Vec<AmbiguityForest>,
    status: ParseStatus,
    work: WorkCounters,
}

fn map_token_point(segments: &[ReusedTokenSegment], old_index: usize) -> Option<usize> {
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

struct RegionInput<'a> {
    tokens: &'a [LosslessToken],
    start: usize,
    end: usize,
    bytes_scanned: u64,
}

#[allow(clippy::too_many_arguments)]
fn parse_region(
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
        } else {
            frontend
                .parse_top_item_with_reuse(source, tokens, index, plan, &mut budget, candidates)
                .ok()?
        };
        if !matches!(item.status, ParseStatus::Complete | ParseStatus::Recovered) {
            return None;
        }
        let next = item.next_token;
        if next <= item_start || next > end {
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
        children.push(GreenChild::Node { field: 0, node });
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

impl IncrementalSession<'_> {
    /// Attempt localized root reconstruction for the current edit. Returns
    /// `None` when any invariant is uncertain so the general driver can run.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_apply_localized(
        &self,
        edit: &Edit,
        old_token_count: usize,
        new_tokens: &[LosslessToken],
        segments: &[ReusedTokenSegment],
        new_source: &str,
        bytes_scanned: u64,
        lexed_diagnostics: &[CoreDiagnostic],
        cancel: Option<&CancelToken>,
        state: Option<&mut Box<dyn SessionParseState>>,
    ) -> Option<CoreParseResult> {
        if cancel.is_some_and(CancelToken::is_cancelled) {
            return None;
        }
        if !matches!(self.status, ParseStatus::Complete | ParseStatus::Recovered)
            || !self.ambiguity_forests.is_empty()
        {
            return None;
        }
        let raw_token_mode = self.tree.root.token_count as usize != old_token_count;
        if raw_token_mode && raw_token_count_node(&self.tree.root) != old_token_count {
            return None;
        }
        let frontend = self.frontend;
        let spec = frontend.spec();
        let children = &self.tree.root.children;
        let delta = edit.delta();
        let old_len = u32::try_from(self.source.len()).ok()?;

        // Determine the token ranges proven unchanged by reused segments.
        let mut prefix_limit_tokens = 0usize;
        for segment in segments {
            if segment.old_start == 0
                && segment.new_start == 0
                && segment.span_delta == 0
                && segment.old_end.saturating_sub(segment.old_start)
                    == segment.new_end.saturating_sub(segment.new_start)
            {
                prefix_limit_tokens = prefix_limit_tokens.max(segment.old_end);
            }
        }
        let mut suffix_limit_tokens = old_token_count;
        let mut has_suffix_segment = false;
        for segment in segments {
            if segment.old_end == old_token_count
                && segment.new_end == new_tokens.len()
                && segment.old_end.saturating_sub(segment.old_start)
                    == segment.new_end.saturating_sub(segment.new_start)
            {
                if !has_suffix_segment || segment.old_start < suffix_limit_tokens {
                    suffix_limit_tokens = segment.old_start;
                }
                has_suffix_segment = true;
            }
        }
        if !has_suffix_segment {
            suffix_limit_tokens = old_token_count;
        }

        // Single forward pass: overlap range, valid prefix/suffix bounds and
        // the byte/token positions needed for region boundaries.
        let mut offset = 0u32;
        let mut token_cursor = 0usize;
        let mut overlap_first: Option<usize> = None;
        let mut overlap_last_raw = 0usize;
        let mut saw_overlap = false;
        let mut previous_start = (0u32, 0usize);
        let mut core_first_start = (0u32, 0usize);
        let mut core_last_start: Option<(u32, usize)> = None;
        let mut after_overlap_seen = false;
        let mut valid_prefix_upto = 0usize;
        let mut valid_prefix_pos = (0u32, 0usize);
        let mut valid_suffix_start = children.len();
        let mut valid_suffix_pos = (0u32, 0usize);
        let mut total_nodes = 0u64;
        let mut first_bad = None;
        let mut last_bad = None;
        let mut first_recovered = None;
        let mut last_recovered = None;
        for (index, child) in children.iter().enumerate() {
            let width = child.width();
            let start = offset;
            let token_start = token_cursor;
            let end = offset.checked_add(width)?;
            let count = if raw_token_mode {
                child_raw_token_count(child)
            } else {
                child_token_count(child)
            };
            let token_end = token_cursor.checked_add(count)?;
            if !(edit.end < start || edit.start > end) {
                if !saw_overlap {
                    overlap_first = Some(index);
                    core_first_start = if index == 0 { (0, 0) } else { previous_start };
                    saw_overlap = true;
                }
                overlap_last_raw = index + 1;
            } else if saw_overlap {
                if !after_overlap_seen {
                    after_overlap_seen = true;
                } else if core_last_start.is_none() {
                    core_last_start = Some((start, token_start));
                }
            }
            if token_end <= prefix_limit_tokens {
                valid_prefix_upto = index + 1;
                valid_prefix_pos = (end, token_end);
            }
            if has_suffix_segment
                && valid_suffix_start == children.len()
                && token_cursor >= suffix_limit_tokens
                && token_end <= old_token_count
            {
                valid_suffix_start = index;
                valid_suffix_pos = (start, token_start);
            }
            if let GreenChild::Node { node, .. } = child {
                total_nodes = total_nodes.saturating_add(1);
                if node.flags.intersects(
                    NodeFlags::OPAQUE | NodeFlags::PARTIAL | NodeFlags::CONTEXT_SENSITIVE,
                ) {
                    first_bad.get_or_insert(index);
                    last_bad = Some(index);
                }
                if node
                    .flags
                    .intersects(NodeFlags::RECOVERED | NodeFlags::ERROR)
                {
                    first_recovered.get_or_insert(index);
                    last_recovered = Some(index);
                }
            }
            offset = end;
            token_cursor = token_end;
            previous_start = (start, token_start);
        }
        if offset != old_len {
            return None;
        }
        let (core_first, core_last) = if !saw_overlap {
            if !children.is_empty() {
                return None;
            }
            (0usize, 0usize)
        } else {
            (
                overlap_first.unwrap_or(0).saturating_sub(1),
                (overlap_last_raw + 1).min(children.len()),
            )
        };
        let prefix_end = core_first.min(valid_prefix_upto);
        let suffix_start = core_last.max(valid_suffix_start).min(children.len());
        if prefix_end > suffix_start {
            return None;
        }
        let (old_region_start_byte, old_region_start_token) = if prefix_end == core_first {
            core_first_start
        } else {
            valid_prefix_pos
        };
        let (old_region_end_byte, old_region_end_token) = if suffix_start == children.len() {
            (old_len, old_token_count)
        } else if suffix_start == core_last {
            core_last_start.unwrap_or((old_len, old_token_count))
        } else {
            valid_suffix_pos
        };

        let mut candidates = ReuseCandidates::new();
        let bad_reused = first_bad.is_some_and(|index| index < prefix_end)
            || last_bad.is_some_and(|index| index >= suffix_start);
        if bad_reused {
            return None;
        }
        let carried_recovered = first_recovered.is_some_and(|index| index < prefix_end)
            || last_recovered.is_some_and(|index| index >= suffix_start);
        if prefix_end > 0
            && let GreenChild::Node { node, .. } = &children[prefix_end - 1]
            && !frontend.reuse_boundary_safe(new_source, new_tokens, old_region_start_token, node)
        {
            return None;
        }
        let mut middle_nodes = 0u64;
        {
            let mut collector = ReuseCollector {
                frontend,
                plan: self.plan,
                edit,
                new_source,
                new_tokens,
                segments,
                allow_top_items: self.status == ParseStatus::Complete,
                candidates: &mut candidates,
            };
            let mut middle_offset = old_region_start_byte;
            let mut middle_token = old_region_start_token;
            for child in &children[prefix_end..suffix_start] {
                let width = child.width();
                let end = middle_offset.checked_add(width)?;
                if let GreenChild::Node { node, .. } = child {
                    middle_nodes = middle_nodes.saturating_add(1);
                    collector.visit_node(
                        node,
                        Span::new(middle_offset, end),
                        middle_token,
                        spec.root_kind,
                    );
                }
                middle_offset = end;
                let child_tokens = if raw_token_mode {
                    child_raw_token_count(child)
                } else {
                    child_token_count(child)
                };
                middle_token = middle_token.checked_add(child_tokens)?;
            }
        }
        let reused_nodes = total_nodes.saturating_sub(middle_nodes);

        let prefix_bytes = u64::from(old_region_start_byte);
        let prefix_tokens = old_region_start_token as u64;
        let suffix_bytes = u64::from(old_len.saturating_sub(old_region_end_byte));
        let suffix_tokens = old_token_count.saturating_sub(old_region_end_token) as u64;
        let reused_bytes = prefix_bytes.saturating_add(suffix_bytes);
        let reused_tokens = prefix_tokens.saturating_add(suffix_tokens);

        let new_parse_start = if prefix_end == 0 {
            0
        } else {
            old_region_start_token
        };
        let new_parse_end = if suffix_start == children.len() {
            new_tokens.len()
        } else {
            map_token_point(segments, old_region_end_token)?
        };
        if new_parse_start > new_parse_end || new_parse_end > new_tokens.len() {
            return None;
        }
        if old_region_start_token > old_region_end_token {
            return None;
        }
        let new_region_start_byte = consumed_width(new_tokens, new_parse_start);
        let new_region_end_byte = consumed_width(new_tokens, new_parse_end);
        let region_lexed_diagnostics = filter_region_lexed_diagnostics(
            lexed_diagnostics,
            new_region_start_byte,
            new_region_end_byte,
        )?;

        let mut diagnostics: Vec<CoreDiagnostic> = Vec::new();
        let mut opaque_regions: Vec<OpaqueRegion> = Vec::new();
        for diagnostic in &self.diagnostics {
            if old_region_start_byte > 0 && diagnostic.span.end <= old_region_start_byte {
                diagnostics.push(*diagnostic);
            } else if old_region_end_byte < old_len && diagnostic.span.start >= old_region_end_byte
            {
                let mut shifted = *diagnostic;
                shifted.span = shift_span(diagnostic.span, delta)?;
                diagnostics.push(shifted);
            } else if diagnostic.span.start >= old_region_start_byte
                && diagnostic.span.end <= old_region_end_byte
                && (frontend.localized_region_owns_diagnostics()
                    || (diagnostic.span.end > edit.start && diagnostic.span.start < edit.end))
            {
                // The edit replaced this diagnostic, or the frontend guarantees
                // its whole reparsed region regenerates diagnostics.
                continue;
            } else {
                // A diagnostic straddling a reused/reparsed boundary cannot be
                // attributed safely; let the conservative driver reproduce
                // full fresh diagnostics.
                return None;
            }
        }
        for region in &self.opaque_regions {
            if region.span.end <= old_region_start_byte {
                opaque_regions.push(*region);
            } else if region.span.start >= old_region_end_byte {
                let mut shifted = *region;
                shifted.span = shift_span(region.span, delta)?;
                opaque_regions.push(shifted);
            }
        }

        let region = parse_region(
            frontend,
            self.plan,
            self.limits,
            new_source,
            RegionInput {
                tokens: new_tokens,
                start: new_parse_start,
                end: new_parse_end,
                bytes_scanned,
            },
            &mut candidates,
            cancel,
            &self.structural_cache,
            state,
        )?;
        diagnostics.extend(region_lexed_diagnostics);
        diagnostics.extend(region.diagnostics.iter().copied());
        if !diagnostics.is_empty() || carried_recovered {
            // Status reflects carried diagnostics/recovered prefix/suffix
            // items without losing middle parser status.
            normalize_diagnostics(&mut diagnostics, self.limits.max_diagnostics as usize);
        }
        let mut status = region.status;
        if !diagnostics.is_empty() || carried_recovered {
            status = status.combine(ParseStatus::Recovered);
        }
        if !matches!(status, ParseStatus::Complete | ParseStatus::Recovered) {
            return None;
        }

        // Middle opaque regions are collected from a temporary tree of only
        // the reparsed region, shifted to absolute source coordinates.
        let region_width = region
            .children
            .iter()
            .try_fold(0u32, |sum, child| sum.checked_add(child.width()))?;
        if new_region_end_byte.saturating_sub(new_region_start_byte) < region_width {
            return None;
        }
        let temporary_root = Arc::new(GreenNode::new(
            spec.root_kind,
            region_width,
            NodeFlags::NONE,
            region.children.clone().into_boxed_slice(),
        ));
        let temporary_tree = CoreTree::new(temporary_root);
        for region_opaque in collect_opaque_regions(&temporary_tree) {
            opaque_regions.push(OpaqueRegion {
                span: Span::new(
                    region_opaque
                        .span
                        .start
                        .saturating_add(new_region_start_byte),
                    region_opaque.span.end.saturating_add(new_region_start_byte),
                ),
                kind: region_opaque.kind,
                reason: region_opaque.reason,
            });
        }
        opaque_regions.sort_by_key(|region| (region.span.start, region.span.end));

        let mut root_children = Vec::with_capacity(
            prefix_end + region.children.len() + children.len().saturating_sub(suffix_start),
        );
        root_children.extend_from_slice(&children[..prefix_end]);
        root_children.extend(region.children);
        root_children.extend_from_slice(&children[suffix_start..]);
        let root_width = u32::try_from(new_source.len()).ok()?;
        let root_flags = match status {
            ParseStatus::Complete => NodeFlags::NONE,
            ParseStatus::Recovered => NodeFlags::RECOVERED,
            _ => return None,
        };
        let root = Arc::new(GreenNode::new(
            spec.root_kind,
            root_width,
            root_flags,
            root_children.into_boxed_slice(),
        ));
        let tree = CoreTree::new(root);
        if cfg!(debug_assertions) || !frontend.guarantees_tree_invariants() {
            let mut opaque_raw = Vec::new();
            tree.validate_parse_invariants(new_source, spec, &mut opaque_raw)
                .ok()?;
        }

        let mut work = region.work;
        work.input_bytes = new_source.len() as u64;
        work.inspected_bytes = new_source.len() as u64;
        work.reused_nodes = work.reused_nodes.saturating_add(reused_nodes);
        work.reused_bytes = work.reused_bytes.saturating_add(reused_bytes);
        work.reused_tokens = work.reused_tokens.saturating_add(reused_tokens);
        work.incremental_fallbacks = 0;
        Some(CoreParseResult {
            language_id: spec.id,
            plan: self.plan,
            tree,
            diagnostics,
            ambiguity_forests: region.ambiguity_forests,
            opaque_regions,
            source_map: vec![SourceSegment::identity(root_width)],
            status,
            work,
        })
    }
}
