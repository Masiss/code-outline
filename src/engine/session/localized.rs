//! Localized incremental root reconstruction for edits bounded to a contiguous
//! old top-level region. Unchanged prefix/suffix root children are reused
//! directly when reused token segments prove unchanged token spans; only the
//! affected token region is parsed. Any uncertainty returns `None` so the
//! caller falls back to the general full-driver path.

use std::sync::Arc;

use crate::engine::cancel::CancelToken;
use crate::engine::diagnostics::{CoreDiagnostic, ParseStatus, normalize_diagnostics};
use crate::engine::frontend::{
    CoreParseResult, OpaqueRegion, SourceSegment, collect_opaque_regions,
};
use crate::engine::lex::LosslessToken;
use crate::engine::lex_incremental::ReusedTokenSegment;
use crate::engine::reuse::ReuseCandidates;
use crate::engine::schema::NodeFlags;
use crate::engine::session::IncrementalSession;
use crate::engine::session::raw_tokens::{
    carried_outside_lexed_diagnostics_match, child_raw_token_count, child_token_count,
    consumed_width, raw_child_token_indices, raw_token_boundary_index, raw_token_count_node,
    shift_span, split_region_lexed_diagnostics,
};
use crate::engine::session::reuse_collector::ReuseCollector;
use crate::engine::session_state::SessionParseState;
use crate::engine::source::Edit;
use crate::engine::tree::{CoreTree, GreenChild, GreenNode};
use crate::span::Span;

