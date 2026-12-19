//! Hot execution kernel for the fused 64-bit compact representation.

use super::super::compact::{
    KIND_ACCEPT, KIND_CONFLICT, KIND_ERROR, KIND_R0_CONST, KIND_R0_DYN, KIND_R1_CONST, KIND_R1_DYN,
    KIND_RN_CONST, KIND_RN_DYN, KIND_SHIFT, MAX_IDS,
};
use super::super::machine::{LogicalParseResult, parse_stateful_reference};
use super::super::{LrLimits, LrOutcome, LrStatus, RuntimeToken, finish_outcome};
use super::{
    ARG_MASK, ARG_SHIFT, FUSED_DYN, FUSED_PREFIX_DYN, FUSED_PREFIX_SHIFT, FUSED_SHIFT,
    FUSED_STEP_DYN, FUSED_STEP_SHIFT, FusedTables, INLINE_STACK, KIND_MASK, PROD_SHIFT, RHS_MASK,
    RHS_SHIFT,
};
use crate::engine::grammar::StateId;
use crate::engine::grammar::lr::ParseTable;

pub fn parse_lr_fused(
    table: &ParseTable,
    fused: &FusedTables,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
) -> LrOutcome {
    if fused.matches_table(table)
        && let Some(outcome) = parse_clean(table, fused, tokens, limits)
    {
        return outcome;
    }
    let _ = eof_pos;
    match parse_stateful_reference(table, tokens, eof_pos, limits, None) {
        LogicalParseResult::Finished(outcome) => outcome,
        LogicalParseResult::Paused(_) => unreachable!("no pause requested"),
    }
}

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
fn fetch(fused: &FusedTables, state: StateId, terminal: u16) -> u64 {
    fused.cell_at(state, terminal)
}

fn parse_clean(
    table: &ParseTable,
    fused: &FusedTables,
    tokens: &[RuntimeToken],
    limits: LrLimits,
) -> Option<LrOutcome> {
    if !fused.structure_valid || !fused.supported {
        return None;
    }
    run(table, fused, tokens, limits)
}

