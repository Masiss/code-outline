//! Clean-path compact kernel: no recovery/conflict/limit machinery in the hot
//! loop. Any error, conflict, underflow, missing GOTO, stack limit or step
//! limit boundary returns `None` and the caller falls back to the authoritative
//! reference executor from the start. This preserves exact outcomes while
//! keeping invariant valid-input execution small enough to stay in registers.

use super::{
    ARG_MASK, ARG_SHIFT, CompactTables, GOTO_NONE, KIND_ACCEPT, KIND_CONFLICT, KIND_ERROR,
    KIND_R0_CONST, KIND_R0_DYN, KIND_R1_CONST, KIND_R1_DYN, KIND_RN_CONST, KIND_RN_DYN, KIND_SHIFT,
    MAX_PRODUCTIONS, PROD_SHIFT, RHS_MASK, RHS_SHIFT,
};
use crate::engine::grammar::StateId;
use crate::engine::grammar::lr::ParseTable;
use crate::engine::grammar::runtime::{
    LrLimits, LrOutcome, LrStatus, RuntimeToken, finish_outcome,
};

const INLINE_STACK: usize = 512;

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

pub(super) fn parse_clean_fast(
    table: &ParseTable,
    compact: &CompactTables,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
) -> Option<LrOutcome> {
    if !compact.structure_valid || !compact.supported {
        return None;
    }
    let _ = eof_pos;
    match (compact.stride_shift, compact.goto_stride_shift) {
        (6, 8) => run::<6, 8>(table, compact, tokens, limits),
        (7, 8) => run::<7, 8>(table, compact, tokens, limits),
        _ => run::<0, 0>(table, compact, tokens, limits),
    }
}

fn run<const SHIFT: u32, const GSHIFT: u32>(
    table: &ParseTable,
    compact: &CompactTables,
    tokens: &[RuntimeToken],
    limits: LrLimits,
) -> Option<LrOutcome> {
    let cells = &compact.cells;
    let stride_shift = compact.stride_shift;
    let terminal_count = table.terminal_count;
    let goto_cols = &compact.goto_lhs;
    let goto_stride_shift = compact.goto_stride_shift;
    let production_count = table.production_rhs_len.len();
    let max_steps = limits.max_steps;
    let stack_limit = (limits.max_stack_entries as usize).min(INLINE_STACK);
    let mut stack = [0u32; INLINE_STACK];
    let mut len = 1usize;
    let mut state: StateId = 0;
    let mut index = 0usize;
    let mut terminal = load_terminal(tokens, 0, terminal_count);
    let mut cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
    let mut used = [0u8; MAX_PRODUCTIONS];
    let mut remaining_steps = max_steps;
    let mut shifts = 0u64;
    let mut reductions = 0u64;
    let mut peak = 1u32;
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
                return None;
            }
            u32::from(target)
        }};
    }
    loop {
        if remaining_steps == 0 {
            return None;
        }
        remaining_steps -= 1;
        match cell & 0xF {
            KIND_SHIFT => {
                stack[(len - 1) & (INLINE_STACK - 1)] = state;
                len += 1;
                state = cell >> ARG_SHIFT;
                index += 1;
                shifts += 1;
                if len as u32 > peak {
                    peak = len as u32;
                }
                terminal = load_terminal(tokens, index, terminal_count);
                cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
            }
            KIND_ACCEPT => {
                if index != tokens.len() || peak as usize > stack_limit {
                    return None;
                }
                let steps = shifts + reductions + 1;
                let mut used_bool: Vec<bool> = Vec::with_capacity(production_count);
                used_bool.extend(used[..production_count].iter().map(|&value| value != 0));
                return Some(finish_outcome(
                    LrStatus::Complete,
                    Vec::new(),
                    steps,
                    shifts,
                    reductions,
                    peak,
                    &used_bool,
                    0,
                    0,
                    0,
                    1,
                ));
            }
            KIND_R0_CONST => {
                let production = (cell >> PROD_SHIFT) as usize;
                used[production] = 1;
                let next_state = (cell >> ARG_SHIFT) & ARG_MASK;
                stack[(len - 1) & (INLINE_STACK - 1)] = state;
                len += 1;
                state = next_state;
                reductions += 1;
                if len as u32 > peak {
                    peak = len as u32;
                }
                cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
            }
            KIND_R0_DYN => {
                let production = (cell >> PROD_SHIFT) as usize;
                used[production] = 1;
                let lhs = (cell >> ARG_SHIFT) & ARG_MASK;
                let next_state = goto_target!(lhs, state);
                stack[(len - 1) & (INLINE_STACK - 1)] = state;
                len += 1;
                state = next_state;
                reductions += 1;
                if len as u32 > peak {
                    peak = len as u32;
                }
                cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
            }
            KIND_R1_CONST => {
                if len <= 1 {
                    return None;
                }
                let production = (cell >> PROD_SHIFT) as usize;
                used[production] = 1;
                state = (cell >> ARG_SHIFT) & ARG_MASK;
                reductions += 1;
                cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
            }
            KIND_R1_DYN => {
                if len <= 1 {
                    return None;
                }
                let production = (cell >> PROD_SHIFT) as usize;
                used[production] = 1;
                let lhs = (cell >> ARG_SHIFT) & ARG_MASK;
                let parent = stack[(len - 2) & (INLINE_STACK - 1)];
                state = goto_target!(lhs, parent);
                reductions += 1;
                cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
            }
            KIND_RN_CONST => {
                let rhs_len = ((cell >> RHS_SHIFT) & RHS_MASK) as usize;
                if len <= rhs_len {
                    return None;
                }
                let production = (cell >> PROD_SHIFT) as usize;
                used[production] = 1;
                state = (cell >> ARG_SHIFT) & ARG_MASK;
                len = len - rhs_len + 1;
                reductions += 1;
                cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
            }
            KIND_RN_DYN => {
                let rhs_len = ((cell >> RHS_SHIFT) & RHS_MASK) as usize;
                if len <= rhs_len {
                    return None;
                }
                let production = (cell >> PROD_SHIFT) as usize;
                used[production] = 1;
                let lhs = (cell >> ARG_SHIFT) & ARG_MASK;
                let parent = stack[(len - rhs_len - 1) & (INLINE_STACK - 1)];
                state = goto_target!(lhs, parent);
                len = len - rhs_len + 1;
                reductions += 1;
                cell = fetch::<SHIFT>(cells, stride_shift, state, terminal);
            }
            KIND_ERROR | KIND_CONFLICT => return None,
            _ => return None,
        }
    }
}
