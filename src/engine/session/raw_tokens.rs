//! Raw-token cardinality helpers for localized root reconstruction.
//!
//! Generated parsers may insert zero-width synthetic tokens (for example Go
//! implicit semicolons), so `GreenNode::token_count` can exceed the underlying
//! lossless token stream. Localized reconstruction needs raw token ranges; these
//! helpers recover positive-width leaf counts when the tree is raw-incompatible.

use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind};
use crate::engine::frontend::EngineError;
use crate::engine::lex::LosslessToken;
use crate::engine::lex_incremental::LexDocument;
use crate::engine::tree::{GreenChild, GreenNode, GreenToken};
use crate::span::Span;

pub(super) fn child_token_count(child: &GreenChild) -> usize {
    match child {
        GreenChild::Node { node, .. } => node.token_count as usize,
        GreenChild::Token(_) => 1,
    }
}

/// Count non-empty leaf tokens, excluding zero-width synthetic tokens.
pub(super) fn raw_token_count_node(node: &GreenNode) -> usize {
    let mut count = 0usize;
    let mut stack: Vec<&GreenNode> = vec![node];
    while let Some(current) = stack.pop() {
        for child in current.children.as_slice() {
            match child {
                GreenChild::Token(token) => {
                    if token.width > 0 {
                        count = count.saturating_add(1);
                    }
                }
                GreenChild::Node { node, .. } => stack.push(node),
            }
        }
    }
    count
}

/// Map a root-child byte boundary to the raw lexer token index when every raw
/// token has positive width. Tree leaves may subdivide a raw token (component
/// template syntax) or add zero-width synthetic tokens, so leaf token counts
/// cannot identify raw lexer ranges directly.
pub(super) fn raw_token_boundary_index(tokens: &[LosslessToken], offset: u32) -> Option<usize> {
    if offset == 0 {
        return tokens
            .first()
            .is_none_or(|token| token.span.start == 0)
            .then_some(0);
    }
    let index = tokens.partition_point(|token| token.span.end <= offset);
    if index == 0 || tokens[index - 1].span.end != offset {
        return None;
    }
    if let Some(next) = tokens.get(index)
        && next.span.start != offset
    {
        return None;
    }
    Some(index)
}

/// True when the old lex document is needed for localized raw-token mapping:
/// either tree leaves subdivide positive-width raw tokens (component
/// templates, JSX/TSX) or the tree preserves all positive raw tokens while
/// adding synthetic zero-width tokens (recovered procedural Python).
pub(super) fn tree_needs_old_lex_for_localization(
    node: &GreenNode,
    old_token_count: usize,
    old_tokens: &[LosslessToken],
) -> bool {
    if node.token_count as usize == old_token_count {
        return false;
    }
    if old_tokens.iter().all(|token| token.width() > 0) {
        return true;
    }
    raw_token_count_node(node) == old_tokens.iter().filter(|token| token.width() > 0).count()
}

fn align_tree_token(token: &GreenToken, raw: &[LosslessToken], cursor: &mut usize) -> Option<()> {
    if token.width > 0 {
        let raw_token = raw.get(*cursor)?;
        if raw_token.width() == 0 || raw_token.width() != token.width {
            return None;
        }
        *cursor += 1;
    } else if let Some(raw_token) = raw.get(*cursor)
        && raw_token.width() == 0
        && raw_token.kind == token.kind
    {
        *cursor += 1;
    }
    Some(())
}

fn align_tree_node(node: &GreenNode, raw: &[LosslessToken], cursor: &mut usize) -> Option<()> {
    for child in node.children.as_slice() {
        match child {
            GreenChild::Token(token) => align_tree_token(token, raw, cursor)?,
            GreenChild::Node { node, .. } => align_tree_node(node, raw, cursor)?,
        }
    }
    Some(())
}

/// Map root-child boundaries to raw lexer token indices when the tree preserves
/// every raw token (including zero-width layout tokens) and may insert only
/// synthetic zero-width leaves.
pub(super) fn raw_child_token_indices(
    children: &[GreenChild],
    old_tokens: &[LosslessToken],
) -> Option<Vec<usize>> {
    let mut cursor = 0usize;
    let mut indices = Vec::with_capacity(children.len() + 1);
    indices.push(0);
    for child in children {
        match child {
            GreenChild::Token(token) => align_tree_token(token, old_tokens, &mut cursor)?,
            GreenChild::Node { node, .. } => align_tree_node(node, old_tokens, &mut cursor)?,
        }
        indices.push(cursor);
    }
    (cursor == old_tokens.len()).then_some(indices)
}

pub(super) fn child_raw_token_count(child: &GreenChild) -> usize {
    match child {
        GreenChild::Node { node, .. } => raw_token_count_node(node),
        GreenChild::Token(token) => usize::from(token.width > 0),
    }
}

pub(super) fn consumed_width(tokens: &[LosslessToken], up_to: usize) -> u32 {
    let up_to = up_to.min(tokens.len());
    if up_to == 0 {
        0
    } else {
        tokens[up_to - 1].span.end
    }
}

pub(super) fn shift_span(span: Span, delta: i64) -> Option<Span> {
    let start = i64::from(span.start) + delta;
    let end = i64::from(span.end) + delta;
    if start < 0 || end < start || end > i64::from(u32::MAX) {
        return None;
    }
    Some(Span::new(start as u32, end as u32))
}

pub(super) fn split_region_lexed_diagnostics(
    diagnostics: &[CoreDiagnostic],
    start: u32,
    end: u32,
) -> (Vec<CoreDiagnostic>, Vec<CoreDiagnostic>) {
    let mut region = Vec::new();
    let mut outside = Vec::new();
    for diagnostic in diagnostics {
        if diagnostic.span.start >= start
            && diagnostic.span.end <= end
            && diagnostic.span.start < end
        {
            region.push(*diagnostic);
        } else {
            outside.push(*diagnostic);
        }
    }
    (region, outside)
}

pub(super) fn carried_outside_lexed_diagnostics_match(
    outside: &[CoreDiagnostic],
    carried: &[CoreDiagnostic],
    old_region_start: u32,
    old_region_end: u32,
    delta: i64,
) -> bool {
    for diagnostic in outside {
        if !matches!(diagnostic.kind, DiagnosticKind::Recovery) {
            return false;
        }
        let expected = if diagnostic.span.end <= old_region_start {
            *diagnostic
        } else if diagnostic.span.start >= old_region_end {
            let Some(span) = shift_span(diagnostic.span, delta) else {
                return false;
            };
            CoreDiagnostic::new(diagnostic.kind, span)
        } else {
            return false;
        };
        if !carried.contains(&expected) {
            return false;
        }
    }
    true
}

pub(super) fn old_tokens_for_edit<'a>(
    replacement: Option<&LexDocument>,
    old: &'a LexDocument,
    reused_old_prefix: Option<usize>,
    current_tokens: &'a [LosslessToken],
) -> Result<&'a [LosslessToken], EngineError> {
    match replacement {
        Some(_) => Ok(old.lexed.tokens.as_slice()),
        None => match reused_old_prefix {
            Some(count) => current_tokens
                .get(..count)
                .ok_or_else(|| EngineError::InvalidTokenStream("append prefix".into())),
            None => Ok(old.lexed.tokens.as_slice()),
        },
    }
}
