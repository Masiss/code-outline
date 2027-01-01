//! Validated incremental subtree reuse protocol shared by the core parse
//! driver, language frontends, and incremental sessions.

use crate::engine::lex::LosslessToken;
use crate::engine::parse_plan::ParsePlan;
use crate::engine::schema::NodeFlags;
use crate::engine::tree::{CoreTree, GreenChild, GreenNode, Walk, WalkItem};
use crate::span::Span;
use std::collections::VecDeque;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReuseUnitKind {
    /// A complete top-level item in the module item list.
    TopItem,
    /// A complete statement in a block/suite statement list.
    Statement,
}

/// Explicit descriptor for a validated incremental subtree reuse decision.
/// Only candidates satisfying every field (unchanged source interval, exact
/// leaf-token sequence verified against the new token stream, unchanged entry
/// continuation/context, clean error/recovery/opacity flags, and a safe
/// following-token boundary) are inserted into [`ReuseCandidates`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ReuseDescriptor {
    pub language_id: std::borrow::Cow<'static, str>,
    pub plan: ParsePlan,
    pub unit: ReuseUnitKind,
    pub grammar_schema_version: u32,
    pub node_schema_version: u32,
    pub outline_projection_version: u32,
    pub frontend_contract_version: u32,
    pub old_span: Span,
    pub new_span: Span,
    pub old_token_start: usize,
    pub new_token_start: usize,
    pub token_count: usize,
    /// Parser list/continuation in which the reused node is entered.
    pub entry_continuation: &'static str,
    /// Evidence that lexical mode/scanner state at entry is unchanged.
    pub entry_lexical_state: &'static str,
    /// Nonterminal/kind accepted by the entry continuation.
    pub accepted_node_kind: std::borrow::Cow<'static, str>,
    /// State after completing the reused node before the next item/statement.
    pub exit_state: &'static str,
    /// Included-range / embedding context under which the candidate was built.
    pub included_range_context: &'static str,
    /// Clean node flags (no error, recovered, opaque, partial, or context
    /// sensitive flags) were checked before insertion.
    pub node_flags: NodeFlags,
    /// Following-token boundary was checked through the frontend hook.
    pub boundary_guarded: bool,
    /// Whether the boundary check also covered lookahead sensitivity.
    pub lookahead_guarded: bool,
}

#[derive(Clone, Debug)]
pub struct ReuseCandidate {
    pub node: Arc<GreenNode>,
    pub descriptor: ReuseDescriptor,
}

/// Validated reuse candidates ordered by the raw token index at which each
/// candidate starts in the new token stream.
///
/// Collection walks the old tree in source order, and span mapping preserves
/// that order, so parser consumption is monotonic. A compact FIFO avoids two
/// BTreeMap/Vec allocations per reusable top-level item on every edit.
#[derive(Clone, Debug, Default)]
pub struct ReuseCandidates {
    top_items: VecDeque<ReuseCandidate>,
    statements: VecDeque<ReuseCandidate>,
}

impl ReuseCandidates {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&mut self, candidate: ReuseCandidate) {
        match candidate.descriptor.unit {
            ReuseUnitKind::TopItem => self.top_items.push_back(candidate),
            ReuseUnitKind::Statement => self.statements.push_back(candidate),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.top_items.is_empty() && self.statements.is_empty()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.top_items.len() + self.statements.len()
    }

    pub fn take(&mut self, unit: ReuseUnitKind, new_token_start: usize) -> Option<ReuseCandidate> {
        let queue = match unit {
            ReuseUnitKind::TopItem => &mut self.top_items,
            ReuseUnitKind::Statement => &mut self.statements,
        };
        while let Some(front) = queue.front() {
            let start = front.descriptor.new_token_start;
            if start > new_token_start {
                return None;
            }
            if start == new_token_start {
                return queue.pop_front();
            }
            // The parser has already advanced past this candidate; it cannot
            // be consumed later in source order.
            queue.pop_front();
        }
        None
    }
}

/// Fallback leaf-sequence verification used when an edit could not reuse a
/// reused-token segment (for example after a full lexical fallback).
pub(crate) fn node_leaf_tokens_match(
    node: &GreenNode,
    tokens: &[LosslessToken],
    token_start: usize,
    expected_start: u32,
    expected_end: u32,
) -> bool {
    if node.width != expected_end.saturating_sub(expected_start) {
        return false;
    }
    let Some(first) = tokens.get(token_start) else {
        return false;
    };
    if first.span.start != expected_start {
        return false;
    }
    if node.token_count as usize > tokens.len().saturating_sub(token_start) {
        return false;
    }
    let wrapper = CoreTree::new(Arc::new(GreenNode::new(
        0,
        node.width,
        NodeFlags::NONE,
        vec![GreenChild::Node {
            field: 0,
            node: Arc::new(GreenNode::new(
                node.kind,
                node.width,
                node.flags,
                node.children.clone(),
            )),
        }]
        .into_boxed_slice(),
    )));
    let mut walk = Walk::new(&wrapper.root);
    let _ = walk.next();
    let mut consumed = 0usize;
    let mut offset = expected_start;
    for item in walk {
        if let WalkItem::Token { token, .. } = item {
            let Some(new_token) = tokens.get(token_start + consumed) else {
                return false;
            };
            if new_token.kind != token.kind
                || new_token.width() != token.width
                || new_token.flags != token.flags
            {
                return false;
            }
            if token.width > 0 {
                if new_token.span.start != offset {
                    return false;
                }
                offset = offset.saturating_add(token.width);
            } else if new_token.span.start < expected_start || new_token.span.start > expected_end {
                return false;
            }
            consumed += 1;
        }
    }
    consumed == node.token_count as usize && offset == expected_end
}
