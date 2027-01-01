//! Raw-token cardinality helpers for localized root reconstruction.
//!
//! Generated parsers may insert zero-width synthetic tokens (for example Go
//! implicit semicolons), so `GreenNode::token_count` can exceed the underlying
//! lossless token stream. Localized reconstruction needs raw token ranges; these
//! helpers recover positive-width leaf counts when the tree is raw-incompatible.

use crate::engine::diagnostics::CoreDiagnostic;
use crate::engine::frontend::EngineError;
use crate::engine::lex::LosslessToken;
use crate::engine::lex_incremental::LexDocument;
use crate::engine::tree::{GreenChild, GreenNode};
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

/// True when top-level tree leaves exceed raw lexer tokens because parser
/// output subdivides raw tokens (component templates, JSX/TSX) rather than
/// only adding zero-width synthetic tokens.
pub(super) fn tree_subdivides_raw_tokens(
    node: &GreenNode,
    old_token_count: usize,
    old_tokens: &[LosslessToken],
) -> bool {
    node.token_count as usize != old_token_count
        && old_tokens.iter().all(|token| token.width() > 0)
        && raw_token_count_node(node) != old_token_count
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

pub(super) fn filter_region_lexed_diagnostics(
    diagnostics: &[CoreDiagnostic],
    start: u32,
    end: u32,
) -> Option<Vec<CoreDiagnostic>> {
    let mut out = Vec::with_capacity(diagnostics.len());
    for diagnostic in diagnostics {
        if diagnostic.span.start < start
            || diagnostic.span.end > end
            || diagnostic.span.start >= end
        {
            return None;
        }
        out.push(*diagnostic);
    }
    Some(out)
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
