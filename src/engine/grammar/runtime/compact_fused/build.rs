//! Fused cell encoding helpers: direct base cells and unary
//! constant-reduction/fused-chain recipe encodings.

use super::super::compact::{
    KIND_ACCEPT, KIND_CONFLICT, KIND_ERROR, KIND_R0_CONST, KIND_R0_DYN, KIND_R1_CONST, KIND_R1_DYN,
    KIND_RN_CONST, KIND_RN_DYN, KIND_SHIFT, MAX_IDS,
};
use super::{
    ARG_SHIFT, FUSED_DYN, FUSED_PREFIX_DYN, FUSED_PREFIX_SHIFT, FUSED_SHIFT, FUSED_STEP_DYN,
    FUSED_STEP_SHIFT, MAX_FUSED_CHAIN, PROD_SHIFT, RHS_MASK, RHS_SHIFT,
};
use crate::engine::grammar::lr::{CONFLICT_ACTION_CODE, NO_GOTO, ParseTable};

pub(super) fn is_const_target(
    constants: &[u32],
    production: usize,
    state_count: usize,
) -> Option<u16> {
    let constant = *constants.get(production)?;
    if constant == NO_GOTO || (constant as usize) >= state_count || constant >= MAX_IDS {
        None
    } else {
        Some(constant as u16)
    }
}

pub(super) fn cell_target(
    table: &ParseTable,
    constants: &[u32],
    state: usize,
    production: usize,
) -> Option<u16> {
    let state_count = table.state_count as usize;
    if let Some(target) = is_const_target(constants, production, state_count) {
        return Some(target);
    }
    if table.production_rhs_len.get(production).copied() != Some(0) {
        return None;
    }
    let nonterminal_count = table.nonterminal_count as usize;
    let lhs = *table.production_lhs.get(production)? as usize;
    if lhs >= nonterminal_count {
        return None;
    }
    let target = table.gotos[state * nonterminal_count + lhs];
    if target == NO_GOTO || target >= table.state_count {
        None
    } else {
        Some(target as u16)
    }
}

