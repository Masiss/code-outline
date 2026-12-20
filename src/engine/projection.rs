//! Shared Surface/Outline projection mechanics for generated frontends.
//!
//! Frontends own language-specific cut discovery (JS braces vs Python
//! indentation suites) and schema binding. This module owns the two generic
//! transformations once a cut token range is known:
//! 1. collapse cut interior tokens to one opaque trivia span before parsing;
//! 2. replace cut child fields in the completed green tree with OPAQUE_REGION
//!    nodes built from the original source tokens, preserving lossless width.

use crate::engine::lex::LosslessToken;
use crate::engine::schema::{FieldId, NodeFlags, NodeKindId, TokenFlags, TokenKindId};
use crate::engine::tree::{GreenChild, GreenNode, GreenToken};
use crate::span::Span;
use std::sync::Arc;

/// Replace each sorted, non-overlapping `[start, end)` raw-token interior
/// range with one synthetic opaque trivia token covering its source bytes.
/// Tokens outside cuts (including boundary tokens) are preserved verbatim.
pub fn collapse_token_ranges(
    tokens: &[LosslessToken],
    cuts: &[(usize, usize)],
    synthetic_kind: TokenKindId,
) -> Vec<LosslessToken> {
    if cuts.is_empty() {
        return tokens.to_vec();
    }
    let mut output_len = tokens.len();
    let mut cursor = 0usize;
    for &(start, end) in cuts {
        let start = start.max(cursor).min(tokens.len());
        let end = end.max(start).min(tokens.len());
        if start >= end {
            cursor = cursor.max(end);
            continue;
        }
        let synthetic = usize::from(tokens[start].span.start < tokens[end - 1].span.end);
        output_len = output_len
            .saturating_sub(end - start)
            .saturating_add(synthetic);
        cursor = end;
    }
    let mut output = Vec::with_capacity(output_len);
    let mut cursor = 0usize;
    for &(start, end) in cuts {
        let start = start.max(cursor).min(tokens.len());
        let end = end.max(start).min(tokens.len());
        if start >= end {
            cursor = cursor.max(end);
            continue;
        }
        output.extend_from_slice(&tokens[cursor..start]);
        let span_start = tokens[start].span.start;
        let span_end = tokens[end - 1].span.end;
        if span_start < span_end {
            output.push(LosslessToken::new(
                synthetic_kind,
                crate::span::Span::new(span_start, span_end),
                TokenFlags::TRIVIA | TokenFlags::OPAQUE,
            ));
        }
        cursor = end;
    }
    output.extend_from_slice(&tokens[cursor..]);
    output
}

fn collect_tree_tokens(node: &GreenNode, out: &mut Vec<GreenChild>) {
    for child in node.children.iter() {
        match child {
            GreenChild::Token(token) => out.push(GreenChild::Token(*token)),
            GreenChild::Node { node, .. } => collect_tree_tokens(node, out),
        }
    }
}

/// Recursively replace child nodes selected by `is_cut(parent_kind, field)`
/// with an OPAQUE_REGION whose direct children are the original source tokens
/// covering that child's span. Width and byte coverage are preserved exactly.
///
/// Subtree paths without cuts reuse their existing Arc unchanged, and output
/// vectors are allocated only after the first actual replacement, so clean
/// projection sites pay a traversal without per-node temporary allocations.
pub fn project_cut_fields<F>(
    node: &Arc<GreenNode>,
    base: u32,
    node_offset: u32,
    source_tokens: &[LosslessToken],
    opaque_kind: NodeKindId,
    is_cut: &F,
) -> Result<Arc<GreenNode>, &'static str>
where
    F: Fn(NodeKindId, FieldId) -> bool,
{
    project_cut_fields_pruned_with_token_ranges(
        node,
        base,
        node_offset,
        source_tokens,
        opaque_kind,
        is_cut,
        &[],
        &[],
    )
}

/// Range-aware variant that also knows the raw token ranges collapsed before
/// parsing. The ranges disambiguate consecutive zero-width layout tokens at a
/// cut boundary (for example nested DEDENTs at EOF) while reconstructing the
/// opaque field from source tokens.
pub fn project_cut_fields_with_token_ranges<F>(
    node: &Arc<GreenNode>,
    base: u32,
    node_offset: u32,
    source_tokens: &[LosslessToken],
    opaque_kind: NodeKindId,
    is_cut: &F,
    cut_tokens: &[(usize, usize)],
) -> Result<Arc<GreenNode>, &'static str>
where
    F: Fn(NodeKindId, FieldId) -> bool,
{
    project_cut_fields_pruned_with_token_ranges(
        node,
        base,
        node_offset,
        source_tokens,
        opaque_kind,
        is_cut,
        &[],
        cut_tokens,
    )
}

