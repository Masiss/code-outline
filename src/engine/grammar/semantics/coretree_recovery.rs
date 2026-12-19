//! Lossless panic recovery for generated CoreTree entries.

use super::coretree_binding::GrammarSchemaBinding;
use super::coretree_input::BoundInputToken;
use super::coretree_types::BoundEntryOutcome;
use crate::engine::budget::ParseBudget;
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind, ParseStatus};
use crate::engine::schema::{LanguageSpec, NodeFlags, TokenFlags};
use crate::engine::tree::{GreenChild, GreenNode, GreenToken};
use crate::span::Span;
use std::sync::Arc;

/// Preserve an item that could not be mapped into generated terminals. This
/// lets a grammar frontend recover at its already-established item boundary.
pub fn recover_unmapped_entry(
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
    input: &[BoundInputToken],
    budget: &mut ParseBudget,
) -> Result<BoundEntryOutcome, &'static str> {
    if !budget.tokens(input.len() as u64) {
        return Err("resource_limit");
    }
    validate_recovery_binding(binding, spec)?;
    recover_entry_unchecked(binding, spec, input, budget, false, true)
}

pub(super) fn input_span(input: &[BoundInputToken]) -> Span {
    match (input.first(), input.last()) {
        (Some(first), Some(last)) => Span::new(first.token.span.start, last.token.span.end),
        _ => Span::new(0, 0),
    }
}

fn validate_recovery_binding(
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
) -> Result<(), &'static str> {
    if binding.language_id != spec.id
        || binding.grammar_schema_version != spec.grammar_schema_version
        || binding.node_schema_version != spec.node_schema_version
        || binding.frontend_contract_version != spec.frontend_contract_version
        || spec.node_name(binding.entry_kind).is_none()
        || spec.node_name(binding.recovery.error_node_kind).is_none()
        || spec.token_name(binding.recovery.error_token_kind).is_none()
        || !binding.recovery.error_node_flags.contains(NodeFlags::ERROR)
        || !binding
            .recovery
            .error_token_flags
            .contains(TokenFlags::ERROR)
    {
        return Err("grammar_recovery_binding_mismatch");
    }
    Ok(())
}

/// Recover an entry that already passed [`ValidatedEntry`] validation.
pub(super) fn recover_entry(
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
    input: &[BoundInputToken],
    budget: &mut ParseBudget,
    ambiguous: bool,
    charge_recovery: bool,
) -> Result<BoundEntryOutcome, &'static str> {
    recover_entry_unchecked(binding, spec, input, budget, ambiguous, charge_recovery)
}

fn recover_entry_unchecked(
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
    input: &[BoundInputToken],
    budget: &mut ParseBudget,
    ambiguous: bool,
    charge_recovery: bool,
) -> Result<BoundEntryOutcome, &'static str> {
    if charge_recovery && !budget.recovery_attempt() {
        return Err("resource_limit");
    }
    if !budget.node() {
        return Err("resource_limit");
    }
    let mut flags = binding.recovery.error_node_flags;
    if ambiguous {
        flags |= NodeFlags::PARTIAL;
    } else {
        flags |= NodeFlags::RECOVERED;
    }
    if binding.entry_kind != spec.root_kind {
        flags |= NodeFlags::TOP_ITEM;
    }
    let mut width = 0u32;
    let mut children = Vec::with_capacity(input.len());
    for item in input {
        let token = item.token;
        let (kind, token_flags) = if token.is_trivia() {
            (token.kind, token.flags)
        } else {
            (
                binding.recovery.error_token_kind,
                token.flags | binding.recovery.error_token_flags,
            )
        };
        width = width
            .checked_add(token.width())
            .ok_or("recovery_event_sink_rejected")?;
        children.push(GreenChild::Token(GreenToken::new(
            kind,
            token.width(),
            token_flags,
        )));
    }
    let token_count = children.len() as u32;
    let node = Arc::new(GreenNode {
        kind: binding.recovery.error_node_kind,
        width,
        token_count,
        flags,
        children: children.into(),
    });
    let span = input_span(input);
    let (status, kind) = if ambiguous {
        (
            ParseStatus::Partial("ambiguous_generated_parse"),
            DiagnosticKind::Ambiguity,
        )
    } else {
        (ParseStatus::Recovered, DiagnosticKind::Recovery)
    };
    Ok(BoundEntryOutcome {
        node,
        ambiguity: None,
        status,
        diagnostics: vec![CoreDiagnostic::new(kind, span)],
    })
}
