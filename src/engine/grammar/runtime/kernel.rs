//! Experimental shared predecoded LR kernel for A/B qualification.
//!
//! This is one genuinely distinct predecode candidate (64-bit packed action
//! cell with inline reduce metadata), plus independent `constant_goto` and
//! `cached_top` toggles. It is not a frozen layout. Unsupported/malformed
//! tables are rejected before optimized actions and use the reference initial
//! state; a separate qualification probe verifies mid-run handoff from a full
//! logical snapshot without replaying the optimized prefix.

use super::machine::{
    LogicalParseResult, LogicalParseState, parse_stateful_reference, resume_stateful_reference,
};
use super::stack::{DeferredTopStack, StateStack, VecStateStack};
use super::{
    LrDiagnostic, LrDiagnosticKind, LrLimits, LrOutcome, LrStatus, RuntimeToken, diagnostic_span,
    finish_outcome, glr::enter_glr, glr::materialize_used,
};
use crate::engine::grammar::lr::{CONFLICT_ACTION_CODE, NO_GOTO, ParseTable};
use crate::engine::grammar::{ProductionId, StateId, TerminalId};

const KIND_ERROR: u8 = 0;
const KIND_SHIFT: u8 = 1;
const KIND_REDUCE: u8 = 2;
const KIND_ACCEPT: u8 = 3;
const KIND_CONFLICT: u8 = 4;
const KIND_REDUCE_CHAIN: u8 = 5;
const KIND_CONST_REDUCE: u8 = 6;

mod constant_goto;
mod reduction_chains;
use constant_goto::build_constant_gotos;
use reduction_chains::ReductionChains;

const KIND_MASK: u64 = 0x7;
const ARG_MASK: u64 = 0x1FFF_FFFF;
const ARG_SHIFT: u32 = 3;
const LHS_SHIFT: u32 = 32;
const RHS_SHIFT: u32 = 48;
const MAX_PREDECODE_ARG: usize = 1 << 29;
const MAX_BACKWARD_DEPTH: usize = 64;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct KernelConfig {
    pub predecode: bool,
    pub constant_goto: bool,
    pub cached_top: bool,
}

#[derive(Clone, Debug)]
pub struct KernelTables {
    predecoded: Vec<u64>,
    constant_goto_by_production: Vec<StateId>,
    predecode_supported: bool,
    structure_valid: bool,
    reduction_chains: ReductionChains,
}

pub(super) fn constant_gotos(table: &ParseTable) -> Vec<StateId> {
    build_constant_gotos(table)
}

impl KernelTables {
    #[must_use]
    pub fn build(table: &ParseTable) -> Self {
        Self::build_with_closures(table, false)
    }

    /// Build an experimental variant with shared closures for deterministic
    /// unary-reduction runs. The canonical action and goto tables are unchanged.
    #[must_use]
    pub fn build_with_unary_reduction_closures(table: &ParseTable) -> Self {
        Self::build_with_closures(table, true)
    }

