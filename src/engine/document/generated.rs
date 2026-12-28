//! Generated-language whole-document execution hooks and recovery/prefix
//! helpers. See the parent [`super`] module for ownership boundaries.

use super::generated_validation::all_trivia_document;
use crate::engine::budget::ParseBudget;
use crate::engine::diagnostics::{CoreDiagnostic, ParseStatus};
use crate::engine::grammar::TerminalId;
use crate::engine::grammar::lr::ParseTable;
use crate::engine::grammar::runtime::compact_fused::FusedSemanticTables;
use crate::engine::grammar::semantics::coretree_binding::{GrammarSchemaBinding, ValidatedEntry};
use crate::engine::grammar::semantics::coretree_parser::{
    BoundEntryOutcome, CleanEntryOutcome, parse_bound_entry_fused_clean,
    parse_bound_entry_projected_clean,
};
use crate::engine::lex::LosslessToken;
use crate::engine::parse_plan::{DocumentParse, ParsePlan};
use crate::engine::schema::{LanguageSpec, NodeFlags, TokenKindId};
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub(crate) struct GeneratedDocumentContext<'a> {
    pub(crate) entry: ValidatedEntry<'a>,
    pub(crate) fused: &'a FusedSemanticTables,
}

/// Language hooks for generated whole-document parsing. Implementations own
/// only language-specific mapping and projection; orchestration, validation of
/// whole-document outcomes, accounting, and recovery/prefix decisions stay in
/// this module.
#[cfg(feature = "grammar-dev")]
pub(crate) trait GeneratedDocumentLanguage {
    fn context(&self) -> GeneratedDocumentContext<'_>;

    fn map_terminal(&self, source: &str, token: LosslessToken) -> Option<TerminalId>;

    fn validation_diagnostics(
        &self,
        _source: &str,
        _tokens: &[LosslessToken],
    ) -> Vec<CoreDiagnostic> {
        Vec::new()
    }

    fn cut_ranges(&self, _source: &str, _tokens: &[LosslessToken]) -> Vec<(usize, usize)> {
        Vec::new()
    }

    fn synthetic_kind(&self) -> TokenKindId {
        0
    }

    fn apply_projection(
        &self,
        _plan: ParsePlan,
        _node: Arc<GreenNode>,
        _tokens: &[LosslessToken],
        _cut_spans: &[Span],
        _cuts: &[(usize, usize)],
    ) -> Result<Arc<GreenNode>, &'static str> {
        Err("projection_not_supported")
    }
}

/// Parse one generated whole document according to `plan`: full-syntax plans
/// use clean/recovered/prefix handling, projected plans collapse language cuts
/// and return only a clean complete root; any dirty/ambiguous/mismatched result
/// returns `None` so the canonical item/session driver keeps ownership.
#[cfg(feature = "grammar-dev")]
pub(crate) fn parse_generated_document_with<L: GeneratedDocumentLanguage>(
    language: &L,
    source: &str,
    tokens: &[LosslessToken],
    plan: ParsePlan,
    budget: &mut ParseBudget,
) -> Option<Result<DocumentParse, &'static str>> {
    if tokens.is_empty() {
        return None;
    }
    if tokens.iter().all(|token| token.is_trivia()) {
        if plan != ParsePlan::FullSyntax {
            return None;
        }
        return all_trivia_document(language, source, tokens, budget).map(Ok);
    }
    match plan {
        ParsePlan::FullSyntax => parse_full_document(language, source, tokens, budget),
        ParsePlan::Surface | ParsePlan::Outline => {
            parse_projected_document(language, source, tokens, plan, budget)
        }
    }
}