/// Variant of [`project_cut_fields`] that prunes subtrees whose byte span does
/// not overlap any sorted cut span. Empty `cut_spans` keeps the unpruned walk.
#[allow(clippy::too_many_arguments)]
pub fn project_cut_fields_pruned<F>(
    node: &Arc<GreenNode>,
    base: u32,
    node_offset: u32,
    source_tokens: &[LosslessToken],
    opaque_kind: NodeKindId,
    is_cut: &F,
    cut_spans: &[Span],
) -> Result<Arc<GreenNode>, &'static str>
where
    F: Fn(NodeKindId, FieldId) -> bool,
{
    project_cut_fields_pruned_with_token_ranges(
        node,
        base,
        node_offset,
        source_tokens,
        opaque_kind,
        is_cut,
        cut_spans,
        &[],
    )
}

#[allow(clippy::too_many_arguments)]
pub fn project_cut_fields_pruned_with_token_ranges<F>(
    node: &Arc<GreenNode>,
    base: u32,
    node_offset: u32,
    source_tokens: &[LosslessToken],
    opaque_kind: NodeKindId,
    is_cut: &F,
    cut_spans: &[Span],
    cut_tokens: &[(usize, usize)],
) -> Result<Arc<GreenNode>, &'static str>
where
    F: Fn(NodeKindId, FieldId) -> bool,
{
    let mut token_cursor = 0usize;
    let mut cut_cursor = 0usize;
    project_cut_fields_inner(
        node,
        base,
        node_offset,
        source_tokens,
        opaque_kind,
        is_cut,
        &mut token_cursor,
        cut_spans,
        cut_tokens,
        &mut cut_cursor,
    )
}

#[allow(clippy::too_many_arguments)]
fn project_cut_fields_inner<F>(
    node: &Arc<GreenNode>,
    base: u32,
    node_offset: u32,
    source_tokens: &[LosslessToken],
    opaque_kind: NodeKindId,
    is_cut: &F,
    token_cursor: &mut usize,
    cut_spans: &[Span],
    cut_tokens: &[(usize, usize)],
    cut_cursor: &mut usize,
) -> Result<Arc<GreenNode>, &'static str>
where
    F: Fn(NodeKindId, FieldId) -> bool,
{
    if !cut_spans.is_empty() {
        let node_start = base.saturating_add(node_offset);
        let node_end = node_start.saturating_add(node.width);
        let first = cut_spans.partition_point(|span| span.end <= node_start);
        if cut_spans
            .get(first)
            .is_none_or(|span| span.start >= node_end)
        {
            return Ok(Arc::clone(node));
        }
    }
    let mut output: Option<Vec<GreenChild>> = None;
    let mut child_offset = 0u32;
    for (child_index, child) in node.children.iter().enumerate() {
        let width = child.width();
        match child {
            GreenChild::Token(_) => {
                if let Some(children) = output.as_mut() {
                    children.push(child.clone());
                }
            }
            GreenChild::Node {
                field,
                node: child_node,
            } => {
                if is_cut(node.kind, *field) {
                    let body_start = base
                        .saturating_add(node_offset)
                        .saturating_add(child_offset);
                    let body_end = body_start.saturating_add(width);
                    let mut token_range = None;
                    while let Some(&(start, end)) = cut_tokens.get(*cut_cursor) {
                        let range_start = source_tokens
                            .get(start)
                            .map_or(body_start, |token| token.span.start);
                        let range_end = end
                            .checked_sub(1)
                            .and_then(|index| source_tokens.get(index))
                            .map_or(range_start, |token| token.span.end);
                        if range_end < body_start {
                            *cut_cursor += 1;
                            continue;
                        }
                        if range_start > body_end {
                            break;
                        }
                        *cut_cursor += 1;
                        token_range = Some((start, end));
                        break;
                    }
                    let tokens = collect_span_tokens(
                        source_tokens,
                        token_cursor,
                        body_start,
                        body_end,
                        child_node,
                        token_range,
                    );
                    let opaque = if tokens.is_empty() {
                        let mut flat = Vec::new();
                        collect_tree_tokens(child_node, &mut flat);
                        Arc::new(GreenNode::new(
                            opaque_kind,
                            child_node.width,
                            NodeFlags::OPAQUE,
                            flat.into_boxed_slice(),
                        ))
                    } else {
                        Arc::new(GreenNode::new(
                            opaque_kind,
                            child_node.width,
                            NodeFlags::OPAQUE,
                            tokens.into_boxed_slice(),
                        ))
                    };
                    let children = ensure_output(&mut output, node, child_index);
                    children.push(GreenChild::Node {
                        field: *field,
                        node: opaque,
                    });
                } else {
                    let rebuilt = project_cut_fields_inner(
                        child_node,
                        base,
                        node_offset.saturating_add(child_offset),
                        source_tokens,
                        opaque_kind,
                        is_cut,
                        token_cursor,
                        cut_spans,
                        cut_tokens,
                        cut_cursor,
                    )?;
                    if Arc::ptr_eq(&rebuilt, child_node) {
                        if let Some(children) = output.as_mut() {
                            children.push(child.clone());
                        }
                    } else {
                        let children = ensure_output(&mut output, node, child_index);
                        children.push(GreenChild::Node {
                            field: *field,
                            node: rebuilt,
                        });
                    }
                }
            }
        }
        child_offset = child_offset.saturating_add(width);
    }
    match output {
        Some(children) => Ok(Arc::new(GreenNode::new(
            node.kind,
            node.width,
            node.flags,
            children.into_boxed_slice(),
        ))),
        None => Ok(Arc::clone(node)),
    }
}

