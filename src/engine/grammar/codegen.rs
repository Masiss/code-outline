//! Deterministic compact table serialization and Rust code generation for the
//! dev-only grammar toolchain.

use super::lr::{ActionCellView, CONFLICT_ACTION_CODE, NO_GOTO, ParseTable, TableAlgorithm};
use super::{Grammar, NonterminalId, StateId, TerminalId, provenance_digest};
use std::collections::BTreeMap;

mod dense;
mod package;
mod package_emit;
pub use dense::GeneratedDenseTableData;
pub use package::{ResolvedAutomaticSemicolonSpec, ResolvedPackage, resolve_package};
pub use package_emit::emit_package_data;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CompactTable {
    pub algorithm: TableAlgorithm,
    pub grammar_name: String,
    pub grammar_version: u32,
    pub grammar_digest: u64,
    pub table_digest: u64,
    pub terminal_count: u16,
    pub nonterminal_count: u16,
    pub state_count: StateId,
    pub production_count: u32,
    pub production_rhs_len: Vec<u32>,
    pub production_lhs: Vec<NonterminalId>,
    pub action_default: Vec<u32>,
    pub action_row_offsets: Vec<u32>,
    pub action_exception_term: Vec<TerminalId>,
    pub action_exception_cell: Vec<u32>,
    pub cell_offsets: Vec<u32>,
    pub cell_actions: Vec<i32>,
    pub goto_default: Vec<StateId>,
    pub goto_row_offsets: Vec<u32>,
    pub goto_exception_nt: Vec<NonterminalId>,
    pub goto_exception_state: Vec<StateId>,
    pub dense_bytes: usize,
    pub compact_bytes: usize,
}

impl CompactTable {
    #[must_use]
    pub fn from_dense(table: &ParseTable) -> Self {
        let mut cell_ids: BTreeMap<Vec<i32>, u32> = BTreeMap::new();
        let mut cells: Vec<Vec<i32>> = vec![Vec::new()];
        cell_ids.insert(Vec::new(), 0);
        let mut dense_cell_ids: Vec<u32> = Vec::with_capacity(table.action_codes.len());
        for cell_index in 0..table.action_codes.len() {
            let cell = table.action_cell_at_index(cell_index);
            let mut actions = match cell {
                ActionCellView::Error => Vec::new(),
                ActionCellView::Single(action) => vec![action.encode()],
                ActionCellView::Conflict(actions) => {
                    actions.iter().map(|action| action.encode()).collect()
                }
            };
            actions.sort_unstable();
            let id = if let Some(existing) = cell_ids.get(&actions) {
                *existing
            } else {
                let id = cells.len() as u32;
                cell_ids.insert(actions.clone(), id);
                cells.push(actions);
                id
            };
            dense_cell_ids.push(id);
        }
        let terminal_count = table.terminal_count as usize;
        let mut action_default = Vec::with_capacity(table.state_count as usize);
        let mut action_row_offsets = Vec::with_capacity(table.state_count as usize + 1);
        let mut action_exception_term = Vec::new();
        let mut action_exception_cell = Vec::new();
        action_row_offsets.push(0);
        for state in 0..table.state_count as usize {
            let row = &dense_cell_ids[state * terminal_count..(state + 1) * terminal_count];
            let mut counts: BTreeMap<u32, usize> = BTreeMap::new();
            for id in row {
                *counts.entry(*id).or_default() += 1;
            }
            let default = counts
                .into_iter()
                .max_by(|(left_id, left_count), (right_id, right_count)| {
                    left_count
                        .cmp(right_count)
                        .then_with(|| right_id.cmp(left_id))
                })
                .map_or(0, |(id, _)| id);
            action_default.push(default);
            for (terminal, id) in row.iter().enumerate() {
                if *id != default {
                    action_exception_term.push(terminal as TerminalId);
                    action_exception_cell.push(*id);
                }
            }
            action_row_offsets.push(action_exception_term.len() as u32);
        }
        let mut cell_offsets = Vec::with_capacity(cells.len() + 1);
        let mut cell_actions = Vec::new();
        cell_offsets.push(0);
        for cell in &cells {
            cell_actions.extend(cell.iter().copied());
            cell_offsets.push(cell_actions.len() as u32);
        }
        let nonterminal_count = table.nonterminal_count as usize;
        let mut goto_default = Vec::with_capacity(table.state_count as usize);
        let mut goto_row_offsets = Vec::with_capacity(table.state_count as usize + 1);
        let mut goto_exception_nt = Vec::new();
        let mut goto_exception_state = Vec::new();
        goto_row_offsets.push(0);
        for state in 0..table.state_count as usize {
            let row = &table.gotos[state * nonterminal_count..(state + 1) * nonterminal_count];
            let mut counts: BTreeMap<StateId, usize> = BTreeMap::new();
            for value in row {
                *counts.entry(*value).or_default() += 1;
            }
            let default = counts
                .into_iter()
                .max_by(|(left_id, left_count), (right_id, right_count)| {
                    left_count
                        .cmp(right_count)
                        .then_with(|| right_id.cmp(left_id))
                })
                .map_or(NO_GOTO, |(id, _)| id);
            goto_default.push(default);
            for (nonterminal, value) in row.iter().enumerate() {
                if *value != default {
                    goto_exception_nt.push(nonterminal as NonterminalId);
                    goto_exception_state.push(*value);
                }
            }
            goto_row_offsets.push(goto_exception_nt.len() as u32);
        }
        let dense_bytes = table.dense_bytes();
        let mut compact = Self {
            algorithm: table.algorithm,
            grammar_name: table.grammar_name.clone(),
            grammar_version: table.grammar_version,
            grammar_digest: table.grammar_digest,
            table_digest: table.table_digest,
            terminal_count: table.terminal_count,
            nonterminal_count: table.nonterminal_count,
            state_count: table.state_count,
            production_count: table.production_count,
            production_rhs_len: table.production_rhs_len.clone(),
            production_lhs: table.production_lhs.clone(),
            action_default,
            action_row_offsets,
            action_exception_term,
            action_exception_cell,
            cell_offsets,
            cell_actions,
            goto_default,
            goto_row_offsets,
            goto_exception_nt,
            goto_exception_state,
            dense_bytes,
            compact_bytes: 0,
        };
        compact.compact_bytes = compact.serialized_bytes();
        compact
    }