#[cfg(feature = "grammar-dev")]
fn parse_full_document<L: GeneratedDocumentLanguage>(
    language: &L,
    source: &str,
    tokens: &[LosslessToken],
    budget: &mut ParseBudget,
) -> Option<Result<DocumentParse, &'static str>> {
    let context = language.context();
    let entry = context.entry;
    let clean =
        parse_bound_entry_fused_clean(entry, source, tokens, budget, context.fused, |token| {
            language.map_terminal(source, token)
        })
        .ok()?;
    let outcome = match clean {
        CleanEntryOutcome::Prefix {
            children,
            width,
            diagnostics,
        } => {
            return prefix_document(children, width, diagnostics, tokens, budget).map(Ok);
        }
        CleanEntryOutcome::Complete(outcome) => outcome,
    };
    if is_clean_complete(&outcome, entry.binding.entry_kind, source) {
        let validation = language.validation_diagnostics(source, tokens);
        if !validation.is_empty() {
            let mut children: Vec<GreenChild> = outcome.node.children.iter().cloned().collect();
            let ranges = child_ranges(&children)?;
            for diagnostic in &validation {
                let start = diagnostic.span.start;
                let end = diagnostic.span.end;
                if let Some(index) =
                    ranges
                        .iter()
                        .enumerate()
                        .find_map(|(index, (child_start, child_end))| {
                            (*child_start <= start
                                && end <= *child_end
                                && matches!(children[index], GreenChild::Node { .. }))
                            .then_some(index)
                        })
                    && let GreenChild::Node { node, .. } = &mut children[index]
                {
                    *node = mark_recovered_item(Arc::clone(node));
                }
            }
            let kept = retained_diagnostics(&validation, budget);
            budget.record_reparsed_tokens(tokens.len() as u64);
            budget.record_reparsed_bytes(source.len() as u64);
            return Some(Ok(DocumentParse {
                children,
                diagnostics: kept,
                ambiguity_forests: Vec::new(),
                status: ParseStatus::Recovered,
                resume_token: None,
            }));
        }
        return Some(Ok(complete_document(
            outcome.node,
            entry.binding.entry_kind,
            source,
            tokens,
            budget,
        )?));
    }
    if let Some(document) =
        full_recovered_document(&outcome, entry.binding.entry_kind, source, tokens, budget)
    {
        return Some(Ok(document));
    }
    let (children, width) = recovered_clean_prefix(&outcome, entry.binding.entry_kind, tokens)?;
    prefix_document(children, width, Vec::new(), tokens, budget).map(Ok)
}

#[cfg(feature = "grammar-dev")]
fn parse_projected_document<L: GeneratedDocumentLanguage>(
    language: &L,
    source: &str,
    tokens: &[LosslessToken],
    plan: ParsePlan,
    budget: &mut ParseBudget,
) -> Option<Result<DocumentParse, &'static str>> {
    let context = language.context();
    let entry = context.entry;
    let cuts = language.cut_ranges(source, tokens);
    let has_cuts = !cuts.is_empty();
    let outcome = if has_cuts {
        parse_bound_entry_projected_clean(
            entry,
            source,
            tokens,
            budget,
            context.fused,
            |token| language.map_terminal(source, token),
            &cuts,
            language.synthetic_kind(),
        )
        .ok()?
    } else {
        match parse_bound_entry_fused_clean(entry, source, tokens, budget, context.fused, |token| {
            language.map_terminal(source, token)
        })
        .ok()?
        {
            CleanEntryOutcome::Complete(outcome) => outcome,
            CleanEntryOutcome::Prefix { .. } => return None,
        }
    };
    if !is_complete_outcome(&outcome, entry.binding.entry_kind, source) {
        return None;
    }
    let node = if has_cuts {
        let cut_spans = projected_cut_spans(tokens, &cuts);
        language
            .apply_projection(plan, outcome.node, tokens, &cut_spans, &cuts)
            .ok()?
    } else {
        outcome.node
    };
    Some(Ok(complete_document(
        node,
        entry.binding.entry_kind,
        source,
        tokens,
        budget,
    )?))
}

#[cfg(feature = "grammar-dev")]
fn is_clean_complete(outcome: &BoundEntryOutcome, entry_kind: u16, source: &str) -> bool {
    is_complete_outcome(outcome, entry_kind, source)
        && outcome.status == ParseStatus::Complete
        && outcome.diagnostics.is_empty()
        && outcome.ambiguity.is_none()
}

