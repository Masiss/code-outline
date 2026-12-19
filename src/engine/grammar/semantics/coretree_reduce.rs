use super::CoreTreeConstructionProfile;
use super::coretree_binding::{GrammarSchemaBinding, ProductionBehavior};
use super::coretree_types::missing_token_diagnostics;
use super::coretree_types::{BoundChild, BoundValue, Branch, SequenceChildren};
use crate::engine::budget::ParseBudget;
use crate::engine::grammar::lr::ParseTable;
use crate::engine::parser_support::GreenTrivia;
use crate::engine::schema::{FieldId, NodeFlags};
use crate::engine::tree::{GreenChild, GreenChildren, GreenNode};
use std::sync::Arc;

macro_rules! emit_sequence_child {
    ($child:expr, $parent_field:expr, $emit:ident, $profile:expr) => {{
        let child = $child;
        match child {
            GreenChild::Token(token) => {
                if let Some(profile) = $profile.as_deref_mut() {
                    profile.routed_token_children = profile.routed_token_children.saturating_add(1);
                }
                $emit!(GreenChild::Token(token));
            }
            GreenChild::Node { field, node } => {
                if let Some(profile) = $profile.as_deref_mut() {
                    profile.routed_node_children = profile.routed_node_children.saturating_add(1);
                    profile.routed_field_entries = profile.routed_field_entries.saturating_add(1);
                }
                let field = if field == 0 { $parent_field } else { field };
                $emit!(GreenChild::Node { field, node });
            }
        }
    }};
}

/// Execute one transparent unit reduction in place: the single RHS value and
/// leading/trailing trivia are forwarded unchanged, and only the top LR state
/// changes to the GOTO target. The caller already validated the stack depth
/// for this logical action.
#[inline]
pub(super) fn transparent_reduction(
    table: &ParseTable,
    production: u32,
    constant_goto: Option<u32>,
    branch: &mut Branch,
    profile: Option<&mut CoreTreeConstructionProfile>,
) -> Result<(), &'static str> {
    if let Some(profile) = profile {
        profile.reductions = profile.reductions.saturating_add(1);
        profile.used_productions.insert(production);
        profile.transparent_reductions = profile.transparent_reductions.saturating_add(1);
    }
    let index = production as usize;
    let rhs_len = *table
        .production_rhs_len
        .get(index)
        .ok_or("invalid_production")?;
    if rhs_len != 1 {
        return Err("invalid_transparent_reduction");
    }
    if branch.values.is_empty() || branch.states.len() < 2 {
        return Err("invalid_lr_reduction");
    }
    let lhs = *table
        .production_lhs
        .get(index)
        .ok_or("invalid_production")?;
    let parent = branch.states[branch.states.len() - 2];
    let target = match constant_goto {
        Some(target) => target,
        None => table.goto(parent, lhs).ok_or("generated_goto_missing")?,
    };
    let top = branch.states.len() - 1;
    branch.states[top] = target;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
