//! Shared generated frontend machinery for brace/semicolon languages
//! (M7 Rust and C#). Language modules supply schema, lexer, token kinds and
//! cut policy; the shared module owns item projection/protocol wiring so new
//! frontends reuse the canonical generated-document, recovery and checkpoint
//! paths rather than duplicating them.

use super::decl_scan::ScanItemConfig;
use super::simple_scan::scan_brace_item;
use crate::engine::budget::ParseBudget;
use crate::engine::document::{
    GeneratedDocumentContext, GeneratedDocumentLanguage, parse_generated_document_with,
};
use crate::engine::facts::DeclarationLowering;
use crate::engine::frontend::{DocumentParse, Frontend, ItemParse};
use crate::engine::frontends::generated as token_mapping;
use crate::engine::grammar::semantics::GeneratedArtifacts;
use crate::engine::grammar::semantics::coretree_parser::{
    BoundEntryOutcome, BoundInputToken, parse_bound_entry_fused_validated, recover_unmapped_entry,
};
use crate::engine::lex::{LexedSource, LosslessToken};
use crate::engine::lex_incremental::{IncrementalLex, LexDocument};
use crate::engine::parse_plan::ParsePlan;
use crate::engine::projection::{
    collapse_token_ranges, project_cut_fields_pruned_with_token_ranges,
    project_cut_fields_with_token_ranges,
};
use crate::engine::schema::{FieldId, LanguageSpec, NodeKindId, TokenKindId};
use crate::engine::source::Edit;
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;
use std::marker::PhantomData;
use std::sync::Arc;

/// Per-language policy consumed by the shared generated adapter.
pub(crate) trait SimpleGeneratedLanguage: Send + Sync + 'static {
    fn artifacts() -> &'static GeneratedArtifacts;
    /// Token kinds/words that open function/method bodies eligible for
    /// Surface/Outline projection. Empty means no additional cut markers.
    fn function_cut_markers() -> &'static [&'static str];
    /// Parent node kind names whose `body` field is the projected cut.
    fn cut_parent_kinds() -> &'static [&'static str];
    fn tokenize(source: &str) -> LexedSource;
    fn tokenize_document(source: &str) -> LexDocument;
    fn lex_incremental(
        old_source: &str,
        old: &LexDocument,
        edit: &Edit,
        new_source: &str,
    ) -> Result<IncrementalLex, &'static str>;
    fn synthetic_kind() -> TokenKindId;
    fn standalone_item_kind() -> Option<TokenKindId> {
        None
    }
    fn aggregate_needs_tail_semicolon() -> bool {
        false
    }
    /// C-style top-level macro invocations/statements end without a trailing
    /// semicolon or brace; recognize them as item boundaries.
    fn item_ends_after_macro_call() -> bool {
        false
    }

    fn declaration_lowering() -> Option<&'static dyn DeclarationLowering> {
        None
    }
    /// Language-owned roles for the shared structural body post-pass.
    fn structural_language() -> Option<&'static dyn super::structural::StructuralLanguage> {
        None
    }
    /// Synthetic type wrapper used only to recover member declarations when a
    /// grammar entry accepts whole compilation units but not bare members.
    fn recovery_member_wrapper() -> Option<(&'static str, &'static str)> {
        None
    }
    fn validation_diagnostics(
        _source: &str,
        _tokens: &[LosslessToken],
    ) -> Vec<crate::engine::diagnostics::CoreDiagnostic> {
        Vec::new()
    }
    fn local_validation_policy() -> Option<super::decl_validate::LocalValidationPolicy> {
        None
    }
    fn session_checkpoints_enabled() -> bool {
        false
    }
    fn member_container_kind_names() -> &'static [&'static str] {
        &[]
    }
    fn member_kind_names() -> &'static [&'static str] {
        &[]
    }
}
pub(crate) struct SimpleGeneratedFrontend<L: SimpleGeneratedLanguage> {
    marker: PhantomData<fn() -> L>,
}
impl<L: SimpleGeneratedLanguage> SimpleGeneratedFrontend<L> {
    pub(crate) const fn new() -> Self {
        Self {
            marker: PhantomData,
        }
    }
}

