//! GLR-capable LR reduction sink that materializes bound grammar entries via
//! direct compact `GreenNode` construction, explicit ambiguity, and bounded
//! item-level recovery via the shared Frontend driver.

use super::CoreTreeConstructionProfile;
use super::coretree_asi::{self, PreDispatch};
use super::coretree_binding::{GrammarSchemaBinding, ValidatedEntry};
use super::coretree_checkpoint_types::CheckpointRecorder;
use super::coretree_dispatch::*;
use super::coretree_input::PreparedView;
pub(super) use super::coretree_input::{prepare_input, prepare_input_suffix};
pub use super::coretree_recovery::recover_unmapped_entry;
use super::coretree_recovery::{input_span, recover_entry};
use super::coretree_reduce::{reduce_branch, take_salvaged_prefix, transparent_reduction};
use crate::engine::budget::ParseBudget;
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind, ParseStatus};
use crate::engine::grammar::lr::{Action, CONFLICT_ACTION_CODE, ParseTable};
use crate::engine::grammar::runtime::compact_fused::FusedSemanticTables;
use crate::engine::parser_support::GreenTrivia;
use crate::engine::schema::{LanguageSpec, TokenFlags};
use crate::engine::tree::{AmbiguityForest, GreenChild, GreenToken};
use std::sync::Arc;

pub use super::coretree_input::BoundInputToken;
use super::coretree_types::{AcceptedBranch, BoundChild, BoundValue, Branch, CoreTreeParseOptions};
pub use super::coretree_types::{BoundAmbiguityResolver, BoundEntryOutcome};

/// Parse one entry using the compact fused semantic executor when its tables
/// support the grammar; unsupported cells fall through at the current action.
/// This grammar-dev seam is used by frontends and differential qualification;
/// its table representation is experimental and not frozen.
pub(crate) use super::{
    CleanEntryOutcome, parse_bound_entry_fused_clean, parse_bound_entry_fused_profiled_validated,
    parse_bound_entry_projected_clean,
};

/// Parse one bound grammar entry with explicit ambiguity and lossless recovery.
pub fn parse_bound_entry(
    table: &ParseTable,
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
    source: &str,
    input: &[BoundInputToken],
    budget: &mut ParseBudget,
) -> Result<BoundEntryOutcome, &'static str> {
    parse_bound_entry_with_resolver(table, binding, spec, source, input, budget, None)
}

pub fn parse_bound_entry_with_resolver(
    table: &ParseTable,
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
    source: &str,
    input: &[BoundInputToken],
    budget: &mut ParseBudget,
    resolver: Option<&dyn BoundAmbiguityResolver>,
) -> Result<BoundEntryOutcome, &'static str> {
    let entry = ValidatedEntry::validate(table, binding, spec)?;
    parse_bound_entry_internal(
        entry,
        source,
        input,
        budget,
        CoreTreeParseOptions {
            resolver,
            profile: None,
            fused: None,
        },
    )
}

/// Profile CoreTree construction on one generated entry; counters are opt-in.
pub fn parse_bound_entry_profiled(
    table: &ParseTable,
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
    source: &str,
    input: &[BoundInputToken],
    budget: &mut ParseBudget,
    profile: &mut CoreTreeConstructionProfile,
) -> Result<BoundEntryOutcome, &'static str> {
    *profile = CoreTreeConstructionProfile::default();
    let entry = ValidatedEntry::validate(table, binding, spec)?;
    parse_bound_entry_internal(
        entry,
        source,
        input,
        budget,
        CoreTreeParseOptions {
            resolver: None,
            profile: Some(profile),
            fused: None,
        },
    )
}

pub fn parse_bound_entry_fused(
    table: &ParseTable,
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
    source: &str,
    input: &[BoundInputToken],
    budget: &mut ParseBudget,
    fused: &FusedSemanticTables,
) -> Result<BoundEntryOutcome, &'static str> {
    let entry = ValidatedEntry::validate(table, binding, spec)?;
    parse_bound_entry_fused_validated(entry, source, input, budget, fused)
}