fn run(
    table: &ParseTable,
    fused: &FusedTables,
    tokens: &[RuntimeToken],
    limits: LrLimits,
) -> Option<LrOutcome> {
    let terminal_count = table.terminal_count;
    let goto_cols = &fused.goto_cols;
    let goto_stride = fused.goto_stride;
    let production_count = table.production_rhs_len.len();
    let max_steps = limits.max_steps;
    let stack_limit = (limits.max_stack_entries as usize).min(INLINE_STACK);
    let mut stack = [0u32; INLINE_STACK];
    let mut len = 1usize;
    let mut state: StateId = 0;
    let mut index = 0usize;
    let raw_terminal = load_terminal(tokens, 0, terminal_count);
    let mut terminal = table.contextual_terminal(state, raw_terminal);
    let mut cell = fetch(fused, state, terminal);
    if terminal != raw_terminal && (cell & KIND_MASK) != u64::from(KIND_SHIFT) {
        return None;
    }
    let mut used = [0u8; MAX_IDS as usize];
    let mut remaining_steps = max_steps;
    let mut shifts = 0u64;
    let mut reductions = 0u64;
    let mut peak = 1u32;
    macro_rules! goto_target {
        ($lhs:expr, $parent:expr) => {{
            let goto_index = $lhs as usize * goto_stride as usize + $parent as usize;
            u32::from(goto_cols[goto_index])
        }};
    }
    macro_rules! mark_fused_prods {
        ($cell:expr, $k:expr) => {{
            let mut packed = ($cell >> 32) as u64;
            for _ in 0..$k {
                used[(packed & 0xFF) as usize] = 1;
                packed >>= 8;
            }
        }};
    }
    loop {
        if remaining_steps == 0 {
            return None;
        }
        remaining_steps -= 1;
        let kind = (cell & KIND_MASK) as u32;
        match kind {
            KIND_SHIFT => {
                let next_state = (cell >> ARG_SHIFT) as u32;
                let next_raw = load_terminal(tokens, index + 1, terminal_count);
                let next_terminal = table.contextual_terminal(next_state, next_raw);
                let next_cell = fetch(fused, next_state, next_terminal);
                if next_terminal != next_raw && (next_cell & KIND_MASK) != u64::from(KIND_SHIFT) {
                    return None;
                }
                stack[(len - 1) & (INLINE_STACK - 1)] = state;
                len += 1;
                state = next_state;
                index += 1;
                shifts += 1;
                if len as u32 > peak {
                    peak = len as u32;
                }
                terminal = next_terminal;
                cell = next_cell;
            }
            FUSED_SHIFT => {
                let k = (((cell >> 28) & 0xF) as usize) + 1;
                let cost = k as u64 + 1;
                if remaining_steps + 1 < cost || len <= 1 {
                    return None;
                }
                remaining_steps -= cost - 1;
                let shift_target = ((cell >> 4) & ARG_MASK) as u32;
                let pre_state = ((cell >> 16) & ARG_MASK) as u32;
                let next_raw = load_terminal(tokens, index + 1, terminal_count);
                let next_terminal = table.contextual_terminal(shift_target, next_raw);
                let next_cell = fetch(fused, shift_target, next_terminal);
                if next_terminal != next_raw && (next_cell & KIND_MASK) != u64::from(KIND_SHIFT) {
                    return None;
                }
                mark_fused_prods!(cell, k);
                stack[(len - 1) & (INLINE_STACK - 1)] = pre_state;
                len += 1;
                state = shift_target;
                reductions += k as u64;
                shifts += 1;
                index += 1;
                if len as u32 > peak {
                    peak = len as u32;
                }
                terminal = next_terminal;
                cell = next_cell;
            }
            FUSED_DYN => {
                let k = (((cell >> 28) & 0xF) as usize) + 1;
                let cost = k as u64 + 1;
                if remaining_steps + 1 < cost {
                    return None;
                }
                let rhs_len = ((cell >> RHS_SHIFT) & RHS_MASK) as usize;
                if len <= rhs_len {
                    return None;
                }
                let lhs = ((cell >> ARG_SHIFT) & ARG_MASK) as u32;
                let parent = stack[(len - rhs_len - 1) & (INLINE_STACK - 1)];
                let next_state = goto_target!(lhs, parent);
                let next_cell = fetch(fused, next_state, terminal);
                remaining_steps -= cost - 1;
                mark_fused_prods!(cell, k);
                let final_prod = ((cell >> 20) & 0xFF) as usize;
                used[final_prod] = 1;
                len = len - rhs_len + 1;
                state = next_state;
                reductions += k as u64 + 1;
                cell = next_cell;
            }
            FUSED_STEP_SHIFT => {
                let cost = 2u64;
                if remaining_steps + 1 < cost {
                    return None;
                }
                let const_rhs = ((cell >> RHS_SHIFT) & RHS_MASK) as usize;
                if const_rhs > 0 && len <= const_rhs {
                    return None;
                }
                let const_target = ((cell >> ARG_SHIFT) & ARG_MASK) as u32;
                let shift_target = ((cell >> 28) & ARG_MASK) as u32;
                let next_raw = load_terminal(tokens, index + 1, terminal_count);
                let next_terminal = table.contextual_terminal(shift_target, next_raw);
                let next_cell = fetch(fused, shift_target, next_terminal);
                if next_terminal != next_raw && (next_cell & KIND_MASK) != u64::from(KIND_SHIFT) {
                    return None;
                }
                remaining_steps -= 1;
                let const_prod = ((cell >> PROD_SHIFT) & 0xFF) as usize;
                used[const_prod] = 1;
                let mut next_len = if const_rhs == 0 {
                    stack[(len - 1) & (INLINE_STACK - 1)] = state;
                    len + 1
                } else {
                    len - const_rhs + 1
                };
                stack[(next_len - 1) & (INLINE_STACK - 1)] = const_target;
                next_len += 1;
                len = next_len;
                state = shift_target;
                reductions += 1;
                shifts += 1;
                index += 1;
                if len as u32 > peak {
                    peak = len as u32;
                }
                terminal = next_terminal;
                cell = next_cell;
            }
            FUSED_STEP_DYN => {
                let cost = 2u64;
                if remaining_steps + 1 < cost {
                    return None;
                }
                let const_rhs = ((cell >> RHS_SHIFT) & RHS_MASK) as usize;
                if const_rhs > 0 && len <= const_rhs {
                    return None;
                }
                let const_target = ((cell >> ARG_SHIFT) & ARG_MASK) as u32;
                let mut next_len = if const_rhs == 0 {
                    stack[(len - 1) & (INLINE_STACK - 1)] = state;
                    len + 1
                } else {
                    len - const_rhs + 1
                };
                if next_len as u32 > peak {
                    peak = next_len as u32;
                }
                let final_rhs = ((cell >> 28) & RHS_MASK) as usize;
                if next_len <= final_rhs {
                    return None;
                }
                let _ = const_target;
                let parent = stack[(next_len - final_rhs - 1) & (INLINE_STACK - 1)];
                let lhs = ((cell >> ARG_SHIFT) & ARG_MASK) as u32;
                let next_state = goto_target!(lhs, parent);
                let next_cell = fetch(fused, next_state, terminal);
                remaining_steps -= 1;
                let const_prod = ((cell >> PROD_SHIFT) & 0xFF) as usize;
                used[const_prod] = 1;
                let final_prod = ((cell >> 32) & 0xFF) as usize;
                used[final_prod] = 1;
                next_len = next_len - final_rhs + 1;
                len = next_len;
                state = next_state;
                reductions += 2;
                cell = next_cell;
            }
            FUSED_PREFIX_SHIFT => {
                let k = (((cell >> 40) & 0x3) as usize) + 1;
                let cost = k as u64 + 2;
                if remaining_steps + 1 < cost {
                    return None;
                }
                let prefix_rhs = ((cell >> RHS_SHIFT) & RHS_MASK) as usize;
                if prefix_rhs > 0 && len <= prefix_rhs {
                    return None;
                }
                let shift_target = ((cell >> 28) & ARG_MASK) as u32;
                let next_raw = load_terminal(tokens, index + 1, terminal_count);
                let next_terminal = table.contextual_terminal(shift_target, next_raw);
                let next_cell = fetch(fused, shift_target, next_terminal);
                if next_terminal != next_raw && (next_cell & KIND_MASK) != u64::from(KIND_SHIFT) {
                    return None;
                }
                remaining_steps -= cost - 1;
                let prefix_prod = ((cell >> PROD_SHIFT) & 0xFF) as usize;
                used[prefix_prod] = 1;
                used[((cell >> 42) & 0xFF) as usize] = 1;
                if k == 2 {
                    used[((cell >> 50) & 0xFF) as usize] = 1;
                }
                let mut next_len = if prefix_rhs == 0 {
                    stack[(len - 1) & (INLINE_STACK - 1)] = state;
                    len + 1
                } else {
                    len - prefix_rhs + 1
                };
                let pre_state = ((cell >> ARG_SHIFT) & ARG_MASK) as u32;
                stack[(next_len - 1) & (INLINE_STACK - 1)] = pre_state;
                next_len += 1;
                len = next_len;
                state = shift_target;
                reductions += k as u64 + 1;
                shifts += 1;
                index += 1;
                if len as u32 > peak {
                    peak = len as u32;
                }
                terminal = next_terminal;
                cell = next_cell;
            }
            FUSED_PREFIX_DYN => {
                let k = (((cell >> 40) & 0x3) as usize) + 1;
                let cost = k as u64 + 2;
                if remaining_steps + 1 < cost {
                    return None;
                }
                let prefix_rhs = ((cell >> RHS_SHIFT) & RHS_MASK) as usize;
                if prefix_rhs > 0 && len <= prefix_rhs {
                    return None;
                }
                let mut next_len = if prefix_rhs == 0 {
                    stack[(len - 1) & (INLINE_STACK - 1)] = state;
                    len + 1
                } else {
                    len - prefix_rhs + 1
                };
                if next_len as u32 > peak {
                    peak = next_len as u32;
                }
                let final_rhs = ((cell >> 28) & RHS_MASK) as usize;
                if next_len <= final_rhs {
                    return None;
                }
                let parent = stack[(next_len - final_rhs - 1) & (INLINE_STACK - 1)];
                let lhs = ((cell >> ARG_SHIFT) & ARG_MASK) as u32;
                let next_state = goto_target!(lhs, parent);
                let next_cell = fetch(fused, next_state, terminal);
                remaining_steps -= cost - 1;
                let prefix_prod = ((cell >> PROD_SHIFT) & 0xFF) as usize;
                used[prefix_prod] = 1;
                used[((cell >> 42) & 0xFF) as usize] = 1;
                if k == 2 {
                    used[((cell >> 50) & 0xFF) as usize] = 1;
                }
                let final_prod = ((cell >> 32) & 0xFF) as usize;
                used[final_prod] = 1;
                next_len = next_len - final_rhs + 1;
                len = next_len;
                state = next_state;
                reductions += k as u64 + 2;
                cell = next_cell;
            }
            KIND_R1_CONST => {
                if len <= 1 {
                    return None;
                }
                let next_state = ((cell >> ARG_SHIFT) & ARG_MASK) as u32;
                let next_cell = fetch(fused, next_state, terminal);
                let production = ((cell >> PROD_SHIFT) & 0xFFF) as usize;
                used[production] = 1;
                state = next_state;
                reductions += 1;
                cell = next_cell;
            }
            KIND_R0_CONST => {
                let next_state = ((cell >> ARG_SHIFT) & ARG_MASK) as u32;
                let next_cell = fetch(fused, next_state, terminal);
                let production = ((cell >> PROD_SHIFT) & 0xFFF) as usize;
                used[production] = 1;
                stack[(len - 1) & (INLINE_STACK - 1)] = state;
                len += 1;
                state = next_state;
                reductions += 1;
                if len as u32 > peak {
                    peak = len as u32;
                }
                cell = next_cell;
            }
            KIND_R1_DYN => {
                if len <= 1 {
                    return None;
                }
                let lhs = ((cell >> ARG_SHIFT) & ARG_MASK) as u32;
                let parent = stack[(len - 2) & (INLINE_STACK - 1)];
                let next_state = goto_target!(lhs, parent);
                let next_cell = fetch(fused, next_state, terminal);
                let production = ((cell >> PROD_SHIFT) & 0xFFF) as usize;
                used[production] = 1;
                state = next_state;
                reductions += 1;
                cell = next_cell;
            }
            KIND_R0_DYN => {
                let production = ((cell >> PROD_SHIFT) & 0xFFF) as usize;
                used[production] = 1;
                let lhs = ((cell >> ARG_SHIFT) & ARG_MASK) as u32;
                let next_state = goto_target!(lhs, state);
                let next_cell = fetch(fused, next_state, terminal);
                stack[(len - 1) & (INLINE_STACK - 1)] = state;
                len += 1;
                state = next_state;
                reductions += 1;
                if len as u32 > peak {
                    peak = len as u32;
                }
                cell = next_cell;
            }
            KIND_RN_CONST => {
                let rhs_len = ((cell >> RHS_SHIFT) & RHS_MASK) as usize;
                if len <= rhs_len {
                    return None;
                }
                let next_state = ((cell >> ARG_SHIFT) & ARG_MASK) as u32;
                let next_cell = fetch(fused, next_state, terminal);
                let production = ((cell >> PROD_SHIFT) & 0xFFF) as usize;
                used[production] = 1;
                state = next_state;
                len = len - rhs_len + 1;
                reductions += 1;
                cell = next_cell;
            }
            KIND_RN_DYN => {
                let rhs_len = ((cell >> RHS_SHIFT) & RHS_MASK) as usize;
                if len <= rhs_len {
                    return None;
                }
                let lhs = ((cell >> ARG_SHIFT) & ARG_MASK) as u32;
                let parent = stack[(len - rhs_len - 1) & (INLINE_STACK - 1)];
                let next_state = goto_target!(lhs, parent);
                let next_cell = fetch(fused, next_state, terminal);
                let production = ((cell >> PROD_SHIFT) & 0xFFF) as usize;
                used[production] = 1;
                state = next_state;
                len = len - rhs_len + 1;
                reductions += 1;
                cell = next_cell;
            }
            KIND_ACCEPT => {
                if index != tokens.len() || peak as usize > stack_limit {
                    return None;
                }
                let steps = shifts + reductions + 1;
                let mut used_bool = Vec::with_capacity(production_count);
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
            KIND_ERROR | KIND_CONFLICT => return None,
            _ => return None,
        }
    }
}