fn is_cut<L: SimpleGeneratedLanguage>(
    artifacts: &GeneratedArtifacts,
    parent: NodeKindId,
    field: FieldId,
) -> bool {
    artifacts.spec.field_name(field) == Some("body")
        && L::cut_parent_kinds()
            .iter()
            .any(|name| artifacts.node_kind(name) == parent)
}

pub(crate) fn map_tokens_with(
    artifacts: &GeneratedArtifacts,
    source: &str,
    tokens: &[LosslessToken],
) -> Result<Vec<BoundInputToken>, ()> {
    token_mapping::map_tokens_with(artifacts, source, tokens, |_, _| None)
}

fn map_terminal(artifacts: &GeneratedArtifacts, source: &str, token: LosslessToken) -> Option<u16> {
    token_mapping::map_token_with(artifacts, token, source, |_, _| None)
}

pub(crate) fn finalize_item<L: SimpleGeneratedLanguage>(
    _plan: ParsePlan,
    mut outcome: BoundEntryOutcome,
) -> Result<BoundEntryOutcome, &'static str> {
    let artifacts = L::artifacts();
    let statements = artifacts.node_kind("generated_statements");
    let wrappers = [artifacts.spec.root_kind, statements];
    loop {
        let wrapper = wrappers.contains(&outcome.node.kind);
        if wrapper
            && outcome.node.children.len() == 1
            && let GreenChild::Node {
                field: 0,
                node: child,
            } = &outcome.node.children[0]
        {
            outcome.node = Arc::clone(child);
            continue;
        }
        return Ok(outcome);
    }
}

pub(crate) fn finalize_full_item<L: SimpleGeneratedLanguage>(
    source: &str,
    raw: &[LosslessToken],
    budget: &mut ParseBudget,
    outcome: BoundEntryOutcome,
) -> Result<BoundEntryOutcome, &'static str> {
    let artifacts = L::artifacts();
    let mut outcome = super::simple_recovery::finalize_with_recovery::<L>(
        ParsePlan::FullSyntax,
        source,
        raw,
        budget,
        outcome,
    )?;
    if outcome.status == crate::engine::diagnostics::ParseStatus::Complete
        && outcome.diagnostics.is_empty()
        && outcome.ambiguity.is_none()
        && let Some(language) = L::structural_language()
    {
        let base = raw.first().map_or(0, |token| token.span.start);
        outcome.node = super::structural::transform_tree(
            source,
            artifacts.spec,
            outcome.node,
            base,
            language,
            budget,
        );
    }
    Ok(outcome)
}

pub(crate) fn parse_item<L: SimpleGeneratedLanguage>(
    source: &str,
    tokens: &[LosslessToken],
    start: usize,
    plan: ParsePlan,
    budget: &mut ParseBudget,
) -> Result<ItemParse, &'static str> {
    parse_item_with_validation::<L>(source, tokens, start, plan, budget, None)
}