pub(crate) fn parse_bound_entry_fused_validated_with_resolver(
    entry: ValidatedEntry<'_>,
    source: &str,
    input: &[BoundInputToken],
    budget: &mut ParseBudget,
    fused: &FusedSemanticTables,
    resolver: Option<&dyn BoundAmbiguityResolver>,
) -> Result<BoundEntryOutcome, &'static str> {
    parse_bound_entry_internal(
        entry,
        source,
        input,
        budget,
        CoreTreeParseOptions {
            resolver,
            profile: None,
            fused: Some(fused),
        },
    )
}

pub(crate) fn parse_bound_entry_fused_validated(
    entry: ValidatedEntry<'_>,
    source: &str,
    input: &[BoundInputToken],
    budget: &mut ParseBudget,
    fused: &FusedSemanticTables,
) -> Result<BoundEntryOutcome, &'static str> {
    parse_bound_entry_internal(
        entry,
        source,
        input,
        budget,
        CoreTreeParseOptions {
            resolver: None,
            profile: None,
            fused: Some(fused),
        },
    )
}

pub(super) fn parse_bound_entry_internal(
    entry: ValidatedEntry<'_>,
    source: &str,
    input: &[BoundInputToken],
    budget: &mut ParseBudget,
    options: CoreTreeParseOptions<'_>,
) -> Result<BoundEntryOutcome, &'static str> {
    let table = entry.table;
    let binding = entry.binding;
    let spec = entry.spec;
    if !budget.tokens(input.len() as u64) {
        return Err("resource_limit");
    }
    let prepared = prepare_input(binding, spec, source, input)?;
    parse_prepared_entry(
        table,
        binding,
        spec,
        source,
        Some(input),
        prepared,
        budget,
        options.resolver,
        options.profile,
        options.fused,
        None,
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn parse_prepared_entry<I: PreparedView>(
    table: &ParseTable,
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
    source: &str,
    input: Option<&[BoundInputToken]>,
    prepared: I,
    budget: &mut ParseBudget,
    resolver: Option<&dyn BoundAmbiguityResolver>,
    mut profile: Option<&mut CoreTreeConstructionProfile>,
    fused: Option<&FusedSemanticTables>,
    initial_branch: Option<Branch>,
    mut record: Option<CheckpointRecorder<'_, '_>>,
    mut salvage: Option<&mut Option<super::coretree_types::SalvagedPrefix>>,
) -> Result<BoundEntryOutcome, &'static str> {
    let transparent_tail_enabled =
        fused.is_some_and(|tables| tables.supported() && tables.transparent_tail_cache_enabled());
    let mut transparent_tail_cache: Option<TransparentTailCache> = None;
    let total_terminals = prepared
        .terminal_offset()
        .saturating_add(prepared.terminal_len());
    let eof = table.terminal_count.saturating_sub(1);
    let mut branches = vec![initial_branch.unwrap_or(Branch {
        states: vec![0],
        values: Vec::new(),
        token_index: 0,
        queued_action: None,
        disable_fused: false,
        missing_attempts: Vec::new(),
        missing_positions: Vec::new(),
        recovery_diagnostics: Vec::new(),
        pending_automatic_semicolon: false,
        automatic_semicolon_attempted: false,
        last_terminal: None,
        shift_boundary: true,
    })];
    let mut accepted: Vec<AcceptedBranch> = Vec::new();
    let max_branches = budget.limits().max_glr_branches as usize;
    if let Some(profile) = profile.as_deref_mut() {
        profile.observe_stack(1, 0);
    }

    let mut entry_peak_depth = 0u32;
    let mut active_branch = branches.pop();
    let mut pending_fused = None;
    let terminal_offset = prepared.terminal_offset();
    enum ActionSelection {
        Action(Action, Option<u32>),
        Retry,
        Yield,
    }
    while let Some(mut branch) = active_branch.take().or_else(|| {
        pending_fused = None;
        branches.pop()
    }) {
        let mut local_index = branch
            .token_index
            .checked_sub(terminal_offset)
            .ok_or("invalid_terminal_index")?;
        let mut raw_lookahead = prepared
            .terminal_at(local_index)
            .map_or(eof, |(terminal, _)| terminal);
        let mut raw_has_contextual = !table.contextual_alternatives(raw_lookahead).is_empty();
        let mut after_transparent = false;
        'branch: loop {
            let at_shift_boundary = branch.shift_boundary;
            if let Some(recorder) = record.as_mut()
                && at_shift_boundary
                && recorder.wants(branch.token_index)
                && branches.is_empty()
                && accepted.is_empty()
                && branch.queued_action.is_none()
                && pending_fused.is_none()
                && !branch.disable_fused
                && branch.missing_attempts.is_empty()
                && branch.missing_positions.is_empty()
                && branch.recovery_diagnostics.is_empty()
                && !budget.is_halted()
            {
                if input.is_none() && recorder.trusted.is_none() {
                    return Err("trusted_suffix_requires_full_input");
                }
                let terminals = prepared
                    .bound_terminals()
                    .ok_or("checkpoint_requires_owned_terminals")?;
                recorder.record(
                    table,
                    spec,
                    source,
                    input,
                    terminals,
                    budget,
                    &branch,
                    entry_peak_depth,
                );
            }
            branch.shift_boundary = false;
            if !after_transparent {
                if let Some(profile) = profile.as_deref_mut() {
                    profile.observe_stack(branch.states.len(), branch.values.len());
                }
                let stack_depth = branch.states.len().saturating_sub(1) as u32;
                entry_peak_depth = entry_peak_depth.max(stack_depth);
                if !budget.check_logical_depth(stack_depth) {
                    return Err("resource_limit");
                }
            }
            if !budget.step() {
                return Err("resource_limit");
            }
            if let Some(profile) = profile.as_deref_mut() {
                profile.logical_actions = profile.logical_actions.saturating_add(1);
            }
            let state = *branch.states.last().ok_or("invalid_lr_stack")?;
            let pre_dispatch = if branch.pending_automatic_semicolon {
                PreDispatch::None
            } else {
                coretree_asi::before_dispatch(
                    binding.automatic_semicolon(),
                    table,
                    state,
                    branch.last_terminal,
                    prepared.terminal_at(local_index),
                )
            };
            if pre_dispatch == PreDispatch::Insert && !branch.automatic_semicolon_attempted {
                branch.pending_automatic_semicolon = true;
                branch.automatic_semicolon_attempted = true;
                after_transparent = false;
                continue 'branch;
            }
            let force_reject = pre_dispatch == PreDispatch::Reject;
            let lookahead = if branch.pending_automatic_semicolon {
                binding
                    .automatic_semicolon()
                    .ok_or("automatic_semicolon_policy_missing")?
                    .terminal
            } else if raw_has_contextual {
                table.contextual_terminal(state, raw_lookahead)
            } else {
                raw_lookahead
            };
            let active_fused = if !force_reject
                && !branch.pending_automatic_semicolon
                && lookahead == raw_lookahead
            {
                fused
            } else {
                None
            };
            let fused_action = if force_reject || branch.pending_automatic_semicolon {
                None
            } else {
                take_fused_action(
                    &mut pending_fused,
                    &mut branch,
                    table,
                    state,
                    lookahead,
                    active_fused,
                    profile.as_deref_mut(),
                )?
            };
            let selection = if let Some((action, constant_goto)) = fused_action {
                ActionSelection::Action(action, constant_goto)
            } else {
                if let Some(profile) = profile.as_deref_mut() {
                    profile.physical_dispatches = profile.physical_dispatches.saturating_add(1);
                }
                let code = if force_reject {
                    0
                } else {
                    table.action_code(state, lookahead)
                };
                if code == CONFLICT_ACTION_CODE {
                    let cell = state as usize * table.terminal_count as usize + lookahead as usize;
                    let actions = table.conflict_actions_for_cell(cell);
                    if actions.is_empty() {
                        return Err("invalid_conflict_cell");
                    }
                    if branches
                        .len()
                        .saturating_add(accepted.len())
                        .saturating_add(actions.len())
                        > max_branches
                    {
                        budget.mark_status(ParseStatus::ResourceExceeded("max_glr_branches"));
                        return Err("max_glr_branches");
                    }
                    if let Some(profile) = profile.as_deref_mut() {
                        let forks = actions.len() as u64;
                        profile.branch_forks = profile.branch_forks.saturating_add(forks);
                        profile.branch_state_slots_cloned = profile
                            .branch_state_slots_cloned
                            .saturating_add((branch.states.len() as u64).saturating_mul(forks));
                        profile.branch_value_slots_cloned = profile
                            .branch_value_slots_cloned
                            .saturating_add((branch.values.len() as u64).saturating_mul(forks));
                        let leading = branch
                            .values
                            .iter()
                            .map(|value| value.leading.len() as u64)
                            .sum::<u64>();
                        profile.branch_leading_trivia_cloned = profile
                            .branch_leading_trivia_cloned
                            .saturating_add(leading.saturating_mul(forks));
                    }
                    // Push in reverse action order so the LIFO work stack tries
                    // Shift before Reduce. A dead shift branch is resolved before
                    // DFS continues, preventing pending forks from accumulating
                    // across independent conflicts in a large item.
                    for action in actions.iter().rev().copied() {
                        if !budget.speculative_step() {
                            return Err("resource_limit");
                        }
                        let mut fork = branch.clone();
                        fork.queued_action = Some(action);
                        // Constant-GOTO proofs are built from deterministic
                        // action cells; GLR alternatives may add reductions at
                        // a conflict cell, so continue them with reference GOTO.
                        fork.disable_fused = true;
                        branches.push(fork);
                    }
                    ActionSelection::Yield
                } else if let Some(action) = Action::decode(code) {
                    ActionSelection::Action(action, None)
                } else {
                    if !force_reject
                        && !branch.pending_automatic_semicolon
                        && !branch.automatic_semicolon_attempted
                        && coretree_asi::should_insert_after_no_action(
                            binding.automatic_semicolon(),
                            table,
                            state,
                            branch.last_terminal,
                            coretree_asi::Lookahead {
                                raw_terminal: raw_lookahead,
                                eof_terminal: eof,
                                source,
                                current: prepared.terminal_at(local_index),
                            },
                        )
                    {
                        branch.pending_automatic_semicolon = true;
                        branch.automatic_semicolon_attempted = true;
                        ActionSelection::Retry
                    } else if let Some((synchronized, target)) = recovery_insertion_shift(
                        table,
                        binding,
                        state,
                        lookahead,
                        branch.token_index,
                        &branch.missing_attempts,
                        profile.as_deref_mut(),
                    ) {
                        if !budget.recovery_attempt() || !budget.token(0) {
                            return Err("resource_limit");
                        }
                        let position = prepared
                            .terminal_at(local_index)
                            .map_or(source.len() as u32, |(_, token)| token.span.start);
                        let missing_depth = branch.states.len() as u32;
                        entry_peak_depth = entry_peak_depth.max(missing_depth);
                        if !budget.check_logical_depth(missing_depth) {
                            return Err("resource_limit");
                        }
                        branch.states.push(target);
                        branch.values.push(BoundValue {
                            child: BoundChild::Tree(GreenChild::Token(GreenToken::new(
                                binding.recovery.missing_token_kind,
                                0,
                                binding.recovery.missing_token_flags | TokenFlags::SYNTHETIC,
                            ))),
                            leading: GreenTrivia::Empty,
                        });
                        branch.missing_attempts.push((state, branch.token_index));
                        if synchronized && binding.reports_sync_token_as_unexpected(lookahead) {
                            if let Some((_, token)) = prepared.terminal_at(local_index) {
                                branch.recovery_diagnostics.push(CoreDiagnostic::new(
                                    DiagnosticKind::UnexpectedToken,
                                    token.span,
                                ));
                            } else {
                                branch.missing_positions.push(position);
                            }
                        } else if synchronized {
                            branch.missing_positions.push(position);
                        } else if let Some((_, token)) = prepared.terminal_at(local_index) {
                            branch.recovery_diagnostics.push(CoreDiagnostic::new(
                                DiagnosticKind::MissingToken,
                                token.span,
                            ));
                        } else {
                            branch.missing_positions.push(position);
                        }
                        if let Some(profile) = profile.as_deref_mut() {
                            profile.observe_stack(branch.states.len(), branch.values.len());
                        }
                        budget.mark_recovered();
                        ActionSelection::Retry
                    } else if let Some(salvage) = salvage.as_deref_mut()
                        && accepted.is_empty()
                        && branches.is_empty()
                        && let Some(prefix) = take_salvaged_prefix(&mut branch)
                    {
                        *salvage = Some(prefix);
                        return Err("salvaged_prefix");
                    } else {
                        ActionSelection::Yield
                    }
                }
            };
            let (action, constant_goto) = match selection {
                ActionSelection::Action(action, constant_goto) => (action, constant_goto),
                ActionSelection::Retry => {
                    after_transparent = false;
                    continue 'branch;
                }
                ActionSelection::Yield => break 'branch,
            };
            match action {
                Action::Shift(target) => {
                    if branch.pending_automatic_semicolon {
                        let Some(token) = coretree_asi::synthetic_semicolon(
                            binding.automatic_semicolon(),
                            binding,
                        ) else {
                            return Err("automatic_semicolon_terminal_missing");
                        };
                        if !budget.token(0) {
                            return Err("resource_limit");
                        }
                        let shift_depth = branch.states.len() as u32;
                        entry_peak_depth = entry_peak_depth.max(shift_depth);
                        if !budget.check_logical_depth(shift_depth) {
                            return Err("resource_limit");
                        }
                        branch.states.push(target);
                        branch.values.push(BoundValue {
                            child: BoundChild::Tree(GreenChild::Token(token)),
                            leading: GreenTrivia::Empty,
                        });
                        branch.last_terminal =
                            binding.automatic_semicolon().map(|policy| policy.terminal);
                        branch.pending_automatic_semicolon = false;
                        branch.shift_boundary = true;
                        if let Some(profile) = profile.as_deref_mut() {
                            profile.observe_stack(branch.states.len(), branch.values.len());
                        }
                        after_transparent = false;
                        continue 'branch;
                    }
                    let Some((terminal, token)) = prepared.terminal_at(local_index) else {
                        break 'branch;
                    };
                    if terminal != raw_lookahead {
                        return Err("generated_lookahead_mismatch");
                    }
                    let Some(terminal_binding) = binding.terminal(terminal) else {
                        return Err("terminal_binding_missing");
                    };
                    let shift_depth = branch.states.len() as u32;
                    entry_peak_depth = entry_peak_depth.max(shift_depth);
                    if !budget.check_logical_depth(shift_depth) {
                        return Err("resource_limit");
                    }
                    branch.states.push(target);
                    let is_error_token = token.flags.contains(TokenFlags::ERROR);
                    branch.values.push(BoundValue {
                        child: BoundChild::Tree(GreenChild::Token(GreenToken::new(
                            terminal_binding.token_kind,
                            token.width(),
                            token.flags,
                        ))),
                        leading: prepared.leading_at(local_index),
                    });
                    if is_error_token {
                        branch.recovery_diagnostics.push(CoreDiagnostic::new(
                            DiagnosticKind::UnexpectedToken,
                            token.span,
                        ));
                        budget.mark_recovered();
                    }
                    branch.last_terminal = Some(terminal);
                    branch.automatic_semicolon_attempted = false;
                    branch.token_index += 1;
                    local_index += 1;
                    raw_lookahead = prepared
                        .terminal_at(local_index)
                        .map_or(eof, |(terminal, _)| terminal);
                    raw_has_contextual = !table.contextual_alternatives(raw_lookahead).is_empty();
                    branch.shift_boundary = true;
                    if let Some(profile) = profile.as_deref_mut() {
                        profile.observe_stack(branch.states.len(), branch.values.len());
                    }
                    after_transparent = false;
                    continue 'branch;
                }
                Action::Reduce(production) => {
                    let transparent = binding.is_transparent_production(production);
                    if transparent {
                        transparent_reduction(
                            table,
                            production,
                            constant_goto,
                            &mut branch,
                            profile.as_deref_mut(),
                        )?;
                        apply_transparent_tail_from_reduce(
                            table,
                            binding,
                            &mut branch,
                            production,
                            lookahead,
                            budget,
                            profile.as_deref_mut(),
                            &mut transparent_tail_cache,
                            transparent_tail_enabled,
                            pending_fused.is_none(),
                        )?;
                    } else {
                        reduce_branch(
                            table,
                            binding,
                            production,
                            constant_goto,
                            &mut branch,
                            prepared.trailing(),
                            budget,
                            profile.as_deref_mut(),
                            &mut entry_peak_depth,
                        )?;
                    }
                    after_transparent = transparent;
                    continue 'branch;
                }
                Action::Accept => {
                    if branch.token_index != total_terminals || lookahead != eof {
                        break 'branch;
                    }
                    if branch.values.len() != 1 {
                        return Err("generated_accept_stack_mismatch");
                    }
                    let value = branch
                        .values
                        .pop()
                        .ok_or("generated_accept_missing_value")?;
                    if !value.leading.is_empty() {
                        return Err("entry_leading_trivia_not_attached");
                    }
                    let child = match value.child {
                        BoundChild::Tree(child) => child,
                        BoundChild::Sequence(sequence) => sequence.into_tree(),
                        BoundChild::SequenceEmpty | BoundChild::SequenceOne(_) => {
                            return Err("entry_result_not_node");
                        }
                    };
                    let GreenChild::Node { node, .. } = child else {
                        return Err("entry_result_not_node");
                    };
                    if node.kind != binding.entry_kind {
                        return Err("entry_result_kind_mismatch");
                    }
                    accepted.push(AcceptedBranch {
                        node,
                        missing_positions: branch.missing_positions,
                        recovery_diagnostics: branch.recovery_diagnostics,
                    });
                    if accepted.len().saturating_add(branches.len()) > max_branches {
                        budget.mark_status(ParseStatus::ResourceExceeded("max_glr_branches"));
                        return Err("max_glr_branches");
                    }
                    break 'branch;
                }
            }
        }
    }

    if accepted.len() > 1 {
        let has_clean = accepted.iter().any(|branch| {
            branch.missing_positions.is_empty() && branch.recovery_diagnostics.is_empty()
        });
        if has_clean {
            accepted.retain(|branch| {
                branch.missing_positions.is_empty() && branch.recovery_diagnostics.is_empty()
            });
        }
    }
    match accepted.len() {
        1 => Ok(accepted
            .pop()
            .expect("one accepted branch")
            .into_outcome(None)),
        0 => {
            let Some(full_input) = input else {
                return Err("trusted_suffix_requires_full_input");
            };
            recover_entry(binding, spec, full_input, budget, false, true)
        }
        _ => {
            let Some(full_input) = input else {
                return Err("trusted_suffix_requires_full_input");
            };
            let span = input_span(full_input);
            let nodes = accepted
                .iter()
                .map(|branch| Arc::clone(&branch.node))
                .collect();
            let mut forest = AmbiguityForest::new(span, nodes)
                .map_err(|_| "invalid_generated_ambiguity_forest")?;
            if let Some(index) = resolver.and_then(|resolver| resolver.select(&forest)) {
                forest
                    .select(index)
                    .map_err(|_| "invalid_ambiguity_resolution")?;
                Ok(accepted[index].clone().into_outcome(Some(forest)))
            } else {
                let mut outcome = recover_entry(binding, spec, full_input, budget, true, false)?;
                outcome.ambiguity = Some(forest);
                Ok(outcome)
            }
        }
    }
}
