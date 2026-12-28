//! Resume, verification and checkpointed entry-driver paths for
//! `coretree_checkpoint` (split by responsibility to keep modules bounded).

use super::{CheckpointRecorder, EntryCheckpoint, TrustedEvidenceSource, decode_varint};
use crate::engine::budget::ParseBudget;
use crate::engine::grammar::lr::ParseTable;
use crate::engine::grammar::runtime::compact_fused::FusedSemanticTables;
use crate::engine::grammar::semantics::coretree_binding::{GrammarSchemaBinding, ValidatedEntry};
use crate::engine::grammar::semantics::coretree_parser::{
    BoundAmbiguityResolver, BoundEntryOutcome, BoundInputToken, parse_prepared_entry,
    prepare_input, prepare_input_suffix,
};
use crate::engine::lex::LosslessToken;
use crate::engine::schema::LanguageSpec;

#[derive(Clone)]
pub struct CheckpointedEntryOutcome {
    pub outcome: BoundEntryOutcome,
    /// Requested checkpoints captured during this parse in ascending token
    /// order. Unreachable/filtered targets or non-contiguous evidence yield
    /// fewer (possibly zero) checkpoints.
    pub checkpoints: Vec<EntryCheckpoint>,
    pub resumed: bool,
    pub prefix_tokens_reused: usize,
    /// Logical parser actions executed by this call only (excluding the
    /// resumed prefix).
    pub actions_executed: u64,
}

enum ResumeRequest<'a> {
    None,
    Verified(&'a EntryCheckpoint),
    TrustedSuffix {
        checkpoint: &'a EntryCheckpoint,
        raw_tokens: &'a [LosslessToken],
        suffix_input: &'a [BoundInputToken],
    },
}