fn parse_item_with_validation<L: SimpleGeneratedLanguage>(
    source: &str,
    tokens: &[LosslessToken],
    start: usize,
    plan: ParsePlan,
    budget: &mut ParseBudget,
    validation: Option<&[crate::engine::diagnostics::CoreDiagnostic]>,
) -> Result<ItemParse, &'static str> {
    let artifacts = L::artifacts();
    let structure = scan_brace_item(
        source,
        tokens,
        start,
        ScanItemConfig {
            collect_cuts: plan != ParsePlan::FullSyntax,
            cut_markers: L::function_cut_markers(),
            standalone_kind: L::standalone_item_kind(),
            aggregate_tail_enabled: L::aggregate_needs_tail_semicolon(),
            macro_style_items: L::item_ends_after_macro_call(),
        },
    );
    let end = structure.end;
    if end <= start || end > tokens.len() {
        return Err("simple_generated_item_boundary");
    }
    let raw = &tokens[start..end];
    let mut cut_tokens = Vec::new();
    let mut outcome = if plan == ParsePlan::FullSyntax {
        match map_tokens_with(artifacts, source, raw) {
            Ok(mapped) => parse_bound_entry_fused_validated(
                artifacts.validated_entry(),
                source,
                &mapped,
                budget,
                &artifacts.fused,
            )?,
            Err(()) => {
                let unmapped = raw
                    .iter()
                    .copied()
                    .map(|token| BoundInputToken {
                        terminal: None,
                        token,
                    })
                    .collect::<Vec<_>>();
                recover_unmapped_entry(&artifacts.binding, artifacts.spec, &unmapped, budget)?
            }
        }
    } else {
        let relative_cuts: Vec<(usize, usize)> = structure
            .cuts
            .iter()
            .map(|&(begin, finish)| (begin.saturating_sub(start), finish.saturating_sub(start)))
            .collect();
        let projected = if relative_cuts.is_empty() {
            map_tokens_with(artifacts, source, raw)
                .map(|input| (input, Vec::new()))
                .map_err(|()| "generated_projection_token_mapping")?
        } else {
            let collapsed = collapse_token_ranges(raw, &relative_cuts, L::synthetic_kind());
            (
                map_tokens_with(artifacts, source, &collapsed)
                    .map_err(|()| "generated_projection_token_mapping")?,
                relative_cuts,
            )
        };
        cut_tokens = projected.1;
        parse_bound_entry_fused_validated(
            artifacts.validated_entry(),
            source,
            &projected.0,
            budget,
            &artifacts.fused,
        )?
    };
    outcome =
        super::simple_recovery::finalize_with_recovery::<L>(plan, source, raw, budget, outcome)?;
    let span_start = raw.first().map_or(0, |token| token.span.start);
    let span_end = raw.last().map_or(span_start, |token| token.span.end);
    let skip_structural = validation.is_some_and(|diagnostics| {
        diagnostics.iter().any(|diagnostic| {
            span_start <= diagnostic.span.start && diagnostic.span.end <= span_end
        })
    });
    if plan == ParsePlan::FullSyntax
        && !skip_structural
        && outcome.status == crate::engine::diagnostics::ParseStatus::Complete
        && outcome.diagnostics.is_empty()
        && outcome.ambiguity.is_none()
        && let Some(language) = L::structural_language()
    {
        let base = raw.first().map_or(0, |token| token.span.start);
        outcome.node = super::structural::transform_tree(
            source,
            artifacts.spec,
            outcome.node,
            base,
            language,
            budget,
        );
    }
    if plan != ParsePlan::FullSyntax {
        let base = raw.first().map_or(0, |token| token.span.start);
        outcome.node = project_cut_fields_with_token_ranges(
            &outcome.node,
            base,
            0,
            raw,
            artifacts.node_kind("opaque_region"),
            &|parent, field| is_cut::<L>(artifacts, parent, field),
            &cut_tokens,
        )?;
    }
    Ok(ItemParse {
        node: outcome.node,
        next_token: end,
        diagnostics: outcome.diagnostics,
        ambiguity_forests: outcome.ambiguity.into_iter().collect(),
        status: outcome.status,
    })
}

