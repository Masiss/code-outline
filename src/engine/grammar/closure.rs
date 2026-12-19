//! Experimental compiled single-symbol reduction closure for deterministic LR.
//!
//! This module is a qualification prototype, not a frozen table/runtime
//! representation. It precomputes chains of unit (`rhs_len == 1`) reductions
//! for reachable adjacent state pairs `(parent, top)` and lookahead terminals:
//!
//! - stack effect: length stays constant, only top state and pair change;
//! - recipe: ordered production ids for logical accounting and future semantic
//!   replay;
//! - logical accounting: reduction count and optional compact used-production
//!   mask (production counts up to 128);
//! - semantic recipes: the ordered productions are retained so a semantic
//!   builder can replay wrapper nodes/fields without repeating action/goto
//!   lookups.
//!
//! Any error, conflict, non-unit reduction, unsupported table shape, custom
//! limit that may cut a chain, or stack-limit condition falls back to the
//! reference `parse_lr` implementation, preserving observable behavior.

use super::lr::{Action, ActionCellView, ParseTable};
use super::runtime::{LrLimits, LrOutcome, LrStatus, RuntimeToken, parse_lr};
use std::collections::{BTreeMap, BTreeSet};

/// Sentinel pair id for a stack frame without a parent transition.
pub const NO_PAIR: u16 = u16::MAX;
/// Sentinel final state for an absent closure entry.
pub const NO_ENTRY: u32 = u32::MAX;
const STACK_CAP: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ClosureEntry {
    pub final_state: u32,
    pub final_pair: u16,
    pub recipe_start: u32,
    pub recipe_len: u16,
    pub used_mask: [u64; 2],
}

