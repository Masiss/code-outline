//! Typed/untyped syntax queries over an immutable green tree. Query matching
//! is read-only, deterministic, source-ordered, and never allocates syntax
//! nodes. A query filtering a complete CST is not selective parsing.

use crate::engine::schema::{FieldId, NodeFlags, NodeKindId, TokenFlags, TokenKindId};
use crate::engine::tree::{CoreTree, GreenChild, GreenNode};
use crate::span::Span;

/// A structural pattern. `children` matches an ordered subsequence of
/// immediate children (nodes or tokens); omit for "any children".
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Pattern {
    Node {
        kind: Option<NodeKindId>,
        field: Option<FieldId>,
        flags_required: NodeFlags,
        children: Vec<Pattern>,
        capture: Option<String>,
    },
    Token {
        kind: Option<TokenKindId>,
        flags_required: TokenFlags,
        capture: Option<String>,
    },
}

impl Pattern {
    #[must_use]
    pub fn any_node() -> Self {
        Self::Node {
            kind: None,
            field: None,
            flags_required: NodeFlags::NONE,
            children: Vec::new(),
            capture: None,
        }
    }

    #[must_use]
    pub fn node(kind: NodeKindId) -> Self {
        Self::Node {
            kind: Some(kind),
            field: None,
            flags_required: NodeFlags::NONE,
            children: Vec::new(),
            capture: None,
        }
    }

    #[must_use]
    pub fn token(kind: TokenKindId) -> Self {
        Self::Token {
            kind: Some(kind),
            flags_required: TokenFlags::NONE,
            capture: None,
        }
    }

    #[must_use]
    pub fn with_field(mut self, field: FieldId) -> Self {
        if let Self::Node { field: slot, .. } = &mut self {
            *slot = Some(field);
        }
        self
    }

    #[must_use]
    pub fn with_capture(mut self, name: impl Into<String>) -> Self {
        let name = Some(name.into());
        match &mut self {
            Self::Node { capture, .. } | Self::Token { capture, .. } => *capture = name,
        }
        self
    }

