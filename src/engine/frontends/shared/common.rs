//! Shared engine-frontend plumbing for lossless top-item parsing and reuse.

use crate::engine::budget::ParseBudget;
use crate::engine::diagnostics::{CoreDiagnostic, ParseStatus};
use crate::engine::events::EventBuffer;
use crate::engine::frontend::{ItemParse, ReuseCandidates, ReuseUnitKind};
use crate::engine::parser_support::TokenCursor;
use crate::engine::schema::NodeFlags;
use crate::engine::tree::GreenNode;
use std::sync::Arc;

/// Reuse one validated interior statement candidate at the parser's current
/// cursor position, emitting hoisted leading trivia before the spliced subtree.
pub(crate) fn try_reuse_statement(
    cursor: &mut TokenCursor<'_>,
    reuse: Option<&mut ReuseCandidates>,
    buffer: &mut EventBuffer,
    budget: &mut ParseBudget,
) -> bool {
    let raw_pos = cursor.source_pos();
    let Some(syntax_pos) = cursor.next_syntax_source_pos() else {
        return false;
    };
    let Some(reuse) = reuse else {
        return false;
    };
    let Some(candidate) = reuse.take(ReuseUnitKind::Statement, syntax_pos) else {
        return false;
    };
    let descriptor = candidate.descriptor;
    if descriptor.new_token_start != syntax_pos || descriptor.token_count == 0 {
        return false;
    }
    let Some(trivia_count) = syntax_pos.checked_sub(raw_pos) else {
        return false;
    };
    let Some(total_count) = trivia_count.checked_add(descriptor.token_count) else {
        return false;
    };
    let tokens = cursor.tokens();
    if total_count > tokens.len().saturating_sub(raw_pos) {
        return false;
    }
    if !cursor.skip_raw_tokens(total_count) {
        return false;
    }
    for token in &tokens[raw_pos..syntax_pos] {
        buffer.token(token.kind, token.width(), token.flags);
    }
    budget.record_reuse(
        1,
        u64::from(candidate.node.width),
        descriptor.token_count as u64,
    );
    buffer.reuse_node(candidate.node, 0);
    true
}

/// Build one top-level item result, combining parser recovery and budget status
/// into node flags with the shared status vocabulary.
pub(crate) fn finish_item(
    node: Arc<GreenNode>,
    diagnostics: Vec<CoreDiagnostic>,
    pending_recovered: bool,
    budget: &ParseBudget,
    next_token: usize,
) -> ItemParse {
    let mut status = match budget.status() {
        ParseStatus::ResourceExceeded(_)
        | ParseStatus::Partial(_)
        | ParseStatus::Cancelled
        | ParseStatus::Unsupported(_) => budget.status(),
        ParseStatus::Complete | ParseStatus::Recovered => ParseStatus::Complete,
    };
    if pending_recovered || !diagnostics.is_empty() {
        status = status.combine(ParseStatus::Recovered);
    }
    let mut flags = node.flags;
    match status {
        ParseStatus::Complete => {}
        ParseStatus::Recovered => flags |= NodeFlags::RECOVERED,
        ParseStatus::Partial(_) | ParseStatus::Cancelled | ParseStatus::ResourceExceeded(_) => {
            flags |= NodeFlags::PARTIAL | NodeFlags::RECOVERED;
        }
        ParseStatus::Unsupported(_) => flags |= NodeFlags::PARTIAL,
    }
    if flags != node.flags {
        let adjusted = GreenNode::new(node.kind, node.width, flags, node.children.clone());
        return ItemParse {
            node: Arc::new(adjusted),
            next_token,
            diagnostics,
            ambiguity_forests: Vec::new(),
            status,
        };
    }
    ItemParse {
        node,
        next_token,
        diagnostics,
        ambiguity_forests: Vec::new(),
        status,
    }
}

