//! Safe compact execution path with exact logical-state handoff. Kept
//! separate from the clean fast kernel because it carries recovery, GLR,
//! resource-limit and pause state tracking.

use super::super::machine::{
    LogicalParseResult, LogicalParseState, parse_stateful_reference, resume_stateful_reference,
};
use super::super::{LrLimits, LrOutcome, LrStatus, RuntimeToken, finish_outcome};
use super::recovery::{
    ColdState, RecoveryAction, handle_conflict, make_logical_state, recover_error, used_to_vec,
};
use super::{
    ARG_MASK, ARG_SHIFT, CompactTables, GOTO_NONE, INLINE_STACK, KIND_ACCEPT, KIND_CONFLICT,
    KIND_ERROR, KIND_MASK, KIND_R0_CONST, KIND_R0_DYN, KIND_R1_CONST, KIND_R1_DYN, KIND_RN_CONST,
    KIND_RN_DYN, KIND_SHIFT, MAX_PRODUCTIONS, PROD_SHIFT, RHS_MASK, RHS_SHIFT,
};
use crate::engine::grammar::StateId;
use crate::engine::grammar::lr::ParseTable;

/// Qualification entrypoint: run the compact prefix until `handoff_after_steps`
/// logical actions, then continue with the shared reference executor from the
/// exact logical state without replaying the prefix.
#[must_use]
pub fn parse_lr_compact_with_reference_handoff_after(
    table: &ParseTable,
    compact: &CompactTables,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    handoff_after_steps: u64,
) -> LrOutcome {
    if table.has_contextual_terminals() {
        return match parse_stateful_reference(table, tokens, eof_pos, limits, None) {
            LogicalParseResult::Finished(outcome) => outcome,
            LogicalParseResult::Paused(_) => unreachable!("no pause requested"),
        };
    }
    match run_compact::<true>(table, compact, tokens, eof_pos, limits, handoff_after_steps) {
        CompactRun::Finished(outcome) => outcome,
        CompactRun::Handoff(state) | CompactRun::Continue(state) => {
            match resume_stateful_reference(table, tokens, eof_pos, limits, state, None) {
                LogicalParseResult::Finished(outcome) => outcome,
                LogicalParseResult::Paused(_) => unreachable!("no pause requested"),
            }
        }
    }
}

enum CompactRun {
    Finished(LrOutcome),
    Handoff(LogicalParseState),
    Continue(LogicalParseState),
}

/// Load the mapped terminal for a token index.
#[inline(always)]
fn load_terminal(tokens: &[RuntimeToken], index: usize, terminal_count: u16) -> u16 {
    if index < tokens.len() {
        let raw = tokens[index].terminal;
        if raw < terminal_count {
            raw
        } else {
            terminal_count
        }
    } else {
        terminal_count - 1
    }
}

#[inline(always)]
fn fetch<const SHIFT: u32>(cells: &[u32], stride_shift: u32, state: StateId, terminal: u16) -> u32 {
    let shift = if SHIFT == 0 { stride_shift } else { SHIFT };
    cells[((state as usize) << shift) | terminal as usize]
}

fn run_compact<const HANDOFF: bool>(
    table: &ParseTable,
    compact: &CompactTables,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    handoff_after_steps: u64,
) -> CompactRun {
    if !compact.structure_valid || !compact.supported {
        return match parse_stateful_reference(table, tokens, eof_pos, limits, None) {
            LogicalParseResult::Finished(outcome) => CompactRun::Finished(outcome),
            LogicalParseResult::Paused(_) => unreachable!("no pause requested"),
        };
    }
    match (compact.stride_shift, compact.goto_stride_shift) {
        (6, 8) => dispatch_check::<6, 8, HANDOFF>(
            table,
            compact,
            tokens,
            eof_pos,
            limits,
            handoff_after_steps,
        ),
        (7, 8) => dispatch_check::<7, 8, HANDOFF>(
            table,
            compact,
            tokens,
            eof_pos,
            limits,
            handoff_after_steps,
        ),
        _ => dispatch_check::<0, 0, HANDOFF>(
            table,
            compact,
            tokens,
            eof_pos,
            limits,
            handoff_after_steps,
        ),
    }
}

