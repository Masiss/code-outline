//! Exactness harness for the shared grammar-dev logical execution state.
//!
//! Optimized kernels and the reference interpreter must produce identical
//! `LrOutcome`s and must be able to hand off at any action boundary through
//! `LogicalParseState` without replaying the consumed prefix.

use super::{
    LogicalParseResult, LrLimits, LrOutcome, RuntimeToken, StackStrategy,
    parse_lr_with_stack_strategy, parse_stateful_reference, resume_stateful_reference,
};
use crate::engine::grammar::lr::ParseTable;
use std::collections::BTreeSet;

#[derive(Clone, Debug)]
pub struct ExactnessCase {
    pub name: String,
    pub table: ParseTable,
    pub tokens: Vec<RuntimeToken>,
    pub eof_pos: u32,
    pub limits: LrLimits,
}

impl ExactnessCase {
    #[must_use]
    pub fn new(
        name: impl Into<String>,
        table: ParseTable,
        tokens: Vec<RuntimeToken>,
        eof_pos: u32,
        limits: LrLimits,
    ) -> Self {
        Self {
            name: name.into(),
            table,
            tokens,
            eof_pos,
            limits,
        }
    }
}

pub trait LrExecutor {
    fn name(&self) -> &str;
    fn parse(&self, case: &ExactnessCase) -> LrOutcome;
}

pub struct ReferenceExecutor {
    pub strategy: StackStrategy,
}

impl ReferenceExecutor {
    #[must_use]
    pub const fn new(strategy: StackStrategy) -> Self {
        Self { strategy }
    }
}

impl LrExecutor for ReferenceExecutor {
    fn name(&self) -> &str {
        "reference"
    }

    fn parse(&self, case: &ExactnessCase) -> LrOutcome {
        parse_lr_with_stack_strategy(
            &case.table,
            &case.tokens,
            case.eof_pos,
            case.limits,
            self.strategy,
        )
    }
}

pub struct StatefulReferenceExecutor;

impl LrExecutor for StatefulReferenceExecutor {
    fn name(&self) -> &str {
        "stateful_reference"
    }

    fn parse(&self, case: &ExactnessCase) -> LrOutcome {
        match parse_stateful_reference(&case.table, &case.tokens, case.eof_pos, case.limits, None) {
            LogicalParseResult::Finished(outcome) => outcome,
            LogicalParseResult::Paused(_) => {
                panic!("stateful reference paused without a pause request")
            }
        }
    }
}

#[must_use]
pub fn reference_outcome(case: &ExactnessCase) -> LrOutcome {
    ReferenceExecutor::new(StackStrategy::VecReserved32).parse(case)
}

/// Compare two outcomes exactly, returning all differing contract fields.
pub fn outcome_mismatch(reference: &LrOutcome, candidate: &LrOutcome) -> Option<String> {
    if reference == candidate {
        return None;
    }
    let mut fields = Vec::new();
    if reference.status != candidate.status {
        fields.push(format!(
            "status ref={:?} cand={:?}",
            reference.status, candidate.status
        ));
    }
    if reference.diagnostics != candidate.diagnostics {
        fields.push(format!(
            "diagnostics ref={:?} cand={:?}",
            reference.diagnostics, candidate.diagnostics
        ));
    }
    if reference.steps != candidate.steps {
        fields.push(format!(
            "steps ref={} cand={}",
            reference.steps, candidate.steps
        ));
    }
    if reference.shifts != candidate.shifts {
        fields.push(format!(
            "shifts ref={} cand={}",
            reference.shifts, candidate.shifts
        ));
    }
    if reference.reductions != candidate.reductions {
        fields.push(format!(
            "reductions ref={} cand={}",
            reference.reductions, candidate.reductions
        ));
    }
    if reference.branches_created != candidate.branches_created
        || reference.max_live_branches != candidate.max_live_branches
        || reference.accepted_branches != candidate.accepted_branches
    {
        fields.push(format!(
            "glr ref=({},{},{}) cand=({},{},{})",
            reference.branches_created,
            reference.max_live_branches,
            reference.accepted_branches,
            candidate.branches_created,
            candidate.max_live_branches,
            candidate.accepted_branches
        ));
    }
    if reference.peak_stack_entries != candidate.peak_stack_entries
        || reference.stack_bytes_peak != candidate.stack_bytes_peak
    {
        fields.push(format!(
            "stack_peak ref=({},{}) cand=({},{})",
            reference.peak_stack_entries,
            reference.stack_bytes_peak,
            candidate.peak_stack_entries,
            candidate.stack_bytes_peak
        ));
    }
    if reference.used_productions != candidate.used_productions {
        fields.push(format!(
            "used ref={:?} cand={:?}",
            reference.used_productions, candidate.used_productions
        ));
    }
    if reference.skipped_tokens != candidate.skipped_tokens
        || reference.skipped_bytes != candidate.skipped_bytes
        || reference.recovery_attempts != candidate.recovery_attempts
    {
        fields.push(format!(
            "recovery ref=({},{},{}) cand=({},{},{})",
            reference.skipped_tokens,
            reference.skipped_bytes,
            reference.recovery_attempts,
            candidate.skipped_tokens,
            candidate.skipped_bytes,
            candidate.recovery_attempts
        ));
    }
    Some(format!(
        "exactness mismatch for {:?}: {}",
        reference.status,
        fields.join("; ")
    ))
}