    #[must_use]
    pub fn serialized_bytes(&self) -> usize {
        self.production_rhs_len.len() * 4
            + self.production_lhs.len() * 2
            + self.action_default.len() * 4
            + self.action_row_offsets.len() * 4
            + self.action_exception_term.len() * 2
            + self.action_exception_cell.len() * 4
            + self.cell_offsets.len() * 4
            + self.cell_actions.len() * 4
            + self.goto_default.len() * 4
            + self.goto_row_offsets.len() * 4
            + self.goto_exception_nt.len() * 2
            + self.goto_exception_state.len() * 4
    }

    #[must_use]
    pub fn action_cell_id(&self, state: StateId, terminal: TerminalId) -> u32 {
        if state >= self.state_count || terminal >= self.terminal_count {
            return 0;
        }
        let state_index = state as usize;
        let start = self.action_row_offsets[state_index] as usize;
        let end = self.action_row_offsets[state_index + 1] as usize;
        let terms = &self.action_exception_term[start..end];
        if let Ok(offset) = terms.binary_search(&terminal) {
            return self.action_exception_cell[start + offset];
        }
        self.action_default[state_index]
    }

    #[must_use]
    pub fn cell_actions(&self, cell_id: u32) -> &[i32] {
        let index = cell_id as usize;
        if index + 1 >= self.cell_offsets.len() {
            return &[];
        }
        let start = self.cell_offsets[index] as usize;
        let end = self.cell_offsets[index + 1] as usize;
        &self.cell_actions[start..end]
    }

    #[must_use]
    pub fn goto_state(&self, state: StateId, nonterminal: NonterminalId) -> u32 {
        if state >= self.state_count || nonterminal >= self.nonterminal_count {
            return NO_GOTO;
        }
        let state_index = state as usize;
        let start = self.goto_row_offsets[state_index] as usize;
        let end = self.goto_row_offsets[state_index + 1] as usize;
        let nts = &self.goto_exception_nt[start..end];
        if let Ok(offset) = nts.binary_search(&nonterminal) {
            return self.goto_exception_state[start + offset];
        }
        self.goto_default[state_index]
    }