    fn build_with_closures(table: &ParseTable, enable_closures: bool) -> Self {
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

        let constant_goto_by_production = if structure_valid {
            build_constant_gotos(table)
        } else {
            vec![NO_GOTO; production_count]
        };
        let mut predecode_supported = structure_valid
            && state_count < MAX_PREDECODE_ARG
            && production_count < MAX_PREDECODE_ARG
            && table
                .production_rhs_len
                .iter()
                .all(|&rhs_len| rhs_len <= u32::from(u16::MAX));
        let mut predecoded = Vec::new();
        if predecode_supported {
            predecoded.reserve(table.action_codes.len());
            'cells: for state in 0..state_count {
                for terminal in 0..terminal_count {
                    let raw = table.action_codes[state * terminal_count + terminal];
                    let (kind, arg, lhs, rhs_len) = match raw {
                        0 => (KIND_ERROR, 0, 0, 0),
                        CONFLICT_ACTION_CODE => (KIND_CONFLICT, 0, 0, 0),
                        i32::MIN => (KIND_ACCEPT, 0, 0, 0),
                        code if code > 0 => (KIND_SHIFT, (code - 1) as u32, 0, 0),
                        code => {
                            let production = (-code - 1) as ProductionId;
                            let rhs_len =
                                u16::try_from(table.production_rhs_len[production as usize]);
                            let Ok(rhs_len) = rhs_len else {
                                predecode_supported = false;
                                break 'cells;
                            };
                            let const_target = constant_goto_by_production
                                .get(production as usize)
                                .copied()
                                .unwrap_or(NO_GOTO);
                            if let Ok(target_u16) = u16::try_from(const_target) {
                                (
                                    KIND_CONST_REDUCE,
                                    production,
                                    u32::from(target_u16),
                                    u32::from(rhs_len),
                                )
                            } else {
                                (
                                    KIND_REDUCE,
                                    production,
                                    u32::from(table.production_lhs[production as usize]),
                                    u32::from(rhs_len),
                                )
                            }
                        }
                    };
                    let packed = (u64::from(rhs_len) << RHS_SHIFT)
                        | (u64::from(lhs) << LHS_SHIFT)
                        | (u64::from(arg) << ARG_SHIFT)
                        | u64::from(kind);
                    predecoded.push(packed);
                }
            }
            if !predecode_supported {
                predecoded.clear();
            }
        }

        let reduction_chains = if enable_closures && predecode_supported {
            ReductionChains::build(table, &constant_goto_by_production, &mut predecoded)
        } else {
            ReductionChains::default()
        };
        Self {
            predecoded,
            constant_goto_by_production,
            predecode_supported,
            structure_valid,
            reduction_chains,
        }
    }

    #[must_use]
    pub fn predecode_supported(&self) -> bool {
        self.predecode_supported
    }

    #[must_use]
    pub fn structure_valid(&self) -> bool {
        self.structure_valid
    }

    #[must_use]
    pub fn predecoded_bytes(&self) -> usize {
        self.predecoded.len() * std::mem::size_of::<u64>()
    }

    #[must_use]
    pub fn reduction_chain_bytes(&self) -> usize {
        self.reduction_chains.bytes()
    }

    #[must_use]
    pub fn reduction_chain_count(&self) -> usize {
        self.reduction_chains.chain_count()
    }

    #[must_use]
    pub fn reduction_chain_step_count(&self) -> usize {
        self.reduction_chains.step_count()
    }

    #[must_use]
    pub fn constant_goto_entries(&self) -> usize {
        self.constant_goto_by_production
            .iter()
            .filter(|&&target| target != NO_GOTO)
            .count()
    }
}

#[must_use]
pub fn parse_lr_kernel(
    table: &ParseTable,
    kernel: &KernelTables,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    config: KernelConfig,
) -> LrOutcome {
    match run_configured::<false>(table, kernel, tokens, eof_pos, limits, config, 0) {
        KernelRunResult::Finished(outcome) => outcome,
        KernelRunResult::Handoff(_) => unreachable!("handoff is disabled"),
    }
}

/// Exercise optimized-to-reference continuation after `handoff_after_steps`
/// logical actions. The optimized prefix is not replayed; this is a contract
/// probe used by grammar-dev qualification, not a default execution mode.
#[must_use]
pub fn parse_lr_kernel_with_reference_handoff_after(
    table: &ParseTable,
    kernel: &KernelTables,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    config: KernelConfig,
    handoff_after_steps: u64,
) -> LrOutcome {
    match run_configured::<true>(
        table,
        kernel,
        tokens,
        eof_pos,
        limits,
        config,
        handoff_after_steps,
    ) {
        KernelRunResult::Finished(outcome) => outcome,
        KernelRunResult::Handoff(state) => {
            match resume_stateful_reference(table, tokens, eof_pos, limits, state, None) {
                LogicalParseResult::Finished(outcome) => outcome,
                LogicalParseResult::Paused(_) => unreachable!("no pause requested"),
            }
        }
    }
}

