//! Summary-mode event-tree builder with collapsed body subtrees.

use super::{EventBuffer, SyntaxEvent};
use crate::engine::schema::{FieldId, NodeFlags, NodeKindId, TokenFlags};
use crate::engine::tree::{GreenChild, GreenNode, GreenToken};
use std::sync::Arc;

/// Build a green item root while collapsing subtrees selected by `collapse`.
/// A collapsed node keeps its kind/width/token-count/flags but drops all
/// descendant child storage; nested collapsed frames allocate no nodes at all.
pub fn event_buffer_to_green_summary(
    buffer: &EventBuffer,
    collapse: impl Fn(NodeKindId, Option<NodeKindId>) -> bool,
) -> Result<Arc<GreenNode>, String> {
    struct SummaryFrame {
        kind: NodeKindId,
        field: FieldId,
        flags: NodeFlags,
        children: Vec<GreenChild>,
        width: u32,
        token_count: u32,
        has_content: bool,
        collapsed: bool,
    }
    let events = buffer.events.as_slice();
    let mut stack: Vec<SummaryFrame> = Vec::new();
    let mut root: Option<Arc<GreenNode>> = None;
    for (index, event) in events.iter().enumerate() {
        match event {
            SyntaxEvent::StartNode { kind, field, flags } => {
                let parent_kind = stack.last().map(|frame| frame.kind);
                let collapsed = stack.last().is_some_and(|frame| frame.collapsed)
                    || collapse(*kind, parent_kind);
                stack.push(SummaryFrame {
                    kind: *kind,
                    field: *field,
                    flags: *flags,
                    children: Vec::new(),
                    width: 0,
                    token_count: 0,
                    has_content: false,
                    collapsed,
                });
            }
            SyntaxEvent::FinishNode => {
                let frame = stack
                    .pop()
                    .ok_or_else(|| format!("finish without start at event {index}"))?;
                if let Some(parent) = stack.last_mut() {
                    parent.width = parent
                        .width
                        .checked_add(frame.width)
                        .ok_or_else(|| "node width overflow".to_owned())?;
                    parent.token_count = parent.token_count.saturating_add(frame.token_count);
                    parent.has_content = true;
                    if parent.collapsed {
                        continue;
                    }
                    let node = if frame.collapsed {
                        Arc::new(GreenNode {
                            kind: frame.kind,
                            width: frame.width,
                            token_count: frame.token_count,
                            flags: frame.flags,
                            children: crate::engine::tree::GreenChildren::Empty,
                        })
                    } else {
                        Arc::new(GreenNode {
                            kind: frame.kind,
                            width: frame.width,
                            token_count: frame.token_count,
                            flags: frame.flags,
                            children: frame.children.into(),
                        })
                    };
                    parent.children.push(GreenChild::Node {
                        field: frame.field,
                        node,
                    });
                } else {
                    if root.is_some() {
                        return Err("event stream has multiple root nodes".to_owned());
                    }
                    let node = if frame.collapsed {
                        Arc::new(GreenNode {
                            kind: frame.kind,
                            width: frame.width,
                            token_count: frame.token_count,
                            flags: frame.flags,
                            children: crate::engine::tree::GreenChildren::Empty,
                        })
                    } else {
                        Arc::new(GreenNode {
                            kind: frame.kind,
                            width: frame.width,
                            token_count: frame.token_count,
                            flags: frame.flags,
                            children: frame.children.into(),
                        })
                    };
                    root = Some(node);
                }
            }
            SyntaxEvent::Token { kind, width, flags } => {
                let Some(current_index) = stack.len().checked_sub(1) else {
                    return Err(format!("token outside node at event {index}"));
                };
                if stack[current_index].collapsed {
                    let frame = &mut stack[current_index];
                    frame.width = frame
                        .width
                        .checked_add(*width)
                        .ok_or_else(|| "node width overflow".to_owned())?;
                    frame.token_count = frame.token_count.saturating_add(1);
                    continue;
                }
                let current = &stack[current_index];
                let target = if !current.has_content && flags.contains(TokenFlags::TRIVIA) {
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
                if !frame.collapsed {
                    frame.children.push(GreenChild::Token(GreenToken {
                        kind: *kind,
                        width: *width,
                        flags: *flags,
                    }));
                }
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
                if !frame.collapsed {
                    frame.children.push(GreenChild::Node {
                        field: *field,
                        node: Arc::clone(node),
                    });
                }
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
                if !frame.collapsed {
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
    }
    if !stack.is_empty() {
        return Err("event stream has unclosed nodes".to_owned());
    }
    root.ok_or_else(|| "event stream has no root node".to_owned())
}
