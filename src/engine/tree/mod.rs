//! Persistent, source-backed lossless green tree, red cursors, and structural
//! validation utilities.

use crate::engine::diagnostics::CoreDiagnostic;
use crate::engine::schema::{
    FIRST_CUSTOM_TOKEN, FieldId, LanguageSpec, NodeFlags, NodeKindId, TOKEN_EOF, TOKEN_ERROR,
    TOKEN_MISSING, TokenFlags, TokenKindId,
};
use crate::engine::source::validate_span_len;
use crate::span::Span;
use std::collections::HashSet;
use std::sync::Arc;

/// Inline-first scoped trivia buffer for direct green-tree builders.
///
/// Most syntax tokens carry zero or one preceding trivia leaf. Keeping those
/// cases allocation-free avoids a thread-local pool round-trip per token;
/// longer runs spill to a heap vector.
#[derive(Clone, Debug)]
pub enum GreenTrivia {
    Empty,
    One(GreenChild),
    Many(Vec<GreenChild>),
}

impl GreenTrivia {
    #[must_use]
    pub fn new() -> Self {
        Self::Empty
    }

    pub fn push(&mut self, item: GreenChild) {
        match self {
            Self::Empty => *self = Self::One(item),
            Self::One(_) => {
                let previous = std::mem::replace(self, Self::Empty);
                let mut items = Vec::with_capacity(2);
                if let Self::One(first) = previous {
                    items.push(first);
                }
                items.push(item);
                *self = Self::Many(items);
            }
            Self::Many(items) => items.push(item),
        }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        match self {
            Self::Empty => 0,
            Self::One(_) => 1,
            Self::Many(items) => items.len(),
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Copy trivia leaves into a parent child vector without consuming self.
    pub fn append_to_ref(&self, out: &mut Vec<GreenChild>) {
        match self {
            Self::Empty => {}
            Self::One(item) => out.push(item.clone()),
            Self::Many(items) => out.extend(items.iter().cloned()),
        }
    }

    /// Move all trivia leaves into a parent child vector.
    pub fn append_to(self, out: &mut Vec<GreenChild>) {
        match self {
            Self::Empty => {}
            Self::One(item) => out.push(item),
            Self::Many(mut items) => out.append(&mut items),
        }
    }

    /// Total width and leaf token count of retained trivia leaves.
    pub fn width_and_token_count(&self) -> Result<(u32, u32), &'static str> {
        let mut width = 0u32;
        let mut tokens = 0u32;
        let mut count = |item: &GreenChild| -> Result<(), &'static str> {
            width = width
                .checked_add(item.width())
                .ok_or("entry_width_overflow")?;
            tokens = tokens.saturating_add(match item {
                GreenChild::Node { node, .. } => node.token_count,
                GreenChild::Token(_) => 1,
            });
            Ok(())
        };
        match self {
            Self::Empty => {}
            Self::One(item) => count(item)?,
            Self::Many(items) => {
                for item in items {
                    count(item)?;
                }
            }
        }
        Ok((width, tokens))
    }

    /// Transfer the backing leaves out as a vector.
    #[must_use]
    pub fn into_vec(self) -> Vec<GreenChild> {
        match self {
            Self::Empty => Vec::new(),
            Self::One(item) => vec![item],
            Self::Many(items) => items,
        }
    }

    /// Consume the trivia buffer as an exact boxed child slice.
    #[must_use]
    pub fn into_boxed_slice(self) -> Box<[GreenChild]> {
        self.into_vec().into_boxed_slice()
    }
}

impl Default for GreenTrivia {
    fn default() -> Self {
        Self::new()
    }
}

impl From<GreenTrivia> for Vec<GreenChild> {
    fn from(value: GreenTrivia) -> Self {
        value.into_vec()
    }
}

pub trait GreenChildSink {
    fn push_green(&mut self, child: GreenChild);
}

impl GreenChildSink for GreenTrivia {
    fn push_green(&mut self, child: GreenChild) {
        self.push(child);
    }
}

impl GreenChildSink for PooledChildren {
    fn push_green(&mut self, child: GreenChild) {
        self.push(child);
    }
}

