//! Explicit-stack LR runtime with bounded GLR branching, panic-mode recovery
//! accounting, and deterministic diagnostics for the E1 prototype.

pub(crate) mod compact;
pub(crate) mod compact_fused;
pub(crate) mod contract;
mod glr;
pub(crate) mod kernel;
mod machine;
pub mod package;
mod stack;

pub use machine::{
    LogicalParseResult, LogicalParseState, LogicalStateViolation, parse_stateful_reference,
    resume_stateful_reference,
};
pub use stack::StackStrategy;

use super::lr::{CONFLICT_ACTION_CODE, ParseTable};
use super::{ProductionId, StateId};
use crate::span::Span;
use std::collections::BTreeSet;

pub use super::runtime_token::RuntimeToken;
use glr::{enter_glr, materialize_used};
use stack::{InlineStateStack, StateStack, VecStateStack};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LrLimits {
    pub max_steps: u64,
    pub max_stack_entries: u32,
    pub max_glr_branches: u32,
    pub max_recovery_attempts: u32,
}

impl Default for LrLimits {
    fn default() -> Self {
        Self {
            max_steps: 10_000_000,
            max_stack_entries: 100_000,
            max_glr_branches: 32,
            max_recovery_attempts: 1_000,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LrStatus {
    Complete,
    Recovered,
    Rejected,
    Ambiguous(u32),
    ResourceExceeded(&'static str),
}

impl LrStatus {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Recovered => "recovered",
            Self::Rejected => "rejected",
            Self::Ambiguous(_) => "ambiguous",
            Self::ResourceExceeded(_) => "resource_exceeded",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LrDiagnosticKind {
    SyntaxError,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LrDiagnostic {
    pub kind: LrDiagnosticKind,
    pub span: Span,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LrOutcome {
    pub status: LrStatus,
    pub diagnostics: Vec<LrDiagnostic>,
    pub steps: u64,
    pub shifts: u64,
    pub reductions: u64,
    pub branches_created: u64,
    pub max_live_branches: u32,
    pub peak_stack_entries: u32,
    pub stack_bytes_peak: usize,
    pub accepted_branches: u32,
    pub used_productions: BTreeSet<ProductionId>,
    pub skipped_tokens: u64,
    pub skipped_bytes: u64,
    pub recovery_attempts: u64,
}

fn diagnostic_span(tokens: &[RuntimeToken], index: usize, eof_pos: u32) -> Span {
    tokens
        .get(index)
        .map_or(Span::new(eof_pos, eof_pos), |token| token.span)
}

/// Deterministic LR parse with panic-mode recovery for error cells. Conflict
/// cells switch to the bounded GLR executor and return its explicit outcome.
pub fn parse_lr(
    table: &ParseTable,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
) -> LrOutcome {
    parse_lr_with_stack_strategy(table, tokens, eof_pos, limits, StackStrategy::VecReserved32)
}

/// Experimental entry point for stack-strategy qualification; semantics and
/// accounting are identical across strategies.
pub fn parse_lr_with_stack_strategy(
    table: &ParseTable,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    strategy: StackStrategy,
) -> LrOutcome {
    match strategy {
        StackStrategy::VecReserved32 => {
            parse_lr_selected::<VecStateStack>(table, tokens, eof_pos, limits, 32)
        }
        StackStrategy::VecReserved256 => {
            parse_lr_selected::<VecStateStack>(table, tokens, eof_pos, limits, 256)
        }
        StackStrategy::Inline64 => {
            parse_lr_selected::<InlineStateStack>(table, tokens, eof_pos, limits, 0)
        }
    }
}

#[inline]
fn parse_lr_selected<S: StateStack>(
    table: &ParseTable,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    stack_capacity: usize,
) -> LrOutcome {
    if table.has_contextual_terminals() {
        return match parse_stateful_reference(table, tokens, eof_pos, limits, None) {
            LogicalParseResult::Finished(outcome) => outcome,
            LogicalParseResult::Paused(_) => unreachable!("no pause requested"),
        };
    }
    if table.conflict_cells.is_empty() {
        parse_lr_impl::<false, S>(table, tokens, eof_pos, limits, stack_capacity)
    } else {
        parse_lr_impl::<true, S>(table, tokens, eof_pos, limits, stack_capacity)
    }
}

#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn finish_outcome(
    status: LrStatus,
    diagnostics: Vec<LrDiagnostic>,
    steps: u64,
    shifts: u64,
    reductions: u64,
    peak_stack: u32,
    used: &[bool],
    skipped_tokens: u64,
    skipped_bytes: u64,
    recovery_attempts: u64,
    accepted_branches: u32,
) -> LrOutcome {
    LrOutcome {
        status,
        diagnostics,
        steps,
        shifts,
        reductions,
        branches_created: 0,
        max_live_branches: 1,
        peak_stack_entries: peak_stack,
        stack_bytes_peak: (peak_stack as usize).saturating_mul(4),
        accepted_branches,
        used_productions: materialize_used(used),
        skipped_tokens,
        skipped_bytes,
        recovery_attempts,
    }
}

fn parse_lr_impl<const CHECK_CONFLICTS: bool, S: StateStack>(
    table: &ParseTable,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    stack_capacity: usize,
) -> LrOutcome {
    let mut diagnostics: Vec<LrDiagnostic> = Vec::new();
    let mut stack = S::new(stack_capacity);
    let mut index = 0usize;
    let mut recovered = false;
    let mut used = vec![false; table.production_rhs_len.len()];
    let terminal_count = table.terminal_count;
    let action_state_count = table.state_count;
    let max_stack_entries = limits.max_stack_entries as usize;
    let all_terminals_eof = terminal_count - 1;
    let mut steps = 0u64;
    let mut shifts = 0u64;
    let mut reductions = 0u64;
    let mut peak_stack = 1u32;
    let mut skipped_tokens = 0u64;
    let mut skipped_bytes = 0u64;
    let mut recovery_attempts = 0u64;
    macro_rules! finish_with {
        ($status:expr, $accepted:expr) => {{
            return finish_outcome(
                $status,
                diagnostics,
                steps,
                shifts,
                reductions,
                peak_stack,
                &used,
                skipped_tokens,
                skipped_bytes,
                recovery_attempts,
                $accepted,
            );
        }};
    }
    loop {
        if steps >= limits.max_steps {
            finish_with!(LrStatus::ResourceExceeded("max_steps"), 0);
        }
        let terminal = if index < tokens.len() {
            tokens[index].terminal
        } else {
            all_terminals_eof
        };
        let state = stack.last().expect("parse stack is never empty");
        let code = if state < action_state_count && terminal < terminal_count {
            table.action_codes[state as usize * terminal_count as usize + terminal as usize]
        } else {
            0
        };
        if code == 0 {
            if recovery_attempts >= u64::from(limits.max_recovery_attempts) {
                finish_with!(LrStatus::ResourceExceeded("max_recovery_attempts"), 0);
            }
            recovery_attempts += 1;
            diagnostics.push(LrDiagnostic {
                kind: LrDiagnosticKind::SyntaxError,
                span: diagnostic_span(tokens, index, eof_pos),
            });
            recovered = true;
            let mut popped = false;
            if stack.len() > 1 {
                for depth in (0..stack.len() - 1).rev() {
                    let Some(depth_state) = stack.state_at(depth) else {
                        continue;
                    };
                    if table.action_code(depth_state, terminal) != 0 {
                        stack.truncate(depth + 1);
                        popped = true;
                        break;
                    }
                }
            }
            if popped {
                continue;
            }
            if index < tokens.len() {
                skipped_tokens += 1;
                skipped_bytes += u64::from(tokens[index].span.len());
                index += 1;
                continue;
            }
            finish_with!(LrStatus::Rejected, 0);
        }
        if CHECK_CONFLICTS && code == CONFLICT_ACTION_CODE {
            let cell_index = state as usize * terminal_count as usize + terminal as usize;
            let actions = table.conflict_actions_for_cell(cell_index);
            if actions.is_empty() {
                finish_with!(LrStatus::ResourceExceeded("invalid_conflict_cell"), 0);
            }
            let mut outcome = finish_outcome(
                LrStatus::Complete,
                diagnostics,
                steps,
                shifts,
                reductions,
                peak_stack,
                &used,
                skipped_tokens,
                skipped_bytes,
                recovery_attempts,
                0,
            );
            let used_set = outcome.used_productions.clone();
            outcome.used_productions = used_set.clone();
            let stack_snapshot = stack.to_vec();
            return enter_glr(
                table,
                tokens,
                eof_pos,
                limits,
                outcome,
                actions,
                stack_snapshot,
                index,
                recovered,
                used_set,
            );
        }
        if code == i32::MIN {
            steps += 1;
            finish_with!(
                if recovered {
                    LrStatus::Recovered
                } else {
                    LrStatus::Complete
                },
                1
            );
        }
        if code > 0 {
            steps += 1;
            stack.push((code - 1) as StateId);
            index += 1;
            shifts += 1;
            let len = stack.len();
            if len > max_stack_entries {
                peak_stack = len.min(u32::MAX as usize) as u32;
                finish_with!(LrStatus::ResourceExceeded("max_stack_entries"), 0);
            }
            if len as u32 > peak_stack {
                peak_stack = len as u32;
            }
            continue;
        }
        // Macro-action for a deterministic reduction chain: every logical
        // reduction still performs its full pop/goto, accounting update and
        // limit check; only dispatch between consecutive reductions is fused.
        let mut reduce_code = code;
        loop {
            steps += 1;
            let production = (-reduce_code - 1) as ProductionId;
            let Some(&rhs_len) = table.production_rhs_len.get(production as usize) else {
                finish_with!(LrStatus::ResourceExceeded("invalid_reduction"), 0);
            };
            let rhs_len = rhs_len as usize;
            let stack_len = stack.len();
            if stack_len <= rhs_len {
                finish_with!(LrStatus::ResourceExceeded("stack_underflow"), 0);
            }
            let Some(&lhs) = table.production_lhs.get(production as usize) else {
                finish_with!(LrStatus::ResourceExceeded("invalid_production_lhs"), 0);
            };
            let next_state = if rhs_len == 1 {
                // A single-symbol reduction leaves the stack length unchanged:
                // replace the top state in place instead of truncate + push.
                let Some(parent) = stack.state_at(stack_len - 2) else {
                    finish_with!(LrStatus::ResourceExceeded("empty_stack"), 0);
                };
                if parent < action_state_count && lhs < table.nonterminal_count {
                    table.gotos[parent as usize * table.nonterminal_count as usize + lhs as usize]
                } else {
                    crate::engine::grammar::lr::NO_GOTO
                }
            } else {
                stack.truncate(stack_len - rhs_len);
                let Some(top) = stack.last() else {
                    finish_with!(LrStatus::ResourceExceeded("empty_stack"), 0);
                };
                if top < action_state_count && lhs < table.nonterminal_count {
                    table.gotos[top as usize * table.nonterminal_count as usize + lhs as usize]
                } else {
                    crate::engine::grammar::lr::NO_GOTO
                }
            };
            if next_state == crate::engine::grammar::lr::NO_GOTO {
                finish_with!(LrStatus::ResourceExceeded("missing_goto"), 0);
            }
            if rhs_len == 1 {
                stack.replace_last(next_state);
            } else {
                stack.push(next_state);
            }
            used[production as usize] = true;
            reductions += 1;
            if rhs_len == 0 {
                let len = stack.len();
                if len > max_stack_entries {
                    peak_stack = len.min(u32::MAX as usize) as u32;
                    finish_with!(LrStatus::ResourceExceeded("max_stack_entries"), 0);
                }
                if len as u32 > peak_stack {
                    peak_stack = len as u32;
                }
            }
            let next_code = if next_state < action_state_count && terminal < terminal_count {
                table.action_codes
                    [next_state as usize * terminal_count as usize + terminal as usize]
            } else {
                0
            };
            if next_code < 0 && next_code != i32::MIN {
                if steps >= limits.max_steps {
                    finish_with!(LrStatus::ResourceExceeded("max_steps"), 0);
                }
                reduce_code = next_code;
                continue;
            }
            break;
        }
    }
}