    /// Reconstruct the dense runtime table from compact serialized data.
    #[must_use]
    pub fn to_dense(&self, grammar: &Grammar) -> ParseTable {
        let terminal_count = self.terminal_count as usize;
        let nonterminal_count = self.nonterminal_count as usize;
        let cell_count = self.state_count as usize * terminal_count;
        let mut action_codes = vec![0i32; cell_count];
        let mut conflict_cells: Vec<u32> = Vec::new();
        let mut conflict_offsets: Vec<u32> = vec![0];
        let mut conflict_actions: Vec<super::lr::Action> = Vec::new();
        for state in 0..self.state_count {
            for terminal in 0..self.terminal_count {
                let cell_id = self.action_cell_id(state, terminal);
                let codes = self.cell_actions(cell_id);
                let actions_for_cell: Vec<super::lr::Action> = codes
                    .iter()
                    .filter_map(|code| super::lr::Action::decode(*code))
                    .collect();
                let cell_index = state as usize * terminal_count + terminal as usize;
                match actions_for_cell.len() {
                    0 => {}
                    1 => action_codes[cell_index] = actions_for_cell[0].encode(),
                    _ => {
                        action_codes[cell_index] = CONFLICT_ACTION_CODE;
                        conflict_cells.push(cell_index as u32);
                        conflict_actions.extend(actions_for_cell);
                        conflict_offsets.push(conflict_actions.len() as u32);
                    }
                }
            }
        }
        let mut gotos = vec![NO_GOTO; self.state_count as usize * nonterminal_count];
        for state in 0..self.state_count {
            for nonterminal in 0..self.nonterminal_count {
                gotos[state as usize * nonterminal_count + nonterminal as usize] =
                    self.goto_state(state, nonterminal);
            }
        }
        let production_rhs_len: Vec<u32> = grammar
            .productions
            .iter()
            .map(|production| production.rhs.len() as u32)
            .collect();
        let production_lhs: Vec<NonterminalId> = grammar
            .productions
            .iter()
            .map(|production| production.lhs)
            .collect();
        let mut contextual_offsets = Vec::with_capacity(grammar.terminal_fallbacks.len() + 1);
        let mut contextual_terminals = Vec::new();
        contextual_offsets.push(0);
        for fallbacks in &grammar.terminal_fallbacks {
            contextual_terminals.extend(fallbacks.iter().copied());
            contextual_offsets.push(contextual_terminals.len() as u32);
        }
        if contextual_terminals.is_empty() {
            contextual_offsets.clear();
        }
        ParseTable {
            grammar_name: self.grammar_name.clone(),
            grammar_version: self.grammar_version,
            grammar_digest: self.grammar_digest,
            algorithm: self.algorithm,
            terminal_count: self.terminal_count,
            nonterminal_count: self.nonterminal_count,
            state_count: self.state_count,
            production_count: self.production_count,
            production_rhs_len,
            production_lhs,
            action_codes,
            contextual_primary_mask: ParseTable::contextual_primary_mask(
                self.terminal_count,
                &grammar.terminal_fallbacks,
            ),
            contextual_offsets,
            contextual_terminals,
            conflict_cells,
            conflict_offsets,
            conflict_actions,
            gotos,
            conflicts: Vec::new(),
            table_digest: self.table_digest,
        }
    }
}

/// Const-compatible generated table data embedded in generated Rust modules.
#[derive(Clone, Copy, Debug)]
pub struct GeneratedTableData<'a> {
    pub algorithm: &'a str,
    pub grammar_name: &'a str,
    pub grammar_version: u32,
    pub grammar_digest: u64,
    pub table_digest: u64,
    pub terminal_count: u16,
    pub nonterminal_count: u16,
    pub state_count: StateId,
    pub production_count: u32,
    pub production_rhs_len: &'a [u32],
    pub production_lhs: &'a [NonterminalId],
    pub action_default: &'a [u32],
    pub action_row_offsets: &'a [u32],
    pub action_exception_term: &'a [TerminalId],
    pub action_exception_cell: &'a [u32],
    pub cell_offsets: &'a [u32],
    pub cell_actions: &'a [i32],
    pub goto_default: &'a [StateId],
    pub goto_row_offsets: &'a [u32],
    pub goto_exception_nt: &'a [NonterminalId],
    pub goto_exception_state: &'a [StateId],
}