#[inline]
pub(super) fn reduce_branch(
    table: &ParseTable,
    binding: &GrammarSchemaBinding,
    production: u32,
    constant_goto: Option<u32>,
    branch: &mut Branch,
    trailing_trivia: &GreenTrivia,
    budget: &mut ParseBudget,
    mut profile: Option<&mut CoreTreeConstructionProfile>,
    entry_peak_depth: &mut u32,
) -> Result<(), &'static str> {
    if let Some(profile) = profile.as_deref_mut() {
        profile.reductions = profile.reductions.saturating_add(1);
        profile.used_productions.insert(production);
    }
    let index = production as usize;
    let rhs_len = *table
        .production_rhs_len
        .get(index)
        .ok_or("invalid_production")? as usize;
    let lhs = *table
        .production_lhs
        .get(index)
        .ok_or("invalid_production")?;
    if rhs_len > branch.values.len() || rhs_len >= branch.states.len() {
        return Err("invalid_lr_reduction");
    }
    let split = branch.values.len() - rhs_len;
    branch.states.truncate(branch.states.len() - rhs_len);
    let binding_for_production = binding
        .production(production)
        .ok_or("production_binding_missing")?;
    let value = match &binding_for_production.behavior {
        ProductionBehavior::Transparent => {
            if let Some(profile) = profile.as_deref_mut() {
                profile.transparent_reductions = profile.transparent_reductions.saturating_add(1);
            }
            if rhs_len != 1 {
                return Err("invalid_transparent_reduction");
            }
            branch.values.pop().ok_or("invalid_transparent_reduction")?
        }
        ProductionBehavior::Node { kind, fields } if binding.is_flattened_sequence(*kind) => {
            reduce_sequence(
                branch,
                split,
                rhs_len,
                *kind,
                fields,
                binding.production_flags(production),
                binding.is_entry_production(production),
                trailing_trivia,
                profile.as_deref_mut(),
            )?
        }
        ProductionBehavior::Node { kind, fields } => {
            let is_entry = binding.is_entry_production(production);
            if fields.len() < rhs_len {
                return Err("production_field_map_mismatch");
            }
            // Pass 1: compute exact child count and accumulated node metadata
            // without allocating an intermediate child vector.
            let mut total_children = 0usize;
            let mut width = 0u32;
            let mut token_count = 0u32;
            for (child_index, child) in branch.values[split..].iter().enumerate() {
                if is_entry || child_index > 0 {
                    let (trivia_width, trivia_tokens) = child.leading.width_and_token_count()?;
                    width = width
                        .checked_add(trivia_width)
                        .ok_or("entry_width_overflow")?;
                    token_count = token_count.saturating_add(trivia_tokens);
                    total_children = total_children
                        .checked_add(child.leading.len())
                        .ok_or("entry_width_overflow")?;
                }
                match &child.child {
                    BoundChild::Tree(GreenChild::Node { node, .. }) => {
                        width = width
                            .checked_add(node.width)
                            .ok_or("entry_width_overflow")?;
                        token_count = token_count.saturating_add(node.token_count);
                        total_children = total_children
                            .checked_add(1)
                            .ok_or("entry_width_overflow")?;
                    }
                    BoundChild::Tree(GreenChild::Token(token)) => {
                        width = width
                            .checked_add(token.width)
                            .ok_or("entry_width_overflow")?;
                        token_count = token_count.saturating_add(1);
                        total_children = total_children
                            .checked_add(1)
                            .ok_or("entry_width_overflow")?;
                    }
                    BoundChild::SequenceEmpty => {}
                    BoundChild::SequenceOne(child) => {
                        add_child_metadata(
                            child,
                            &mut width,
                            &mut token_count,
                            &mut total_children,
                        )?;
                    }
                    BoundChild::Sequence(sequence) => {
                        width = width
                            .checked_add(sequence.width)
                            .ok_or("entry_width_overflow")?;
                        token_count = token_count.saturating_add(sequence.token_count);
                        total_children = total_children
                            .checked_add(sequence.children.len())
                            .ok_or("entry_width_overflow")?;
                    }
                }
            }
            if is_entry {
                let (trivia_width, trivia_tokens) = trailing_trivia.width_and_token_count()?;
                width = width
                    .checked_add(trivia_width)
                    .ok_or("entry_width_overflow")?;
                token_count = token_count.saturating_add(trivia_tokens);
                total_children = total_children
                    .checked_add(trailing_trivia.len())
                    .ok_or("entry_width_overflow")?;
            }
            let flags = binding.production_flags(production);
            // Pass 2: place the final children directly into inline/inline-one
            // storage or one exact-capacity boxed slice. No pooled temporary
            // vector, no shrink/realloc, no second child traversal.
            let mut children_vec =
                (total_children >= 2).then(|| Vec::with_capacity(total_children));
            let mut single_child: Option<GreenChild> = None;
            macro_rules! emit_child {
                ($child:expr) => {{
                    let child = $child;
                    if let Some(children) = children_vec.as_mut() {
                        children.push(child);
                    } else {
                        debug_assert!(single_child.is_none());
                        single_child = Some(child);
                    }
                }};
            }
            let mut value_leading = GreenTrivia::Empty;
            for (child_index, child) in branch.values.drain(split..).enumerate() {
                let BoundValue {
                    child: child_value,
                    leading,
                } = child;
                if let Some(profile) = profile.as_deref_mut() {
                    profile.routed_leading_trivia = profile
                        .routed_leading_trivia
                        .saturating_add(leading.len() as u64);
                }
                if is_entry || child_index > 0 {
                    match leading {
                        GreenTrivia::Empty => {}
                        GreenTrivia::One(item) => emit_child!(item),
                        GreenTrivia::Many(items) => {
                            for item in items {
                                emit_child!(item);
                            }
                        }
                    }
                } else {
                    value_leading = leading;
                }
                let parent_field = *fields
                    .get(child_index)
                    .ok_or("production_field_map_mismatch")?;
                match child_value {
                    BoundChild::Tree(GreenChild::Node { node, .. }) => {
                        if let Some(profile) = profile.as_deref_mut() {
                            profile.routed_node_children =
                                profile.routed_node_children.saturating_add(1);
                            profile.routed_field_entries =
                                profile.routed_field_entries.saturating_add(1);
                        }
                        emit_child!(GreenChild::Node {
                            field: parent_field,
                            node,
                        });
                    }
                    BoundChild::Tree(GreenChild::Token(token)) => {
                        if let Some(profile) = profile.as_deref_mut() {
                            profile.routed_token_children =
                                profile.routed_token_children.saturating_add(1);
                        }
                        emit_child!(GreenChild::Token(token));
                    }
                    BoundChild::SequenceEmpty => {}
                    BoundChild::SequenceOne(child) => {
                        emit_sequence_child!(child, parent_field, emit_child, profile);
                    }
                    BoundChild::Sequence(sequence) => {
                        for child in sequence.children {
                            emit_sequence_child!(child, parent_field, emit_child, profile);
                        }
                    }
                }
            }
            if is_entry {
                if let Some(profile) = profile.as_deref_mut() {
                    profile.routed_trailing_trivia = profile
                        .routed_trailing_trivia
                        .saturating_add(trailing_trivia.len() as u64);
                }
                match trailing_trivia {
                    GreenTrivia::Empty => {}
                    GreenTrivia::One(item) => emit_child!(item.clone()),
                    GreenTrivia::Many(items) => {
                        for item in items {
                            emit_child!(item.clone());
                        }
                    }
                }
                value_leading = GreenTrivia::Empty;
            }
            let green_children = if let Some(children) = children_vec {
                GreenChildren::Many(children.into_boxed_slice())
            } else if let Some(child) = single_child {
                GreenChildren::One(child)
            } else {
                GreenChildren::Empty
            };
            if !budget.node() {
                return Err("resource_limit");
            }
            let child_count = total_children;
            if let Some(profile) = profile.as_deref_mut() {
                profile.materialized_nodes = profile.materialized_nodes.saturating_add(1);
                profile.child_entries = profile.child_entries.saturating_add(child_count as u64);
                if child_count <= 1 {
                    profile.inline_child_nodes = profile.inline_child_nodes.saturating_add(1);
                } else {
                    profile.boxed_child_nodes = profile.boxed_child_nodes.saturating_add(1);
                }
            }
            let node = Arc::new(GreenNode {
                kind: *kind,
                width,
                token_count,
                flags,
                children: green_children,
            });
            BoundValue {
                child: BoundChild::Tree(GreenChild::Node { field: 0, node }),
                leading: value_leading,
            }
        }
    };
    let state = *branch.states.last().ok_or("invalid_lr_stack")?;
    let target = match constant_goto {
        Some(target) => target,
        None => table.goto(state, lhs).ok_or("generated_goto_missing")?,
    };
    let stack_depth = branch.states.len() as u32;
    *entry_peak_depth = (*entry_peak_depth).max(stack_depth);
    if !budget.check_logical_depth(stack_depth) {
        return Err("resource_limit");
    }
    branch.states.push(target);
    branch.values.push(value);
    if let Some(profile) = profile {
        profile.observe_stack(branch.states.len(), branch.values.len());
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn reduce_sequence(
    branch: &mut Branch,
    split: usize,
    rhs_len: usize,
    kind: crate::engine::schema::NodeKindId,
    fields: &[FieldId],
    flags: NodeFlags,
    is_entry: bool,
    trailing_trivia: &GreenTrivia,
    mut profile: Option<&mut CoreTreeConstructionProfile>,
) -> Result<BoundValue, &'static str> {
    if fields.len() < rhs_len {
        return Err("production_field_map_mismatch");
    }
    let mut children: Vec<GreenChild> = Vec::new();
    let mut width = 0u32;
    let mut token_count = 0u32;
    let mut value_leading = GreenTrivia::Empty;
    macro_rules! emit {
        ($child:expr) => {{
            let child = $child;
            width = width
                .checked_add(child.width())
                .ok_or("entry_width_overflow")?;
            token_count = token_count.saturating_add(match &child {
                GreenChild::Node { node, .. } => node.token_count,
                GreenChild::Token(_) => 1,
            });
            children.push(child);
        }};
    }
    for (child_index, child) in branch.values.drain(split..).enumerate() {
        let BoundValue {
            child: child_value,
            leading,
        } = child;
        if let Some(profile) = profile.as_deref_mut() {
            profile.routed_leading_trivia = profile
                .routed_leading_trivia
                .saturating_add(leading.len() as u64);
        }
        if is_entry || child_index > 0 {
            match leading {
                GreenTrivia::Empty => {}
                GreenTrivia::One(item) => emit!(item),
                GreenTrivia::Many(items) => {
                    for item in items {
                        emit!(item);
                    }
                }
            }
        } else {
            value_leading = leading;
        }
        let parent_field = *fields
            .get(child_index)
            .ok_or("production_field_map_mismatch")?;
        match child_value {
            BoundChild::Tree(GreenChild::Node { node, .. }) => {
                if let Some(profile) = profile.as_deref_mut() {
                    profile.routed_node_children = profile.routed_node_children.saturating_add(1);
                    profile.routed_field_entries = profile.routed_field_entries.saturating_add(1);
                }
                emit!(GreenChild::Node {
                    field: parent_field,
                    node,
                });
            }
            BoundChild::Tree(GreenChild::Token(token)) => {
                if let Some(profile) = profile.as_deref_mut() {
                    profile.routed_token_children = profile.routed_token_children.saturating_add(1);
                }
                emit!(GreenChild::Token(token));
            }
            BoundChild::SequenceEmpty => {}
            BoundChild::SequenceOne(child) => {
                emit_sequence_child!(child, parent_field, emit, profile);
            }
            BoundChild::Sequence(sequence) => {
                let sequence = *sequence;
                if children.is_empty() && parent_field == 0 {
                    width = width
                        .checked_add(sequence.width)
                        .ok_or("entry_width_overflow")?;
                    token_count = token_count.saturating_add(sequence.token_count);
                    children = sequence.children;
                } else {
                    for child in sequence.children {
                        emit_sequence_child!(child, parent_field, emit, profile);
                    }
                }
            }
        }
    }
    if is_entry {
        if let Some(profile) = profile {
            profile.routed_trailing_trivia = profile
                .routed_trailing_trivia
                .saturating_add(trailing_trivia.len() as u64);
        }
        match trailing_trivia {
            GreenTrivia::Empty => {}
            GreenTrivia::One(item) => emit!(item.clone()),
            GreenTrivia::Many(items) => {
                for item in items {
                    emit!(item.clone());
                }
            }
        }
        value_leading = GreenTrivia::Empty;
    }
    let child = if is_entry || children.len() > 1 {
        BoundChild::Sequence(Box::new(SequenceChildren {
            kind,
            flags,
            width,
            token_count,
            children,
        }))
    } else if let Some(child) = children.pop() {
        BoundChild::SequenceOne(child)
    } else {
        BoundChild::SequenceEmpty
    };
    Ok(BoundValue {
        child,
        leading: value_leading,
    })
}