impl<L: SimpleGeneratedLanguage> Frontend for SimpleGeneratedFrontend<L> {
    fn spec(&self) -> &'static LanguageSpec {
        L::artifacts().spec
    }
    fn guarantees_tree_invariants(&self) -> bool {
        true
    }
    fn localized_region_owns_diagnostics(&self) -> bool {
        true
    }

    fn localized_region_synthesizes_validation_diagnostics(&self) -> bool {
        true
    }

    fn parse_top_item_for_localized(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
        validation: &[crate::engine::diagnostics::CoreDiagnostic],
    ) -> Result<ItemParse, &'static str> {
        parse_item_with_validation::<L>(source, tokens, start, plan, budget, Some(validation))
    }
    fn open_session_state(
        &self,
    ) -> Option<Box<dyn crate::engine::session_state::SessionParseState>> {
        L::session_checkpoints_enabled()
            .then(|| super::simple_generated_adapter::session_state::<L>())
    }
    fn declaration_lowering(&self) -> Option<&'static dyn DeclarationLowering> {
        L::declaration_lowering()
    }
    fn may_produce_opaque_regions(&self, plan: ParsePlan) -> bool {
        plan != ParsePlan::FullSyntax
    }
    fn tokenize(&self, source: &str) -> LexedSource {
        L::tokenize(source)
    }
    fn supports_plan(&self, _plan: ParsePlan) -> bool {
        true
    }
    fn item_trees_are_trivia_normalized(&self) -> bool {
        true
    }
    fn reuse_boundary_safe(
        &self,
        _source: &str,
        tokens: &[LosslessToken],
        after_raw: usize,
        _node: &GreenNode,
    ) -> bool {
        after_raw <= tokens.len()
    }
    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        parse_item::<L>(source, tokens, start, plan, budget)
    }
    fn parse_document(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Option<Result<DocumentParse, &'static str>> {
        let result = parse_generated_document_with(
            &SimpleDocumentLanguage::<L>::new(),
            source,
            tokens,
            plan,
            budget,
        )?;
        if plan == ParsePlan::FullSyntax
            && let Some(language) = L::structural_language()
        {
            return Some(result.map(|mut document| {
                if document.ambiguity_forests.is_empty() {
                    let spec = L::artifacts().spec;
                    let mut offset = 0u32;
                    for child in &mut document.children {
                        let width = match child {
                            crate::engine::tree::GreenChild::Token(token) => token.width,
                            crate::engine::tree::GreenChild::Node { node, .. } => node.width,
                        };
                        if let crate::engine::tree::GreenChild::Node { node, .. } = child
                            && !node.flags.intersects(
                                crate::engine::schema::NodeFlags::ERROR
                                    | crate::engine::schema::NodeFlags::RECOVERED
                                    | crate::engine::schema::NodeFlags::OPAQUE
                                    | crate::engine::schema::NodeFlags::PARTIAL
                                    | crate::engine::schema::NodeFlags::CONTEXT_SENSITIVE,
                            )
                        {
                            *node = super::structural::transform_tree(
                                source,
                                spec,
                                std::sync::Arc::clone(node),
                                offset,
                                language,
                                budget,
                            );
                        }
                        offset = offset.saturating_add(width);
                    }
                }
                document
            }));
        }
        Some(result)
    }
    fn document_validation_diagnostics(
        &self,
        source: &str,
        tokens: &[LosslessToken],
    ) -> Vec<crate::engine::diagnostics::CoreDiagnostic> {
        L::validation_diagnostics(source, tokens)
    }

    fn parse_tree_invariant_after_edit(
        &self,
        old_source: &str,
        new_source: &str,
        old_tokens: &[LosslessToken],
        new_tokens: &[LosslessToken],
        edit: &Edit,
    ) -> bool {
        super::parse_invariance::tokens_are_parse_invariant(
            L::artifacts().spec,
            old_source,
            new_source,
            old_tokens,
            new_tokens,
            edit,
            |token, source| map_terminal(L::artifacts(), source, token),
        )
    }

    fn try_reuse_edited_member(
        &self,
        source: &str,
        new_tokens: &[LosslessToken],
        old_node: &Arc<GreenNode>,
        base: u32,
        edit: &Edit,
        budget: &mut ParseBudget,
    ) -> Option<(Arc<GreenNode>, u32)> {
        super::member_reuse::try_reuse_edited_member::<L>(
            source, new_tokens, old_node, base, edit, budget,
        )
    }

    fn document_validation_has_findings_after_edit(
        &self,
        source: &str,
        new_tokens: &[LosslessToken],
        old_tokens: Option<&[LosslessToken]>,
        _segments: &[crate::engine::lex_incremental::ReusedTokenSegment],
        edit: &Edit,
        previous_clean_complete: bool,
        lexed_diagnostics_empty: bool,
    ) -> bool {
        if previous_clean_complete
            && lexed_diagnostics_empty
            && let Some(policy) = L::local_validation_policy()
            && let Some(old_tokens) = old_tokens
            && let Some(result) = super::decl_validate::local_validation_has_findings(
                source, new_tokens, old_tokens, edit, policy,
            )
        {
            return result;
        }
        !self
            .document_validation_diagnostics(source, new_tokens)
            .is_empty()
    }
    fn tokenize_document(&self, source: &str) -> LexDocument {
        L::tokenize_document(source)
    }
    fn lex_incremental(
        &self,
        old_source: &str,
        old: &LexDocument,
        edit: &Edit,
        new_source: &str,
    ) -> Result<IncrementalLex, &'static str> {
        L::lex_incremental(old_source, old, edit, new_source)
    }
}

