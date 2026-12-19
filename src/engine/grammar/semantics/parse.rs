//! Semantic-construction parser loop for the F3 qualification spike.

use super::build::{
    ApplyResult, Branch, Frame, apply_action, finalize_tree, make_error_node, update_stack_peak,
};
use super::*;
use crate::engine::grammar::lr::{Action, CONFLICT_ACTION_CODE};
use crate::engine::grammar::runtime::{
    LrDiagnostic, LrDiagnosticKind, LrLimits, LrStatus, RuntimeToken,
};
use crate::span::Span;
use std::collections::BTreeSet;

/// Run the semantic-construction spike with bounded deterministic LR and
/// bounded-GLR branch handling.
pub fn parse_semantic(
    table: &ParseTable,
    tokens: &[RuntimeToken],
    spec: &SemanticSpec,
    source: &str,
    limits: LrLimits,
) -> SemanticParseResult {
    let mut profile = SemanticProfile::default();
    parse_semantic_inner::<false>(table, tokens, spec, source, limits, &mut profile)
}

/// Profiled variant for direct instrumentation/qualification. The profile
/// counters are compiled out of the normal `parse_semantic` entrypoint.
pub fn parse_semantic_profiled(
    table: &ParseTable,
    tokens: &[RuntimeToken],
    spec: &SemanticSpec,
    source: &str,
    limits: LrLimits,
) -> (SemanticParseResult, SemanticProfile) {
    let mut profile = SemanticProfile::default();
    let result = parse_semantic_inner::<true>(table, tokens, spec, source, limits, &mut profile);
    (result, profile)
}