fn dispatch_check<const SHIFT: u32, const GSHIFT: u32, const HANDOFF: bool>(
    table: &ParseTable,
    compact: &CompactTables,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    handoff_after_steps: u64,
) -> CompactRun {
    if table.conflict_cells.is_empty() {
        run_loop::<false, HANDOFF, SHIFT, GSHIFT>(
            table,
            compact,
            tokens,
            eof_pos,
            limits,
            handoff_after_steps,
        )
    } else {
        run_loop::<true, HANDOFF, SHIFT, GSHIFT>(
            table,
            compact,
            tokens,
            eof_pos,
            limits,
            handoff_after_steps,
        )
    }
}

struct Counters {
    shifts: u64,
    reductions: u64,
    peak_stack: u32,
}

fn run_loop<
    const CHECK_CONFLICTS: bool,
    const HANDOFF: bool,
    const SHIFT: u32,
    const GSHIFT: u32,
>(
    table: &ParseTable,
    compact: &CompactTables,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    handoff_after_steps: u64,
) -> CompactRun {
    let cells = &compact.cells;
    let stride_shift = compact.stride_shift;
    let terminal_count = table.terminal_count;
    let goto_cols = &compact.goto_lhs;
    let goto_stride_shift = compact.goto_stride_shift;
    let production_count = table.production_rhs_len.len();
    let max_stack_entries = limits.max_stack_entries as usize;
    let stack_limit = max_stack_entries.min(INLINE_STACK);
    let mut cold = ColdState::new();
    let mut used_bytes = [0u8; MAX_PRODUCTIONS];
    let mut counters = Counters {
        shifts: 0,
        reductions: 0,
        peak_stack: 1,
    };
    let mut stack = [0u32; INLINE_STACK];
    let mut len = 1usize;
    let mut state: StateId = 0;
    let mut index = 0usize;
    let mut terminal = load_terminal(tokens, 0, terminal_count);
    let mut cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
    let mut steps = 0u64;
    macro_rules! finish_with {
        ($status:expr, $accepted:expr) => {{
            let used = used_to_vec(&used_bytes, production_count);
            return CompactRun::Finished(finish_outcome(
                $status,
                std::mem::take(&mut cold.diagnostics),
                steps,
                counters.shifts,
                counters.reductions,
                counters.peak_stack,
                &used,
                cold.skipped_tokens,
                cold.skipped_bytes,
                cold.recovery_attempts,
                $accepted,
            ));
        }};
    }
    macro_rules! goto_target {
        ($lhs:expr, $parent:expr) => {{
            let shift = if GSHIFT == 0 {
                goto_stride_shift
            } else {
                GSHIFT
            };
            let goto_index = (($lhs as usize) << shift) | ($parent as usize);
            let target = goto_cols[goto_index];
            if target == GOTO_NONE {
                finish_with!(LrStatus::ResourceExceeded("missing_goto"), 0);
            }
            target as StateId
        }};
    }
    macro_rules! overflow_stack {
        () => {{
            if len > stack_limit {
                if len > max_stack_entries {
                    counters.peak_stack = len.min(u32::MAX as usize) as u32;
                    finish_with!(LrStatus::ResourceExceeded("max_stack_entries"), 0);
                }
                return CompactRun::Continue(make_logical_state(
                    &stack,
                    len,
                    state,
                    index,
                    steps,
                    counters.shifts,
                    counters.reductions,
                    counters.peak_stack,
                    &used_bytes,
                    production_count,
                    &mut cold,
                ));
            }
        }};
    }
    loop {
        if steps >= limits.max_steps {
            finish_with!(LrStatus::ResourceExceeded("max_steps"), 0);
        }
        if HANDOFF && steps >= handoff_after_steps {
            return CompactRun::Handoff(make_logical_state(
                &stack,
                len,
                state,
                index,
                steps,
                counters.shifts,
                counters.reductions,
                counters.peak_stack,
                &used_bytes,
                production_count,
                &mut cold,
            ));
        }
        match cell & KIND_MASK {
            KIND_SHIFT => {
                steps += 1;
                let target = cell >> ARG_SHIFT;
                stack[(len - 1) & (INLINE_STACK - 1)] = state;
                len += 1;
                state = target;
                index += 1;
                counters.shifts += 1;
                if len as u32 > counters.peak_stack {
                    counters.peak_stack = len as u32;
                }
                overflow_stack!();
                terminal = load_terminal(tokens, index, terminal_count);
                cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
            }
            KIND_R0_CONST => {
                steps += 1;
                let production = (cell >> PROD_SHIFT) as usize;
                let next_state = (cell >> ARG_SHIFT) & ARG_MASK;
                used_bytes[production] = 1;
                stack[(len - 1) & (INLINE_STACK - 1)] = state;
                len += 1;
                state = next_state;
                counters.reductions += 1;
                if len as u32 > counters.peak_stack {
                    counters.peak_stack = len as u32;
                }
                overflow_stack!();
                cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
            }
            KIND_R0_DYN => {
                steps += 1;
                let production = (cell >> PROD_SHIFT) as usize;
                let lhs = (cell >> ARG_SHIFT) & ARG_MASK;
                let next_state = goto_target!(lhs, state);
                used_bytes[production] = 1;
                stack[(len - 1) & (INLINE_STACK - 1)] = state;
                len += 1;
                state = next_state;
                counters.reductions += 1;
                if len as u32 > counters.peak_stack {
                    counters.peak_stack = len as u32;
                }
                overflow_stack!();
                cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
            }
            KIND_R1_CONST => {
                steps += 1;
                if len <= 1 {
                    finish_with!(LrStatus::ResourceExceeded("stack_underflow"), 0);
                }
                let production = (cell >> PROD_SHIFT) as usize;
                let next_state = (cell >> ARG_SHIFT) & ARG_MASK;
                used_bytes[production] = 1;
                state = next_state;
                counters.reductions += 1;
                cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
            }
            KIND_R1_DYN => {
                steps += 1;
                if len <= 1 {
                    finish_with!(LrStatus::ResourceExceeded("stack_underflow"), 0);
                }
                let production = (cell >> PROD_SHIFT) as usize;
                let lhs = (cell >> ARG_SHIFT) & ARG_MASK;
                let parent = stack[(len - 2) & (INLINE_STACK - 1)];
                let next_state = goto_target!(lhs, parent);
                used_bytes[production] = 1;
                state = next_state;
                counters.reductions += 1;
                cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
            }
            KIND_RN_CONST => {
                steps += 1;
                let rhs_len = ((cell >> RHS_SHIFT) & RHS_MASK) as usize;
                if len <= rhs_len {
                    finish_with!(LrStatus::ResourceExceeded("stack_underflow"), 0);
                }
                let production = (cell >> PROD_SHIFT) as usize;
                let next_state = (cell >> ARG_SHIFT) & ARG_MASK;
                used_bytes[production] = 1;
                len = len - rhs_len + 1;
                state = next_state;
                counters.reductions += 1;
                cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
            }
            KIND_RN_DYN => {
                steps += 1;
                let rhs_len = ((cell >> RHS_SHIFT) & RHS_MASK) as usize;
                if len <= rhs_len {
                    finish_with!(LrStatus::ResourceExceeded("stack_underflow"), 0);
                }
                let production = (cell >> PROD_SHIFT) as usize;
                let lhs = (cell >> ARG_SHIFT) & ARG_MASK;
                let parent = stack[(len - rhs_len - 1) & (INLINE_STACK - 1)];
                let next_state = goto_target!(lhs, parent);
                used_bytes[production] = 1;
                len = len - rhs_len + 1;
                state = next_state;
                counters.reductions += 1;
                cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
            }
            KIND_ERROR => {
                let flow = recover_error(
                    table, tokens, eof_pos, limits, &mut index, terminal, &stack, len, &mut cold,
                );
                match flow {
                    RecoveryAction::Retry(new_state, new_len) => {
                        state = new_state;
                        len = new_len;
                        cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
                    }
                    RecoveryAction::Skipped => {
                        terminal = load_terminal(tokens, index, terminal_count);
                        cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
                    }
                    RecoveryAction::Rejected => finish_with!(LrStatus::Rejected, 0),
                    RecoveryAction::Resource(reason) => {
                        finish_with!(LrStatus::ResourceExceeded(reason), 0);
                    }
                }
            }
            KIND_ACCEPT => {
                steps += 1;
                finish_with!(
                    if cold.recovered {
                        LrStatus::Recovered
                    } else {
                        LrStatus::Complete
                    },
                    1
                );
            }
            KIND_CONFLICT if CHECK_CONFLICTS => {
                return CompactRun::Finished(handle_conflict(
                    table,
                    tokens,
                    eof_pos,
                    limits,
                    state,
                    terminal,
                    &stack,
                    len,
                    index,
                    steps,
                    counters.shifts,
                    counters.reductions,
                    counters.peak_stack,
                    &used_bytes,
                    production_count,
                    &mut cold,
                ));
            }
            _ => finish_with!(LrStatus::ResourceExceeded("invalid_action_cell"), 0),
        }
    }
}
