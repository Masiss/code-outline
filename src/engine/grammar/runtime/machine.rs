//! Shared logical parse-state contract for grammar-dev LR execution.
//!
//! The reference runtime currently keeps this state in local variables. This
//! module exposes the same logical state explicitly so optimized executors,
//! fallback handoff and exactness harnesses can share one authoritative model.
//! It is experimental grammar-dev infrastructure, not a frozen table layout.

use super::glr::enter_glr;
use super::{
    LrDiagnostic, LrLimits, LrOutcome, LrStatus, RuntimeToken, diagnostic_span, finish_outcome,
};
use crate::engine::grammar::lr::{CONFLICT_ACTION_CODE, NO_GOTO, ParseTable};
use crate::engine::grammar::{ProductionId, StateId};

/// Authoritative logical state at an action boundary. A future optimized
/// stack may keep a deferred top or bitset internally, but handoff and exact
/// comparison use this complete materialized snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LogicalParseState {
    pub stack: Vec<StateId>,
    pub token_index: usize,
    pub steps: u64,
    pub shifts: u64,
    pub reductions: u64,
    pub peak_stack_entries: u32,
    pub used_productions: Vec<bool>,
    pub diagnostics: Vec<LrDiagnostic>,
    pub recovered: bool,
    pub skipped_tokens: u64,
    pub skipped_bytes: u64,
    pub recovery_attempts: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LogicalStateViolation {
    EmptyStack,
    StateOutOfRange {
        depth: usize,
        state: StateId,
        state_count: u32,
    },
    PeakStackTooSmall {
        peak: u32,
        len: usize,
    },
    UsedProductionLength {
        expected: usize,
        actual: usize,
    },
    TokenIndexOutOfRange {
        index: usize,
        token_count: usize,
    },
    DiagnosticSpanInvalid {
        index: usize,
    },
    RecoveryAccounting {
        recovered: bool,
        attempts: u64,
        diagnostics: usize,
    },
}

impl LogicalParseState {
    #[must_use]
    pub fn new(production_count: usize) -> Self {
        Self {
            stack: vec![0],
            token_index: 0,
            steps: 0,
            shifts: 0,
            reductions: 0,
            peak_stack_entries: 1,
            used_productions: vec![false; production_count],
            diagnostics: Vec::new(),
            recovered: false,
            skipped_tokens: 0,
            skipped_bytes: 0,
            recovery_attempts: 0,
        }
    }

    pub fn validate(
        &self,
        table: &ParseTable,
        token_count: usize,
        eof_pos: u32,
    ) -> Result<(), LogicalStateViolation> {
        let Some(&first) = self.stack.first() else {
            return Err(LogicalStateViolation::EmptyStack);
        };
        if first >= table.state_count {
            return Err(LogicalStateViolation::StateOutOfRange {
                depth: 0,
                state: first,
                state_count: table.state_count,
            });
        }
        for (depth, &state) in self.stack.iter().enumerate() {
            if state >= table.state_count {
                return Err(LogicalStateViolation::StateOutOfRange {
                    depth,
                    state,
                    state_count: table.state_count,
                });
            }
        }
        if self.peak_stack_entries < self.stack.len() as u32 {
            return Err(LogicalStateViolation::PeakStackTooSmall {
                peak: self.peak_stack_entries,
                len: self.stack.len(),
            });
        }
        if self.used_productions.len() != table.production_rhs_len.len() {
            return Err(LogicalStateViolation::UsedProductionLength {
                expected: table.production_rhs_len.len(),
                actual: self.used_productions.len(),
            });
        }
        if self.token_index > token_count {
            return Err(LogicalStateViolation::TokenIndexOutOfRange {
                index: self.token_index,
                token_count,
            });
        }
        for (index, diagnostic) in self.diagnostics.iter().enumerate() {
            if diagnostic.span.start > diagnostic.span.end || diagnostic.span.end > eof_pos {
                return Err(LogicalStateViolation::DiagnosticSpanInvalid { index });
            }
        }
        if self.recovered != (self.recovery_attempts > 0)
            || self.diagnostics.len() as u64 != self.recovery_attempts
        {
            return Err(LogicalStateViolation::RecoveryAccounting {
                recovered: self.recovered,
                attempts: self.recovery_attempts,
                diagnostics: self.diagnostics.len(),
            });
        }
        Ok(())
    }