#[cfg(feature = "grammar-dev")]
fn is_complete_outcome(outcome: &BoundEntryOutcome, entry_kind: u16, source: &str) -> bool {
    outcome.status == ParseStatus::Complete
        && outcome.diagnostics.is_empty()
        && outcome.ambiguity.is_none()
        && outcome.node.kind == entry_kind
        && outcome.node.width as usize == source.len()
}

#[cfg(feature = "grammar-dev")]
fn projected_cut_spans(tokens: &[LosslessToken], cuts: &[(usize, usize)]) -> Vec<Span> {
    let mut spans = Vec::with_capacity(cuts.len());
    for &(start, end) in cuts {
        let Some(open) = start.checked_sub(1).and_then(|index| tokens.get(index)) else {
            spans.clear();
            break;
        };
        let Some(close) = tokens.get(end) else {
            spans.clear();
            break;
        };
        let span = Span::new(open.span.start, close.span.end);
        if span.start >= span.end {
            spans.clear();
            break;
        }
        spans.push(span);
    }
    spans
}

#[cfg(feature = "grammar-dev")]
fn complete_document(
    node: Arc<GreenNode>,
    entry_kind: u16,
    source: &str,
    tokens: &[LosslessToken],
    budget: &mut ParseBudget,
) -> Option<DocumentParse> {
    if node.kind != entry_kind || node.width as usize != source.len() {
        return None;
    }
    let children: Vec<GreenChild> = node.children.iter().cloned().collect();
    let direct_trivia = children
        .iter()
        .filter(|child| matches!(child, GreenChild::Token(_)))
        .count() as u64;
    let reparsed_tokens = (tokens.len() as u64).saturating_sub(direct_trivia);
    budget.record_reparsed_tokens(reparsed_tokens);
    budget.record_reparsed_bytes(source.len() as u64);
    Some(DocumentParse {
        children,
        diagnostics: Vec::new(),
        ambiguity_forests: Vec::new(),
        status: ParseStatus::Complete,
        resume_token: None,
    })
}

#[cfg(feature = "grammar-dev")]
fn child_ranges(children: &[GreenChild]) -> Option<Vec<(u32, u32)>> {
    let mut ranges = Vec::with_capacity(children.len());
    let mut offset = 0u32;
    for child in children {
        let width = match child {
            GreenChild::Token(token) => token.width,
            GreenChild::Node { node, .. } => node.width,
        };
        let end = offset.checked_add(width)?;
        ranges.push((offset, end));
        offset = end;
    }
    Some(ranges)
}

/// Stamp recovered flags on top-level item children containing diagnostics.
/// Diagnostic containment, deduplication order, and failure on out-of-range
/// diagnostics are shared by full recovered documents and resumable prefixes.
#[cfg(feature = "grammar-dev")]
fn stamp_recovered_items(
    children: &mut [GreenChild],
    ranges: &[(u32, u32)],
    diagnostics: &[CoreDiagnostic],
) -> Option<()> {
    let mut recovered_indices = Vec::new();
    for diagnostic in diagnostics {
        let start = diagnostic.span.start;
        let end = diagnostic.span.end;
        let index = ranges
            .iter()
            .enumerate()
            .find_map(|(index, (child_start, child_end))| {
                (*child_start <= start
                    && end <= *child_end
                    && matches!(children[index], GreenChild::Node { .. }))
                .then_some(index)
            })?;
        if !recovered_indices.contains(&index) {
            recovered_indices.push(index);
        }
    }
    for index in recovered_indices {
        if let GreenChild::Node { node, .. } = &mut children[index] {
            *node = mark_recovered_item(Arc::clone(node));
        }
    }
    Some(())
}

#[cfg(feature = "grammar-dev")]
pub(super) fn retained_diagnostics(
    diagnostics: &[CoreDiagnostic],
    budget: &mut ParseBudget,
) -> Vec<CoreDiagnostic> {
    let mut kept = Vec::new();
    for diagnostic in diagnostics {
        if budget.diagnostic_slot() {
            kept.push(*diagnostic);
        }
    }
    kept
}