#[allow(clippy::too_many_arguments)]
fn parse_semantic_inner<const PROFILE: bool>(
    table: &ParseTable,
    tokens: &[RuntimeToken],
    spec: &SemanticSpec,
    source: &str,
    limits: LrLimits,
    profile: &mut SemanticProfile,
) -> SemanticParseResult {
    let source_len = u32::try_from(source.len()).unwrap_or(u32::MAX);
    let mut work = SemanticWork {
        max_live_branches: 1,
        ..SemanticWork::default()
    };
    let mut branch_ids = 0u32;
    let initial = Branch {
        id: 0,
        stack: vec![Frame {
            state: 0,
            value: None,
        }],
        index: 0,
        cursor: 0,
        nodes: Vec::new(),
        orphans: Vec::new(),
        used_productions: BTreeSet::new(),
        recovered: false,
        diagnostics: Vec::new(),
    };
    update_stack_peak(&mut work, initial.stack.len());
    let mut configs = vec![initial];
    let mut accepted: Vec<(Branch, SemanticNodeId)> = Vec::new();
    let mut resource_status: Option<LrStatus> = None;
    let max_stack_entries = limits.max_stack_entries as usize;

    'search: while !configs.is_empty() {
        work.max_live_branches = work
            .max_live_branches
            .max(u32::try_from(configs.len() + accepted.len()).unwrap_or(u32::MAX));
        let mut next_configs: Vec<Branch> = Vec::new();
        for mut branch in configs.drain(..) {
            if work.steps >= limits.max_steps {
                resource_status = Some(LrStatus::ResourceExceeded("max_steps"));
                break 'search;
            }
            let raw_terminal = tokens
                .get(branch.index)
                .map_or(table.terminal_count - 1, |token| token.terminal);
            let Some(top) = branch.stack.last() else {
                resource_status = Some(LrStatus::ResourceExceeded("empty_stack"));
                break 'search;
            };
            let state = top.state;
            let terminal = table.contextual_terminal(state, raw_terminal);
            let code = table.action_code(state, terminal);
            if code == 0 {
                if work.recovery_attempts >= u64::from(limits.max_recovery_attempts) {
                    resource_status = Some(LrStatus::ResourceExceeded("max_recovery_attempts"));
                    break 'search;
                }
                work.recovery_attempts += 1;
                branch.recovered = true;
                let span = tokens
                    .get(branch.index)
                    .map_or(Span::new(source_len, source_len), |token| token.span);
                branch.diagnostics.push(LrDiagnostic {
                    kind: LrDiagnosticKind::SyntaxError,
                    span,
                });
                let mut popped = false;
                if branch.stack.len() > 1 {
                    for depth in (0..branch.stack.len() - 1).rev() {
                        let depth_state = branch.stack[depth].state;
                        let depth_terminal = table.contextual_terminal(depth_state, raw_terminal);
                        if table.action_code(depth_state, depth_terminal) != 0 {
                            while branch.stack.len() > depth + 1 {
                                if let Some(frame) = branch.stack.pop()
                                    && let Some(value) = frame.value
                                {
                                    branch.orphans.push(value);
                                }
                            }
                            popped = true;
                            break;
                        }
                    }
                }
                if popped {
                    next_configs.push(branch);
                    continue;
                }
                if let Some(token) = tokens.get(branch.index).copied() {
                    work.skipped_tokens += 1;
                    work.skipped_bytes += u64::from(token.span.len());
                    let token_index = branch.index;
                    make_error_node::<PROFILE>(
                        &mut branch,
                        &mut work,
                        profile,
                        source,
                        token,
                        token_index,
                        state,
                    );
                    branch.index += 1;
                    next_configs.push(branch);
                    continue;
                }
                continue;
            }
            if code == CONFLICT_ACTION_CODE {
                let cell_index = state as usize * table.terminal_count as usize + terminal as usize;
                let actions = table.conflict_actions_for_cell(cell_index);
                if actions.is_empty() {
                    resource_status = Some(LrStatus::ResourceExceeded("invalid_conflict_cell"));
                    break 'search;
                }
                work.branches_created += actions.len().saturating_sub(1) as u64;
                for action in actions {
                    branch_ids = branch_ids.saturating_add(1);
                    let new_id = branch_ids;
                    if PROFILE {
                        profile.branch_clone_count += 1;
                        profile.branch_clone_nodes += branch.nodes.len() as u64;
                        profile.branch_clone_used_productions +=
                            branch.used_productions.len() as u64;
                        for node in &branch.nodes {
                            profile.branch_clone_child_entries += node.children.len() as u64;
                            profile.branch_clone_field_entries += node.fields.len() as u64;
                            profile.branch_clone_trivia_entries +=
                                (node.leading_trivia.len() + node.trailing_trivia.len()) as u64;
                        }
                    }
                    let mut child = branch.clone();
                    child.id = new_id;
                    for node in &mut child.nodes {
                        node.branch_id = new_id;
                    }
                    if PROFILE {
                        profile.branch_id_rewrite_nodes += child.nodes.len() as u64;
                    }
                    work.steps += 1;
                    match apply_action::<PROFILE>(
                        table,
                        tokens,
                        source,
                        spec,
                        &mut child,
                        &mut work,
                        profile,
                        *action,
                        max_stack_entries,
                        limits.max_steps,
                    ) {
                        ApplyResult::Continue => next_configs.push(child),
                        ApplyResult::Accept(node) => accepted.push((child, node)),
                        ApplyResult::Reject(reason) => {
                            if reason == "max_stack_entries" || reason == "max_steps" {
                                resource_status = Some(LrStatus::ResourceExceeded(reason));
                                break 'search;
                            }
                        }
                    }
                }
                if next_configs.len() > limits.max_glr_branches as usize {
                    work.max_live_branches = work
                        .max_live_branches
                        .max(u32::try_from(next_configs.len()).unwrap_or(u32::MAX));
                    resource_status = Some(LrStatus::ResourceExceeded("max_glr_branches"));
                    break 'search;
                }
                continue;
            }
            work.steps += 1;
            let Some(action) = Action::decode(code) else {
                resource_status = Some(LrStatus::ResourceExceeded("invalid_action"));
                break 'search;
            };
            match apply_action::<PROFILE>(
                table,
                tokens,
                source,
                spec,
                &mut branch,
                &mut work,
                profile,
                action,
                max_stack_entries,
                limits.max_steps,
            ) {
                ApplyResult::Continue => next_configs.push(branch),
                ApplyResult::Accept(node) => accepted.push((branch, node)),
                ApplyResult::Reject(reason) => {
                    if reason == "max_stack_entries" || reason == "max_steps" {
                        resource_status = Some(LrStatus::ResourceExceeded(reason));
                        break 'search;
                    }
                }
            }
        }
        configs = next_configs;
    }

    if let Some(status) = resource_status {
        return SemanticParseResult {
            status,
            trees: Vec::new(),
            diagnostics: Vec::new(),
            work,
        };
    }

    let mut diagnostics = Vec::new();
    for (branch, _) in &accepted {
        for diagnostic in &branch.diagnostics {
            if !diagnostics.contains(diagnostic) {
                diagnostics.push(*diagnostic);
            }
        }
    }
    let accepted_count = accepted.len();
    work.accepted_branches = u32::try_from(accepted_count).unwrap_or(u32::MAX);
    if accepted.is_empty() {
        return SemanticParseResult {
            status: LrStatus::Rejected,
            trees: Vec::new(),
            diagnostics,
            work,
        };
    }
    let mut trees = Vec::with_capacity(accepted.len());
    let recovered = accepted.iter().any(|(branch, _)| branch.recovered);
    for (branch, node) in accepted {
        let tree =
            finalize_tree::<PROFILE>(&branch, node, source, source_len, tokens.len(), profile);
        work.used_productions
            .extend(branch.used_productions.iter().copied());
        trees.push(tree);
    }
    let status = if accepted_count > 1 {
        LrStatus::Ambiguous(accepted_count.min(u32::MAX as usize) as u32)
    } else if recovered {
        LrStatus::Recovered
    } else {
        LrStatus::Complete
    };
    SemanticParseResult {
        status,
        trees,
        diagnostics,
        work,
    }
}
