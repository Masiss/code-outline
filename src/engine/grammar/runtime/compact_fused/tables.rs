//! Fused table builder: encodes direct compact cells plus inline fused
//! constant-reduction chains into 64-bit cells.

use super::super::compact::{KIND_ERROR, KIND_R0_CONST, KIND_R1_CONST, KIND_RN_CONST, MAX_IDS};
use super::build::{base_cell, try_fuse_prefix_unary, try_fuse_single_const, try_fuse_unary};
use super::{FUSED_SHIFT, FusedTables, KIND_MASK, RHS_MASK};
use crate::engine::grammar::lr::{CONFLICT_ACTION_CODE, NO_GOTO, ParseTable};
use std::collections::{HashMap, HashSet};

impl FusedTables {
    #[must_use]
    pub fn build(table: &ParseTable) -> Self {
        Self::build_parts(table).0
    }

    pub(super) fn build_with_constants(table: &ParseTable) -> (Self, Vec<u32>) {
        Self::build_parts(table)
    }

    fn build_parts(table: &ParseTable) -> (Self, Vec<u32>) {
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
            && production_count <= MAX_IDS as usize
            && table
                .production_rhs_len
                .iter()
                .all(|&rhs| u64::from(rhs) <= RHS_MASK);
        if !supported {
            return (
                Self {
                    cells: Vec::new(),
                    fused_recipes: Vec::new(),
                    row_stride: 0,
                    goto_cols: Vec::new(),
                    goto_stride: 0,
                    structure_valid,
                    supported: false,
                    fused_cells: 0,
                    unique_cells: 0,
                    table_digest: table.table_digest,
                },
                Vec::new(),
            );
        }
        let row_stride = terminal_count + 1;
        let synthetic_state = state_count as u16;
        let mut goto_cols = vec![synthetic_state; nonterminal_count.saturating_mul(state_count)];
        for state in 0..state_count {
            for nonterminal in 0..nonterminal_count {
                let target = table.gotos[state * nonterminal_count + nonterminal];
                if target != NO_GOTO {
                    goto_cols[nonterminal * state_count + state] = target as u16;
                }
            }
        }
        let constants = super::super::kernel::constant_gotos(table);
        let can_fuse = production_count <= 255;
        let mut cells: Vec<u32> = Vec::with_capacity((state_count + 1) * row_stride);
        let mut fused_recipes: Vec<u64> = Vec::new();
        let mut recipe_ids: HashMap<u64, u32> = HashMap::new();
        let mut fused_cells = 0usize;
        'cells: for state in 0..=state_count {
            for terminal in 0..row_stride {
                if state == state_count || terminal == terminal_count {
                    cells.push(KIND_ERROR);
                    continue;
                }
                let raw = table.action_codes[state * terminal_count + terminal];
                let base = base_cell(table, &constants, state, terminal, raw);
                let base_kind = (base & KIND_MASK) as u32;
                if can_fuse
                    && (base_kind == KIND_R1_CONST
                        || base_kind == KIND_R0_CONST
                        || base_kind == KIND_RN_CONST)
                {
                    let fused = if base_kind == KIND_R1_CONST {
                        try_fuse_unary(
                            table,
                            &constants,
                            state,
                            terminal,
                            can_fuse,
                            production_count,
                            terminal_count,
                        )
                    } else {
                        try_fuse_single_const(
                            table,
                            &constants,
                            state,
                            terminal,
                            can_fuse,
                            production_count,
                            terminal_count,
                        )
                        .or_else(|| {
                            try_fuse_prefix_unary(
                                table,
                                &constants,
                                state,
                                terminal,
                                can_fuse,
                                production_count,
                                terminal_count,
                            )
                        })
                    };
                    if let Some(fused) = fused {
                        fused_cells += 1;
                        let Some(recipe) =
                            intern_recipe(&mut fused_recipes, &mut recipe_ids, fused)
                        else {
                            supported = false;
                            break 'cells;
                        };
                        let kind = (fused & KIND_MASK) as u32;
                        cells.push(kind | (recipe << 4));
                        continue;
                    }
                }
                let Ok(cell) = u32::try_from(base) else {
                    supported = false;
                    break 'cells;
                };
                cells.push(cell);
            }
        }
        if !supported {
            return (
                Self {
                    cells: Vec::new(),
                    fused_recipes: Vec::new(),
                    row_stride: 0,
                    goto_cols: Vec::new(),
                    goto_stride: 0,
                    structure_valid,
                    supported: false,
                    fused_cells: 0,
                    unique_cells: 0,
                    table_digest: table.table_digest,
                },
                Vec::new(),
            );
        }
        let mut base_values: HashSet<u32> = HashSet::new();
        for &cell in &cells {
            if cell & (KIND_MASK as u32) < FUSED_SHIFT {
                base_values.insert(cell);
            }
        }
        let unique_cells = base_values.len().saturating_add(fused_recipes.len());
        drop(base_values);
        fused_recipes.shrink_to_fit();
        // The final row is the synthetic fallback state for missing GOTO
        // entries; it was populated with ERROR cells in the loop above.
        (
            Self {
                cells,
                fused_recipes,
                row_stride: row_stride as u32,
                goto_cols,
                goto_stride: state_count as u32,
                structure_valid,
                supported: true,
                fused_cells,
                unique_cells,
                table_digest: table.table_digest,
            },
            constants,
        )
    }

    #[inline]
    pub(super) fn matches_table(&self, table: &ParseTable) -> bool {
        self.table_digest == table.table_digest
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
    pub fn fused_cell_count(&self) -> usize {
        self.fused_cells
    }

    #[must_use]
    pub fn cell_bytes(&self) -> usize {
        self.cells.len() * std::mem::size_of::<u32>()
            + self.fused_recipes.len() * std::mem::size_of::<u64>()
            + self.goto_cols.len() * std::mem::size_of::<u16>()
    }

    /// Heap capacity retained by the direct base-cell grid, fused recipe pool,
    /// and GOTO columns; excludes allocator metadata and headers.
    #[must_use]
    pub fn storage_bytes(&self) -> usize {
        self.cells.capacity() * std::mem::size_of::<u32>()
            + self.fused_recipes.capacity() * std::mem::size_of::<u64>()
            + self.goto_cols.capacity() * std::mem::size_of::<u16>()
    }

    /// Number of distinct executing cell values (base cells plus fused recipes).
    #[must_use]
    pub fn unique_cell_count(&self) -> usize {
        self.unique_cells
    }

    /// Retained capacity of the direct base-cell grid in bytes.
    #[must_use]
    pub fn base_grid_bytes(&self) -> usize {
        self.cells.capacity() * std::mem::size_of::<u32>()
    }

    /// Retained capacity of the fused recipe pool in bytes.
    #[must_use]
    pub fn recipe_pool_bytes(&self) -> usize {
        self.fused_recipes.capacity() * std::mem::size_of::<u64>()
    }

    #[inline(always)]
    pub(super) fn cell_at(&self, state: u32, terminal: u16) -> u64 {
        let index = state as usize * self.row_stride as usize + terminal as usize;
        let packed = self.cells[index];
        if packed & (KIND_MASK as u32) < FUSED_SHIFT {
            u64::from(packed)
        } else {
            let recipe = ((packed >> 4) & 0x0FFF_FFFF) as usize;
            self.fused_recipes[recipe]
        }
    }
}

fn intern_recipe(recipes: &mut Vec<u64>, ids: &mut HashMap<u64, u32>, value: u64) -> Option<u32> {
    if let Some(&id) = ids.get(&value) {
        return Some(id);
    }
    let id = u32::try_from(recipes.len()).ok()?;
    if id > 0x0FFF_FFFF {
        return None;
    }
    recipes.push(value);
    ids.insert(value, id);
    Some(id)
}