#[cfg(feature = "grammar-dev")]
fn raw_resume_index(tokens: &[LosslessToken], width: u32) -> Option<usize> {
    if width == 0 {
        return None;
    }
    let mut offset = 0u32;
    for (index, token) in tokens.iter().enumerate() {
        if offset == width {
            return (index > 0 && index < tokens.len() && token.span.start == width)
                .then_some(index);
        }
        if token.span.start != offset {
            return None;
        }
        offset = offset.checked_add(token.width())?;
    }
    None
}

#[cfg(feature = "grammar-dev")]
fn record_prefix_accounting(
    budget: &mut ParseBudget,
    tokens: &[LosslessToken],
    resume: usize,
    children: &[GreenChild],
    width: u32,
    prefix_recovery_tokens: u64,
) {
    let direct_trivia = children
        .iter()
        .filter(|child| matches!(child, GreenChild::Token(_)))
        .count() as u64;
    let reparsed_tokens = (resume as u64).saturating_sub(direct_trivia);
    budget.record_reparsed_tokens(reparsed_tokens);
    budget.record_reparsed_bytes(u64::from(width));
    let extra_tokens = budget.counters().tokens.saturating_sub(tokens.len() as u64);
    let suffix_tokens = tokens.len().saturating_sub(resume) as u64;
    let suffix_recovery_tokens = extra_tokens.saturating_sub(prefix_recovery_tokens);
    budget.release_token_slots(suffix_tokens.saturating_add(suffix_recovery_tokens));
}

#[cfg(feature = "grammar-dev")]
fn prefix_document(
    mut children: Vec<GreenChild>,
    width: u32,
    prefix_diagnostics: Vec<CoreDiagnostic>,
    tokens: &[LosslessToken],
    budget: &mut ParseBudget,
) -> Option<DocumentParse> {
    let resume = raw_resume_index(tokens, width)?;
    let ranges = child_ranges(&children)?;
    if ranges.last().map_or(0, |(_, end)| *end) != width {
        return None;
    }
    stamp_recovered_items(&mut children, &ranges, &prefix_diagnostics)?;
    let kept_diagnostics = retained_diagnostics(&prefix_diagnostics, budget);
    let status = if prefix_diagnostics.is_empty() {
        ParseStatus::Complete
    } else {
        ParseStatus::Recovered
    };
    record_prefix_accounting(
        budget,
        tokens,
        resume,
        &children,
        width,
        prefix_diagnostics.len() as u64,
    );
    Some(DocumentParse {
        children,
        diagnostics: kept_diagnostics,
        ambiguity_forests: Vec::new(),
        status,
        resume_token: Some(resume),
    })
}

#[cfg(feature = "grammar-dev")]
fn full_recovered_document(
    outcome: &BoundEntryOutcome,
    entry_kind: u16,
    source: &str,
    tokens: &[LosslessToken],
    budget: &mut ParseBudget,
) -> Option<DocumentParse> {
    if outcome.status != ParseStatus::Recovered
        || outcome.ambiguity.is_some()
        || outcome.diagnostics.is_empty()
        || outcome.node.kind != entry_kind
    {
        return None;
    }
    if outcome.node.width as usize != source.len() {
        return None;
    }
    let mut children: Vec<GreenChild> = outcome.node.children.iter().cloned().collect();
    let ranges = child_ranges(&children)?;
    if ranges.last().map_or(0, |(_, end)| *end) as usize != source.len() {
        return None;
    }
    stamp_recovered_items(&mut children, &ranges, &outcome.diagnostics)?;
    let kept_diagnostics = retained_diagnostics(&outcome.diagnostics, budget);
    let direct_trivia = children
        .iter()
        .filter(|child| matches!(child, GreenChild::Token(_)))
        .count() as u64;
    let reparsed_tokens = (tokens.len() as u64).saturating_sub(direct_trivia);
    budget.record_reparsed_tokens(reparsed_tokens);
    budget.record_reparsed_bytes(source.len() as u64);
    Some(DocumentParse {
        children,
        diagnostics: kept_diagnostics,
        ambiguity_forests: Vec::new(),
        status: ParseStatus::Recovered,
        resume_token: None,
    })
}