fn ensure_output<'a>(
    output: &'a mut Option<Vec<GreenChild>>,
    parent: &GreenNode,
    prefix_len: usize,
) -> &'a mut Vec<GreenChild> {
    if output.is_none() {
        let mut children = Vec::with_capacity(parent.children.len());
        children.extend_from_slice(&parent.children[..prefix_len]);
        *output = Some(children);
    }
    output.as_mut().expect("projection output initialized")
}

fn collect_zero_leaves(node: &GreenNode, offset: u32, out: &mut Vec<(u32, u16)>) {
    let mut child_offset = offset;
    for child in node.children.iter() {
        match child {
            GreenChild::Token(token) => {
                if token.width == 0 {
                    out.push((child_offset, token.kind));
                }
                child_offset = child_offset.saturating_add(token.width);
            }
            GreenChild::Node { node, .. } => {
                collect_zero_leaves(node, child_offset, out);
                child_offset = child_offset.saturating_add(node.width);
            }
        }
    }
}

fn collect_span_tokens(
    source_tokens: &[LosslessToken],
    cursor: &mut usize,
    body_start: u32,
    body_end: u32,
    cut_node: &GreenNode,
    token_range: Option<(usize, usize)>,
) -> Vec<GreenChild> {
    if *cursor > 0 && source_tokens[*cursor - 1].span.start > body_start {
        *cursor = source_tokens.partition_point(|token| token.span.start < body_start);
    }
    while *cursor < source_tokens.len() && source_tokens[*cursor].span.start < body_start {
        *cursor += 1;
    }
    let mut zero_counts: Vec<(u32, u16)> = Vec::new();
    collect_zero_leaves(cut_node, body_start, &mut zero_counts);
    let upper = source_tokens.partition_point(|token| token.span.start <= body_end);
    let mut tokens = Vec::with_capacity(upper.saturating_sub(*cursor));
    let mut index = *cursor;
    while index < source_tokens.len() {
        let token = source_tokens[index];
        if token.span.start > body_end {
            break;
        }
        if token.span.end <= body_end {
            let collapsed = token_range.is_some_and(|(start, end)| index >= start && index < end);
            let include = if token.width() == 0 {
                if collapsed {
                    true
                } else {
                    let matched = zero_counts
                        .iter()
                        .position(|&(offset, kind)| {
                            offset == token.span.start && kind == token.kind
                        })
                        .map(|position| {
                            zero_counts.swap_remove(position);
                            true
                        })
                        .unwrap_or(false);
                    let boundary = token.span.start == body_start || token.span.end == body_end;
                    if boundary { matched } else { true }
                }
            } else {
                true
            };
            if include {
                tokens.push(GreenChild::Token(GreenToken::new(
                    token.kind,
                    token.width(),
                    token.flags,
                )));
            }
        }
        index += 1;
    }
    *cursor = index;
    tokens
}
