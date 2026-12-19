//! Sparse, interned closures for deterministic unary-reduction runs.
//!
//! The builder overlays only closure start cells in the existing predecoded
//! action array. The sidecar stores `(production, constant-goto)` pairs once per
//! unique sequence; it does not allocate another dense state×terminal table.

use super::{ARG_SHIFT, KIND_CONST_REDUCE, KIND_MASK, KIND_REDUCE, KIND_REDUCE_CHAIN};
use crate::engine::grammar::ProductionId;
use crate::engine::grammar::StateId;
use crate::engine::grammar::lr::{CONFLICT_ACTION_CODE, NO_GOTO, ParseTable};
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub(super) struct ReductionChains {
    /// Packed `(offset:u32, len:u32)` descriptors.
    ranges: Vec<u64>,
    /// Packed `(target_state:u32, production:u32)` steps.
    steps: Vec<u64>,
}

impl ReductionChains {
    pub(super) fn build(
        table: &ParseTable,
        constant_goto_by_production: &[StateId],
        predecoded: &mut [u64],
    ) -> Self {
        let terminal_count = table.terminal_count as usize;
        let state_count = table.state_count as usize;
        let mut chains = Self::default();
        let mut interned: HashMap<Vec<u64>, u32> = HashMap::new();
        let mut candidate = Vec::new();
        let mut visited = vec![false; state_count];
        let mut visited_states = Vec::new();

        for (cell, packed_cell) in predecoded.iter_mut().enumerate() {
            let kind = (*packed_cell & KIND_MASK) as u8;
            if kind != KIND_REDUCE && kind != KIND_CONST_REDUCE {
                continue;
            }
            let start_state = cell / terminal_count;
            let terminal = cell % terminal_count;
            let mut state = start_state;
            candidate.clear();
            visited_states.clear();

            loop {
                if state >= state_count || visited[state] {
                    break;
                }
                visited[state] = true;
                visited_states.push(state);
                let raw = table.action_codes[state * terminal_count + terminal];
                if raw >= 0 || raw == i32::MIN || raw == CONFLICT_ACTION_CODE {
                    break;
                }
                let production = (-raw - 1) as ProductionId;
                let index = production as usize;
                if table.production_rhs_len.get(index) != Some(&1) {
                    break;
                }
                let Some(&target) = constant_goto_by_production.get(index) else {
                    break;
                };
                if target == NO_GOTO || target as usize >= state_count {
                    break;
                }
                candidate.push((u64::from(target) << 32) | u64::from(production));
                state = target as usize;
            }
            for state in visited_states.drain(..) {
                visited[state] = false;
            }
            if candidate.len() < 2 {
                continue;
            }

            let chain_id = if let Some(&chain_id) = interned.get(&candidate) {
                chain_id
            } else {
                let Ok(offset) = u32::try_from(chains.steps.len()) else {
                    continue;
                };
                let Ok(len) = u32::try_from(candidate.len()) else {
                    continue;
                };
                let Ok(chain_id) = u32::try_from(chains.ranges.len()) else {
                    continue;
                };
                chains
                    .ranges
                    .push((u64::from(offset) << 32) | u64::from(len));
                chains.steps.extend_from_slice(&candidate);
                interned.insert(candidate.clone(), chain_id);
                chain_id
            };
            if u64::from(chain_id) >= (1u64 << 29) {
                continue;
            }
            *packed_cell = (u64::from(chain_id) << ARG_SHIFT) | u64::from(KIND_REDUCE_CHAIN);
        }
        chains
    }

    pub(super) fn get(&self, chain_id: u32) -> Option<&[u64]> {
        let range = *self.ranges.get(chain_id as usize)?;
        let offset = (range >> 32) as usize;
        let len = range as u32 as usize;
        self.steps.get(offset..offset.checked_add(len)?)
    }

    pub(super) fn bytes(&self) -> usize {
        self.ranges.capacity() * std::mem::size_of::<u64>()
            + self.steps.capacity() * std::mem::size_of::<u64>()
    }

    pub(super) fn chain_count(&self) -> usize {
        self.ranges.len()
    }

    pub(super) fn step_count(&self) -> usize {
        self.steps.len()
    }
}
