//! Narrow nested member reuse for generated brace languages with wrapper
//! member entries (Java/C#). An edit confined to one member reparses only that
//! member inside the synthetic recovery wrapper and splices its transformed
//! subtree into the unchanged parent tree.

use super::simple_generated::SimpleGeneratedLanguage;
use crate::engine::budget::ParseBudget;
use crate::engine::lex::LosslessToken;
use crate::engine::schema::NodeFlags;
use crate::engine::source::Edit;
use crate::engine::tree::{GreenChild, GreenNode};
use std::sync::Arc;

fn add_delta(width: u32, delta: i64) -> Option<u32> {
    let value = i64::from(width).checked_add(delta)?;
    (value > 0 && value <= i64::from(u32::MAX)).then_some(value as u32)
}

fn overlaps(edit: &Edit, start: u32, end: u32) -> bool {
    if edit.start == edit.end {
        edit.start > start && edit.start < end
    } else {
        edit.start < end && edit.end > start
    }
}

pub(crate) fn try_reuse_edited_member<L: SimpleGeneratedLanguage>(
    source: &str,
    new_tokens: &[LosslessToken],
    old_node: &Arc<GreenNode>,
    base: u32,
    edit: &Edit,
    budget: &mut ParseBudget,
) -> Option<(Arc<GreenNode>, u32)> {
    if L::recovery_member_wrapper().is_none()
        || L::member_container_kind_names().is_empty()
        || L::member_kind_names().is_empty()
    {
        return None;
    }
    let delta = edit.delta();
    let node_end = base.checked_add(old_node.width)?;
    if edit.start < base || edit.end > node_end {
        return None;
    }
    reuse_in_node::<L>(source, new_tokens, old_node, base, edit, delta, budget)
}

#[allow(clippy::too_many_arguments)]
fn reuse_in_node<L: SimpleGeneratedLanguage>(
    source: &str,
    new_tokens: &[LosslessToken],
    node: &Arc<GreenNode>,
    base: u32,
    edit: &Edit,
    delta: i64,
    budget: &mut ParseBudget,
) -> Option<(Arc<GreenNode>, u32)> {
    let spec = &L::artifacts().spec;
    let mut offset = base;
    for (index, child) in node.children.as_slice().iter().enumerate() {
        match child {
            GreenChild::Node {
                field,
                node: child_node,
            } => {
                let child_start = offset;
                let child_end = child_start.checked_add(child_node.width)?;
                if overlaps(edit, child_start, child_end) {
                    if edit.start < child_start || edit.end > child_end {
                        return None;
                    }
                    let kind_name = spec.node_name(child_node.kind)?;
                    let replacement = if L::member_container_kind_names().contains(&kind_name) {
                        reuse_in_node::<L>(
                            source,
                            new_tokens,
                            child_node,
                            child_start,
                            edit,
                            delta,
                            budget,
                        )
                    } else if L::member_kind_names().contains(&kind_name) {
                        reparse_member::<L>(
                            source,
                            new_tokens,
                            child_node,
                            child_start,
                            delta,
                            budget,
                        )
                    } else {
                        None
                    };
                    let (new_child, member_width) = replacement?;
                    let new_width = add_delta(node.width, delta)?;
                    let mut children = node.children.as_slice().to_vec();
                    children[index] = GreenChild::Node {
                        field: *field,
                        node: new_child,
                    };
                    return Some((
                        Arc::new(GreenNode::new(node.kind, new_width, node.flags, children)),
                        member_width,
                    ));
                }
                offset = child_end;
            }
            GreenChild::Token(token) => {
                let child_end = offset.checked_add(token.width)?;
                if overlaps(edit, offset, child_end) {
                    return None;
                }
                offset = child_end;
            }
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn reparse_member<L: SimpleGeneratedLanguage>(
    source: &str,
    new_tokens: &[LosslessToken],
    old_member: &Arc<GreenNode>,
    member_start: u32,
    delta: i64,
    budget: &mut ParseBudget,
) -> Option<(Arc<GreenNode>, u32)> {
    let new_width = add_delta(old_member.width, delta)?;
    let member_end = i64::from(member_start).checked_add(i64::from(new_width))?;
    let member_end = usize::try_from(member_end).ok()?;
    if member_end > source.len() || member_end <= member_start as usize {
        return None;
    }
    let first = new_tokens.partition_point(|token| token.span.start < member_start);
    let first_token = new_tokens.get(first)?;
    if first_token.span.start != member_start {
        return None;
    }
    let mut end_index = first;
    let mut cursor = member_start;
    while (cursor as usize) < member_end {
        let token = *new_tokens.get(end_index)?;
        if token.span.start != cursor {
            return None;
        }
        cursor = token.span.end;
        if cursor as usize > member_end {
            return None;
        }
        end_index += 1;
    }
    if cursor as usize != member_end || end_index <= first {
        return None;
    }
    let raw = &new_tokens[first..end_index];
    let raw_width = raw
        .iter()
        .try_fold(0u32, |sum, token| sum.checked_add(token.width()))?;
    if raw_width != new_width {
        return None;
    }
    let payload = super::simple_recovery::try_wrapped_recovery::<L>(source, raw, budget).ok()??;
    if payload
        .flags
        .intersects(NodeFlags::ERROR | NodeFlags::RECOVERED | NodeFlags::PARTIAL)
    {
        return None;
    }
    let node = if let Some(language) = L::structural_language() {
        super::structural::transform_tree(
            source,
            &L::artifacts().spec,
            payload,
            member_start,
            language,
            budget,
        )
    } else {
        payload
    };
    (node.width == new_width).then_some((node, new_width))
}