/// A direct-built green node whose leading trivia prefix has been separated.
///
/// Direct builders construct nodes bottom-up without a parent event frame.
/// Carrying the prefix separately lets a parent splice trivia before the node
/// without rebuilding already-created child nodes.
pub(crate) enum BuiltNode {
    Node {
        prefix: crate::engine::tree::Leading,
        node: std::sync::Arc<crate::engine::tree::GreenNode>,
    },
    Discard(crate::engine::schema::NodeKindId),
}

impl BuiltNode {
    pub(crate) fn from_parts(
        prefix: crate::engine::tree::Leading,
        node: std::sync::Arc<crate::engine::tree::GreenNode>,
    ) -> Self {
        Self::Node { prefix, node }
    }

    pub(crate) fn discard(kind: crate::engine::schema::NodeKindId) -> Self {
        Self::Discard(kind)
    }

    pub(crate) fn kind(&self) -> crate::engine::schema::NodeKindId {
        match self {
            Self::Node { node, .. } => node.kind,
            Self::Discard(kind) => *kind,
        }
    }

    pub(crate) fn push_to(
        self,
        out: &mut Vec<crate::engine::tree::GreenChild>,
        field: crate::engine::schema::FieldId,
    ) {
        match self {
            Self::Node { prefix, node } => {
                prefix.extend_into(out);
                out.push(crate::engine::tree::GreenChild::Node { field, node });
            }
            Self::Discard(_) => {}
        }
    }