/// Parse one generated entry, optionally resuming from a validated prefix
/// checkpoint and/or recording checkpoints at the requested syntax-token
/// indices. Resumed trees must match a fresh full parse losslessly.
#[allow(clippy::too_many_arguments)]
pub fn parse_bound_entry_checkpointed(
    table: &ParseTable,
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
    source: &str,
    input: &[BoundInputToken],
    budget: &mut ParseBudget,
    resume: Option<&EntryCheckpoint>,
    record_at: &[usize],
) -> Result<CheckpointedEntryOutcome, &'static str> {
    let entry = ValidatedEntry::validate(table, binding, spec)?;
    let request = resume.map_or(ResumeRequest::None, ResumeRequest::Verified);
    parse_bound_entry_checkpointed_internal(
        entry, source, input, budget, request, record_at, None, None,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn parse_bound_entry_checkpointed_validated(
    entry: ValidatedEntry<'_>,
    source: &str,
    input: &[BoundInputToken],
    budget: &mut ParseBudget,
    resume: Option<&EntryCheckpoint>,
    record_at: &[usize],
    resolver: Option<&dyn BoundAmbiguityResolver>,
) -> Result<CheckpointedEntryOutcome, &'static str> {
    let request = resume.map_or(ResumeRequest::None, ResumeRequest::Verified);
    parse_bound_entry_checkpointed_internal(
        entry, source, input, budget, request, record_at, None, resolver,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn parse_bound_entry_checkpointed_fused(
    entry: ValidatedEntry<'_>,
    source: &str,
    input: &[BoundInputToken],
    budget: &mut ParseBudget,
    resume: Option<&EntryCheckpoint>,
    record_at: &[usize],
    fused: &FusedSemanticTables,
    resolver: Option<&dyn BoundAmbiguityResolver>,
) -> Result<CheckpointedEntryOutcome, &'static str> {
    let request = resume.map_or(ResumeRequest::None, ResumeRequest::Verified);
    parse_bound_entry_checkpointed_internal(
        entry,
        source,
        input,
        budget,
        request,
        record_at,
        Some(fused),
        resolver,
    )
}

/// Session-native suffix-only resume: the session maps only the suffix tokens
/// and supplies the full item raw-token slice for O(1) boundary checks. Parsing
/// that needs full-entry recovery/ambiguity returns
/// `trusted_suffix_requires_full_input` so the caller falls back to a fresh
/// full map+parse instead of risking partial-input recovery.
#[allow(clippy::too_many_arguments)]
pub(crate) fn parse_bound_entry_checkpointed_trusted_suffix(
    entry: ValidatedEntry<'_>,
    source: &str,
    raw_tokens: &[LosslessToken],
    suffix_input: &[BoundInputToken],
    budget: &mut ParseBudget,
    checkpoint: &EntryCheckpoint,
    record_at: &[usize],
    resolver: Option<&dyn BoundAmbiguityResolver>,
) -> Result<CheckpointedEntryOutcome, &'static str> {
    parse_bound_entry_checkpointed_internal(
        entry,
        source,
        &[],
        budget,
        ResumeRequest::TrustedSuffix {
            checkpoint,
            raw_tokens,
            suffix_input,
        },
        record_at,
        None,
        resolver,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn parse_bound_entry_checkpointed_trusted_suffix_fused(
    entry: ValidatedEntry<'_>,
    source: &str,
    raw_tokens: &[LosslessToken],
    suffix_input: &[BoundInputToken],
    budget: &mut ParseBudget,
    checkpoint: &EntryCheckpoint,
    record_at: &[usize],
    fused: &FusedSemanticTables,
    resolver: Option<&dyn BoundAmbiguityResolver>,
) -> Result<CheckpointedEntryOutcome, &'static str> {
    parse_bound_entry_checkpointed_internal(
        entry,
        source,
        &[],
        budget,
        ResumeRequest::TrustedSuffix {
            checkpoint,
            raw_tokens,
            suffix_input,
        },
        record_at,
        Some(fused),
        resolver,
    )
}

#[allow(clippy::too_many_arguments)]
fn parse_bound_entry_checkpointed_internal(
    entry: ValidatedEntry<'_>,
    source: &str,
    input: &[BoundInputToken],
    budget: &mut ParseBudget,
    resume: ResumeRequest<'_>,
    record_at: &[usize],
    fused: Option<&FusedSemanticTables>,
    resolver: Option<&dyn BoundAmbiguityResolver>,
) -> Result<CheckpointedEntryOutcome, &'static str> {
    let table = entry.table;
    let binding = entry.binding;
    let spec = entry.spec;
    let resume_checkpoint = match resume {
        ResumeRequest::None => None,
        ResumeRequest::Verified(checkpoint) | ResumeRequest::TrustedSuffix { checkpoint, .. } => {
            Some(checkpoint)
        }
    };
    let suffix_only = matches!(resume, ResumeRequest::TrustedSuffix { .. });
    let entry_baseline = budget.counters();
    let mut trusted_context: Option<TrustedEvidenceSource<'_>> = None;
    let prepared = match &resume {
        ResumeRequest::None => {
            if !budget.tokens(input.len() as u64) {
                return Err("resource_limit");
            }
            prepare_input(binding, spec, source, input)?
        }
        ResumeRequest::Verified(checkpoint) => {
            let checkpoint = *checkpoint;
            let split = verify_checkpoint(checkpoint, table, binding, spec, source, input)?;
            let prepared = prepare_input_suffix(
                binding,
                spec,
                source,
                &input[split..],
                checkpoint.token_index,
            )?;
            if !budget.apply_checkpoint_work(
                &checkpoint.work,
                checkpoint.evidence.input_tokens_reserved,
                input.len() as u64,
                source.len() as u64,
            ) {
                return Err("resource_limit");
            }
            trusted_context = Some(TrustedEvidenceSource::FullInput(input));
            prepared
        }
        ResumeRequest::TrustedSuffix {
            checkpoint,
            raw_tokens,
            suffix_input,
        } => {
            let checkpoint = *checkpoint;
            let raw_tokens = *raw_tokens;
            let suffix_input = *suffix_input;
            verify_trusted_suffix_boundary(
                checkpoint,
                table,
                binding,
                spec,
                source,
                raw_tokens,
                suffix_input,
            )?;
            let prepared =
                prepare_input_suffix(binding, spec, source, suffix_input, checkpoint.token_index)?;
            if !budget.apply_checkpoint_work(
                &checkpoint.work,
                checkpoint.evidence.input_tokens_reserved,
                raw_tokens.len() as u64,
                source.len() as u64,
            ) {
                return Err("resource_limit");
            }
            if let Some(prefix_terminals) =
                checkpoint.evidence.terminals.get(..checkpoint.token_index)
            {
                trusted_context = Some(TrustedEvidenceSource::Suffix {
                    raw_tokens,
                    suffix_input,
                    prefix_token_index: checkpoint.token_index,
                    prefix_terminals,
                    split: checkpoint.raw_token_count(),
                });
            }
            prepared
        }
    };
    let total_terminals = prepared
        .terminal_offset
        .saturating_add(prepared.terminals.len());
    let steps_before = budget.steps();
    let mut checkpoints: Vec<EntryCheckpoint> = Vec::new();
    let record = if record_at.is_empty() {
        None
    } else {
        let mut recorder =
            CheckpointRecorder::new(record_at, total_terminals, entry_baseline, &mut checkpoints);
        if let Some(context) = trusted_context {
            recorder = recorder.with_trusted(context);
        }
        (!recorder.is_empty()).then_some(recorder)
    };
    let initial_branch = resume_checkpoint.map(|checkpoint| {
        let mut branch = checkpoint.branch.clone();
        branch.shift_boundary = true;
        branch
    });
    let outcome = parse_prepared_entry(
        table,
        binding,
        spec,
        source,
        (!suffix_only).then_some(input),
        prepared,
        budget,
        resolver,
        None,
        fused,
        initial_branch,
        record,
        None,
    )?;
    let actions_executed = budget.steps().saturating_sub(steps_before);
    Ok(CheckpointedEntryOutcome {
        outcome,
        checkpoints,
        resumed: resume_checkpoint.is_some(),
        prefix_tokens_reused: resume_checkpoint.map_or(0, |checkpoint| checkpoint.token_index),
        actions_executed,
    })
}

