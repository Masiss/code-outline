//! Canonical LR(1) and LALR(1) table construction with precedence resolution
//! and declared bounded-GLR conflict cells.

use super::{
    Grammar, GrammarDiagnostic, NonterminalId, Precedence, ProductionId, StateId, SymbolId,
    TerminalId, provenance_digest,
};
use std::collections::{BTreeMap, BTreeSet};

pub const NO_GOTO: StateId = u32::MAX;
/// Dense action-code sentinel for a conflict cell that must consult the
/// multi-action `ActionCell::Conflict` list.
pub const CONFLICT_ACTION_CODE: i32 = i32::MAX;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TableAlgorithm {
    CanonicalLr1,
    Lalr1,
}

impl TableAlgorithm {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::CanonicalLr1 => "canonical_lr1",
            Self::Lalr1 => "lalr1",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum Action {
    Shift(StateId),
    Reduce(ProductionId),
    Accept,
}

impl Action {
    #[must_use]
    pub fn encode(self) -> i32 {
        match self {
            Self::Shift(state) => i32::try_from(state + 1).unwrap_or(i32::MAX),
            Self::Reduce(production) => {
                let production = i32::try_from(production).unwrap_or(i32::MAX - 1);
                -production - 1
            }
            Self::Accept => i32::MIN,
        }
    }

