//! Action selection for the CoreTree semantic executor.

use super::CoreTreeConstructionProfile;
use super::coretree_binding::GrammarSchemaBinding;
use super::coretree_types::Branch;
use crate::engine::budget::ParseBudget;
use crate::engine::grammar::lr::{Action, CONFLICT_ACTION_CODE, ParseTable};
use crate::engine::grammar::runtime::compact_fused::{
    FusedSemanticDispatch, FusedSemanticTables, PendingSemanticCell,
};

/// Take a queued, pending, or compact semantic operation. `None` means the
/// caller must consult the reference action table at this exact logical state.
#[inline]
pub(super) fn take_fused_action(
    pending: &mut Option<PendingSemanticCell>,
    branch: &mut Branch,
    table: &ParseTable,
    state: u32,
    lookahead: u16,
    fused: Option<&FusedSemanticTables>,
    mut profile: Option<&mut CoreTreeConstructionProfile>,
) -> Result<Option<(Action, Option<u32>)>, &'static str> {
    if let Some(action) = branch.queued_action.take() {
        return Ok(Some((action, None)));
    }
    if let Some(mut cursor) = pending.take() {
        let Some(fused) = fused else {
            return Err("empty_fused_program");
        };
        let operation = fused
            .next_pending_operation(&mut cursor)
            .ok_or("empty_fused_program")?;
        if cursor.has_pending() {
            *pending = Some(cursor);
        }
        return Ok(Some((operation.action, operation.constant_goto)));
    }
    let Some(fused) = fused.filter(|_| !branch.disable_fused) else {
        return Ok(None);
    };
    if let Some(profile) = profile.as_mut() {
        profile.physical_dispatches = profile.physical_dispatches.saturating_add(1);
    }
    let Some(dispatch) = fused.semantic_dispatch(table, state, lookahead) else {
        return Ok(None);
    };
    match dispatch {
        FusedSemanticDispatch::Single(operation) => {
            Ok(Some((operation.action, operation.constant_goto)))
        }
        FusedSemanticDispatch::Batch {
            first,
            pending: pending_cell,
        } => {
            if let Some(profile) = profile.as_mut() {
                profile.fused_batches = profile.fused_batches.saturating_add(1);
                profile.fused_actions = profile
                    .fused_actions
                    .saturating_add(pending_cell.total() as u64);
            }
            if pending_cell.has_pending() {
                *pending = Some(pending_cell);
            }
            Ok(Some((first.action, first.constant_goto)))
        }
    }
}

/// Resolve the optional synthetic insertion action on an error cell.
pub(super) fn recovery_insertion_shift(
    table: &ParseTable,
    binding: &GrammarSchemaBinding,
    state: u32,
    lookahead: u16,
    token_index: usize,
    missing_attempts: &[(u32, usize)],
    mut profile: Option<&mut CoreTreeConstructionProfile>,
) -> Option<(bool, u32)> {
    let (terminal, synchronized) = binding.recovery_insertion_for_error(lookahead)?;
    if missing_attempts.contains(&(state, token_index)) {
        return None;
    }
    if let Some(profile) = profile.as_mut() {
        profile.physical_dispatches = profile.physical_dispatches.saturating_add(1);
    }
    match Action::decode(table.action_code(state, terminal))? {
        Action::Shift(target) => Some((synchronized, target)),
        Action::Reduce(_) | Action::Accept => None,
    }
}

const CACHE_SLOTS: usize = 128;
const MAX_TAIL: usize = 16;

#[derive(Clone, Copy)]
struct CacheSlot {
    key: u64,
    final_state: u32,
    len: u8,
    recipe: [u16; MAX_TAIL],
}

impl CacheSlot {
    const EMPTY: Self = Self {
        key: u64::MAX,
        final_state: 0,
        len: 0,
        recipe: [0; MAX_TAIL],
    };
}

pub(super) struct TransparentTailCache {
    slots: [CacheSlot; CACHE_SLOTS],
}

impl TransparentTailCache {
    pub(super) fn new() -> Self {
        Self {
            slots: [CacheSlot::EMPTY; CACHE_SLOTS],
        }
    }
}