fn verify_provenance(
    checkpoint: &EntryCheckpoint,
    table: &ParseTable,
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
) -> Result<(), &'static str> {
    let evidence = &checkpoint.evidence;
    if evidence.grammar_name != table.grammar_name
        || evidence.grammar_version != table.grammar_version
        || evidence.grammar_digest != table.grammar_digest
        || evidence.table_digest != table.table_digest
        || evidence.language_id != spec.id
        || evidence.language_id != binding.language_id
        || evidence.grammar_schema_version != spec.grammar_schema_version
        || evidence.node_schema_version != spec.node_schema_version
        || evidence.frontend_contract_version != spec.frontend_contract_version
    {
        return Err("checkpoint_provenance_mismatch");
    }
    Ok(())
}

fn verify_trusted_suffix_boundary(
    checkpoint: &EntryCheckpoint,
    table: &ParseTable,
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
    source: &str,
    raw_tokens: &[LosslessToken],
    suffix_input: &[BoundInputToken],
) -> Result<usize, &'static str> {
    verify_provenance(checkpoint, table, binding, spec)?;
    if checkpoint.token_index > checkpoint.evidence.terminals.len() {
        return Err("checkpoint_prefix_mismatch");
    }
    let split = checkpoint.raw_token_count();
    if split == 0 || split > raw_tokens.len() || suffix_input.len() != raw_tokens.len() - split {
        return Err("checkpoint_prefix_mismatch");
    }
    if let (Some(raw), Some(bound)) = (raw_tokens.get(split), suffix_input.first())
        && raw.span.start != bound.token.span.start
    {
        return Err("checkpoint_prefix_mismatch");
    }
    let prefix_len = checkpoint.prefix_len;
    let new_start = raw_tokens
        .first()
        .ok_or("checkpoint_prefix_mismatch")?
        .span
        .start;
    let new_prefix_end = new_start
        .checked_add(prefix_len)
        .ok_or("checkpoint_prefix_mismatch")?;
    if raw_tokens[split - 1].span.end != new_prefix_end {
        return Err("checkpoint_prefix_mismatch");
    }
    if split < raw_tokens.len() && raw_tokens[split].span.start < new_prefix_end {
        return Err("checkpoint_prefix_mismatch");
    }
    if source
        .get(new_start as usize..new_prefix_end as usize)
        .is_none()
    {
        return Err("checkpoint_prefix_mismatch");
    }
    Ok(split)
}