#[cfg(feature = "grammar-dev")]
fn mark_recovered_item(mut node: Arc<GreenNode>) -> Arc<GreenNode> {
    let added = NodeFlags::TOP_ITEM | NodeFlags::RECOVERED;
    if node.flags.contains(added) {
        return node;
    }
    if let Some(inner) = Arc::get_mut(&mut node) {
        inner.flags |= added;
        return node;
    }
    Arc::new(GreenNode::new(
        node.kind,
        node.width,
        node.flags | added,
        node.children.clone(),
    ))
}

#[cfg(feature = "grammar-dev")]
fn recovered_clean_prefix(
    outcome: &BoundEntryOutcome,
    entry_kind: u16,
    tokens: &[LosslessToken],
) -> Option<(Vec<GreenChild>, u32)> {
    if outcome.status != ParseStatus::Recovered
        || outcome.ambiguity.is_some()
        || outcome.diagnostics.is_empty()
        || outcome.node.kind != entry_kind
    {
        return None;
    }
    let diagnostic_start = outcome
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.span.start)
        .min()?;
    let mut offset = 0u32;
    let mut last_node = None;
    let mut cut = None;
    for (index, child) in outcome.node.children.iter().enumerate() {
        let width = match child {
            GreenChild::Token(token) => token.width,
            GreenChild::Node { node, .. } => node.width,
        };
        let end = offset.checked_add(width)?;
        if matches!(child, GreenChild::Node { .. }) {
            last_node = Some((index, offset));
            if diagnostic_start <= end {
                cut = Some((index, offset));
                break;
            }
        }
        offset = end;
    }
    let (cut_index, prefix_width) = cut.or(last_node)?;
    if cut_index == 0 || prefix_width == 0 {
        return None;
    }
    if outcome
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.span.start < prefix_width)
    {
        return None;
    }
    let prefix: Vec<GreenChild> = outcome.node.children[..cut_index].to_vec();
    let mut total = 0u32;
    for child in &prefix {
        total = total.checked_add(match child {
            GreenChild::Token(token) => token.width,
            GreenChild::Node { node, .. } => node.width,
        })?;
    }
    if total != prefix_width {
        return None;
    }
    // Validate the source boundary before returning a resumable prefix.
    raw_resume_index(tokens, prefix_width)?;
    Some((prefix, prefix_width))
}

/// Shared whole-document program-entry parsing for generated LR grammars.
///
/// This compatibility entry point preserves the closure-based public API for
/// full-syntax callers; generated frontends route both plans through
/// [`GeneratedDocumentLanguage`] and [`parse_generated_document_with`].
#[cfg(feature = "grammar-dev")]
#[allow(clippy::too_many_arguments)]
pub fn parse_generated_document<F>(
    table: &ParseTable,
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
    source: &str,
    tokens: &[LosslessToken],
    plan: ParsePlan,
    budget: &mut ParseBudget,
    fused: &FusedSemanticTables,
    terminal_for: F,
) -> Option<Result<DocumentParse, &'static str>>
where
    F: FnMut(LosslessToken) -> Option<TerminalId>,
{
    if plan != ParsePlan::FullSyntax {
        return None;
    }
    struct ClosureLanguage<'a, F> {
        context: GeneratedDocumentContext<'a>,
        terminal_for: std::cell::RefCell<F>,
    }
    impl<F: FnMut(LosslessToken) -> Option<TerminalId>> GeneratedDocumentLanguage
        for ClosureLanguage<'_, F>
    {
        fn context(&self) -> GeneratedDocumentContext<'_> {
            self.context
        }

        fn map_terminal(&self, _source: &str, token: LosslessToken) -> Option<TerminalId> {
            (self.terminal_for.borrow_mut())(token)
        }
    }
    let entry = ValidatedEntry::validate(table, binding, spec).ok()?;
    let language = ClosureLanguage {
        context: GeneratedDocumentContext { entry, fused },
        terminal_for: std::cell::RefCell::new(terminal_for),
    };
    parse_generated_document_with(&language, source, tokens, plan, budget)
}