    #[must_use]
    pub fn outcome(&self, status: LrStatus, accepted_branches: u32) -> LrOutcome {
        finish_outcome(
            status,
            self.diagnostics.clone(),
            self.steps,
            self.shifts,
            self.reductions,
            self.peak_stack_entries,
            &self.used_productions,
            self.skipped_tokens,
            self.skipped_bytes,
            self.recovery_attempts,
            accepted_branches,
        )
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LogicalParseResult {
    Paused(LogicalParseState),
    Finished(LrOutcome),
}

/// Run the reference interpreter from an explicit logical state, optionally
/// pausing before the next action once `pause_after_steps` is reached.
pub fn parse_stateful_reference(
    table: &ParseTable,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    pause_after_steps: Option<u64>,
) -> LogicalParseResult {
    let state = LogicalParseState::new(table.production_rhs_len.len());
    resume_stateful_reference(table, tokens, eof_pos, limits, state, pause_after_steps)
}

/// Resume the reference interpreter from a previously saved logical state.
/// No prefix is replayed and all counters/diagnostics/used productions carry
/// over unchanged. This is the handoff contract optimized executors must obey.
pub fn resume_stateful_reference(
    table: &ParseTable,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    state: LogicalParseState,
    pause_after_steps: Option<u64>,
) -> LogicalParseResult {
    if table.conflict_cells.is_empty() {
        run_stateful::<false>(table, tokens, eof_pos, limits, state, pause_after_steps)
    } else {
        run_stateful::<true>(table, tokens, eof_pos, limits, state, pause_after_steps)
    }
}

fn run_stateful<const CHECK_CONFLICTS: bool>(
    table: &ParseTable,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    mut state: LogicalParseState,
    pause_after_steps: Option<u64>,
) -> LogicalParseResult {
    let terminal_count = table.terminal_count;
    let action_state_count = table.state_count;
    let max_stack_entries = limits.max_stack_entries as usize;
    let all_terminals_eof = terminal_count - 1;
    loop {
        if state.steps >= limits.max_steps {
            return LogicalParseResult::Finished(
                state.outcome(LrStatus::ResourceExceeded("max_steps"), 0),
            );
        }
        if let Some(pause) = pause_after_steps
            && state.steps >= pause
        {
            return LogicalParseResult::Paused(state);
        }
        let raw_terminal = if state.token_index < tokens.len() {
            tokens[state.token_index].terminal
        } else {
            all_terminals_eof
        };
        let current_state = *state.stack.last().expect("parse stack is never empty");
        let terminal = table.contextual_terminal(current_state, raw_terminal);
        let code = if current_state < action_state_count && terminal < terminal_count {
            table.action_codes[current_state as usize * terminal_count as usize + terminal as usize]
        } else {
            0
        };
        if code == 0 {
            if state.recovery_attempts >= u64::from(limits.max_recovery_attempts) {
                return LogicalParseResult::Finished(
                    state.outcome(LrStatus::ResourceExceeded("max_recovery_attempts"), 0),
                );
            }
            state.recovery_attempts += 1;
            state.diagnostics.push(LrDiagnostic {
                kind: super::LrDiagnosticKind::SyntaxError,
                span: diagnostic_span(tokens, state.token_index, eof_pos),
            });
            state.recovered = true;
            let mut popped = false;
            if state.stack.len() > 1 {
                for depth in (0..state.stack.len() - 1).rev() {
                    let depth_state = state.stack[depth];
                    let depth_terminal = table.contextual_terminal(depth_state, raw_terminal);
                    if table.action_code(depth_state, depth_terminal) != 0 {
                        state.stack.truncate(depth + 1);
                        popped = true;
                        break;
                    }
                }
            }
            if popped {
                continue;
            }
            if state.token_index < tokens.len() {
                state.skipped_tokens += 1;
                state.skipped_bytes += u64::from(tokens[state.token_index].span.len());
                state.token_index += 1;
                continue;
            }
            return LogicalParseResult::Finished(state.outcome(LrStatus::Rejected, 0));
        }
        if CHECK_CONFLICTS && code == CONFLICT_ACTION_CODE {
            let cell_index = current_state as usize * terminal_count as usize + terminal as usize;
            let actions = table.conflict_actions_for_cell(cell_index);
            if actions.is_empty() {
                return LogicalParseResult::Finished(
                    state.outcome(LrStatus::ResourceExceeded("invalid_conflict_cell"), 0),
                );
            }
            let mut outcome = state.outcome(LrStatus::Complete, 0);
            let used_set = outcome.used_productions.clone();
            outcome.used_productions = used_set.clone();
            return LogicalParseResult::Finished(enter_glr(
                table,
                tokens,
                eof_pos,
                limits,
                outcome,
                actions,
                state.stack.clone(),
                state.token_index,
                state.recovered,
                used_set,
            ));
        }
        if code == i32::MIN {
            state.steps += 1;
            let status = if state.recovered {
                LrStatus::Recovered
            } else {
                LrStatus::Complete
            };
            return LogicalParseResult::Finished(state.outcome(status, 1));
        }
        if code > 0 {
            state.steps += 1;
            state.stack.push((code - 1) as StateId);
            state.token_index += 1;
            state.shifts += 1;
            let len = state.stack.len();
            if len > max_stack_entries {
                state.peak_stack_entries = len.min(u32::MAX as usize) as u32;
                return LogicalParseResult::Finished(
                    state.outcome(LrStatus::ResourceExceeded("max_stack_entries"), 0),
                );
            }
            if len as u32 > state.peak_stack_entries {
                state.peak_stack_entries = len as u32;
            }
            continue;
        }
        state.steps += 1;
        let production = (-code - 1) as ProductionId;
        let Some(&rhs_len) = table.production_rhs_len.get(production as usize) else {
            return LogicalParseResult::Finished(
                state.outcome(LrStatus::ResourceExceeded("invalid_reduction"), 0),
            );
        };
        let rhs_len = rhs_len as usize;
        if state.stack.len() <= rhs_len {
            return LogicalParseResult::Finished(
                state.outcome(LrStatus::ResourceExceeded("stack_underflow"), 0),
            );
        }
        let Some(&lhs) = table.production_lhs.get(production as usize) else {
            return LogicalParseResult::Finished(
                state.outcome(LrStatus::ResourceExceeded("invalid_production_lhs"), 0),
            );
        };
        let next_state = if rhs_len == 1 {
            let parent = state.stack[state.stack.len() - 2];
            if parent < action_state_count && lhs < table.nonterminal_count {
                table.gotos[parent as usize * table.nonterminal_count as usize + lhs as usize]
            } else {
                NO_GOTO
            }
        } else {
            state.stack.truncate(state.stack.len() - rhs_len);
            let Some(&top) = state.stack.last() else {
                return LogicalParseResult::Finished(
                    state.outcome(LrStatus::ResourceExceeded("empty_stack"), 0),
                );
            };
            if top < action_state_count && lhs < table.nonterminal_count {
                table.gotos[top as usize * table.nonterminal_count as usize + lhs as usize]
            } else {
                NO_GOTO
            }
        };
        if next_state == NO_GOTO {
            return LogicalParseResult::Finished(
                state.outcome(LrStatus::ResourceExceeded("missing_goto"), 0),
            );
        }
        if rhs_len == 1 {
            *state.stack.last_mut().expect("parse stack is never empty") = next_state;
        } else {
            state.stack.push(next_state);
        }
        state.used_productions[production as usize] = true;
        state.reductions += 1;
        if rhs_len == 0 {
            let len = state.stack.len();
            if len > max_stack_entries {
                state.peak_stack_entries = len.min(u32::MAX as usize) as u32;
                return LogicalParseResult::Finished(
                    state.outcome(LrStatus::ResourceExceeded("max_stack_entries"), 0),
                );
            }
            if len as u32 > state.peak_stack_entries {
                state.peak_stack_entries = len as u32;
            }
        }
    }
}