fn add_child_metadata(
    child: &GreenChild,
    width: &mut u32,
    token_count: &mut u32,
    total_children: &mut usize,
) -> Result<(), &'static str> {
    match child {
        GreenChild::Node { node, .. } => {
            *width = width
                .checked_add(node.width)
                .ok_or("entry_width_overflow")?;
            *token_count = token_count.saturating_add(node.token_count);
        }
        GreenChild::Token(token) => {
            *width = width
                .checked_add(token.width)
                .ok_or("entry_width_overflow")?;
            *token_count = token_count.saturating_add(1);
        }
    }
    *total_children = total_children
        .checked_add(1)
        .ok_or("entry_width_overflow")?;
    Ok(())
}

pub(super) fn take_salvaged_prefix(
    branch: &mut Branch,
) -> Option<super::coretree_types::SalvagedPrefix> {
    let value = branch.values.first_mut()?;
    if !value.leading.is_empty() {
        return None;
    }
    let (width, children) = match &mut value.child {
        BoundChild::SequenceOne(child) => (child.width(), vec![child.clone()]),
        BoundChild::Sequence(sequence) => {
            let width = sequence.width;
            let children = std::mem::take(&mut sequence.children);
            (width, children)
        }
        BoundChild::SequenceEmpty | BoundChild::Tree(_) => return None,
    };
    if width == 0 || children.is_empty() {
        return None;
    }
    let mut total = 0u32;
    for child in &children {
        let child_width = match child {
            GreenChild::Token(token) => token.width,
            GreenChild::Node { node, .. } => node.width,
        };
        total = total.checked_add(child_width)?;
    }
    if total != width {
        return None;
    }
    let prefix_diagnostics = branch
        .missing_positions
        .iter()
        .copied()
        .filter(|position| *position < width)
        .collect::<Vec<_>>();
    let mut diagnostics = missing_token_diagnostics(&prefix_diagnostics);
    diagnostics.extend(
        branch
            .recovery_diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.span.start < width)
            .cloned(),
    );
    diagnostics.sort_unstable();
    diagnostics.dedup();
    Some(super::coretree_types::SalvagedPrefix {
        children,
        width,
        diagnostics,
    })
}
