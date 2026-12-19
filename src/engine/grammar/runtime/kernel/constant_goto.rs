//! Constant-goto discovery for reductions whose target is independent of
//! the runtime parser stack.

use super::MAX_BACKWARD_DEPTH;
use crate::engine::grammar::lr::{CONFLICT_ACTION_CODE, NO_GOTO, ParseTable};
use crate::engine::grammar::{ProductionId, StateId};
use std::collections::{BTreeSet, HashMap};

pub(super) fn build_constant_gotos(table: &ParseTable) -> Vec<StateId> {
    let state_count = table.state_count as usize;
    let terminal_count = table.terminal_count as usize;
    let nonterminal_count = table.nonterminal_count as usize;
    let production_count = table.production_rhs_len.len();
    let mut constant = vec![NO_GOTO; production_count];
    let mut outgoing: Vec<BTreeSet<StateId>> = vec![BTreeSet::new(); state_count];
    let mut incoming: Vec<BTreeSet<StateId>> = vec![BTreeSet::new(); state_count];
    for (state, outgoing_edges) in outgoing.iter_mut().enumerate() {
        for terminal in 0..terminal_count {
            let raw = table.action_codes[state * terminal_count + terminal];
            if raw > 0 && raw != CONFLICT_ACTION_CODE {
                let target = (raw - 1) as StateId;
                if (target as usize) < state_count {
                    outgoing_edges.insert(target);
                    incoming[target as usize].insert(state as StateId);
                }
            }
        }
        for nonterminal in 0..nonterminal_count {
            let target = table.gotos[state * nonterminal_count + nonterminal];
            if target != NO_GOTO && (target as usize) < state_count {
                outgoing_edges.insert(target);
                incoming[target as usize].insert(state as StateId);
            }
        }
    }
    let mut reachable = vec![false; state_count];
    if state_count > 0 {
        let mut stack = vec![0usize];
        reachable[0] = true;
        while let Some(state) = stack.pop() {
            for &next in &outgoing[state] {
                let next = next as usize;
                if !reachable[next] {
                    reachable[next] = true;
                    stack.push(next);
                }
            }
        }
    }
    let mut reduce_tops: Vec<BTreeSet<StateId>> = vec![BTreeSet::new(); production_count];
    for state in 0..state_count {
        for terminal in 0..terminal_count {
            let raw = table.action_codes[state * terminal_count + terminal];
            if raw < 0 && raw != i32::MIN {
                let production = (-raw - 1) as ProductionId;
                if (production as usize) < production_count {
                    reduce_tops[production as usize].insert(state as StateId);
                }
            }
        }
    }
    let mut ancestor_cache: HashMap<(StateId, usize), Vec<StateId>> = HashMap::new();
    for production in 0..production_count {
        let rhs_len = table.production_rhs_len[production] as usize;
        if rhs_len > MAX_BACKWARD_DEPTH {
            continue;
        }
        let lhs = table.production_lhs[production] as usize;
        if lhs >= nonterminal_count {
            continue;
        }
        let mut unique = true;
        let mut target: Option<StateId> = None;
        let mut saw_parent = false;
        for &top in &reduce_tops[production] {
            if !reachable[top as usize] {
                continue;
            }
            let parents = if rhs_len == 0 {
                vec![top]
            } else {
                ancestors_for(top, rhs_len, &incoming, &reachable, &mut ancestor_cache)
            };
            if parents.is_empty() {
                unique = false;
                break;
            }
            for parent in parents {
                let Some(next) = table.goto(parent, table.production_lhs[production]) else {
                    unique = false;
                    break;
                };
                if next == NO_GOTO {
                    unique = false;
                    break;
                }
                saw_parent = true;
                if let Some(existing) = target {
                    if existing != next {
                        unique = false;
                        break;
                    }
                } else {
                    target = Some(next);
                }
            }
            if !unique {
                break;
            }
        }
        if unique
            && saw_parent
            && let Some(target) = target
        {
            constant[production] = target;
        }
    }
    constant
}

fn ancestors_for(
    top: StateId,
    depth: usize,
    incoming: &[BTreeSet<StateId>],
    reachable: &[bool],
    cache: &mut HashMap<(StateId, usize), Vec<StateId>>,
) -> Vec<StateId> {
    if let Some(cached) = cache.get(&(top, depth)) {
        return cached.clone();
    }
    let mut frontier: BTreeSet<StateId> = BTreeSet::new();
    frontier.insert(top);
    for _ in 0..depth {
        let mut next: BTreeSet<StateId> = BTreeSet::new();
        for state in frontier {
            for &parent in &incoming[state as usize] {
                if reachable[parent as usize] {
                    next.insert(parent);
                }
            }
        }
        if next.is_empty() {
            cache.insert((top, depth), Vec::new());
            return Vec::new();
        }
        frontier = next;
    }
    let result: Vec<StateId> = frontier.into_iter().collect();
    cache.insert((top, depth), result.clone());
    result
}