struct SimpleDocumentLanguage<L: SimpleGeneratedLanguage>(PhantomData<fn() -> L>);

impl<L: SimpleGeneratedLanguage> SimpleDocumentLanguage<L> {
    const fn new() -> Self {
        Self(PhantomData)
    }
}

impl<L: SimpleGeneratedLanguage> GeneratedDocumentLanguage for SimpleDocumentLanguage<L> {
    fn context(&self) -> GeneratedDocumentContext<'_> {
        GeneratedDocumentContext {
            entry: L::artifacts().validated_entry(),
            fused: &L::artifacts().fused,
        }
    }
    fn map_terminal(&self, source: &str, token: LosslessToken) -> Option<u16> {
        map_terminal(L::artifacts(), source, token)
    }
    fn cut_ranges(&self, source: &str, tokens: &[LosslessToken]) -> Vec<(usize, usize)> {
        let mut cuts = Vec::new();
        let mut start = 0usize;
        while start < tokens.len() {
            let structure = scan_brace_item(
                source,
                tokens,
                start,
                ScanItemConfig {
                    collect_cuts: true,
                    cut_markers: L::function_cut_markers(),
                    standalone_kind: L::standalone_item_kind(),
                    aggregate_tail_enabled: L::aggregate_needs_tail_semicolon(),
                    macro_style_items: L::item_ends_after_macro_call(),
                },
            );
            cuts.extend(structure.cuts);
            if structure.end <= start || structure.end > tokens.len() {
                break;
            }
            start = structure.end;
        }
        cuts
    }
    fn synthetic_kind(&self) -> TokenKindId {
        L::synthetic_kind()
    }
    fn validation_diagnostics(
        &self,
        source: &str,
        tokens: &[LosslessToken],
    ) -> Vec<crate::engine::diagnostics::CoreDiagnostic> {
        L::validation_diagnostics(source, tokens)
    }
    fn apply_projection(
        &self,
        plan: ParsePlan,
        node: Arc<GreenNode>,
        tokens: &[LosslessToken],
        cut_spans: &[Span],
        cuts: &[(usize, usize)],
    ) -> Result<Arc<GreenNode>, &'static str> {
        if plan == ParsePlan::FullSyntax {
            return Ok(node);
        }
        let artifacts = L::artifacts();
        let base = tokens.first().map_or(0, |token| token.span.start);
        project_cut_fields_pruned_with_token_ranges(
            &node,
            base,
            0,
            tokens,
            artifacts.node_kind("opaque_region"),
            &|parent, field| is_cut::<L>(artifacts, parent, field),
            cut_spans,
            cuts,
        )
    }
}