impl ClosureEntry {
    #[must_use]
    pub const fn is_valid(self) -> bool {
        self.final_state != NO_ENTRY
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClosureTable {
    pub shift_pairs: Vec<u16>,
    pub goto_pairs: Vec<u16>,
    pub lookup: Vec<u32>,
    pub entries: Vec<ClosureEntry>,
    pub recipes: Vec<u32>,
    pub pair_count: usize,
    pub valid_entries: usize,
    pub max_chain: usize,
    pub state_count: u32,
    pub terminal_count: u16,
    pub nonterminal_count: u16,
    pub production_count: usize,
    enabled: bool,
    use_mask: bool,
}

impl ClosureTable {
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    #[must_use]
    pub fn pair_id(&self, shift_or_goto_index: usize) -> u16 {
        self.shift_pairs
            .get(shift_or_goto_index)
            .copied()
            .or_else(|| self.goto_pairs.get(shift_or_goto_index).copied())
            .unwrap_or(NO_PAIR)
    }

    #[must_use]
    #[inline(always)]
    pub fn entry(&self, pair_id: u16, terminal: u16) -> Option<ClosureEntry> {
        if !self.enabled || pair_id == NO_PAIR || terminal >= self.terminal_count {
            return None;
        }
        let lookup_index = pair_id as usize * self.terminal_count as usize + terminal as usize;
        let entry_index = *self.lookup.get(lookup_index)?;
        if entry_index == NO_ENTRY {
            return None;
        }
        self.entries.get(entry_index as usize).copied()
    }

    #[must_use]
    pub fn recipe(&self, entry: ClosureEntry) -> &[u32] {
        let start = entry.recipe_start as usize;
        let end = start + entry.recipe_len as usize;
        self.recipes.get(start..end).unwrap_or(&[])
    }
}

#[must_use]
pub fn build_closure(table: &ParseTable) -> ClosureTable {
    let state_count = table.state_count;
    let terminal_count = table.terminal_count;
    let nonterminal_count = table.nonterminal_count;
    let production_count = table.production_rhs_len.len();
    let mut disabled = ClosureTable {
        shift_pairs: Vec::new(),
        goto_pairs: Vec::new(),
        lookup: Vec::new(),
        entries: Vec::new(),
        recipes: Vec::new(),
        pair_count: 0,
        valid_entries: 0,
        max_chain: 0,
        state_count,
        terminal_count,
        nonterminal_count,
        production_count,
        enabled: false,
        use_mask: production_count <= 128,
    };
    let mut pair_set: BTreeSet<(u32, u32)> = BTreeSet::new();
    for state in 0..state_count {
        for terminal in 0..terminal_count {
            if let ActionCellView::Single(Action::Shift(target)) =
                table.action_cell(state, terminal)
            {
                pair_set.insert((state, target));
            }
        }
        for nt in 0..nonterminal_count {
            if let Some(target) = table.goto(state, nt) {
                pair_set.insert((state, target));
            }
        }
    }
    if pair_set.len() >= NO_PAIR as usize {
        return disabled;
    }
    let pairs: Vec<(u32, u32)> = pair_set.into_iter().collect();
    let mut pair_ids: BTreeMap<(u32, u32), u16> = BTreeMap::new();
    for (index, pair) in pairs.iter().copied().enumerate() {
        pair_ids.insert(pair, index as u16);
    }
    let mut shift_pairs = vec![NO_PAIR; state_count as usize * terminal_count as usize];
    let mut goto_pairs = vec![NO_PAIR; state_count as usize * nonterminal_count as usize];
    for state in 0..state_count {
        for terminal in 0..terminal_count {
            if let ActionCellView::Single(Action::Shift(target)) =
                table.action_cell(state, terminal)
                && let Some(pair_id) = pair_ids.get(&(state, target))
            {
                shift_pairs[state as usize * terminal_count as usize + terminal as usize] =
                    *pair_id;
            }
        }
        for nt in 0..nonterminal_count {
            if let Some(target) = table.goto(state, nt)
                && let Some(pair_id) = pair_ids.get(&(state, target))
            {
                goto_pairs[state as usize * nonterminal_count as usize + nt as usize] = *pair_id;
            }
        }
    }
    let mut lookup = vec![NO_ENTRY; pairs.len() * terminal_count as usize];
    let mut entries: Vec<ClosureEntry> = Vec::new();
    let mut recipes: Vec<u32> = Vec::new();
    let mut valid_entries = 0usize;
    let mut max_chain = 0usize;
    let max_chain_cap = state_count as usize + 1;
    let use_mask = production_count <= 128;
    for (pair_index, (parent, top)) in pairs.iter().copied().enumerate() {
        for terminal in 0..terminal_count {
            let mut state = top;
            let mut chain: Vec<u32> = Vec::new();
            let mut valid = true;
            loop {
                if chain.len() > max_chain_cap || chain.len() >= u16::MAX as usize {
                    valid = false;
                    break;
                }
                match table.action_cell(state, terminal) {
                    ActionCellView::Single(Action::Reduce(production))
                        if table.production_rhs_len.get(production as usize).copied()
                            == Some(1) =>
                    {
                        let Some(lhs) = table.production_lhs.get(production as usize).copied()
                        else {
                            valid = false;
                            break;
                        };
                        let Some(next) = table.goto(parent, lhs) else {
                            valid = false;
                            break;
                        };
                        chain.push(production);
                        state = next;
                    }
                    _ => break,
                }
            }
            if !valid || chain.is_empty() || chain.len() > u16::MAX as usize {
                continue;
            }
            let Some(final_pair) = pair_ids.get(&(parent, state)).copied() else {
                continue;
            };
            let start = recipes.len();
            let mut used_mask = [0u64; 2];
            if use_mask {
                for production in &chain {
                    let index = *production as usize;
                    used_mask[index / 64] |= 1u64 << (index % 64);
                }
            }
            recipes.extend_from_slice(&chain);
            let recipe_len = chain.len() as u16;
            lookup[pair_index * terminal_count as usize + terminal as usize] = entries.len() as u32;
            entries.push(ClosureEntry {
                final_state: state,
                final_pair,
                recipe_start: start as u32,
                recipe_len,
                used_mask,
            });
            valid_entries += 1;
            max_chain = max_chain.max(chain.len());
        }
    }
    disabled.shift_pairs = shift_pairs;
    disabled.goto_pairs = goto_pairs;
    disabled.lookup = lookup;
    disabled.entries = entries;
    disabled.recipes = recipes;
    disabled.pair_count = pairs.len();
    disabled.valid_entries = valid_entries;
    disabled.max_chain = max_chain;
    disabled.enabled = true;
    disabled
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ClosureStats {
    pub lookups: u64,
    pub applied: u64,
    pub closed_reductions: u64,
    pub scalar_actions: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClosureParseResult {
    pub outcome: LrOutcome,
    pub stats: ClosureStats,
}

#[must_use]
pub fn parse_with_closure(
    table: &ParseTable,
    closure: &ClosureTable,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
) -> LrOutcome {
    parse_with_closure_impl::<false>(table, closure, tokens, eof_pos, limits).0
}

#[must_use]
pub fn parse_with_closure_tracked(
    table: &ParseTable,
    closure: &ClosureTable,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
) -> ClosureParseResult {
    let (outcome, stats) = parse_with_closure_impl::<true>(table, closure, tokens, eof_pos, limits);
    ClosureParseResult { outcome, stats }
}

#[derive(Clone, Copy, Default)]
struct Frame {
    state: u32,
    pair: u16,
}

fn parse_with_closure_impl<const TRACK: bool>(
    table: &ParseTable,
    closure: &ClosureTable,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
) -> (LrOutcome, ClosureStats) {
    let mut stats = ClosureStats::default();
    if !closure.enabled
        || closure.state_count != table.state_count
        || closure.terminal_count != table.terminal_count
        || closure.nonterminal_count != table.nonterminal_count
        || closure.production_count != table.production_rhs_len.len()
    {
        return (parse_lr(table, tokens, eof_pos, limits), stats);
    }
    let terminal_count = table.terminal_count;
    let action_terminal_count = terminal_count;
    let eof_terminal = terminal_count - 1;
    let mut frames = [Frame::default(); STACK_CAP];
    frames[0] = Frame {
        state: 0,
        pair: NO_PAIR,
    };
    let mut len = 1usize;
    let mut index = 0usize;
    let mut steps = 0u64;
    let mut shifts = 0u64;
    let mut reductions = 0u64;
    let mut peak = 1u32;
    const USED_STACK_WORDS: usize = 16;
    let production_count = table.production_rhs_len.len();
    let used_word_count = production_count.div_ceil(64);
    if used_word_count > USED_STACK_WORDS {
        return (parse_lr(table, tokens, eof_pos, limits), stats);
    }
    let mut used_words = [0u64; USED_STACK_WORDS];
    let use_mask = closure.use_mask;
    let max_stack = limits.max_stack_entries as usize;
    let mut terminal = if index < tokens.len() {
        let value = tokens[index].terminal;
        if value >= terminal_count {
            return (parse_lr(table, tokens, eof_pos, limits), stats);
        }
        value
    } else {
        eof_terminal
    };
    loop {
        if steps >= limits.max_steps {
            return (parse_lr(table, tokens, eof_pos, limits), stats);
        }
        let top = frames[len - 1];
        let cell_index = top.state as usize * action_terminal_count as usize + terminal as usize;
        let code = table.action_codes.get(cell_index).copied().unwrap_or(0);
        if code == 0 || code == super::lr::CONFLICT_ACTION_CODE {
            return (parse_lr(table, tokens, eof_pos, limits), stats);
        }
        if let Action::Reduce(production) = Action::decode(code).unwrap_or(Action::Accept) {
            let rhs_len = table.production_rhs_len[production as usize] as usize;
            if rhs_len == 1 && len > 1 && top.pair != NO_PAIR {
                if TRACK {
                    stats.lookups += 1;
                }
                if let Some(entry) = closure.entry(top.pair, terminal) {
                    let recipe_len = entry.recipe_len as usize;
                    if steps + recipe_len as u64 > limits.max_steps {
                        return (parse_lr(table, tokens, eof_pos, limits), stats);
                    }
                    if use_mask {
                        used_words[0] |= entry.used_mask[0];
                        used_words[1] |= entry.used_mask[1];
                    } else {
                        for &closed_production in closure.recipe(entry) {
                            mark_used(&mut used_words, closed_production as usize);
                        }
                    }
                    steps += recipe_len as u64;
                    reductions += recipe_len as u64;
                    frames[len - 1] = Frame {
                        state: entry.final_state,
                        pair: entry.final_pair,
                    };
                    if TRACK {
                        stats.applied += 1;
                        stats.closed_reductions += recipe_len as u64;
                    }
                    continue;
                }
            }
            if TRACK {
                stats.scalar_actions += 1;
            }
            if steps + 1 > limits.max_steps {
                return (parse_lr(table, tokens, eof_pos, limits), stats);
            }
            if len <= rhs_len {
                return (parse_lr(table, tokens, eof_pos, limits), stats);
            }
            let Some(lhs) = table.production_lhs.get(production as usize).copied() else {
                return (parse_lr(table, tokens, eof_pos, limits), stats);
            };
            let parent_index = len - rhs_len - 1;
            let parent_state = frames[parent_index].state;
            let Some(next_state) = table.goto(parent_state, lhs) else {
                return (parse_lr(table, tokens, eof_pos, limits), stats);
            };
            let next_pair = closure
                .goto_pairs
                .get(parent_state as usize * closure.nonterminal_count as usize + lhs as usize)
                .copied()
                .unwrap_or(NO_PAIR);
            let new_len = len - rhs_len + 1;
            if new_len > STACK_CAP || new_len > max_stack {
                return (parse_lr(table, tokens, eof_pos, limits), stats);
            }
            frames[new_len - 1] = Frame {
                state: next_state,
                pair: next_pair,
            };
            len = new_len;
            if rhs_len == 0 && len as u32 > peak {
                peak = len as u32;
            }
            steps += 1;
            reductions += 1;
            mark_used(&mut used_words, production as usize);
            continue;
        }
        match Action::decode(code) {
            Some(Action::Shift(target)) => {
                if TRACK {
                    stats.scalar_actions += 1;
                }
                if steps + 1 > limits.max_steps {
                    return (parse_lr(table, tokens, eof_pos, limits), stats);
                }
                if index >= tokens.len() || len >= STACK_CAP || len + 1 > max_stack {
                    return (parse_lr(table, tokens, eof_pos, limits), stats);
                }
                let pair = closure
                    .shift_pairs
                    .get(top.state as usize * closure.terminal_count as usize + terminal as usize)
                    .copied()
                    .unwrap_or(NO_PAIR);
                frames[len] = Frame {
                    state: target,
                    pair,
                };
                len += 1;
                index += 1;
                let new_len = len as u32;
                if new_len > peak {
                    peak = new_len;
                }
                shifts += 1;
                steps += 1;
                terminal = if index < tokens.len() {
                    let value = tokens[index].terminal;
                    if value >= terminal_count {
                        return (parse_lr(table, tokens, eof_pos, limits), stats);
                    }
                    value
                } else {
                    eof_terminal
                };
            }
            Some(Action::Accept) => {
                if index != tokens.len() {
                    return (parse_lr(table, tokens, eof_pos, limits), stats);
                }
                if steps + 1 > limits.max_steps {
                    return (parse_lr(table, tokens, eof_pos, limits), stats);
                }
                steps += 1;
                let mut used_set = BTreeSet::new();
                for (word_index, words) in used_words[..used_word_count].iter().enumerate() {
                    let mut word = *words;
                    while word != 0 {
                        let bit = word.trailing_zeros() as usize;
                        used_set.insert((word_index * 64 + bit) as u32);
                        word &= word - 1;
                    }
                }
                let outcome = LrOutcome {
                    status: LrStatus::Complete,
                    diagnostics: Vec::new(),
                    steps,
                    shifts,
                    reductions,
                    branches_created: 0,
                    max_live_branches: 1,
                    peak_stack_entries: peak,
                    stack_bytes_peak: (peak as usize).saturating_mul(4),
                    accepted_branches: 1,
                    used_productions: used_set,
                    skipped_tokens: 0,
                    skipped_bytes: 0,
                    recovery_attempts: 0,
                };
                return (outcome, stats);
            }
            _ => return (parse_lr(table, tokens, eof_pos, limits), stats),
        }
    }
}

#[inline]
fn mark_used(used_words: &mut [u64], production: usize) {
    if let Some(slot) = used_words.get_mut(production / 64) {
        *slot |= 1u64 << (production % 64);
    }
}
