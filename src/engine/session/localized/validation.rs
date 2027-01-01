//! Whole-document validation merge for localized generated-frontend results.

use std::sync::Arc;

use crate::engine::diagnostics::{CoreDiagnostic, normalize_diagnostics};
use crate::engine::schema::NodeFlags;
use crate::engine::session::raw_tokens::shift_span;
use crate::engine::tree::{GreenChild, GreenNode};

/// Merge validation diagnostics into a localized tree. Region-local findings
/// are added and mark covering top-level items recovered; findings outside the
/// region must match already-carried shifted diagnostics. Returns true when any
/// region-local finding was added.
pub(super) fn merge_validation_diagnostics(
    diagnostics: &mut Vec<CoreDiagnostic>,
    root_children: &mut [GreenChild],
    validation: &[CoreDiagnostic],
    new_region_start: u32,
    new_region_end: u32,
    delta: i64,
    limit: usize,
) -> Option<bool> {
    let mut inside = Vec::new();
    for diagnostic in validation {
        if diagnostic.span.start >= new_region_start && diagnostic.span.end <= new_region_end {
            inside.push(*diagnostic);
        } else {
            let expected = if diagnostic.span.end <= new_region_start {
                *diagnostic
            } else if diagnostic.span.start >= new_region_end {
                CoreDiagnostic::new(diagnostic.kind, shift_span(diagnostic.span, delta)?)
            } else {
                return None;
            };
            if !diagnostics.contains(&expected) {
                return None;
            }
        }
    }
    if inside.is_empty() {
        return Some(false);
    }
    diagnostics.extend(inside.iter().copied());
    normalize_diagnostics(diagnostics, limit);
    let mut offset = 0u32;
    for child in root_children.iter_mut() {
        let start = offset;
        let end = offset.saturating_add(child.width());
        offset = end;
        if let GreenChild::Node { node, .. } = child
            && inside
                .iter()
                .any(|diagnostic| start <= diagnostic.span.start && diagnostic.span.end <= end)
        {
            let added = NodeFlags::TOP_ITEM | NodeFlags::RECOVERED;
            if !node.flags.contains(added) {
                *node = Arc::new(GreenNode::new(
                    node.kind,
                    node.width,
                    node.flags | added,
                    node.children.clone(),
                ));
            }
        }
    }
    Some(true)
}