#[allow(clippy::too_many_arguments)]
#[inline]
pub(super) fn apply_transparent_tail_from_reduce(
    table: &ParseTable,
    binding: &GrammarSchemaBinding,
    branch: &mut Branch,
    production: u32,
    lookahead: u16,
    budget: &mut ParseBudget,
    profile: Option<&mut CoreTreeConstructionProfile>,
    cache: &mut Option<TransparentTailCache>,
    enabled: bool,
    pending_fused_empty: bool,
) -> Result<(), &'static str> {
    if !enabled || !pending_fused_empty || branch.disable_fused {
        return Ok(());
    }
    let cache = cache.get_or_insert_with(TransparentTailCache::new);
    apply_transparent_tail(
        table, binding, branch, production, lookahead, budget, profile, cache,
    )
}

#[allow(clippy::too_many_arguments)]
#[inline]
pub(super) fn apply_transparent_tail(
    table: &ParseTable,
    binding: &GrammarSchemaBinding,
    branch: &mut Branch,
    production: u32,
    lookahead: u16,
    budget: &mut ParseBudget,
    profile: Option<&mut CoreTreeConstructionProfile>,
    cache: &mut TransparentTailCache,
) -> Result<(), &'static str> {
    if branch.states.len() < 2 {
        return Ok(());
    }
    let parent = branch.states[branch.states.len() - 2];
    let lhs = *table
        .production_lhs
        .get(production as usize)
        .ok_or("invalid_production")?;
    let Some(cell) = (parent as usize)
        .checked_mul(table.nonterminal_count as usize)
        .and_then(|value| value.checked_add(lhs as usize))
    else {
        return Ok(());
    };
    let key = ((cell as u64) << 16) | u64::from(lookahead);
    let slot_index = (key.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 57) as usize & (CACHE_SLOTS - 1);
    let slot = &mut cache.slots[slot_index];
    let (final_state, tail_len, recipe) = if slot.key == key {
        (slot.final_state, slot.len as usize, slot.recipe)
    } else {
        let mut state = *branch.states.last().ok_or("invalid_lr_stack")?;
        let mut len = 0usize;
        let mut recipe = [0u16; MAX_TAIL];
        let mut valid = true;
        loop {
            if len >= MAX_TAIL {
                break;
            }
            let Some(&raw) = table
                .action_codes
                .get(state as usize * table.terminal_count as usize + lookahead as usize)
            else {
                valid = false;
                break;
            };
            if raw == 0 || raw == CONFLICT_ACTION_CODE || raw == i32::MIN {
                break;
            }
            let Some(Action::Reduce(next_production)) = Action::decode(raw) else {
                break;
            };
            if !binding.is_transparent_production(next_production) {
                break;
            }
            let index = next_production as usize;
            if table.production_rhs_len.get(index).copied() != Some(1) {
                valid = false;
                break;
            }
            let Some(next_lhs) = table.production_lhs.get(index).copied() else {
                valid = false;
                break;
            };
            let Some(next_state) = table.goto(parent, next_lhs) else {
                valid = false;
                break;
            };
            let Ok(packed) = u16::try_from(next_production) else {
                valid = false;
                break;
            };
            recipe[len] = packed;
            len += 1;
            state = next_state;
        }
        if !valid {
            return Ok(());
        }
        slot.key = key;
        slot.final_state = state;
        slot.len = len as u8;
        slot.recipe = recipe;
        (state, len, recipe)
    };
    if tail_len == 0 || budget.is_halted() {
        return Ok(());
    }
    let available = budget.available_steps().min(usize::MAX as u64) as usize;
    if tail_len > available {
        return Ok(());
    }
    budget.steps_batch(tail_len as u64);
    if let Some(top) = branch.states.last_mut() {
        *top = final_state;
    }
    if let Some(profile) = profile {
        profile.logical_actions = profile.logical_actions.saturating_add(tail_len as u64);
        profile.reductions = profile.reductions.saturating_add(tail_len as u64);
        profile.transparent_reductions = profile
            .transparent_reductions
            .saturating_add(tail_len as u64);
        profile.physical_dispatches = profile.physical_dispatches.saturating_add(1);
        for &packed in &recipe[..tail_len] {
            profile.used_productions.insert(u32::from(packed));
        }
    }
    Ok(())
}
