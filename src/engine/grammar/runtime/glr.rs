//! Bounded-GLR execution and conflict-branch finishing for the E1 runtime.

use super::*;
use crate::engine::grammar::lr::{Action, ActionCellView};
use crate::engine::grammar::{ProductionId, StateId, TerminalId};

#[derive(Clone, Debug)]
pub(super) struct Config {
    stack: Vec<StateId>,
    index: usize,
    used_productions: BTreeSet<ProductionId>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum StepEffect {
    Continue,
    Accept,
}

fn apply_action(
    table: &ParseTable,
    stack: &mut Vec<StateId>,
    index: &mut usize,
    action: Action,
    used_productions: &mut BTreeSet<ProductionId>,
) -> Result<StepEffect, &'static str> {
    match action {
        Action::Shift(state) => {
            stack.push(state);
            *index += 1;
            Ok(StepEffect::Continue)
        }
        Action::Reduce(production) => {
            let Some(&rhs_len) = table.production_rhs_len.get(production as usize) else {
                return Err("invalid_reduction");
            };
            let rhs_len = rhs_len as usize;
            if stack.len() <= rhs_len {
                return Err("stack_underflow");
            }
            stack.truncate(stack.len() - rhs_len);
            let Some(&lhs) = table.production_lhs.get(production as usize) else {
                return Err("invalid_production_lhs");
            };
            let top = *stack.last().ok_or("empty_stack")?;
            let Some(next_state) = table.goto(top, lhs) else {
                return Err("missing_goto");
            };
            stack.push(next_state);
            used_productions.insert(production);
            Ok(StepEffect::Continue)
        }
        Action::Accept => Ok(StepEffect::Accept),
    }
}

fn current_token_terminal(table: &ParseTable, tokens: &[RuntimeToken], index: usize) -> TerminalId {
    if index < tokens.len() {
        tokens[index].terminal
    } else {
        table.terminal_count - 1
    }
}

#[cold]
#[allow(clippy::too_many_arguments)]
pub(super) fn enter_glr(
    table: &ParseTable,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    mut outcome: LrOutcome,
    actions: &[Action],
    stack_snapshot: Vec<StateId>,
    index: usize,
    recovered: bool,
    used_set: BTreeSet<ProductionId>,
) -> LrOutcome {
    let mut configs: Vec<Config> = Vec::new();
    for action in actions {
        let mut branch_stack = stack_snapshot.clone();
        let mut branch_index = index;
        let mut branch_used = used_set.clone();
        match apply_action(
            table,
            &mut branch_stack,
            &mut branch_index,
            *action,
            &mut branch_used,
        ) {
            Ok(StepEffect::Continue) => configs.push(Config {
                stack: branch_stack,
                index: branch_index,
                used_productions: branch_used,
            }),
            Ok(StepEffect::Accept) => {
                configs.push(Config {
                    stack: branch_stack,
                    index: branch_index,
                    used_productions: branch_used,
                });
            }
            Err(_) => {}
        }
    }
    outcome.branches_created += actions.len().saturating_sub(1) as u64;
    finish_glr(table, tokens, eof_pos, limits, outcome, configs, recovered)
}

pub(super) fn materialize_used(used: &[bool]) -> BTreeSet<ProductionId> {
    used.iter()
        .enumerate()
        .filter_map(|(index, &used)| {
            used.then_some(u32::try_from(index).unwrap_or(ProductionId::MAX))
        })
        .collect()
}

fn finish_glr(
    table: &ParseTable,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    mut outcome: LrOutcome,
    mut configs: Vec<Config>,
    recovered: bool,
) -> LrOutcome {
    let mut accepted: Vec<Config> = Vec::new();
    let mut saw_error = false;
    loop {
        if configs.is_empty() {
            break;
        }
        outcome.max_live_branches = outcome.max_live_branches.max(configs.len() as u32);
        let mut next_configs: Vec<Config> = Vec::new();
        for config in configs.drain(..) {
            if outcome.steps >= limits.max_steps {
                outcome.status = LrStatus::ResourceExceeded("max_steps");
                return outcome;
            }
            if config.stack.len() > limits.max_stack_entries as usize {
                outcome.status = LrStatus::ResourceExceeded("max_stack_entries");
                return outcome;
            }
            let raw_terminal = current_token_terminal(table, tokens, config.index);
            let state = *config.stack.last().unwrap_or(&0);
            let terminal = table.contextual_terminal(state, raw_terminal);
            let cell = table.action_cell(state, terminal);
            match cell {
                ActionCellView::Error => {
                    if !saw_error {
                        saw_error = true;
                        outcome.diagnostics.push(LrDiagnostic {
                            kind: LrDiagnosticKind::SyntaxError,
                            span: diagnostic_span(tokens, config.index, eof_pos),
                        });
                    }
                }
                ActionCellView::Single(action) => {
                    outcome.steps += 1;
                    let mut stack = config.stack;
                    let mut index = config.index;
                    let mut used = config.used_productions;
                    match apply_action(table, &mut stack, &mut index, action, &mut used) {
                        Ok(StepEffect::Continue) => {
                            match action {
                                Action::Shift(_) => outcome.shifts += 1,
                                Action::Reduce(_) => outcome.reductions += 1,
                                Action::Accept => {}
                            }
                            outcome.peak_stack_entries =
                                outcome.peak_stack_entries.max(stack.len() as u32);
                            outcome.stack_bytes_peak =
                                outcome.stack_bytes_peak.max(stack.len().saturating_mul(4));
                            next_configs.push(Config {
                                stack,
                                index,
                                used_productions: used,
                            });
                        }
                        Ok(StepEffect::Accept) => {
                            outcome.used_productions = used;
                            accepted.push(Config {
                                stack,
                                index,
                                used_productions: outcome.used_productions.clone(),
                            });
                        }
                        Err(_) => {}
                    }
                }
                ActionCellView::Conflict(actions) => {
                    outcome.steps += 1;
                    outcome.branches_created += actions.len().saturating_sub(1) as u64;
                    for action in actions {
                        let mut stack = config.stack.clone();
                        let mut index = config.index;
                        let mut used = config.used_productions.clone();
                        match apply_action(table, &mut stack, &mut index, *action, &mut used) {
                            Ok(StepEffect::Continue) => {
                                match action {
                                    Action::Shift(_) => outcome.shifts += 1,
                                    Action::Reduce(_) => outcome.reductions += 1,
                                    Action::Accept => {}
                                }
                                next_configs.push(Config {
                                    stack,
                                    index,
                                    used_productions: used,
                                });
                            }
                            Ok(StepEffect::Accept) => {
                                accepted.push(Config {
                                    stack,
                                    index,
                                    used_productions: used,
                                });
                            }
                            Err(_) => {}
                        }
                    }
                    if next_configs.len() > limits.max_glr_branches as usize {
                        outcome.status = LrStatus::ResourceExceeded("max_glr_branches");
                        outcome.max_live_branches =
                            outcome.max_live_branches.max(next_configs.len() as u32);
                        return outcome;
                    }
                }
            }
        }
        configs = next_configs;
    }
    outcome.accepted_branches = accepted.len().min(u32::MAX as usize) as u32;
    if accepted.is_empty() {
        outcome.status = LrStatus::Rejected;
    } else if accepted.len() > 1 {
        outcome.status = LrStatus::Ambiguous(outcome.accepted_branches);
    } else if recovered {
        outcome.status = LrStatus::Recovered;
    } else {
        outcome.status = LrStatus::Complete;
    }
    outcome
}