pub(super) fn base_cell(
    table: &ParseTable,
    constants: &[u32],
    state: usize,
    terminal: usize,
    raw: i32,
) -> u64 {
    let terminal_count = table.terminal_count as usize;
    if raw == 0 {
        return u64::from(KIND_ERROR);
    }
    if raw == CONFLICT_ACTION_CODE {
        return u64::from(KIND_CONFLICT);
    }
    if raw == i32::MIN {
        return u64::from(KIND_ACCEPT);
    }
    if raw > 0 {
        let target = (raw - 1) as u64;
        return (target << ARG_SHIFT) | u64::from(KIND_SHIFT);
    }
    let production = (-raw - 1) as u32 as usize;
    let rhs_len = table.production_rhs_len[production];
    if let Some(constant) = cell_target(table, constants, state, production) {
        let kind = match rhs_len {
            0 => KIND_R0_CONST,
            1 => KIND_R1_CONST,
            _ => KIND_RN_CONST,
        };
        return u64::from(constant) << ARG_SHIFT
            | (production as u64) << PROD_SHIFT
            | (u64::from(rhs_len) << RHS_SHIFT)
            | u64::from(kind);
    }
    let lhs = table.production_lhs[production] as u64;
    let kind = match rhs_len {
        0 => KIND_R0_DYN,
        1 => KIND_R1_DYN,
        _ => KIND_RN_DYN,
    };
    let _ = (state, terminal, terminal_count);
    lhs << ARG_SHIFT
        | (production as u64) << PROD_SHIFT
        | (u64::from(rhs_len) << RHS_SHIFT)
        | u64::from(kind)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn try_fuse_unary(
    table: &ParseTable,
    constants: &[u32],
    state: usize,
    terminal: usize,
    can_fuse: bool,
    production_count: usize,
    terminal_count: usize,
) -> Option<u64> {
    if !can_fuse || production_count > 255 {
        return None;
    }
    let state_count = table.state_count as usize;
    let mut current = state;
    let mut prods = [0u8; MAX_FUSED_CHAIN];
    let mut k = 0usize;
    let mut visited = [usc_len_marker(); MAX_FUSED_CHAIN];
    loop {
        let raw = table.action_codes[current * terminal_count + terminal];
        if raw == 0 || raw == i32::MIN || raw == CONFLICT_ACTION_CODE || raw > 0 {
            break;
        }
        let production = (-raw - 1) as u32 as usize;
        if production >= 255
            || table.production_rhs_len[production] != 1
            || is_const_target(constants, production, state_count).is_none()
            || production_count > 255
        {
            break;
        }
        if k > 0 && visited[..k].contains(&(current as u32)) {
            return None;
        }
        if k == MAX_FUSED_CHAIN {
            return None;
        }
        let target = is_const_target(constants, production, state_count)? as u32;
        if target as usize >= state_count {
            return None;
        }
        prods[k] = production as u8;
        visited[k] = current as u32;
        k += 1;
        current = target as usize;
    }
    if k == 0 || k > MAX_FUSED_CHAIN {
        return None;
    }
    let raw = table.action_codes[current * terminal_count + terminal];
    let mut packed_prods = 0u64;
    for (index, &production) in prods[..k].iter().enumerate() {
        packed_prods |= u64::from(production) << (32 + 8 * index);
    }
    if raw > 0 {
        let target = (raw - 1) as u64;
        if target >= state_count as u64 || target >= MAX_IDS as u64 {
            return None;
        }
        // Layout: kind | shift target | pre-shift state | (k-1) | prods[32..64].
        return Some(
            u64::from(FUSED_SHIFT)
                | (target << 4)
                | ((current as u64) << 16)
                | (((k - 1) as u64) << 28)
                | packed_prods,
        );
    }
    if raw < 0 && raw != i32::MIN && raw != CONFLICT_ACTION_CODE {
        let production = (-raw - 1) as u32 as usize;
        if is_const_target(constants, production, state_count).is_some() {
            return None;
        }
        let rhs_len = *table.production_rhs_len.get(production)?;
        let lhs = *table.production_lhs.get(production)?;
        if production >= 255
            || rhs_len == 0
            || u64::from(rhs_len) > RHS_MASK
            || lhs >= MAX_IDS as u16
        {
            return None;
        }
        // Layout: kind | rhs | lhs | final prod | (k-1) | prods[32..64].
        return Some(
            u64::from(FUSED_DYN)
                | (u64::from(rhs_len) << RHS_SHIFT)
                | (u64::from(lhs) << ARG_SHIFT)
                | ((production as u64) << 20)
                | (((k - 1) as u64) << 28)
                | packed_prods,
        );
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub(super) fn try_fuse_single_const(
    table: &ParseTable,
    constants: &[u32],
    state: usize,
    terminal: usize,
    can_fuse: bool,
    production_count: usize,
    terminal_count: usize,
) -> Option<u64> {
    if !can_fuse || production_count > 255 {
        return None;
    }
    let state_count = table.state_count as usize;
    let raw = table.action_codes[state * terminal_count + terminal];
    if raw >= 0 || raw == i32::MIN || raw == CONFLICT_ACTION_CODE {
        return None;
    }
    let production = (-raw - 1) as u32 as usize;
    if production >= 255 || production_count > 255 {
        return None;
    }
    let rhs_len = *table.production_rhs_len.get(production)?;
    if u64::from(rhs_len) > RHS_MASK {
        return None;
    }
    let target = cell_target(table, constants, state, production)? as usize;
    if target >= state_count {
        return None;
    }
    let raw_final = table.action_codes[target * terminal_count + terminal];
    if raw_final > 0 {
        let shift_target = (raw_final - 1) as u64;
        if shift_target >= state_count as u64 || shift_target >= MAX_IDS as u64 {
            return None;
        }
        // kind | const rhs | const target | const prod | shift target
        return Some(
            u64::from(FUSED_STEP_SHIFT)
                | (u64::from(rhs_len) << RHS_SHIFT)
                | ((target as u64) << ARG_SHIFT)
                | ((production as u64) << PROD_SHIFT)
                | (shift_target << 28),
        );
    }
    if raw_final < 0 && raw_final != i32::MIN && raw_final != CONFLICT_ACTION_CODE {
        let final_prod = (-raw_final - 1) as u32 as usize;
        if is_const_target(constants, final_prod, state_count).is_some() || final_prod >= 255 {
            return None;
        }
        let final_rhs = *table.production_rhs_len.get(final_prod)?;
        let lhs = *table.production_lhs.get(final_prod)?;
        if final_rhs == 0 || u64::from(final_rhs) > RHS_MASK || lhs >= MAX_IDS as u16 {
            return None;
        }
        // kind | const rhs | final rhs? Reuse layout:
        // bits 4..7 const rhs, bits 8..19 lhs, bits20..27 const prod,
        // bits28..31 final rhs, bits32..39 final prod.
        return Some(
            u64::from(FUSED_STEP_DYN)
                | (u64::from(rhs_len) << RHS_SHIFT)
                | (u64::from(lhs) << ARG_SHIFT)
                | ((production as u64) << PROD_SHIFT)
                | (u64::from(final_rhs) << 28)
                | ((final_prod as u64) << 32),
        );
    }
    None
}

#[allow(clippy::too_many_arguments)]
pub(super) fn try_fuse_prefix_unary(
    table: &ParseTable,
    constants: &[u32],
    state: usize,
    terminal: usize,
    can_fuse: bool,
    production_count: usize,
    terminal_count: usize,
) -> Option<u64> {
    if !can_fuse || production_count > 255 {
        return None;
    }
    let state_count = table.state_count as usize;
    let raw = table.action_codes[state * terminal_count + terminal];
    if raw >= 0 || raw == i32::MIN || raw == CONFLICT_ACTION_CODE {
        return None;
    }
    let prefix_prod = (-raw - 1) as u32 as usize;
    if prefix_prod >= 255 {
        return None;
    }
    let prefix_rhs = *table.production_rhs_len.get(prefix_prod)?;
    if u64::from(prefix_rhs) > RHS_MASK {
        return None;
    }
    let mut current = cell_target(table, constants, state, prefix_prod)? as usize;
    if current >= state_count {
        return None;
    }
    let mut unary = [0u8; 2];
    let mut k = 0usize;
    while k < 2 {
        let raw_next = table.action_codes[current * terminal_count + terminal];
        if raw_next >= 0 || raw_next == i32::MIN || raw_next == CONFLICT_ACTION_CODE {
            break;
        }
        let production = (-raw_next - 1) as u32 as usize;
        if production >= 255 || table.production_rhs_len.get(production) != Some(&1) {
            break;
        }
        let Some(target) = cell_target(table, constants, current, production) else {
            break;
        };
        let target = target as usize;
        if target >= state_count {
            return None;
        }
        unary[k] = production as u8;
        k += 1;
        current = target;
    }
    if k == 0 {
        return None;
    }
    let raw_final = table.action_codes[current * terminal_count + terminal];
    if raw_final > 0 {
        let shift_target = (raw_final - 1) as u64;
        if shift_target >= state_count as u64 || shift_target >= MAX_IDS as u64 {
            return None;
        }
        // kind | prefix rhs | pre-state | prefix prod | shift target | k-1 | unary prods
        return Some(
            u64::from(FUSED_PREFIX_SHIFT)
                | (u64::from(prefix_rhs) << RHS_SHIFT)
                | ((current as u64) << ARG_SHIFT)
                | ((prefix_prod as u64) << PROD_SHIFT)
                | (shift_target << 28)
                | (((k - 1) as u64) << 40)
                | (u64::from(unary[0]) << 42)
                | (u64::from(unary[1]) << 50),
        );
    }
    if raw_final < 0 && raw_final != i32::MIN && raw_final != CONFLICT_ACTION_CODE {
        let final_prod = (-raw_final - 1) as u32 as usize;
        if final_prod >= 255 || is_const_target(constants, final_prod, state_count).is_some() {
            return None;
        }
        let final_rhs = *table.production_rhs_len.get(final_prod)?;
        let lhs = *table.production_lhs.get(final_prod)?;
        if final_rhs == 0 || u64::from(final_rhs) > RHS_MASK || lhs >= MAX_IDS as u16 {
            return None;
        }
        // kind | prefix rhs | final lhs | prefix prod | final rhs | final prod | k-1 | unary prods
        return Some(
            u64::from(FUSED_PREFIX_DYN)
                | (u64::from(prefix_rhs) << RHS_SHIFT)
                | (u64::from(lhs) << ARG_SHIFT)
                | ((prefix_prod as u64) << PROD_SHIFT)
                | (u64::from(final_rhs) << 28)
                | ((final_prod as u64) << 32)
                | (((k - 1) as u64) << 40)
                | (u64::from(unary[0]) << 42)
                | (u64::from(unary[1]) << 50),
        );
    }
    None
}

fn usc_len_marker() -> u32 {
    u32::MAX
}