enum KernelRunResult {
    Finished(LrOutcome),
    Handoff(LogicalParseState),
}

fn run_configured<const HANDOFF: bool>(
    table: &ParseTable,
    kernel: &KernelTables,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    config: KernelConfig,
    handoff_after_steps: u64,
) -> KernelRunResult {
    if !kernel.structure_valid || table.has_contextual_terminals() {
        // No optimized prefix was executed; continue from the initial logical
        // state using the shared reference contract.
        return match parse_stateful_reference(table, tokens, eof_pos, limits, None) {
            LogicalParseResult::Finished(outcome) => KernelRunResult::Finished(outcome),
            LogicalParseResult::Paused(_) => unreachable!("no pause requested"),
        };
    }
    let predecode = config.predecode && kernel.predecode_supported;
    let constant_goto = config.constant_goto;
    macro_rules! dispatch {
        ($predecode:literal, $constant:literal, $stack:ty) => {{
            if table.conflict_cells.is_empty() {
                run_kernel::<false, $predecode, $constant, HANDOFF, $stack>(
                    table,
                    kernel,
                    tokens,
                    eof_pos,
                    limits,
                    32,
                    handoff_after_steps,
                )
            } else {
                run_kernel::<true, $predecode, $constant, HANDOFF, $stack>(
                    table,
                    kernel,
                    tokens,
                    eof_pos,
                    limits,
                    32,
                    handoff_after_steps,
                )
            }
        }};
    }
    match (predecode, constant_goto, config.cached_top) {
        (false, false, false) => dispatch!(false, false, VecStateStack),
        (false, false, true) => dispatch!(false, false, DeferredTopStack),
        (false, true, false) => dispatch!(false, true, VecStateStack),
        (false, true, true) => dispatch!(false, true, DeferredTopStack),
        (true, false, false) => dispatch!(true, false, VecStateStack),
        (true, false, true) => dispatch!(true, false, DeferredTopStack),
        (true, true, false) => dispatch!(true, true, VecStateStack),
        (true, true, true) => dispatch!(true, true, DeferredTopStack),
    }
}

#[inline(always)]
fn fetch_action<const PREDECODE: bool>(
    table: &ParseTable,
    kernel: &KernelTables,
    state: StateId,
    terminal: TerminalId,
) -> (u8, u32, u32, u32) {
    if state >= table.state_count || terminal >= table.terminal_count {
        return (KIND_ERROR, 0, 0, 0);
    }
    let index = state as usize * table.terminal_count as usize + terminal as usize;
    if PREDECODE {
        let bits = kernel.predecoded[index];
        (
            (bits & KIND_MASK) as u8,
            ((bits >> ARG_SHIFT) & ARG_MASK) as u32,
            ((bits >> LHS_SHIFT) & 0xFFFF) as u32,
            ((bits >> RHS_SHIFT) & 0xFFFF) as u32,
        )
    } else {
        let raw = table.action_codes[index];
        match raw {
            0 => (KIND_ERROR, 0, 0, 0),
            CONFLICT_ACTION_CODE => (KIND_CONFLICT, 0, 0, 0),
            i32::MIN => (KIND_ACCEPT, 0, 0, 0),
            code if code > 0 => (KIND_SHIFT, (code - 1) as u32, 0, 0),
            code => (KIND_REDUCE, (-code - 1) as u32, 0, 0),
        }
    }
}

fn run_kernel<
    const CHECK_CONFLICTS: bool,
    const PREDECODE: bool,
    const CONSTANT_GOTO: bool,
    const HANDOFF: bool,
    S: StateStack,