#[path = "localized/region.rs"]
mod region;
use region::{
    RegionInput, child_position, map_token_point, next_node_index, node_is_dirty, parse_region,
    previous_node_index,
};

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
        old_lex_document_available: bool,
    ) -> Option<CoreParseResult> {
        if cancel.is_some_and(CancelToken::is_cancelled) {
            return None;
        }
        if !matches!(self.status, ParseStatus::Complete | ParseStatus::Recovered)
            || !self.ambiguity_forests.is_empty()
        {
            return None;
        }
        let old_tokens = self.lex_document.lexed.tokens.as_slice();
        let raw_token_mode = self.tree.root.token_count as usize != old_token_count;
        // Frontends with in-place lexing replace `self.lex_document` before
        // parse reconstruction; byte positions only describe the old tree when
        // the old token document is still available.
        let byte_map_raw_tokens = raw_token_mode
            && old_lex_document_available
            && old_tokens.iter().all(|token| token.width() > 0);
        let frontend = self.frontend;
        let spec = frontend.spec();
        let children = &self.tree.root.children;
        let aligned_raw_indices =
            if raw_token_mode && !byte_map_raw_tokens && old_lex_document_available {
                Some(raw_child_token_indices(children, old_tokens)?)
            } else {
                if raw_token_mode
                    && !byte_map_raw_tokens
                    && raw_token_count_node(&self.tree.root) != old_token_count
                {
                    return None;
                }
                None
            };
        let mapped_raw_tokens = byte_map_raw_tokens || aligned_raw_indices.is_some();
        let boundary = |index: usize, offset: u32| -> Option<usize> {
            if let Some(indices) = aligned_raw_indices.as_deref() {
                indices.get(index).copied()
            } else if byte_map_raw_tokens {
                raw_token_boundary_index(old_tokens, offset)
            } else {
                None
            }
        };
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
            let token_start = if mapped_raw_tokens {
                boundary(index, start)?
            } else {
                token_cursor
            };
            let end = offset.checked_add(width)?;
            let token_end = if mapped_raw_tokens {
                boundary(index + 1, end)?
            } else {
                let count = if raw_token_mode {
                    child_raw_token_count(child)
                } else {
                    child_token_count(child)
                };
                token_cursor.checked_add(count)?
            };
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
        let mut prefix_end = core_first.min(valid_prefix_upto);
        let mut suffix_start = core_last.max(valid_suffix_start).min(children.len());
        if prefix_end > suffix_start {
            return None;
        }
        let (mut old_region_start_byte, mut old_region_start_token) = if prefix_end == core_first {
            core_first_start
        } else {
            valid_prefix_pos
        };
        let (mut old_region_end_byte, mut old_region_end_token) = if suffix_start == children.len()
        {
            (old_len, old_token_count)
        } else if suffix_start == core_last {
            core_last_start.unwrap_or((old_len, old_token_count))
        } else {
            valid_suffix_pos
        };
        // Recovered/error items can emit diagnostics whose spans target the
        // next item's first token. Absorb contiguous dirty items at both
        // boundaries so every dropped region diagnostic is regenerated by a
        // reparsed item, and finish at a clean item so no dirty item inside
        // the region points past its end.
        if !self.diagnostics.is_empty() {
            let original_prefix = prefix_end;
            let original_suffix = suffix_start;
            while let Some(index) = previous_node_index(children, prefix_end) {
                if !node_is_dirty(&children[index]) {
                    break;
                }
                prefix_end = index;
            }
            while let Some(last) = previous_node_index(children, suffix_start) {
                if !node_is_dirty(&children[last]) {
                    break;
                }
                let Some(next) = next_node_index(children, last + 1) else {
                    suffix_start = children.len();
                    break;
                };
                suffix_start = next + 1;
            }
            if prefix_end != original_prefix || suffix_start != original_suffix {
                (old_region_start_byte, old_region_start_token) = child_position(
                    children,
                    old_tokens,
                    aligned_raw_indices.as_deref(),
                    byte_map_raw_tokens,
                    raw_token_mode,
                    prefix_end,
                )?;
                (old_region_end_byte, old_region_end_token) = if suffix_start == children.len() {
                    (old_len, old_token_count)
                } else {
                    child_position(
                        children,
                        old_tokens,
                        aligned_raw_indices.as_deref(),
                        byte_map_raw_tokens,
                        raw_token_mode,
                        suffix_start,
                    )?
                };
            }
        }

        if frontend.localized_region_owns_diagnostics()
            && frontend.localized_region_can_trim_prefix_boundary()
        {
            while prefix_end > 0 {
                let last = prefix_end - 1;
                let boundary_safe = match &children[last] {
                    GreenChild::Node { node, .. } => {
                        !node_is_dirty(&children[last])
                            && frontend.reuse_boundary_safe(
                                new_source,
                                new_tokens,
                                old_region_start_token,
                                node,
                            )
                    }
                    GreenChild::Token(_) => true,
                };
                if boundary_safe {
                    break;
                }
                let Some(previous) = previous_node_index(children, last) else {
                    prefix_end = 0;
                    break;
                };
                prefix_end = previous;
                (old_region_start_byte, old_region_start_token) = if prefix_end == 0 {
                    (0, 0)
                } else {
                    child_position(
                        children,
                        old_tokens,
                        aligned_raw_indices.as_deref(),
                        byte_map_raw_tokens,
                        raw_token_mode,
                        prefix_end,
                    )?
                };
            }
        }
        let mut state = state;
        loop {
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
                && !frontend.reuse_boundary_safe(
                    new_source,
                    new_tokens,
                    old_region_start_token,
                    node,
                )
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
                for (slice_index, child) in children[prefix_end..suffix_start].iter().enumerate() {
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
                    let child_index = prefix_end + slice_index;
                    middle_token = if mapped_raw_tokens {
                        boundary(child_index + 1, middle_offset)?
                    } else {
                        let child_tokens = if raw_token_mode {
                            child_raw_token_count(child)
                        } else {
                            child_token_count(child)
                        };
                        middle_token.checked_add(child_tokens)?
                    };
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
            let (region_lexed_diagnostics, outside_lexed_diagnostics) =
                split_region_lexed_diagnostics(
                    lexed_diagnostics,
                    new_region_start_byte,
                    new_region_end_byte,
                );

            let mut diagnostics: Vec<CoreDiagnostic> = Vec::new();
            let mut opaque_regions: Vec<OpaqueRegion> = Vec::new();
            for diagnostic in &self.diagnostics {
                if old_region_start_byte > 0 && diagnostic.span.end <= old_region_start_byte {
                    diagnostics.push(*diagnostic);
                } else if old_region_end_byte < old_len
                    && diagnostic.span.start >= old_region_end_byte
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
            if !carried_outside_lexed_diagnostics_match(
                &outside_lexed_diagnostics,
                &diagnostics,
                old_region_start_byte,
                old_region_end_byte,
                delta,
            ) {
                return None;
            }

            let mut boundary_overrun = false;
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
                state.as_deref_mut(),
                &mut boundary_overrun,
            );
            let region = if let Some(region) = region {
                region
            } else if boundary_overrun && state.is_none() && suffix_start < children.len() {
                // The edited region now parses as one item spanning into the old
                // suffix (for example removing an error restores an enclosing
                // construct). Reparse through end of document and reuse only the
                // unchanged prefix.
                suffix_start = children.len();
                old_region_end_byte = old_len;
                old_region_end_token = old_token_count;
                continue;
            } else {
                return None;
            };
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
            return Some(CoreParseResult {
                language_id: spec.id,
                plan: self.plan,
                tree,
                diagnostics,
                ambiguity_forests: region.ambiguity_forests,
                opaque_regions,
                source_map: vec![SourceSegment::identity(root_width)],
                status,
                work,
            });
        }
    }
}
