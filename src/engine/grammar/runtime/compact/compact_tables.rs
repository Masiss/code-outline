//! Compact 32-bit derived execution table builder (specialized action kinds).
//!
//! Cells have 4-bit kind, 4-bit RHS length (only for multi-symbol reductions),
//! 12-bit target/LHS argument and 12-bit production id. Reduction kinds
//! specialize zero/one/multi-symbol stack effects and constant/GOTO targets so
//! the runtime keeps invariant execution logic separate from state data. Dynamic
//! GOTO targets live in a transposed, state-padded `u16` column table indexed by
//! `(lhs, parent_state)` with a sentinel for missing entries.

use super::{
    ARG_SHIFT, KIND_ACCEPT, KIND_CONFLICT, KIND_ERROR, KIND_MASK, KIND_R0_CONST, KIND_R0_DYN,
    KIND_R1_CONST, KIND_R1_DYN, KIND_RN_CONST, KIND_RN_DYN, KIND_SHIFT, MAX_IDS, PROD_SHIFT,
    RHS_MASK, RHS_SHIFT,
};
use crate::engine::grammar::lr::{CONFLICT_ACTION_CODE, NO_GOTO, ParseTable};

#[derive(Clone, Debug)]
pub struct CompactTables {
    pub(super) cells: Vec<u32>,
    pub(super) stride_shift: u32,
    pub(super) goto_lhs: Vec<u16>,
    pub(super) goto_stride_shift: u32,
    pub(super) structure_valid: bool,
    pub(super) supported: bool,
}

impl CompactTables {
    #[must_use]
    pub fn build(table: &ParseTable) -> Self {
        let production_count = table.production_rhs_len.len();
        let terminal_count = table.terminal_count as usize;
        let nonterminal_count = table.nonterminal_count as usize;
        let state_count = table.state_count as usize;
        let action_cells = state_count.checked_mul(terminal_count);
        let goto_cells = state_count.checked_mul(nonterminal_count);
        let mut structure_valid = production_count > 0
            && terminal_count > 0
            && nonterminal_count > 0
            && state_count > 0
            && action_cells == Some(table.action_codes.len())
            && goto_cells == Some(table.gotos.len())
            && table.production_lhs.len() == production_count
            && table.production_count as usize == production_count;
        if structure_valid {
            for &lhs in &table.production_lhs {
                if lhs as usize >= nonterminal_count {
                    structure_valid = false;
                    break;
                }
            }
        }
        if structure_valid {
            for &raw in &table.action_codes {
                if raw == 0 || raw == i32::MIN || raw == CONFLICT_ACTION_CODE {
                    continue;
                }
                if raw > 0 {
                    if (raw - 1) as u32 >= table.state_count {
                        structure_valid = false;
                        break;
                    }
                } else if (-raw - 1) as u32 as usize >= production_count {
                    structure_valid = false;
                    break;
                }
            }
        }
        if structure_valid
            && table.action_codes.contains(&CONFLICT_ACTION_CODE)
            && table.conflict_cells.is_empty()
        {
            structure_valid = false;
        }
        if structure_valid {
            for &target in &table.gotos {
                if target != NO_GOTO && target >= table.state_count {
                    structure_valid = false;
                    break;
                }
            }
        }
        let mut supported = structure_valid
            && state_count < MAX_IDS as usize
            && nonterminal_count < MAX_IDS as usize
            && production_count < MAX_IDS as usize
            && table.production_rhs_len.iter().all(|&rhs| rhs <= RHS_MASK);
        let stride_shift = (terminal_count + 1).next_power_of_two().trailing_zeros();
        let stride = 1usize << stride_shift;
        let goto_stride_shift = state_count.next_power_of_two().trailing_zeros();
        let goto_stride = 1usize << goto_stride_shift;
        let mut goto_lhs = vec![u16::MAX; nonterminal_count.saturating_mul(goto_stride)];
        let mut cells = Vec::new();
        if supported {
            for state in 0..state_count {
                for nonterminal in 0..nonterminal_count {
                    let target = table.gotos[state * nonterminal_count + nonterminal];
                    if target != NO_GOTO {
                        let index = (nonterminal << goto_stride_shift) | state;
                        goto_lhs[index] = target as u16;
                    }
                }
            }
            let constants = super::super::kernel::constant_gotos(table);
            cells.reserve(state_count * stride);
            'rows: for state in 0..state_count {
                for terminal in 0..stride {
                    if terminal >= terminal_count {
                        cells.push(KIND_ERROR);
                        continue;
                    }
                    let raw = table.action_codes[state * terminal_count + terminal];
                    let cell = match raw {
                        0 => KIND_ERROR,
                        CONFLICT_ACTION_CODE => KIND_CONFLICT,
                        i32::MIN => KIND_ACCEPT,
                        code if code > 0 => {
                            let target = (code - 1) as u32;
                            (target << ARG_SHIFT) | KIND_SHIFT
                        }
                        code => {
                            let production = (-code - 1) as u32;
                            let rhs_len = table.production_rhs_len[production as usize];
                            if rhs_len > RHS_MASK || production >= MAX_IDS {
                                supported = false;
                                break 'rows;
                            }
                            let lhs = table.production_lhs[production as usize] as u32;
                            let constant = constants[production as usize];
                            let is_const = constant != NO_GOTO
                                && (constant as usize) < state_count
                                && constant < MAX_IDS;
                            let arg = if is_const {
                                constant
                            } else {
                                if lhs >= MAX_IDS {
                                    supported = false;
                                    break 'rows;
                                }
                                lhs
                            };
                            let (kind, rhs_bits) = match (is_const, rhs_len) {
                                (true, 0) => (KIND_R0_CONST, 0),
                                (false, 0) => (KIND_R0_DYN, 0),
                                (true, 1) => (KIND_R1_CONST, 0),
                                (false, 1) => (KIND_R1_DYN, 0),
                                (true, _) => (KIND_RN_CONST, rhs_len << RHS_SHIFT),
                                (false, _) => (KIND_RN_DYN, rhs_len << RHS_SHIFT),
                            };
                            (production << PROD_SHIFT) | (arg << ARG_SHIFT) | rhs_bits | kind
                        }
                    };
                    cells.push(cell);
                }
            }
            if !supported {
                cells.clear();
            }
        }
        if !supported {
            goto_lhs.clear();
        }
        Self {
            cells,
            stride_shift,
            goto_lhs,
            goto_stride_shift,
            structure_valid,
            supported,
        }
    }

    #[must_use]
    pub fn structure_valid(&self) -> bool {
        self.structure_valid
    }

    #[must_use]
    pub fn supported(&self) -> bool {
        self.supported
    }

    #[must_use]
    pub fn cell_bytes(&self) -> usize {
        self.cells.len() * std::mem::size_of::<u32>()
    }

    #[must_use]
    pub fn reduce_cell_counts(&self) -> (usize, usize) {
        let mut constant = 0usize;
        let mut dynamic = 0usize;
        for &cell in &self.cells {
            match cell & KIND_MASK {
                KIND_R0_CONST | KIND_R1_CONST | KIND_RN_CONST => constant += 1,
                KIND_R0_DYN | KIND_R1_DYN | KIND_RN_DYN => dynamic += 1,
                _ => {}
            }
        }
        (constant, dynamic)
    }
}
