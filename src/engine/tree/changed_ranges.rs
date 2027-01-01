use super::{CoreTree, GreenChild, GreenNode};
use crate::span::Span;
use std::sync::Arc;

enum Task<'a> {
    Compare(&'a GreenNode, &'a GreenNode, u32),
    Changed(Span),
}

impl CoreTree {
    /// Return ordered, non-overlapping spans whose syntax differs in `updated`.
    /// Spans use byte offsets in the updated tree. Text-only changes that leave
    /// green structure unchanged produce no ranges; a deleted structure may
    /// produce a zero-width range at its new location.
    #[must_use]
    pub fn changed_ranges(&self, updated: &Self) -> Vec<Span> {
        let mut tasks = vec![Task::Compare(&self.root, &updated.root, 0)];
        let mut ranges = Vec::new();
        while let Some(task) = tasks.pop() {
            let (old, new, offset) = match task {
                Task::Changed(span) => {
                    push_range(&mut ranges, span);
                    continue;
                }
                Task::Compare(old, new, offset) => (old, new, offset),
            };
            if std::ptr::eq(old, new) {
                continue;
            }
            if old.kind != new.kind || old.flags != new.flags {
                push_range(&mut ranges, node_span(new, offset));
                continue;
            }

            let old_children = old.children.as_slice();
            let new_children = new.children.as_slice();
            if old_children.len() != new_children.len() {
                let mut prefix = 0;
                while prefix < old_children.len().min(new_children.len())
                    && children_equal(&old_children[prefix], &new_children[prefix])
                {
                    prefix += 1;
                }
                let mut old_suffix = old_children.len();
                let mut new_suffix = new_children.len();
                while old_suffix > prefix
                    && new_suffix > prefix
                    && children_equal(&old_children[old_suffix - 1], &new_children[new_suffix - 1])
                {
                    old_suffix -= 1;
                    new_suffix -= 1;
                }
                let start = new_children[..prefix]
                    .iter()
                    .fold(offset, |at, child| at.saturating_add(child.width()));
                let end = new_children[..new_suffix]
                    .iter()
                    .fold(offset, |at, child| at.saturating_add(child.width()));
                push_range(&mut ranges, Span { start, end });
                continue;
            }

            let mut child_offset = offset;
            let mut child_tasks = Vec::new();
            for (old_child, new_child) in old_children.iter().zip(new_children) {
                match (old_child, new_child) {
                    (
                        GreenChild::Node {
                            field: old_field,
                            node: old_node,
                        },
                        GreenChild::Node {
                            field: new_field,
                            node: new_node,
                        },
                    ) if old_field == new_field => {
                        child_tasks.push(Task::Compare(old_node, new_node, child_offset))
                    }
                    (GreenChild::Token(old_token), GreenChild::Token(new_token))
                        if old_token == new_token => {}
                    _ => child_tasks.push(Task::Changed(Span {
                        start: child_offset,
                        end: child_offset.saturating_add(new_child.width()),
                    })),
                }
                child_offset = child_offset.saturating_add(new_child.width());
            }
            tasks.extend(child_tasks.into_iter().rev());
        }
        ranges
    }
}

fn node_span(node: &GreenNode, start: u32) -> Span {
    Span {
        start,
        end: start.saturating_add(node.width),
    }
}

fn push_range(ranges: &mut Vec<Span>, span: Span) {
    if let Some(previous) = ranges.last_mut()
        && span.start <= previous.end
    {
        previous.end = previous.end.max(span.end);
    } else {
        ranges.push(span);
    }
}

fn children_equal(left: &GreenChild, right: &GreenChild) -> bool {
    match (left, right) {
        (GreenChild::Token(left), GreenChild::Token(right)) => left == right,
        (
            GreenChild::Node {
                field: left_field,
                node: left_node,
            },
            GreenChild::Node {
                field: right_field,
                node: right_node,
            },
        ) => left_field == right_field && nodes_equal(left_node, right_node),
        _ => false,
    }
}

fn nodes_equal(left: &Arc<GreenNode>, right: &Arc<GreenNode>) -> bool {
    let mut pending = vec![(left.as_ref(), right.as_ref())];
    while let Some((left, right)) = pending.pop() {
        if std::ptr::eq(left, right) {
            continue;
        }
        if left.kind != right.kind
            || left.width != right.width
            || left.token_count != right.token_count
            || left.flags != right.flags
            || left.children.len() != right.children.len()
        {
            return false;
        }
        for (left_child, right_child) in left
            .children
            .as_slice()
            .iter()
            .zip(right.children.as_slice())
        {
            match (left_child, right_child) {
                (GreenChild::Token(left), GreenChild::Token(right)) if left == right => {}
                (
                    GreenChild::Node {
                        field: left_field,
                        node: left,
                    },
                    GreenChild::Node {
                        field: right_field,
                        node: right,
                    },
                ) if left_field == right_field => pending.push((left, right)),
                _ => return false,
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::schema::{NodeFlags, TokenFlags};
    use crate::engine::tree::GreenToken;

    fn token(kind: u16, width: u32) -> GreenChild {
        GreenChild::Token(GreenToken::new(kind, width, TokenFlags::NONE))
    }

    fn tree(children: Vec<GreenChild>) -> CoreTree {
        let width = children
            .iter()
            .fold(0u32, |sum, child| sum.saturating_add(child.width()));
        CoreTree::new(Arc::new(GreenNode::new(
            1,
            width,
            NodeFlags::NONE,
            children,
        )))
    }

    #[test]
    fn changed_ranges_select_inserted_and_resized_tokens() {
        let old = tree(vec![token(1, 1), token(2, 1)]);
        let inserted = tree(vec![token(1, 1), token(3, 2), token(2, 1)]);
        assert_eq!(old.changed_ranges(&inserted), [Span { start: 1, end: 3 }]);

        let resized = tree(vec![token(1, 1), token(2, 2)]);
        assert_eq!(old.changed_ranges(&resized), [Span { start: 1, end: 3 }]);
    }

    #[test]
    fn changed_ranges_represent_deletion_at_the_new_offset() {
        let old = tree(vec![token(1, 1), token(2, 1), token(3, 1)]);
        let updated = tree(vec![token(1, 1), token(3, 1)]);
        assert_eq!(old.changed_ranges(&updated), [Span { start: 1, end: 1 }]);
    }

    #[test]
    fn unchanged_shared_or_equal_trees_have_no_changed_ranges() {
        let original = tree(vec![token(1, 1), token(2, 2)]);
        let equal = tree(vec![token(1, 1), token(2, 2)]);
        assert!(original.changed_ranges(&equal).is_empty());
        assert!(original.changed_ranges(&original).is_empty());
    }
}
