//! Transactional syntax event protocol, separate from the legacy semantic
//! event ABI used by `analysis`.

use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind, ParseStatus};
use crate::engine::schema::{FieldId, NodeFlags, NodeKindId, TokenFlags, TokenKindId};
use crate::engine::tree::{GreenChild, GreenNode, GreenToken};
use crate::span::Span;
use std::cell::{Cell, RefCell};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub enum SyntaxEvent {
    StartNode {
        kind: NodeKindId,
        field: FieldId,
        flags: NodeFlags,
    },
    FinishNode,
    Token {
        kind: TokenKindId,
        width: u32,
        flags: TokenFlags,
    },
    /// Splice an immutable green subtree (used by incremental reparsing).
    ReuseNode {
        node: Arc<GreenNode>,
        field: FieldId,
    },
    /// A summary-mode validating subtree that was parsed without emitting
    /// child events or allocating child nodes. Carries its final metadata.
    CollapsedNode {
        kind: NodeKindId,
        field: FieldId,
        flags: NodeFlags,
        width: u32,
        token_count: u32,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EventCheckpoint {
    pub events_len: usize,
    pub diagnostics_len: usize,
    pub status: Option<ParseStatus>,
}

thread_local! {
    static EVENT_BUFFER_POOL: RefCell<Vec<Vec<SyntaxEvent>>> = const { RefCell::new(Vec::new()) };
    static EVENT_BUFFER_POOL_ACTIVE: Cell<usize> = const { Cell::new(0) };
}

const EVENT_BUFFER_POOL_LIMIT: usize = 64;

/// Scopes thread-local event-buffer recycling to one module parse so normal
/// callers and long-lived sessions do not retain pooled allocations.
pub(crate) struct EventBufferPoolGuard;

impl EventBufferPoolGuard {
    pub(crate) fn new() -> Self {
        EVENT_BUFFER_POOL_ACTIVE.with(|active| {
            let depth = active.get();
            if depth == 0 {
                EVENT_BUFFER_POOL.with(|pool| {
                    if let Ok(mut pool) = pool.try_borrow_mut() {
                        pool.clear();
                    }
                });
            }
            active.set(depth + 1);
        });
        Self
    }
}

impl Drop for EventBufferPoolGuard {
    fn drop(&mut self) {
        EVENT_BUFFER_POOL_ACTIVE.with(|active| {
            let depth = active.get().saturating_sub(1);
            active.set(depth);
            if depth == 0 {
                EVENT_BUFFER_POOL.with(|pool| {
                    if let Ok(mut pool) = pool.try_borrow_mut() {
                        pool.clear();
                    }
                });
            }
        });
    }
}

#[derive(Clone, Debug)]
pub struct EventBuffer {
    events: Vec<SyntaxEvent>,
    diagnostics: Vec<CoreDiagnostic>,
    status: Option<ParseStatus>,
    suppress_events: u32,
    #[cfg(feature = "grammar-dev")]
    reused_from_pool: bool,
}

impl Default for EventBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl EventBuffer {
    #[must_use]
    pub fn new() -> Self {
        let pooled = if EVENT_BUFFER_POOL_ACTIVE.with(|active| active.get() > 0) {
            EVENT_BUFFER_POOL
                .with(|pool| pool.try_borrow_mut().ok().and_then(|mut pool| pool.pop()))
        } else {
            None
        };
        #[cfg(feature = "grammar-dev")]
        let reused_from_pool = pooled.is_some();
        Self {
            events: pooled.unwrap_or_default(),
            diagnostics: Vec::new(),
            status: None,
            suppress_events: 0,
            #[cfg(feature = "grammar-dev")]
            reused_from_pool,
        }
    }

    #[must_use]
    pub fn events(&self) -> &[SyntaxEvent] {
        &self.events
    }

    #[cfg(feature = "grammar-dev")]
    #[must_use]
    pub fn event_capacity(&self) -> usize {
        self.events.capacity()
    }

    #[cfg(feature = "grammar-dev")]
    #[must_use]
    pub fn reused_from_pool(&self) -> bool {
        self.reused_from_pool
    }

    #[must_use]
    pub fn diagnostics(&self) -> &[CoreDiagnostic] {
        &self.diagnostics
    }

    #[must_use]
    pub fn status(&self) -> Option<ParseStatus> {
        self.status
    }

    pub fn checkpoint(&self) -> EventCheckpoint {
        EventCheckpoint {
            events_len: self.events.len(),
            diagnostics_len: self.diagnostics.len(),
            status: self.status,
        }
    }

    pub fn rollback(&mut self, checkpoint: EventCheckpoint) {
        self.events.truncate(checkpoint.events_len);
        self.diagnostics.truncate(checkpoint.diagnostics_len);
        self.status = checkpoint.status;
    }

    pub fn start_node(&mut self, kind: NodeKindId, field: FieldId, flags: NodeFlags) {
        if self.suppress_events == 0 {
            self.events
                .push(SyntaxEvent::StartNode { kind, field, flags });
        }
    }

    pub fn finish_node(&mut self) {
        if self.suppress_events == 0 {
            self.events.push(SyntaxEvent::FinishNode);
        }
    }

    pub fn token(&mut self, kind: TokenKindId, width: u32, flags: TokenFlags) {
        if self.suppress_events == 0 {
            self.events.push(SyntaxEvent::Token { kind, width, flags });
        }
    }

    pub fn reuse_node(&mut self, node: Arc<GreenNode>, field: FieldId) {
        if self.suppress_events == 0 {
            self.events.push(SyntaxEvent::ReuseNode { node, field });
        }
    }

    pub(crate) fn begin_summary_collapse(&mut self) {
        self.suppress_events = self.suppress_events.saturating_add(1);
    }

    pub(crate) fn end_summary_collapse(&mut self) {
        self.suppress_events = self.suppress_events.saturating_sub(1);
    }

    pub(crate) fn collapsed_node(
        &mut self,
        kind: NodeKindId,
        field: FieldId,
        flags: NodeFlags,
        width: u32,
        token_count: u32,
    ) {
        if self.suppress_events == 0 {
            self.events.push(SyntaxEvent::CollapsedNode {
                kind,
                field,
                flags,
                width,
                token_count,
            });
        }
    }

    pub fn diagnostic(&mut self, kind: DiagnosticKind, span: Span) {
        self.diagnostics.push(CoreDiagnostic::new(kind, span));
    }

    pub fn mark_status(&mut self, status: ParseStatus) {
        self.status = Some(self.status.unwrap_or(ParseStatus::Complete).combine(status));
    }

    pub fn append(&mut self, other: &mut Self) {
        self.events.append(&mut other.events);
        self.diagnostics.append(&mut other.diagnostics);
        if let Some(status) = other.status.take() {
            self.mark_status(status);
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}

impl Drop for EventBuffer {
    fn drop(&mut self) {
        if !EVENT_BUFFER_POOL_ACTIVE.with(|active| active.get() > 0) {
            return;
        }
        if self.events.capacity() == 0 {
            return;
        }
        let mut events = std::mem::take(&mut self.events);
        events.clear();
        let _ = EVENT_BUFFER_POOL.try_with(|pool| {
            if let Ok(mut pool) = pool.try_borrow_mut()
                && pool.len() < EVENT_BUFFER_POOL_LIMIT
            {
                pool.push(events);
            }
        });
    }
}

/// Helper to build a standalone item root from an event buffer.
///
/// Nested semantic nodes are built already trivia-normalized: leading trivia
/// emitted lazily inside a nested node is routed to the nearest ancestor that
/// already has content (or to the item root when no ancestor has content).
/// The root keeps its own leading trivia; the module driver hoists that prefix.
pub fn event_buffer_to_green(buffer: &EventBuffer) -> Result<Arc<GreenNode>, String> {
    buffer.to_green()
}

mod summary;
pub use summary::event_buffer_to_green_summary;

impl EventBuffer {
    fn to_green(&self) -> Result<Arc<GreenNode>, String> {
        let events = self.events.as_slice();

        // First pass: validate the stream and compute exact capacities after the
        // same leading-trivia routing performed by the build pass.
        struct PreFrame {
            node_id: usize,
            has_content: bool,
        }
        let mut capacities: Vec<usize> = Vec::new();
        let mut open: Vec<PreFrame> = Vec::new();
        let mut max_depth = 0usize;
        let mut root_seen = false;
        for (index, event) in events.iter().enumerate() {
            match event {
                SyntaxEvent::StartNode { .. } => {
                    let node_id = capacities.len();
                    capacities.push(0);
                    open.push(PreFrame {
                        node_id,
                        has_content: false,
                    });
                    max_depth = max_depth.max(open.len());
                }
                SyntaxEvent::FinishNode => {
                    let _ = open
                        .pop()
                        .ok_or_else(|| format!("finish without start at event {index}"))?;
                    if let Some(parent) = open.last_mut() {
                        capacities[parent.node_id] = capacities[parent.node_id].saturating_add(1);
                        parent.has_content = true;
                    } else {
                        if root_seen {
                            return Err("event stream has multiple root nodes".to_owned());
                        }
                        root_seen = true;
                    }
                }
                SyntaxEvent::Token { flags, .. } => {
                    let Some(current_index) = open.len().checked_sub(1) else {
                        return Err(format!("token outside node at event {index}"));
                    };
                    let current = &open[current_index];
                    let target = if !current.has_content && flags.contains(TokenFlags::TRIVIA) {
                        if current_index == 0 {
                            0
                        } else {
                            let mut target = 0usize;
                            for candidate in (0..current_index).rev() {
                                if open[candidate].has_content {
                                    target = candidate;
                                    break;
                                }
                            }
                            target
                        }
                    } else {
                        current_index
                    };
                    let node_id = open[target].node_id;
                    capacities[node_id] = capacities[node_id].saturating_add(1);
                    if target == current_index && !flags.contains(TokenFlags::TRIVIA) {
                        open[target].has_content = true;
                    }
                }
                SyntaxEvent::ReuseNode { .. } => {
                    let Some(current) = open.last_mut() else {
                        return Err(format!("reuse outside node at event {index}"));
                    };
                    capacities[current.node_id] = capacities[current.node_id].saturating_add(1);
                    current.has_content = true;
                }
                SyntaxEvent::CollapsedNode { .. } => {
                    let Some(current) = open.last_mut() else {
                        return Err(format!("collapsed outside node at event {index}"));
                    };
                    capacities[current.node_id] = capacities[current.node_id].saturating_add(1);
                    current.has_content = true;
                }
            }
        }
        if !open.is_empty() {
            return Err("event stream has unclosed nodes".to_owned());
        }
        if !root_seen {
            return Err("event stream has no root node".to_owned());
        }

        let mut stack: Vec<Frame> = Vec::with_capacity(max_depth);
        let mut root: Option<Arc<GreenNode>> = None;
        let mut next_node_id = 0usize;
        for (index, event) in events.iter().enumerate() {
            match event {
                SyntaxEvent::StartNode { kind, field, flags } => {
                    let capacity = capacities.get(next_node_id).copied().unwrap_or(0);
                    next_node_id += 1;
                    stack.push(Frame {
                        kind: *kind,
                        field: *field,
                        flags: *flags,
                        children: Vec::with_capacity(capacity),
                        width: 0,
                        token_count: 0,
                        has_content: false,
                    });
                }
                SyntaxEvent::FinishNode => {
                    let frame = stack
                        .pop()
                        .ok_or_else(|| format!("finish without start at event {index}"))?;
                    let node = Arc::new(GreenNode {
                        kind: frame.kind,
                        width: frame.width,
                        token_count: frame.token_count,
                        flags: frame.flags,
                        children: frame.children.into(),
                    });
                    if let Some(parent) = stack.last_mut() {
                        parent.width = parent
                            .width
                            .checked_add(node.width)
                            .ok_or_else(|| "node width overflow".to_owned())?;
                        parent.token_count = parent.token_count.saturating_add(node.token_count);
                        parent.has_content = true;
                        parent.children.push(GreenChild::Node {
                            field: frame.field,
                            node,
                        });
                    } else {
                        if root.is_some() {
                            return Err("event stream has multiple root nodes".to_owned());
                        }
                        root = Some(node);
                    }
                }
                SyntaxEvent::Token { kind, width, flags } => {
                    let Some(current_index) = stack.len().checked_sub(1) else {
                        return Err(format!("token outside node at event {index}"));
                    };
                    let target = if !stack[current_index].has_content
                        && flags.contains(TokenFlags::TRIVIA)
                    {
                        if current_index == 0 {
                            0
                        } else {
                            let mut target = 0usize;
                            for candidate in (0..current_index).rev() {
                                if stack[candidate].has_content {
                                    target = candidate;
                                    break;
                                }
                            }
                            target
                        }
                    } else {
                        current_index
                    };
                    let frame = &mut stack[target];
                    frame.width = frame
                        .width
                        .checked_add(*width)
                        .ok_or_else(|| "node width overflow".to_owned())?;
                    frame.token_count = frame.token_count.saturating_add(1);
                    frame.children.push(GreenChild::Token(GreenToken {
                        kind: *kind,
                        width: *width,
                        flags: *flags,
                    }));
                    if target == current_index && !flags.contains(TokenFlags::TRIVIA) {
                        frame.has_content = true;
                    }
                }
                SyntaxEvent::ReuseNode { node, field } => {
                    let frame = stack
                        .last_mut()
                        .ok_or_else(|| format!("reuse outside node at event {index}"))?;
                    frame.width = frame
                        .width
                        .checked_add(node.width)
                        .ok_or_else(|| "node width overflow".to_owned())?;
                    frame.token_count = frame.token_count.saturating_add(node.token_count);
                    frame.has_content = true;
                    frame.children.push(GreenChild::Node {
                        field: *field,
                        node: Arc::clone(node),
                    });
                }
                SyntaxEvent::CollapsedNode {
                    kind,
                    field,
                    flags,
                    width,
                    token_count,
                } => {
                    let frame = stack
                        .last_mut()
                        .ok_or_else(|| format!("collapsed outside node at event {index}"))?;
                    frame.width = frame
                        .width
                        .checked_add(*width)
                        .ok_or_else(|| "node width overflow".to_owned())?;
                    frame.token_count = frame.token_count.saturating_add(*token_count);
                    frame.has_content = true;
                    frame.children.push(GreenChild::Node {
                        field: *field,
                        node: Arc::new(GreenNode {
                            kind: *kind,
                            width: *width,
                            token_count: *token_count,
                            flags: *flags,
                            children: crate::engine::tree::GreenChildren::Empty,
                        }),
                    });
                }
            }
        }
        if !stack.is_empty() {
            return Err("event stream has unclosed nodes".to_owned());
        }
        root.ok_or_else(|| "event stream has no root node".to_owned())
    }
}

struct Frame {
    kind: NodeKindId,
    field: FieldId,
    flags: NodeFlags,
    children: Vec<GreenChild>,
    width: u32,
    token_count: u32,
    has_content: bool,
}

/// Validate event balance without building a tree.
pub fn validate_events(events: &[SyntaxEvent]) -> Result<usize, String> {
    let mut depth = 0usize;
    let mut roots = 0usize;
    for (index, event) in events.iter().enumerate() {
        match event {
            SyntaxEvent::StartNode { .. } => depth += 1,
            SyntaxEvent::FinishNode => {
                if depth == 0 {
                    return Err(format!("finish without start at event {index}"));
                }
                depth -= 1;
                if depth == 0 {
                    roots += 1;
                }
            }
            SyntaxEvent::Token { .. }
            | SyntaxEvent::ReuseNode { .. }
            | SyntaxEvent::CollapsedNode { .. } => {
                if depth == 0 {
                    return Err(format!("leaf outside node at event {index}"));
                }
            }
        }
    }
    if depth != 0 {
        return Err("unclosed node at end of events".to_owned());
    }
    if roots != 1 {
        return Err(format!("expected one root node, found {roots}"));
    }
    Ok(roots)
}