impl GreenChildSink for Vec<GreenChild> {
    fn push_green(&mut self, child: GreenChild) {
        self.push(child);
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct GreenToken {
    pub kind: TokenKindId,
    pub width: u32,
    pub flags: TokenFlags,
}

impl GreenToken {
    #[must_use]
    pub const fn new(kind: TokenKindId, width: u32, flags: TokenFlags) -> Self {
        Self { kind, width, flags }
    }

    #[must_use]
    pub const fn is_missing(self) -> bool {
        self.kind == TOKEN_MISSING || self.flags.contains(TokenFlags::MISSING)
    }

    #[must_use]
    pub const fn is_synthetic(self) -> bool {
        self.flags.contains(TokenFlags::SYNTHETIC)
    }

    #[must_use]
    pub const fn is_trivia(self) -> bool {
        self.flags.contains(TokenFlags::TRIVIA)
    }
}

#[derive(Clone, Debug)]
pub enum GreenChild {
    Node {
        field: FieldId,
        node: Arc<GreenNode>,
    },
    Token(GreenToken),
}

impl GreenChild {
    #[must_use]
    pub fn width(&self) -> u32 {
        match self {
            Self::Node { node, .. } => node.width,
            Self::Token(token) => token.width,
        }
    }

    #[must_use]
    pub fn field(&self) -> FieldId {
        match self {
            Self::Node { field, .. } => *field,
            Self::Token(_) => 0,
        }
    }
}

/// Compact child storage for green nodes.
///
/// Nodes with zero or one child (overwhelmingly token wrappers such as
/// identifiers and literals) keep the child inline; only nodes with two or
/// more children allocate a boxed slice. The public read API behaves like a
/// `&[GreenChild]` slice through `Deref`.
#[derive(Clone, Debug)]
pub enum GreenChildren {
    Empty,
    One(GreenChild),
    Many(Box<[GreenChild]>),
}

impl GreenChildren {
    #[must_use]
    pub fn as_slice(&self) -> &[GreenChild] {
        match self {
            Self::Empty => &[],
            Self::One(child) => std::slice::from_ref(child),
            Self::Many(children) => children,
        }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.as_slice().len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.as_slice().is_empty()
    }

    pub(crate) fn heap_children_bytes(&self) -> usize {
        match self {
            Self::Empty | Self::One(_) => 0,
            Self::Many(children) => children.len() * std::mem::size_of::<GreenChild>(),
        }
    }

    fn into_owned_children(self) -> Vec<GreenChild> {
        match self {
            Self::Empty => Vec::new(),
            Self::One(child) => vec![child],
            Self::Many(children) => children.into_vec(),
        }
    }
}

impl std::ops::Deref for GreenChildren {
    type Target = [GreenChild];

    fn deref(&self) -> &Self::Target {
        self.as_slice()
    }
}

impl<'a> IntoIterator for &'a GreenChildren {
    type Item = &'a GreenChild;
    type IntoIter = std::slice::Iter<'a, GreenChild>;

    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

impl From<Vec<GreenChild>> for GreenChildren {
    fn from(mut children: Vec<GreenChild>) -> Self {
        match children.len() {
            0 => Self::Empty,
            1 => Self::One(children.pop().expect("length checked")),
            _ => Self::Many(children.into_boxed_slice()),
        }
    }
}

impl From<Box<[GreenChild]>> for GreenChildren {
    fn from(children: Box<[GreenChild]>) -> Self {
        Self::from(children.into_vec())
    }
}

impl FromIterator<GreenChild> for GreenChildren {
    fn from_iter<I: IntoIterator<Item = GreenChild>>(iter: I) -> Self {
        Self::from(iter.into_iter().collect::<Vec<_>>())
    }
}

#[derive(Clone, Debug)]
pub struct GreenNode {
    pub kind: NodeKindId,
    pub width: u32,
    /// Number of leaf token events (syntax, trivia, and zero-width synthetic)
    /// in this subtree. Used by incremental reuse to advance the raw token
    /// cursor without re-walking reused subtrees.
    pub token_count: u32,
    pub flags: NodeFlags,
    pub children: GreenChildren,
}

impl GreenNode {
    #[must_use]
    pub fn new<C: Into<GreenChildren>>(
        kind: NodeKindId,
        width: u32,
        flags: NodeFlags,
        children: C,
    ) -> Self {
        let children: GreenChildren = children.into();
        let token_count = children.iter().fold(0u32, |sum, child| match child {
            GreenChild::Node { node, .. } => sum.saturating_add(node.token_count),
            GreenChild::Token(_) => sum.saturating_add(1),
        });
        Self {
            kind,
            width,
            token_count,
            flags,
            children,
        }
    }

    #[must_use]
    pub fn has_errors(&self) -> bool {
        self.flags
            .intersects(NodeFlags::ERROR | NodeFlags::RECOVERED | NodeFlags::PARTIAL)
    }

    #[must_use]
    pub fn has_opaque(&self) -> bool {
        self.flags.contains(NodeFlags::OPAQUE)
    }

    #[must_use]
    pub fn is_top_item(&self) -> bool {
        self.flags.contains(NodeFlags::TOP_ITEM)
    }

    #[must_use]
    pub fn is_clean_top_item(&self) -> bool {
        self.is_top_item()
            && !self.flags.intersects(
                NodeFlags::ERROR
                    | NodeFlags::RECOVERED
                    | NodeFlags::OPAQUE
                    | NodeFlags::PARTIAL
                    | NodeFlags::CONTEXT_SENSITIVE,
            )
    }

    /// Approximate uniquely retained bytes reachable from this node (header +
    /// child slice + descendants). Shared subtrees are counted once per
    /// reachable object, not once per edge.
    #[must_use]
    pub fn retained_bytes(&self) -> usize {
        let mut total = 0usize;
        let mut seen: HashSet<*const GreenNode> = HashSet::new();
        let mut stack: Vec<&GreenNode> = vec![self];
        while let Some(node) = stack.pop() {
            if !seen.insert(std::ptr::from_ref(node)) {
                continue;
            }
            total = total
                .saturating_add(std::mem::size_of::<Self>())
                .saturating_add(node.children.heap_children_bytes());
            for child in node.children.iter() {
                if let GreenChild::Node { node, .. } = child {
                    stack.push(node);
                }
            }
        }
        total
    }
}

impl Drop for GreenNode {
    fn drop(&mut self) {
        // Explicitly drain descendant chains without relying on the call
        // stack; custom depth limits can otherwise turn destruction into a
        // process stack overflow.
        let children = std::mem::replace(&mut self.children, GreenChildren::Empty);
        let mut pending: Vec<GreenChild> = children.into_owned_children();
        while let Some(child) = pending.pop() {
            if let GreenChild::Node { node, .. } = child
                && let Ok(mut inner) = Arc::try_unwrap(node)
            {
                let inner_children = std::mem::replace(&mut inner.children, GreenChildren::Empty);
                match inner_children {
                    GreenChildren::Empty => {}
                    GreenChildren::One(child) => pending.push(child),
                    GreenChildren::Many(children) => pending.extend(children.into_vec()),
                }
                drop(inner);
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct CoreTree {
    pub root: Arc<GreenNode>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TreeStats {
    pub nodes: usize,
    pub tokens: usize,
    pub source_bytes: u32,
    pub retained_bytes: usize,
    pub max_depth: usize,
    pub error_nodes: usize,
    pub opaque_nodes: usize,
    pub missing_tokens: usize,
}

mod changed_ranges;
mod forest;
mod leading;
pub(crate) mod leaf_cache;
mod validate;
pub(crate) use leading::Leading;
pub(crate) use validate::{ParseTreeValidationError, TreeOpaqueKind, TreeOpaqueRegion};

impl CoreTree {
    #[must_use]
    pub fn new(root: Arc<GreenNode>) -> Self {
        Self { root }
    }

    #[must_use]
    pub fn width(&self) -> u32 {
        self.root.width
    }

    #[must_use]
    pub fn root_kind(&self) -> NodeKindId {
        self.root.kind
    }

    #[must_use]
    pub fn retained_bytes(&self) -> usize {
        self.root.retained_bytes()
    }

    #[must_use]
    pub fn walk(&self) -> Walk<'_> {
        Walk::new(&self.root)
    }

    #[must_use]
    pub fn cursor(&self) -> Cursor<'_> {
        Cursor::new(&self.root)
    }
}

mod inspect;
mod walk;
pub use forest::AmbiguityForest;
pub use walk::{Cursor, Walk, WalkItem, collect_tokens, lossless_yield, normalize_trivia};
mod walk_range;
pub(crate) use walk::{hoist_node, split_root_leading};
pub use walk_range::WalkRange;

#[cfg(test)]
mod tests;

thread_local! {
    static GREEN_CHILDREN_POOL: std::cell::RefCell<Vec<Vec<GreenChild>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

const GREEN_CHILDREN_POOL_LIMIT: usize = 64;

/// Return an emptied child buffer to the scoped pool. Callers transfer the
/// buffer's contents into inline node storage first; recycling avoids one
/// allocation for the next node that builds a longer child list.
pub(crate) fn recycle_green_children(mut buffer: Vec<GreenChild>) {
    buffer.clear();
    if buffer.capacity() == 0 {
        return;
    }
    let _ = GREEN_CHILDREN_POOL.try_with(|pool| {
        if let Ok(mut pool) = pool.try_borrow_mut()
            && pool.len() < GREEN_CHILDREN_POOL_LIMIT
        {
            pool.push(buffer);
        }
    });
}

/// Pooled mutable child vector for direct builders whose consumed trivia
/// prefix is then extended with syntax tokens and nested nodes.
pub struct PooledChildren {
    inner: Option<Vec<GreenChild>>,
}

impl PooledChildren {
    #[must_use]
    pub fn new() -> Self {
        let inner = GREEN_CHILDREN_POOL
            .with(|pool| pool.borrow_mut().pop())
            .unwrap_or_default();
        Self { inner: Some(inner) }
    }

    #[must_use]
    pub fn into_vec(mut self) -> Vec<GreenChild> {
        self.inner.take().unwrap_or_default()
    }

    #[must_use]
    pub fn into_boxed_slice(self) -> Box<[GreenChild]> {
        self.into_vec().into_boxed_slice()
    }

    /// Convert the collected children into compact green-node storage,
    /// returning a single-child buffer to the scoped pool.
    #[must_use]
    pub fn into_green_children(mut self) -> crate::engine::tree::GreenChildren {
        let inner = self.inner.take().unwrap_or_default();
        green_children_from_vec(inner)
    }
}

/// Convert a child vector into compact node storage. For zero or one child the
/// buffer is returned to the scoped pool instead of being boxed.
pub(crate) fn green_children_from_vec(
    mut children: Vec<GreenChild>,
) -> crate::engine::tree::GreenChildren {
    match children.len() {
        0 => {
            recycle_green_children(children);
            crate::engine::tree::GreenChildren::Empty
        }
        1 => {
            let child = children.pop().expect("length checked");
            recycle_green_children(children);
            crate::engine::tree::GreenChildren::One(child)
        }
        _ => crate::engine::tree::GreenChildren::Many(children.into_boxed_slice()),
    }
}

impl Default for PooledChildren {
    fn default() -> Self {
        Self::new()
    }
}

impl From<PooledChildren> for Vec<GreenChild> {
    fn from(value: PooledChildren) -> Self {
        value.into_vec()
    }
}

impl std::ops::Deref for PooledChildren {
    type Target = Vec<GreenChild>;

    fn deref(&self) -> &Self::Target {
        self.inner.as_ref().expect("child buffer present")
    }
}

impl std::ops::DerefMut for PooledChildren {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.inner.as_mut().expect("child buffer present")
    }
}

impl Drop for PooledChildren {
    fn drop(&mut self) {
        let Some(mut inner) = self.inner.take() else {
            return;
        };
        inner.clear();
        if inner.capacity() > 0 {
            let _ = GREEN_CHILDREN_POOL.try_with(|pool| {
                if let Ok(mut pool) = pool.try_borrow_mut()
                    && pool.len() < GREEN_CHILDREN_POOL_LIMIT
                {
                    pool.push(inner);
                }
            });
        }
    }
}
