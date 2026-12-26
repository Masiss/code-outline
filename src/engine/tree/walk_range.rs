//! Range-pruned pre-order tree walk used by bounded textual queries.

use super::*;

struct RangeFrame<'a> {
    node: &'a GreenNode,
    field: FieldId,
    start: u32,
    depth: usize,
    next_child: usize,
    child_offset: u32,
}

fn span_overlaps(span: Span, range: Span) -> bool {
    span.end >= range.start && span.start <= range.end
}

fn span_contained(span: Span, range: Span) -> bool {
    span.start >= range.start && span.end <= range.end
}

/// Iterator yielding only items fully contained in a range, pruning subtrees
/// that cannot intersect it. Ancestors that merely contain the range are
/// traversed but not emitted, preserving `Walk` containment semantics.
pub struct WalkRange<'a> {
    stack: Vec<RangeFrame<'a>>,
    root_emitted: bool,
    range: Span,
}

impl<'a> WalkRange<'a> {
    fn new(root: &'a GreenNode, range: Span) -> Self {
        Self {
            stack: vec![RangeFrame {
                node: root,
                field: 0,
                start: 0,
                depth: 0,
                next_child: 0,
                child_offset: 0,
            }],
            root_emitted: false,
            range,
        }
    }
}

impl<'a> Iterator for WalkRange<'a> {
    type Item = WalkItem<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if !self.root_emitted {
            self.root_emitted = true;
            let frame = self.stack.last()?;
            let span = Span::new(frame.start, frame.start.saturating_add(frame.node.width));
            if !span_overlaps(span, self.range) {
                self.stack.clear();
                return None;
            }
            if !span_contained(span, self.range) {
                return self.next();
            }
            return Some(WalkItem::Node {
                depth: frame.depth,
                field: frame.field,
                kind: frame.node.kind,
                flags: frame.node.flags,
                span,
                node: frame.node,
            });
        }
        loop {
            let frame = self.stack.last_mut()?;
            if frame.next_child >= frame.node.children.len() {
                self.stack.pop();
                continue;
            }
            let child = &frame.node.children[frame.next_child];
            let child_start = frame.child_offset;
            let width = child.width();
            frame.next_child += 1;
            frame.child_offset = frame.child_offset.saturating_add(width);
            let depth = frame.depth + 1;
            let child_span = Span::new(child_start, child_start.saturating_add(width));
            if !span_overlaps(child_span, self.range) {
                continue;
            }
            match child {
                GreenChild::Node { field, node } => {
                    let field = *field;
                    let node = &**node;
                    self.stack.push(RangeFrame {
                        node,
                        field,
                        start: child_start,
                        depth,
                        next_child: 0,
                        child_offset: child_start,
                    });
                    if !span_contained(child_span, self.range) {
                        continue;
                    }
                    return Some(WalkItem::Node {
                        depth,
                        field,
                        kind: node.kind,
                        flags: node.flags,
                        span: child_span,
                        node,
                    });
                }
                GreenChild::Token(token) => {
                    if !span_contained(child_span, self.range) {
                        continue;
                    }
                    return Some(WalkItem::Token {
                        depth,
                        field: 0,
                        kind: token.kind,
                        flags: token.flags,
                        span: child_span,
                        token: *token,
                    });
                }
            }
        }
    }
}

impl CoreTree {
    /// Range-pruned walk containing only items fully inside `range` while
    /// skipping disjoint subtrees.
    #[must_use]
    pub fn walk_range(&self, range: Span) -> WalkRange<'_> {
        WalkRange::new(&self.root, range)
    }
}