    #[must_use]
    pub fn decode(code: i32) -> Option<Self> {
        if code == 0 {
            None
        } else if code == i32::MIN {
            Some(Self::Accept)
        } else if code > 0 {
            Some(Self::Shift((code - 1) as StateId))
        } else {
            Some(Self::Reduce((-code - 1) as ProductionId))
        }
    }
}

pub(super) fn action_sort_key(action: Action) -> (u8, u32) {
    match action {
        Action::Shift(state) => (0, state),
        Action::Reduce(production) => (1, production),
        Action::Accept => (2, 0),
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ActionCell {
    Error,
    Single(Action),
    Conflict(Vec<Action>),
}

impl ActionCell {
    #[must_use]
    pub fn actions(&self) -> Vec<Action> {
        match self {
            Self::Error => Vec::new(),
            Self::Single(action) => vec![*action],
            Self::Conflict(actions) => actions.clone(),
        }
    }

    #[must_use]
    pub fn is_error(&self) -> bool {
        matches!(self, Self::Error)
    }
}

/// Borrowed view over a canonical packed action cell. `ActionCell` remains
/// the builder/qualification helper used during table construction; runtime
/// storage keeps packed codes plus sparse conflict actions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActionCellView<'a> {
    Error,
    Single(Action),
    Conflict(&'a [Action]),
}

impl ActionCellView<'_> {
    #[must_use]
    pub fn is_error(self) -> bool {
        matches!(self, Self::Error)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConflictKind {
    ShiftReduce,
    ReduceReduce,
    Accept,
}

impl ConflictKind {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ShiftReduce => "shift_reduce",
            Self::ReduceReduce => "reduce_reduce",
            Self::Accept => "accept",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConflictResolution {
    Precedence,
    Glr,
    Unresolved,
}

impl ConflictResolution {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Precedence => "precedence",
            Self::Glr => "glr",
            Self::Unresolved => "unresolved",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConflictReport {
    pub state: StateId,
    pub terminal: TerminalId,
    pub kind: ConflictKind,
    pub resolution: ConflictResolution,
    pub actions: Vec<Action>,
    pub productions: Vec<ProductionId>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParseTable {
    pub grammar_name: String,
    pub grammar_version: u32,
    pub grammar_digest: u64,
    pub algorithm: TableAlgorithm,
    pub terminal_count: u16,
    pub nonterminal_count: u16,
    pub state_count: StateId,
    pub production_count: u32,
    pub production_rhs_len: Vec<u32>,
    pub production_lhs: Vec<NonterminalId>,
    /// Canonical packed dense action cells: 0 error, positive shift
    /// (`state + 1`), negative reduce (`-production - 1`), `i32::MIN` accept,
    /// or `CONFLICT_ACTION_CODE` to consult the sparse conflict side table.
    pub action_codes: Vec<i32>,
    /// Flattened contextual terminal fallbacks: offsets of length
    /// `terminal_count + 1`, empty when the grammar has none.
    pub contextual_offsets: Vec<u32>,
    pub contextual_terminals: Vec<TerminalId>,
    /// One bit per primary terminal indicating whether it has contextual
    /// fallbacks; derived from `contextual_terminals` and kept in dense tables
    /// so the common non-contextual lookup avoids the offset indirection.
    pub contextual_primary_mask: Vec<u64>,
    /// Sorted dense cell indices whose action is `Conflict`.
    pub conflict_cells: Vec<u32>,
    /// Offsets into `conflict_actions`, length = conflict_cells.len() + 1.
    pub conflict_offsets: Vec<u32>,
    /// Sorted action lists for conflict cells, in `conflict_cells` order.
    pub conflict_actions: Vec<Action>,
    pub gotos: Vec<StateId>,
    pub conflicts: Vec<ConflictReport>,
    pub table_digest: u64,
}

impl ParseTable {
    #[must_use]
    #[inline]
    pub fn action_code_at_index(&self, index: usize) -> i32 {
        self.action_codes.get(index).copied().unwrap_or(0)
    }

    #[must_use]
    #[inline]
    pub fn contextual_alternatives(&self, terminal: TerminalId) -> &[TerminalId] {
        if self.contextual_offsets.is_empty() {
            return &[];
        }
        let index = terminal as usize;
        let (Some(&start), Some(&end)) = (
            self.contextual_offsets.get(index),
            self.contextual_offsets.get(index + 1),
        ) else {
            return &[];
        };
        self.contextual_terminals
            .get(start as usize..end as usize)
            .unwrap_or(&[])
    }

    #[must_use]
    pub fn has_contextual_terminals(&self) -> bool {
        !self.contextual_terminals.is_empty()
    }

    /// Resolve a lexer-emitted primary terminal against the current parser
    /// state. Primary wins whenever it has an action; otherwise the first
    /// ordered contextual fallback with an action is selected.
    #[must_use]
    #[inline]
    pub fn contextual_terminal(&self, state: StateId, primary: TerminalId) -> TerminalId {
        let Some(&word) = self.contextual_primary_mask.get(primary as usize / 64) else {
            return primary;
        };
        if word & (1u64 << (primary as usize % 64)) == 0 {
            return primary;
        }
        self.contextual_fallback(state, primary)
    }

    #[cold]
    #[inline(never)]
    fn contextual_fallback(&self, state: StateId, primary: TerminalId) -> TerminalId {
        let fallbacks = self.contextual_alternatives(primary);
        if fallbacks.is_empty() || self.action_code(state, primary) != 0 {
            return primary;
        }
        for &fallback in fallbacks {
            if self.action_code(state, fallback) != 0 {
                return fallback;
            }
        }
        primary
    }

    /// Derive the contextual primary-terminal bitmask from grammar fallbacks.
    #[must_use]
    pub(crate) fn contextual_primary_mask(
        terminal_count: u16,
        fallbacks: &[Vec<TerminalId>],
    ) -> Vec<u64> {
        let mut mask = vec![0u64; (usize::from(terminal_count)).div_ceil(64)];
        for (primary, alternatives) in fallbacks.iter().enumerate() {
            if !alternatives.is_empty() && primary < usize::from(terminal_count) {
                mask[primary / 64] |= 1u64 << (primary % 64);
            }
        }
        mask
    }

    #[must_use]
    #[inline]
    pub fn action_code(&self, state: StateId, terminal: TerminalId) -> i32 {
        if state >= self.state_count || terminal >= self.terminal_count {
            return 0;
        }
        self.action_codes[state as usize * self.terminal_count as usize + terminal as usize]
    }

    #[must_use]
    pub fn conflict_actions_for_cell(&self, cell_index: usize) -> &[Action] {
        let Ok(position) = self.conflict_cells.binary_search(&(cell_index as u32)) else {
            return &[];
        };
        let start = self.conflict_offsets[position] as usize;
        let end = self.conflict_offsets[position + 1] as usize;
        &self.conflict_actions[start..end]
    }

    #[must_use]
    pub fn action_cell_at_index(&self, index: usize) -> ActionCellView<'_> {
        let code = self.action_code_at_index(index);
        if code == 0 {
            ActionCellView::Error
        } else if code == CONFLICT_ACTION_CODE {
            ActionCellView::Conflict(self.conflict_actions_for_cell(index))
        } else {
            match Action::decode(code) {
                Some(action) => ActionCellView::Single(action),
                None => ActionCellView::Error,
            }
        }
    }

    #[must_use]
    pub fn action_cell(&self, state: StateId, terminal: TerminalId) -> ActionCellView<'_> {
        if state >= self.state_count || terminal >= self.terminal_count {
            return ActionCellView::Error;
        }
        self.action_cell_at_index(state as usize * self.terminal_count as usize + terminal as usize)
    }

    #[must_use]
    #[inline]
    pub fn goto(&self, state: StateId, nonterminal: NonterminalId) -> Option<StateId> {
        if state >= self.state_count || nonterminal >= self.nonterminal_count {
            return None;
        }
        let value =
            self.gotos[state as usize * self.nonterminal_count as usize + nonterminal as usize];
        (value != NO_GOTO).then_some(value)
    }

    /// Dense uncompressed table footprint estimate in bytes (state x terminal
    /// action codes and state x nonterminal goto entries plus production data).
    #[must_use]
    pub fn dense_bytes(&self) -> usize {
        let actions =
            self.state_count as usize * self.terminal_count as usize * std::mem::size_of::<i32>();
        let gotos = self.state_count as usize
            * self.nonterminal_count as usize
            * std::mem::size_of::<u32>();
        let productions = self.production_rhs_len.len() * (4 + 2);
        actions + gotos + productions
    }

    pub fn refresh_digest(&mut self) {
        self.table_digest = provenance_digest(self.digest_input().as_bytes());
    }

    fn digest_input(&self) -> String {
        let mut input = String::new();
        input.push_str(&format!(
            "grammar={}@{} digest={} algorithm={} states={} terms={} nts={} productions={}\n",
            self.grammar_name,
            self.grammar_version,
            self.grammar_digest,
            self.algorithm.name(),
            self.state_count,
            self.terminal_count,
            self.nonterminal_count,
            self.production_count
        ));
        for (index, &code) in self.action_codes.iter().enumerate() {
            if code == 0 {
                continue;
            }
            input.push_str(&format!("A {index}"));
            if code == CONFLICT_ACTION_CODE {
                for action in self.conflict_actions_for_cell(index) {
                    input.push_str(&format!(" {}", action.encode()));
                }
            } else {
                input.push_str(&format!(" {code}"));
            }
            input.push('\n');
        }
        for (index, state) in self.gotos.iter().enumerate() {
            if *state != NO_GOTO {
                input.push_str(&format!("G {index} {state}\n"));
            }
        }
        for terminal in 0..self.terminal_count {
            let fallbacks = self.contextual_alternatives(terminal);
            if !fallbacks.is_empty() {
                input.push_str(&format!("T {terminal}"));
                for fallback in fallbacks {
                    input.push_str(&format!(" {fallback}"));
                }
                input.push('\n');
            }
        }
        for conflict in &self.conflicts {
            input.push_str(&format!(
                "C {} {} {} {} {:?}\n",
                conflict.state,
                conflict.terminal,
                conflict.kind.name(),
                conflict.resolution.name(),
                conflict.actions
            ));
        }
        input
    }
}

mod build;
pub use build::{build_table, conflict_counts};