/// Assert exact outcome equality for one candidate executor over all cases.
pub fn assert_executor_exact(
    executor: &dyn LrExecutor,
    cases: &[ExactnessCase],
) -> Result<(), String> {
    for case in cases {
        let reference = reference_outcome(case);
        let candidate = executor.parse(case);
        if let Some(mismatch) = outcome_mismatch(&reference, &candidate) {
            return Err(format!("{} in {}", mismatch, case.name));
        }
    }
    Ok(())
}

fn pause_thresholds(final_steps: u64) -> Vec<u64> {
    let mut thresholds = BTreeSet::new();
    for value in [
        1,
        2,
        3,
        final_steps / 4,
        final_steps / 2,
        final_steps.saturating_sub(1),
    ] {
        if value > 0 && value < final_steps {
            thresholds.insert(value);
        }
    }
    thresholds.into_iter().collect()
}

/// Verify stateful reference execution, pause/resume handoff, and the logical
/// state invariants against the production reference runtime for one case.
pub fn verify_state_contract_case(case: &ExactnessCase) -> Result<(), String> {
    let reference = reference_outcome(case);
    let full = parse_stateful_reference(&case.table, &case.tokens, case.eof_pos, case.limits, None);
    let LogicalParseResult::Finished(full_outcome) = full else {
        return Err(format!(
            "{}: full stateful run unexpectedly paused",
            case.name
        ));
    };
    if let Some(mismatch) = outcome_mismatch(&reference, &full_outcome) {
        return Err(format!("{} in full stateful {}", mismatch, case.name));
    }

    let thresholds = pause_thresholds(reference.steps);
    let mut observed_pause = false;
    for threshold in &thresholds {
        let prefix = parse_stateful_reference(
            &case.table,
            &case.tokens,
            case.eof_pos,
            case.limits,
            Some(*threshold),
        );
        match prefix {
            LogicalParseResult::Finished(outcome) => {
                if let Some(mismatch) = outcome_mismatch(&reference, &outcome) {
                    return Err(format!(
                        "{} in finished prefix threshold={} {}",
                        mismatch, case.name, threshold
                    ));
                }
            }
            LogicalParseResult::Paused(state) => {
                observed_pause = true;
                state
                    .validate(&case.table, case.tokens.len(), case.eof_pos)
                    .map_err(|violation| {
                        format!(
                            "{}: invalid paused state at threshold={threshold}: {violation:?}",
                            case.name
                        )
                    })?;
                if state.steps < *threshold {
                    return Err(format!(
                        "{}: paused at steps={} before threshold={threshold}",
                        case.name, state.steps
                    ));
                }
                let resumed = resume_stateful_reference(
                    &case.table,
                    &case.tokens,
                    case.eof_pos,
                    case.limits,
                    state,
                    None,
                );
                let LogicalParseResult::Finished(outcome) = resumed else {
                    return Err(format!("{}: resumed state unexpectedly paused", case.name));
                };
                if let Some(mismatch) = outcome_mismatch(&reference, &outcome) {
                    return Err(format!(
                        "{} in resumed threshold={} {}",
                        mismatch, case.name, threshold
                    ));
                }
            }
        }
    }
    if !thresholds.is_empty() && !observed_pause {
        return Err(format!(
            "{}: no threshold produced a paused state",
            case.name
        ));
    }

    // Exercise two consecutive handoffs on longer parses.
    if reference.steps >= 6 {
        let first = (reference.steps / 3).max(1);
        let second = ((reference.steps * 2) / 3).max(first + 1);
        if first < reference.steps
            && let LogicalParseResult::Paused(state1) = parse_stateful_reference(
                &case.table,
                &case.tokens,
                case.eof_pos,
                case.limits,
                Some(first),
            )
        {
            state1
                .validate(&case.table, case.tokens.len(), case.eof_pos)
                .map_err(|violation| {
                    format!("{}: invalid first handoff state: {violation:?}", case.name)
                })?;
            match resume_stateful_reference(
                &case.table,
                &case.tokens,
                case.eof_pos,
                case.limits,
                state1,
                Some(second),
            ) {
                LogicalParseResult::Paused(state2) => {
                    state2
                        .validate(&case.table, case.tokens.len(), case.eof_pos)
                        .map_err(|violation| {
                            format!("{}: invalid second handoff state: {violation:?}", case.name)
                        })?;
                    let LogicalParseResult::Finished(outcome) = resume_stateful_reference(
                        &case.table,
                        &case.tokens,
                        case.eof_pos,
                        case.limits,
                        state2,
                        None,
                    ) else {
                        return Err(format!("{}: second resume unexpectedly paused", case.name));
                    };
                    if let Some(mismatch) = outcome_mismatch(&reference, &outcome) {
                        return Err(format!("{} in two-handoff {}", mismatch, case.name));
                    }
                }
                LogicalParseResult::Finished(outcome) => {
                    if let Some(mismatch) = outcome_mismatch(&reference, &outcome) {
                        return Err(format!("{} in second-prefix {}", mismatch, case.name));
                    }
                }
            }
        }
    }
    Ok(())
}