    pub(crate) fn into_children(
        self,
        field: crate::engine::schema::FieldId,
    ) -> Vec<crate::engine::tree::GreenChild> {
        match self {
            Self::Node { prefix, node } => {
                let mut children = Vec::with_capacity(prefix.len() + 1);
                prefix.extend_into(&mut children);
                children.push(crate::engine::tree::GreenChild::Node { field, node });
                children
            }
            Self::Discard(_) => Vec::new(),
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> Option<(
        crate::engine::tree::Leading,
        std::sync::Arc<crate::engine::tree::GreenNode>,
    )> {
        match self {
            Self::Node { prefix, node } => Some((prefix, node)),
            Self::Discard(_) => None,
        }
    }
}

/// Finish a direct green node: separate its leading trivia prefix and build
/// the node with normalized children, without rebuilding child nodes.
pub(crate) fn finish_direct_node<C: Into<Vec<crate::engine::tree::GreenChild>>>(
    kind: crate::engine::schema::NodeKindId,
    flags: crate::engine::schema::NodeFlags,
    children: C,
) -> BuiltNode {
    finish_direct_node_inner(kind, flags, children, None, false).0
}

/// Cached variant used by direct parsers for single-token leaf nodes.
pub(crate) fn finish_direct_node_cached<C: Into<Vec<crate::engine::tree::GreenChild>>>(
    kind: crate::engine::schema::NodeKindId,
    flags: crate::engine::schema::NodeFlags,
    children: C,
    cache: &mut crate::engine::tree::leaf_cache::LeafCache,
) -> (BuiltNode, bool) {
    finish_direct_node_inner(kind, flags, children, Some(cache), false)
}

/// Cached leaf-node builder with parse-level accounting.
pub(crate) fn finish_direct_node_with_budget<C: Into<Vec<crate::engine::tree::GreenChild>>>(
    kind: crate::engine::schema::NodeKindId,
    flags: crate::engine::schema::NodeFlags,
    children: C,
    budget: &mut ParseBudget,
) -> BuiltNode {
    finish_direct_node_with_budget_mode(kind, flags, children, budget, false)
}

pub(crate) fn finish_direct_node_summary_with_budget<
    C: Into<Vec<crate::engine::tree::GreenChild>>,
>(
    kind: crate::engine::schema::NodeKindId,
    flags: crate::engine::schema::NodeFlags,
    children: C,
    budget: &mut ParseBudget,
) -> BuiltNode {
    finish_direct_node_with_budget_mode(kind, flags, children, budget, true)
}

fn finish_direct_node_with_budget_mode<C: Into<Vec<crate::engine::tree::GreenChild>>>(
    kind: crate::engine::schema::NodeKindId,
    flags: crate::engine::schema::NodeFlags,
    children: C,
    budget: &mut ParseBudget,
    trim_children: bool,
) -> BuiltNode {
    let (node, reused) = if trim_children {
        finish_direct_node_inner(kind, flags, children, Some(budget.leaf_cache_mut()), true)
    } else {
        finish_direct_node_cached(kind, flags, children, budget.leaf_cache_mut())
    };
    if reused {
        budget.record_reused_leaf();
    }
    node
}

fn finish_direct_node_inner<C: Into<Vec<crate::engine::tree::GreenChild>>>(
    kind: crate::engine::schema::NodeKindId,
    flags: crate::engine::schema::NodeFlags,
    children: C,
    mut cache: Option<&mut crate::engine::tree::leaf_cache::LeafCache>,
    trim_children: bool,
) -> (BuiltNode, bool) {
    let mut children: Vec<crate::engine::tree::GreenChild> = children.into();
    let split = children
        .iter()
        .take_while(|child| {
            matches!(
                child,
                crate::engine::tree::GreenChild::Token(token)
                    if token.flags.contains(crate::engine::schema::TokenFlags::TRIVIA)
            )
        })
        .count();
    let mut prefix = crate::engine::tree::Leading::None;
    if split > 0 {
        for item in children.drain(..split) {
            prefix.push(item);
        }
    }
    let mut width = 0u32;
    let mut token_count = 0u32;
    for child in children.iter() {
        width = width.saturating_add(child.width());
        token_count = token_count.saturating_add(match child {
            crate::engine::tree::GreenChild::Node { node, .. } => node.token_count,
            crate::engine::tree::GreenChild::Token(_) => 1,
        });
    }
    let trim_children = trim_children && children.len() > 1;
    let leaf_key = (children.len() == 1)
        .then(|| match &children[0] {
            crate::engine::tree::GreenChild::Token(token) => Some(
                crate::engine::tree::leaf_cache::LeafCache::key(kind, flags, *token),
            ),
            crate::engine::tree::GreenChild::Node { .. } => None,
        })
        .flatten();
    if let Some(key) = leaf_key
        && let Some(cache) = cache.as_mut()
        && let Some(existing) = cache.get(key)
    {
        return (BuiltNode::from_parts(prefix, existing), true);
    }
    let green_children = if trim_children {
        crate::engine::tree::GreenChildren::Empty
    } else {
        crate::engine::parser_support::green_children_from_vec(children)
    };
    let node = std::sync::Arc::new(crate::engine::tree::GreenNode {
        kind,
        width,
        token_count,
        flags,
        children: green_children,
    });
    if let Some(key) = leaf_key
        && let Some(cache) = cache.as_mut()
    {
        cache.insert(key, std::sync::Arc::clone(&node));
    }
    (BuiltNode::from_parts(prefix, node), false)
}

/// Emit a normalized direct-built node into an event buffer, emitting its
/// leading trivia prefix as token events before splicing the node.
pub(crate) fn reuse_built_node(
    buffer: &mut EventBuffer,
    built: BuiltNode,
    field: crate::engine::schema::FieldId,
) {
    if let Some((prefix, node)) = built.into_parts() {
        emit_leading_prefix(buffer, prefix);
        buffer.reuse_node(node, field);
    }
}

/// Reuse a sub-buffer tree whose nested nodes are already normalized, moving
/// only root-level leading trivia into preceding token events.
pub(crate) fn reuse_root_normalized_node(
    buffer: &mut EventBuffer,
    node: &std::sync::Arc<crate::engine::tree::GreenNode>,
    field: crate::engine::schema::FieldId,
) {
    let (prefix, normalized) = crate::engine::tree::split_root_leading(node);
    emit_leading_prefix(buffer, prefix);
    buffer.reuse_node(normalized, field);
}

fn emit_leading_prefix(buffer: &mut EventBuffer, prefix: crate::engine::tree::Leading) {
    prefix.for_each(|child| {
        if let crate::engine::tree::GreenChild::Token(token) = child {
            buffer.token(token.kind, token.width, token.flags);
        } else {
            debug_assert!(false, "leading prefix must contain trivia tokens only");
        }
    });
}