fn verify_checkpoint(
    checkpoint: &EntryCheckpoint,
    table: &ParseTable,
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
    source: &str,
    input: &[BoundInputToken],
) -> Result<usize, &'static str> {
    verify_provenance(checkpoint, table, binding, spec)?;
    let evidence = &checkpoint.evidence;
    if checkpoint.token_index > evidence.terminals.len() {
        return Err("checkpoint_prefix_mismatch");
    }
    let new_start = input.first().map_or(0, |item| item.token.span.start);
    let new_prefix_end = new_start
        .checked_add(checkpoint.prefix_len)
        .ok_or("checkpoint_prefix_mismatch")?;
    let old_source = evidence
        .source_prefix
        .get(..checkpoint.prefix_len as usize)
        .ok_or("checkpoint_prefix_mismatch")?;
    if source.get(new_start as usize..new_prefix_end as usize) != Some(old_source) {
        return Err("checkpoint_prefix_mismatch");
    }
    let stream = evidence
        .raw_tokens
        .get(..checkpoint.raw_evidence_bytes as usize)
        .ok_or("checkpoint_prefix_mismatch")?;
    let mut cursor = 0usize;
    let mut expected_offset = new_start;
    let mut input_index = 0usize;
    let mut terminals_seen = 0usize;
    while input_index < input.len() {
        let item = input[input_index];
        let token = item.token;
        if token.span.start >= new_prefix_end {
            break;
        }
        if token.span.end > new_prefix_end {
            return Err("checkpoint_token_boundary_mismatch");
        }
        if token.span.start != expected_offset {
            return Err("checkpoint_prefix_mismatch");
        }
        let kind = decode_varint(stream, &mut cursor).ok_or("checkpoint_prefix_mismatch")?;
        let flags = decode_varint(stream, &mut cursor).ok_or("checkpoint_prefix_mismatch")?;
        let width = decode_varint(stream, &mut cursor).ok_or("checkpoint_prefix_mismatch")?;
        if kind != u32::from(token.kind)
            || flags != u32::from(token.flags.0)
            || width != token.width()
        {
            return Err("checkpoint_prefix_mismatch");
        }
        if token.span.end
            != expected_offset
                .checked_add(width)
                .ok_or("checkpoint_prefix_mismatch")?
        {
            return Err("checkpoint_prefix_mismatch");
        }
        if token.is_trivia() {
            if item.terminal.is_some() || !spec.is_trivia_token(token.kind) || token.is_missing() {
                return Err("invalid_trivia_token");
            }
        } else {
            let terminal = item.terminal.ok_or("syntax_token_missing_terminal")?;
            let terminal_binding = binding
                .terminal(terminal)
                .ok_or("terminal_binding_missing")?;
            if terminal_binding.token_kind != token.kind
                || !token.flags.contains(terminal_binding.flags)
                || token.is_trivia()
            {
                return Err("terminal_token_mismatch");
            }
            let stored = evidence
                .terminals
                .get(terminals_seen)
                .copied()
                .ok_or("checkpoint_prefix_mismatch")?;
            if terminals_seen >= checkpoint.token_index || stored != terminal {
                return Err("checkpoint_prefix_mismatch");
            }
            terminals_seen += 1;
        }
        expected_offset = token.span.end;
        input_index += 1;
    }
    if expected_offset != new_prefix_end
        || cursor != stream.len()
        || terminals_seen != checkpoint.token_index
    {
        return Err("checkpoint_prefix_mismatch");
    }
    Ok(input_index)
}