>(
    table: &ParseTable,
    kernel: &KernelTables,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
    stack_capacity: usize,
    handoff_after_steps: u64,
) -> KernelRunResult {
    let mut diagnostics: Vec<LrDiagnostic> = Vec::new();
    let mut stack = S::new(stack_capacity);
    let mut index = 0usize;
    let mut recovered = false;
    let mut used = vec![false; table.production_rhs_len.len()];
    let terminal_count = table.terminal_count;
    let action_state_count = table.state_count;
    let nonterminal_count = table.nonterminal_count as usize;
    let max_stack_entries = limits.max_stack_entries as usize;
    let all_terminals_eof = terminal_count - 1;
    let load_terminal = |index: usize| -> TerminalId {
        if index < tokens.len() {
            let value = tokens[index].terminal;
            if value < terminal_count {
                value
            } else {
                u16::MAX
            }
        } else {
            all_terminals_eof
        }
    };
    let mut terminal = load_terminal(0);
    let mut steps = 0u64;
    let mut shifts = 0u64;
    let mut reductions = 0u64;
    let mut peak_stack = 1u32;
    let mut skipped_tokens = 0u64;
    let mut skipped_bytes = 0u64;
    let mut recovery_attempts = 0u64;
    macro_rules! finish_with {
        ($status:expr, $accepted:expr) => {{
            return KernelRunResult::Finished(finish_outcome(
                $status,
                diagnostics,
                steps,
                shifts,
                reductions,
                peak_stack,
                &used,
                skipped_tokens,
                skipped_bytes,
                recovery_attempts,
                $accepted,
            ));
        }};
    }
    let mut pending_action: Option<(u8, u32, u32, u32)> = None;
    loop {
        if steps >= limits.max_steps {
            finish_with!(LrStatus::ResourceExceeded("max_steps"), 0);
        }
        if HANDOFF && steps >= handoff_after_steps {
            return KernelRunResult::Handoff(LogicalParseState {
                stack: stack.to_vec(),
                token_index: index,
                steps,
                shifts,
                reductions,
                peak_stack_entries: peak_stack,
                used_productions: used,
                diagnostics,
                recovered,
                skipped_tokens,
                skipped_bytes,
                recovery_attempts,
            });
        }
        let current_state = stack.last().expect("parse stack is never empty");
        let (kind, arg, meta_lhs, meta_rhs) = if let Some(action) = pending_action.take() {
            action
        } else if PREDECODE && terminal != u16::MAX {
            // structure_valid + predecode_supported validated every table state
            // and transition target; terminal was range-checked once on load.
            let cell = current_state as usize * terminal_count as usize + terminal as usize;
            match kernel.predecoded.get(cell).copied() {
                Some(bits) => (
                    (bits & KIND_MASK) as u8,
                    ((bits >> ARG_SHIFT) & ARG_MASK) as u32,
                    ((bits >> LHS_SHIFT) & 0xFFFF) as u32,
                    ((bits >> RHS_SHIFT) & 0xFFFF) as u32,
                ),
                None => (KIND_ERROR, 0, 0, 0),
            }
        } else {
            fetch_action::<PREDECODE>(table, kernel, current_state, terminal)
        };
        if kind == KIND_ERROR {
            if recovery_attempts >= u64::from(limits.max_recovery_attempts) {
                finish_with!(LrStatus::ResourceExceeded("max_recovery_attempts"), 0);
            }
            recovery_attempts += 1;
            diagnostics.push(LrDiagnostic {
                kind: LrDiagnosticKind::SyntaxError,
                span: diagnostic_span(tokens, index, eof_pos),
            });
            recovered = true;
            let mut popped = false;
            if stack.len() > 1 {
                for depth in (0..stack.len() - 1).rev() {
                    let Some(depth_state) = stack.state_at(depth) else {
                        continue;
                    };
                    if table.action_code(depth_state, terminal) != 0 {
                        stack.truncate(depth + 1);
                        popped = true;
                        break;
                    }
                }
            }
            if popped {
                continue;
            }
            if index < tokens.len() {
                skipped_tokens += 1;
                skipped_bytes += u64::from(tokens[index].span.len());
                index += 1;
                terminal = load_terminal(index);
                continue;
            }
            finish_with!(LrStatus::Rejected, 0);
        }
        if CHECK_CONFLICTS && kind == KIND_CONFLICT {
            let cell_index = current_state as usize * terminal_count as usize + terminal as usize;
            let actions = table.conflict_actions_for_cell(cell_index);
            if actions.is_empty() {
                finish_with!(LrStatus::ResourceExceeded("invalid_conflict_cell"), 0);
            }
            let mut outcome = finish_outcome(
                LrStatus::Complete,
                diagnostics,
                steps,
                shifts,
                reductions,
                peak_stack,
                &used,
                skipped_tokens,
                skipped_bytes,
                recovery_attempts,
                0,
            );
            let used_set = materialize_used(&used);
            outcome.used_productions = used_set.clone();
            let stack_snapshot = stack.to_vec();
            return KernelRunResult::Finished(enter_glr(
                table,
                tokens,
                eof_pos,
                limits,
                outcome,
                actions,
                stack_snapshot,
                index,
                recovered,
                used_set,
            ));
        }
        if kind == KIND_REDUCE_CHAIN {
            let Some(chain) = kernel.reduction_chains.get(arg) else {
                finish_with!(LrStatus::ResourceExceeded("invalid_reduction_chain"), 0);
            };
            for &packed_step in chain {
                if steps >= limits.max_steps {
                    finish_with!(LrStatus::ResourceExceeded("max_steps"), 0);
                }
                if HANDOFF && steps >= handoff_after_steps {
                    return KernelRunResult::Handoff(LogicalParseState {
                        stack: stack.to_vec(),
                        token_index: index,
                        steps,
                        shifts,
                        reductions,
                        peak_stack_entries: peak_stack,
                        used_productions: used,
                        diagnostics,
                        recovered,
                        skipped_tokens,
                        skipped_bytes,
                        recovery_attempts,
                    });
                }
                steps += 1;
                let production = packed_step as u32;
                let target_state = (packed_step >> 32) as u32;
                let stack_len = stack.len();
                if stack_len <= 1 {
                    finish_with!(LrStatus::ResourceExceeded("stack_underflow"), 0);
                }
                if production as usize >= used.len()
                    || table.production_rhs_len.get(production as usize) != Some(&1)
                    || target_state >= action_state_count
                {
                    finish_with!(LrStatus::ResourceExceeded("invalid_reduction_chain"), 0);
                }
                stack.replace_last(target_state);
                used[production as usize] = true;
                reductions += 1;
            }
            continue;
        }
        if kind == KIND_ACCEPT {
            steps += 1;
            finish_with!(
                if recovered {
                    LrStatus::Recovered
                } else {
                    LrStatus::Complete
                },
                1
            );
        }
        if kind == KIND_SHIFT {
            steps += 1;
            stack.push(arg);
            index += 1;
            terminal = load_terminal(index);
            shifts += 1;
            let len = stack.len();
            if len > max_stack_entries {
                peak_stack = len.min(u32::MAX as usize) as u32;
                finish_with!(LrStatus::ResourceExceeded("max_stack_entries"), 0);
            }
            if len as u32 > peak_stack {
                peak_stack = len as u32;
            }
            continue;
        }
        // KIND_REDUCE / KIND_CONST_REDUCE: macro-fused dispatch for
        // consecutive reductions while preserving every logical
        // reduction/goto/accounting/limit check. Const-reduce cells inline the
        // constant goto target in the lhs/target 16-bit field so the common
        // constant-goto path needs no production side-table lookup.
        let mut reduce_prod = arg;
        let mut reduce_lhs = meta_lhs;
        let mut reduce_rhs = meta_rhs;
        let mut reduce_const = kind == KIND_CONST_REDUCE;
        loop {
            steps += 1;
            let production = reduce_prod;
            let rhs_len = if PREDECODE {
                reduce_rhs as usize
            } else {
                let Some(&rhs_len) = table.production_rhs_len.get(production as usize) else {
                    finish_with!(LrStatus::ResourceExceeded("invalid_reduction"), 0);
                };
                rhs_len as usize
            };
            let stack_len = stack.len();
            if stack_len <= rhs_len {
                finish_with!(LrStatus::ResourceExceeded("stack_underflow"), 0);
            }
            let next_state;
            if CONSTANT_GOTO && reduce_const {
                next_state = reduce_lhs;
                if rhs_len == 1 {
                    stack.replace_last(next_state);
                } else {
                    stack.truncate(stack_len - rhs_len);
                    stack.push(next_state);
                }
            } else {
                let lhs = if PREDECODE {
                    if reduce_const {
                        let Some(&lhs) = table.production_lhs.get(production as usize) else {
                            finish_with!(LrStatus::ResourceExceeded("invalid_production_lhs"), 0);
                        };
                        u32::from(lhs)
                    } else {
                        reduce_lhs
                    }
                } else {
                    let Some(&lhs) = table.production_lhs.get(production as usize) else {
                        finish_with!(LrStatus::ResourceExceeded("invalid_production_lhs"), 0);
                    };
                    u32::from(lhs)
                };
                if CONSTANT_GOTO
                    && kernel
                        .constant_goto_by_production
                        .get(production as usize)
                        .copied()
                        .unwrap_or(NO_GOTO)
                        != NO_GOTO
                {
                    next_state = kernel.constant_goto_by_production[production as usize];
                    if rhs_len == 1 {
                        stack.replace_last(next_state);
                    } else {
                        stack.truncate(stack_len - rhs_len);
                        stack.push(next_state);
                    }
                } else {
                    next_state = if rhs_len == 1 {
                        let Some(parent) = stack.state_at(stack_len - 2) else {
                            finish_with!(LrStatus::ResourceExceeded("empty_stack"), 0);
                        };
                        if parent < action_state_count && (lhs as usize) < nonterminal_count {
                            table.gotos[parent as usize * nonterminal_count + lhs as usize]
                        } else {
                            NO_GOTO
                        }
                    } else {
                        stack.truncate(stack_len - rhs_len);
                        let Some(top) = stack.last() else {
                            finish_with!(LrStatus::ResourceExceeded("empty_stack"), 0);
                        };
                        if top < action_state_count && (lhs as usize) < nonterminal_count {
                            table.gotos[top as usize * nonterminal_count + lhs as usize]
                        } else {
                            NO_GOTO
                        }
                    };
                    if next_state == NO_GOTO {
                        finish_with!(LrStatus::ResourceExceeded("missing_goto"), 0);
                    }
                    if rhs_len == 1 {
                        stack.replace_last(next_state);
                    } else {
                        stack.push(next_state);
                    }
                }
            }
            used[production as usize] = true;
            reductions += 1;
            if rhs_len == 0 {
                let len = stack.len();
                if len > max_stack_entries {
                    peak_stack = len.min(u32::MAX as usize) as u32;
                    finish_with!(LrStatus::ResourceExceeded("max_stack_entries"), 0);
                }
                if len as u32 > peak_stack {
                    peak_stack = len as u32;
                }
            }
            let (next_kind, next_arg, next_lhs, next_rhs) =
                fetch_action::<PREDECODE>(table, kernel, next_state, terminal);
            if next_kind == KIND_REDUCE || next_kind == KIND_CONST_REDUCE {
                if steps >= limits.max_steps {
                    finish_with!(LrStatus::ResourceExceeded("max_steps"), 0);
                }
                reduce_const = next_kind == KIND_CONST_REDUCE;
                reduce_prod = next_arg;
                reduce_lhs = next_lhs;
                reduce_rhs = next_rhs;
                continue;
            }
            // Carry the already-fetched non-reduction action to the outer
            // dispatch instead of looking up and decoding the same table cell
            // again on the next loop iteration.
            pending_action = Some((next_kind, next_arg, next_lhs, next_rhs));
            break;
        }
    }
}