    #[must_use]
    pub fn with_children(mut self, children: Vec<Self>) -> Self {
        if let Self::Node { children: slot, .. } = &mut self {
            *slot = children;
        }
        self
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum CaptureKind {
    Node(NodeKindId),
    Token(TokenKindId),
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Capture {
    pub name: String,
    pub span: Span,
    pub kind: CaptureKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SyntaxQuery {
    pub roots: Vec<Pattern>,
}

impl SyntaxQuery {
    #[must_use]
    pub fn new(roots: Vec<Pattern>) -> Self {
        Self { roots }
    }

    #[must_use]
    pub fn single(pattern: Pattern) -> Self {
        Self {
            roots: vec![pattern],
        }
    }
}

struct MatchState<'a> {
    captures: &'a mut Vec<Capture>,
}

fn push_capture(captures: &mut Vec<Capture>, name: &Option<String>, span: Span, kind: CaptureKind) {
    if let Some(name) = name {
        captures.push(Capture {
            name: name.clone(),
            span,
            kind,
        });
    }
}

fn match_node(
    node: &GreenNode,
    span: Span,
    field: FieldId,
    pattern: &Pattern,
    state: &mut MatchState<'_>,
    depth: usize,
) -> bool {
    if depth > 256 {
        return false;
    }
    let Pattern::Node {
        kind,
        field: required_field,
        flags_required,
        children,
        capture,
    } = pattern
    else {
        return false;
    };
    if let Some(kind) = kind
        && *kind != node.kind
    {
        return false;
    }
    if let Some(required_field) = required_field
        && *required_field != field
    {
        return false;
    }
    if !node.flags.contains(*flags_required) {
        return false;
    }
    let checkpoint = state.captures.len();
    push_capture(state.captures, capture, span, CaptureKind::Node(node.kind));
    if children.is_empty() || match_children(&node.children, span.start, children, state, depth + 1)
    {
        true
    } else {
        state.captures.truncate(checkpoint);
        false
    }
}

fn match_children(
    children: &[GreenChild],
    base: u32,
    patterns: &[Pattern],
    state: &mut MatchState<'_>,
    depth: usize,
) -> bool {
    if patterns.is_empty() {
        return true;
    }
    // Ordered subsequence search with backtracking over child positions.
    let mut starts = Vec::new();
    let mut offset = base;
    for child in children {
        starts.push(offset);
        offset = offset.saturating_add(child.width());
    }
    struct Search<'a> {
        children: &'a [GreenChild],
        offsets: &'a [u32],
        patterns: &'a [Pattern],
    }
    fn search(
        context: &Search<'_>,
        child_index: usize,
        pattern_index: usize,
        state: &mut MatchState<'_>,
        failed: &mut std::collections::HashSet<(usize, usize)>,
        depth: usize,
    ) -> bool {
        if pattern_index == context.patterns.len() {
            return true;
        }
        if child_index >= context.children.len() || depth > 256 {
            return false;
        }
        if failed.contains(&(child_index, pattern_index)) {
            return false;
        }
        for index in child_index..context.children.len() {
            let checkpoint = state.captures.len();
            let candidate = &context.patterns[pattern_index];
            let matched = match (candidate, &context.children[index]) {
                (Pattern::Node { .. }, GreenChild::Node { field, node }) => {
                    let span =
                        Span::new(context.offsets[index], context.offsets[index] + node.width);
                    match_node(node, span, *field, candidate, state, depth + 1)
                }
                (Pattern::Token { .. }, GreenChild::Token(token)) => {
                    if let Pattern::Token {
                        kind,
                        flags_required,
                        capture,
                    } = candidate
                    {
                        if let Some(kind) = kind
                            && *kind != token.kind
                        {
                            false
                        } else if !token.flags.contains(*flags_required) {
                            false
                        } else {
                            push_capture(
                                state.captures,
                                capture,
                                Span::new(
                                    context.offsets[index],
                                    context.offsets[index] + token.width,
                                ),
                                CaptureKind::Token(token.kind),
                            );
                            true
                        }
                    } else {
                        false
                    }
                }
                _ => false,
            };
            if matched
                && search(
                    context,
                    index + 1,
                    pattern_index + 1,
                    state,
                    failed,
                    depth + 1,
                )
            {
                return true;
            }
            state.captures.truncate(checkpoint);
        }
        failed.insert((child_index, pattern_index));
        false
    }
    let context = Search {
        children,
        offsets: &starts,
        patterns,
    };
    let mut failed = std::collections::HashSet::new();
    search(&context, 0, 0, state, &mut failed, depth)
}

/// Run a query over the whole tree, returning captures in deterministic
/// source/traversal order.
#[must_use]
pub fn query(tree: &CoreTree, syntax: &SyntaxQuery) -> Vec<Capture> {
    let mut captures = Vec::new();
    let walk = tree.walk();
    for item in walk {
        match item {
            crate::engine::tree::WalkItem::Node {
                node, span, field, ..
            } => {
                for pattern in &syntax.roots {
                    let checkpoint = captures.len();
                    let mut state = MatchState {
                        captures: &mut captures,
                    };
                    if !match_node(node, span, field, pattern, &mut state, 0) {
                        captures.truncate(checkpoint);
                    }
                }
            }
            crate::engine::tree::WalkItem::Token { token, span, .. } => {
                for pattern in &syntax.roots {
                    if let Pattern::Token {
                        kind,
                        flags_required,
                        capture,
                    } = pattern
                        && kind.is_none_or(|kind| kind == token.kind)
                        && token.flags.contains(*flags_required)
                    {
                        push_capture(&mut captures, capture, span, CaptureKind::Token(token.kind));
                    }
                }
            }
        }
    }
    captures
}

/// Convenience helper to find all nodes of a kind.
#[must_use]
pub fn find_nodes(tree: &CoreTree, kind: NodeKindId) -> Vec<Span> {
    let mut spans = Vec::new();
    let walk = tree.walk();
    for item in walk {
        if let crate::engine::tree::WalkItem::Node {
            kind: item_kind,
            span,
            ..
        } = item
            && item_kind == kind
        {
            spans.push(span);
        }
    }
    spans
}

/// Convenience helper to find all nodes carrying a field from a matching parent.
#[must_use]
pub fn find_field_nodes(tree: &CoreTree, field: FieldId) -> Vec<Span> {
    let mut spans = Vec::new();
    for item in tree.walk() {
        if let crate::engine::tree::WalkItem::Node {
            field: item_field,
            span,
            ..
        } = item
            && item_field == field
        {
            spans.push(span);
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::schema::{NodeFlags, TokenFlags};
    use std::sync::Arc;

    fn tree() -> CoreTree {
        let child = Arc::new(GreenNode::new(
            2,
            3,
            NodeFlags::NONE,
            vec![
                GreenChild::Token(crate::engine::tree::GreenToken::new(
                    16,
                    1,
                    TokenFlags::NONE,
                )),
                GreenChild::Token(crate::engine::tree::GreenToken::new(
                    17,
                    2,
                    TokenFlags::TRIVIA,
                )),
            ]
            .into_boxed_slice(),
        ));
        let root = Arc::new(GreenNode::new(
            1,
            4,
            NodeFlags::TOP_ITEM,
            vec![
                GreenChild::Node {
                    field: 1,
                    node: child,
                },
                GreenChild::Token(crate::engine::tree::GreenToken::new(
                    16,
                    1,
                    TokenFlags::NONE,
                )),
            ]
            .into_boxed_slice(),
        ));
        CoreTree::new(root)
    }

    #[test]
    fn query_finds_nested_nodes_fields_and_tokens() {
        let tree = tree();
        let query = SyntaxQuery::single(Pattern::node(1).with_capture("root").with_children(vec![
                    Pattern::node(2).with_field(1).with_capture("child").with_children(vec![
                        Pattern::token(16).with_capture("ident"),
                    ]),
                ]));
        let captures = super::query(&tree, &query);
        let names: Vec<_> = captures.iter().map(|c| (c.name.as_str(), c.span)).collect();
        assert_eq!(
            names,
            vec![
                ("root", Span::new(0, 4)),
                ("child", Span::new(0, 3)),
                ("ident", Span::new(0, 1)),
            ]
        );
        assert_eq!(find_nodes(&tree, 2), vec![Span::new(0, 3)]);
        assert_eq!(find_field_nodes(&tree, 1), vec![Span::new(0, 3)]);
    }

    #[test]
    fn token_query_returns_all_matching_tokens_in_order() {
        let tree = tree();
        let query = SyntaxQuery::single(Pattern::token(16).with_capture("id"));
        let captures = super::query(&tree, &query);
        let spans: Vec<_> = captures.iter().map(|c| c.span).collect();
        assert_eq!(spans, vec![Span::new(0, 1), Span::new(3, 4)]);
    }
}
