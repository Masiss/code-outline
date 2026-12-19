//! Cold recovery, conflict and pause-state helpers for the safe compact kernel.

use super::super::glr::{enter_glr, materialize_used};
use super::super::machine::LogicalParseState;
use super::super::{
    LrDiagnostic, LrDiagnosticKind, LrLimits, LrOutcome, LrStatus, RuntimeToken, diagnostic_span,
    finish_outcome,
};
use super::{INLINE_STACK, MAX_PRODUCTIONS};
use crate::engine::grammar::StateId;
use crate::engine::grammar::lr::ParseTable;

pub(super) struct ColdState {
    pub(super) diagnostics: Vec<LrDiagnostic>,
    pub(super) recovered: bool,
    pub(super) skipped_tokens: u64,
    pub(super) skipped_bytes: u64,
    pub(super) recovery_attempts: u64,
}

impl ColdState {
    pub(super) fn new() -> Self {
        Self {
            diagnostics: Vec::new(),
            recovered: false,
            skipped_tokens: 0,
            skipped_bytes: 0,
            recovery_attempts: 0,
        }
    }
}

pub(super) enum RecoveryAction {
    Retry(StateId, usize),
    Skipped,
    Rejected,
    Resource(&'static str),
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn recover_error(
    table: &ParseTable,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    index: &mut usize,
    terminal: u16,
    stack: &[StateId; INLINE_STACK],
    len: usize,
    cold: &mut ColdState,
) -> RecoveryAction {
    if cold.recovery_attempts >= u64::from(limits.max_recovery_attempts) {
        return RecoveryAction::Resource("max_recovery_attempts");
    }
    cold.recovery_attempts += 1;
    cold.diagnostics.push(LrDiagnostic {
        kind: LrDiagnosticKind::SyntaxError,
        span: diagnostic_span(tokens, *index, eof_pos),
    });
    cold.recovered = true;
    if len > 1 {
        for depth in (0..len - 1).rev() {
            let depth_state = stack[depth];
            if table.action_code(depth_state, terminal) != 0 {
                return RecoveryAction::Retry(stack[depth], depth + 1);
            }
        }
    }
    if *index < tokens.len() {
        cold.skipped_tokens += 1;
        cold.skipped_bytes += u64::from(tokens[*index].span.len());
        *index += 1;
        return RecoveryAction::Skipped;
    }
    RecoveryAction::Rejected
}

#[cold]
#[inline(never)]
pub(super) fn used_to_vec(
    used_bytes: &[u8; MAX_PRODUCTIONS],
    production_count: usize,
) -> Vec<bool> {
    used_bytes[..production_count]
        .iter()
        .map(|&byte| byte != 0)
        .collect()
}

#[cold]
#[inline(never)]
fn snapshot_stack(stack: &[StateId; INLINE_STACK], len: usize, state: StateId) -> Vec<StateId> {
    let mut out = Vec::with_capacity(len);
    out.extend_from_slice(&stack[..len - 1]);
    out.push(state);
    out
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn make_logical_state(
    stack: &[StateId; INLINE_STACK],
    len: usize,
    state: StateId,
    index: usize,
    steps: u64,
    shifts: u64,
    reductions: u64,
    peak_stack: u32,
    used_bytes: &[u8; MAX_PRODUCTIONS],
    production_count: usize,
    cold: &mut ColdState,
) -> LogicalParseState {
    LogicalParseState {
        stack: snapshot_stack(stack, len, state),
        token_index: index,
        steps,
        shifts,
        reductions,
        peak_stack_entries: peak_stack,
        used_productions: used_to_vec(used_bytes, production_count),
        diagnostics: std::mem::take(&mut cold.diagnostics),
        recovered: cold.recovered,
        skipped_tokens: cold.skipped_tokens,
        skipped_bytes: cold.skipped_bytes,
        recovery_attempts: cold.recovery_attempts,
    }
}

#[cold]
#[inline(never)]
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_conflict(
    table: &ParseTable,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    state: StateId,
    terminal: u16,
    stack: &[StateId; INLINE_STACK],
    len: usize,
    index: usize,
    steps: u64,
    shifts: u64,
    reductions: u64,
    peak_stack: u32,
    used_bytes: &[u8; MAX_PRODUCTIONS],
    production_count: usize,
    cold: &mut ColdState,
) -> LrOutcome {
    let terminal_count = table.terminal_count as usize;
    let cell_index = state as usize * terminal_count + terminal as usize;
    let actions = table.conflict_actions_for_cell(cell_index);
    let used = used_to_vec(used_bytes, production_count);
    if actions.is_empty() {
        return finish_outcome(
            LrStatus::ResourceExceeded("invalid_conflict_cell"),
            std::mem::take(&mut cold.diagnostics),
            steps,
            shifts,
            reductions,
            peak_stack,
            &used,
            cold.skipped_tokens,
            cold.skipped_bytes,
            cold.recovery_attempts,
            0,
        );
    }
    let mut outcome = finish_outcome(
        LrStatus::Complete,
        std::mem::take(&mut cold.diagnostics),
        steps,
        shifts,
        reductions,
        peak_stack,
        &used,
        cold.skipped_tokens,
        cold.skipped_bytes,
        cold.recovery_attempts,
        0,
    );
    let used_set = materialize_used(&used);
    outcome.used_productions = used_set.clone();
    let stack_snapshot = snapshot_stack(stack, len, state);
    enter_glr(
        table,
        tokens,
        eof_pos,
        limits,
        outcome,
        actions,
        stack_snapshot,
        index,
        cold.recovered,
        used_set,
    )
}