impl<'a> From<&'a CompactTable> for GeneratedTableData<'a> {
    fn from(compact: &'a CompactTable) -> Self {
        Self {
            algorithm: compact.algorithm.name(),
            grammar_name: &compact.grammar_name,
            grammar_version: compact.grammar_version,
            grammar_digest: compact.grammar_digest,
            table_digest: compact.table_digest,
            terminal_count: compact.terminal_count,
            nonterminal_count: compact.nonterminal_count,
            state_count: compact.state_count,
            production_count: compact.production_count,
            production_rhs_len: &compact.production_rhs_len,
            production_lhs: &compact.production_lhs,
            action_default: &compact.action_default,
            action_row_offsets: &compact.action_row_offsets,
            action_exception_term: &compact.action_exception_term,
            action_exception_cell: &compact.action_exception_cell,
            cell_offsets: &compact.cell_offsets,
            cell_actions: &compact.cell_actions,
            goto_default: &compact.goto_default,
            goto_row_offsets: &compact.goto_row_offsets,
            goto_exception_nt: &compact.goto_exception_nt,
            goto_exception_state: &compact.goto_exception_state,
        }
    }
}

impl<'a> GeneratedTableData<'a> {
    #[must_use]
    pub fn to_compact(&self) -> CompactTable {
        let algorithm = match self.algorithm {
            "canonical_lr1" => TableAlgorithm::CanonicalLr1,
            _ => TableAlgorithm::Lalr1,
        };
        let mut compact = CompactTable {
            algorithm,
            grammar_name: self.grammar_name.to_owned(),
            grammar_version: self.grammar_version,
            grammar_digest: self.grammar_digest,
            table_digest: self.table_digest,
            terminal_count: self.terminal_count,
            nonterminal_count: self.nonterminal_count,
            state_count: self.state_count,
            production_count: self.production_count,
            production_rhs_len: self.production_rhs_len.to_vec(),
            production_lhs: self.production_lhs.to_vec(),
            action_default: self.action_default.to_vec(),
            action_row_offsets: self.action_row_offsets.to_vec(),
            action_exception_term: self.action_exception_term.to_vec(),
            action_exception_cell: self.action_exception_cell.to_vec(),
            cell_offsets: self.cell_offsets.to_vec(),
            cell_actions: self.cell_actions.to_vec(),
            goto_default: self.goto_default.to_vec(),
            goto_row_offsets: self.goto_row_offsets.to_vec(),
            goto_exception_nt: self.goto_exception_nt.to_vec(),
            goto_exception_state: self.goto_exception_state.to_vec(),
            dense_bytes: 0,
            compact_bytes: 0,
        };
        compact.compact_bytes = compact.serialized_bytes();
        compact
    }
}

mod emit;
pub use emit::{
    GeneratedModuleInput, emit_generated_module, emit_generated_module_with_grammars,
    emit_generated_module_with_packages, emit_table_module, emit_table_module_with_grammar,
    emit_table_module_with_package,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::grammar::lr::{TableAlgorithm, build_table};
    use crate::engine::grammar::parse_grammar;

    #[test]
    fn compact_table_round_trip_preserves_actions_and_gotos() {
        let grammar = parse_grammar(
            "grammar calc version 1 start expr\ntoken NUMBER\ntoken PLUS\nprecedence left PLUS\nrule expr : expr PLUS expr | NUMBER ;\n",
        )
        .expect("valid");
        let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
        let compact = CompactTable::from_dense(&table);
        let compact2 = CompactTable::from_dense(&compact.to_dense(&grammar));
        assert_eq!(compact.action_default, compact2.action_default);
        assert_eq!(
            compact.action_exception_term,
            compact2.action_exception_term
        );
        assert_eq!(
            compact.action_exception_cell,
            compact2.action_exception_cell
        );
        assert_eq!(compact.goto_default, compact2.goto_default);
        assert_eq!(compact.goto_exception_nt, compact2.goto_exception_nt);
        assert_eq!(compact.goto_exception_state, compact2.goto_exception_state);
        assert!(compact.compact_bytes > 0);
        assert!(compact.dense_bytes > 0);
    }

    #[test]
    fn generated_table_data_round_trips() {
        let grammar = parse_grammar(
            "grammar calc version 1 start expr\ntoken NUMBER\ntoken PLUS\nprecedence left PLUS\nrule expr : expr PLUS expr | NUMBER ;\n",
        )
        .expect("valid");
        let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
        let compact = CompactTable::from_dense(&table);
        let data = GeneratedTableData::from(&compact);
        let back = data.to_compact();
        assert_eq!(back.action_default, compact.action_default);
        assert_eq!(back.cell_actions, compact.cell_actions);
        assert_eq!(back.table_digest, table.table_digest);
    }
}
