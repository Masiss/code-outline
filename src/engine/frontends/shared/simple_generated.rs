//! Shared generated frontend machinery for brace/semicolon languages
//! (M7 Rust and C#). Language modules supply schema, lexer, token kinds and
//! cut policy; the shared module owns item projection/protocol wiring so new
//! frontends reuse the canonical generated-document, recovery and checkpoint
//! paths rather than duplicating them.

use super::decl_scan::ScanItemConfig;
use crate::engine::budget::ParseBudget;
use crate::engine::document::{
    GeneratedDocumentContext, GeneratedDocumentLanguage, parse_generated_document_with,
};
use crate::engine::facts::DeclarationLowering;
use crate::engine::frontend::{DocumentParse, Frontend, ItemParse};
use crate::engine::frontends::generated as token_mapping;
use crate::engine::grammar::lr::ParseTable;
use crate::engine::grammar::runtime::compact_fused::FusedSemanticTables;
use crate::engine::grammar::semantics::GeneratedArtifacts;
use crate::engine::grammar::semantics::coretree_binding::GrammarSchemaBinding;
use crate::engine::grammar::semantics::coretree_checkpoint_session::{
    GeneratedEntryAdapter, GeneratedEntrySessionState,
};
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
use crate::engine::session_state::SessionParseState;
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

#[derive(Clone, Debug)]
pub(crate) struct SimpleItemStructure {
    pub(crate) end: usize,
    pub(crate) cuts: Vec<(usize, usize)>,
}

fn peek_syntax<'a>(
    source: &'a str,
    tokens: &[LosslessToken],
    mut index: usize,
) -> Option<(usize, usize, &'a str)> {
    while let Some(token) = tokens.get(index).copied() {
        if !token.is_trivia() {
            return Some((index, token.kind as usize, token.text(source)));
        }
        index += 1;
    }
    None
}

/// Scan one top-level item for a language whose items end at a top-level
/// semicolon or after a balanced top-level brace group. Comments/strings are
/// already lexical tokens, so only delimiter/brace nesting is tracked.
pub(crate) fn scan_brace_item(
    source: &str,
    tokens: &[LosslessToken],
    start: usize,
    config: ScanItemConfig<'_>,
) -> SimpleItemStructure {
    let ScanItemConfig {
        collect_cuts,
        cut_markers,
        standalone_kind,
        aggregate_tail_enabled,
        macro_style_items,
    } = config;
    let Some((first, _, first_text)) = peek_syntax(source, tokens, start) else {
        return SimpleItemStructure {
            end: tokens.len(),
            cuts: Vec::new(),
        };
    };
    if matches!(first_text, ")" | "]" | "}") {
        return SimpleItemStructure {
            end: first + 1,
            cuts: Vec::new(),
        };
    }
    let aggregate = matches!(first_text, "struct" | "union" | "enum" | "class");
    let mut saw_top_paren = false;
    let mut brace = 0i32;
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut pending_fn = false;
    let mut aggregate_tail = false;
    let mut saw_top_eq = false;
    let mut cut_open: Option<(usize, i32)> = None;
    let mut cuts = Vec::new();
    let mut end = tokens.len();
    let mut index = start;
    while let Some(token) = tokens.get(index).copied() {
        if token.is_trivia() {
            index += 1;
            continue;
        }
        let text = token.text(source);
        if index == first && standalone_kind.is_some_and(|kind| token.kind == kind) {
            let mut next = index + 1;
            while next < tokens.len() && tokens[next].is_trivia() {
                next += 1;
            }
            end = if next < tokens.len() && tokens[next].text(source) == ";" {
                next + 1
            } else {
                index + 1
            };
            break;
        }
        if cut_markers.contains(&text) {
            pending_fn = true;
        }
        match text {
            "(" => {
                if brace == 0 && paren == 0 && bracket == 0 {
                    saw_top_paren = true;
                }
                paren += 1;
            }
            ")" => {
                paren -= 1;
                if macro_style_items && brace == 0 && paren == 0 && bracket == 0 {
                    let mut next = index + 1;
                    while next < tokens.len() && tokens[next].is_trivia() {
                        next += 1;
                    }
                    let next_text = tokens.get(next).map(|t| t.text(source));
                    if !matches!(next_text, Some("{" | ";" | "," | "=" | "(" | "[")) {
                        end = index + 1;
                        break;
                    }
                }
            }
            "[" => bracket += 1,
            "]" => bracket -= 1,
            "{" => {
                if brace == 0 && paren == 0 && bracket == 0 && saw_top_eq {
                    saw_top_eq = true;
                }
                brace += 1;
                if pending_fn && cut_open.is_none() {
                    cut_open = Some((index, brace));
                }
                pending_fn = false;
            }
            "}" => {
                if let Some((open, depth)) = cut_open
                    && brace == depth
                {
                    if collect_cuts && index > open + 1 {
                        cuts.push((open + 1, index));
                    }
                    cut_open = None;
                }
                brace -= 1;
                if brace == 0 && paren == 0 && bracket == 0 {
                    let mut next = index + 1;
                    while next < tokens.len() && tokens[next].is_trivia() {
                        next += 1;
                    }
                    let next_text = tokens.get(next).map(|t| t.text(source));
                    let mut after_macro = false;
                    if macro_style_items && saw_top_eq && next_text != Some(";") {
                        let mut after = next + 1;
                        while after < tokens.len() && tokens[after].is_trivia() {
                            after += 1;
                        }
                        if next_text.is_some()
                            && tokens.get(after).map(|t| t.text(source)) == Some("(")
                        {
                            after_macro = true;
                        }
                    }
                    if aggregate && !saw_top_paren && aggregate_tail_enabled {
                        aggregate_tail = true;
                    } else if !after_macro {
                        let close = index;
                        end = if next_text == Some(";") {
                            next + 1
                        } else {
                            close + 1
                        };
                        break;
                    }
                }
            }
            "=" if brace == 0 && paren == 0 && bracket == 0 => {
                saw_top_eq = true;
            }
            ";" if brace == 0 && paren == 0 && bracket == 0 => {
                let _ = aggregate_tail;
                end = index + 1;
                break;
            }
            _ => {}
        }
        index += 1;
    }
    SimpleItemStructure { end, cuts }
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

fn map_tokens_with(
    artifacts: &GeneratedArtifacts,
    source: &str,
    tokens: &[LosslessToken],
) -> Result<Vec<BoundInputToken>, ()> {
    token_mapping::map_tokens_with(artifacts, source, tokens, |_, _| None)
}

fn map_terminal(artifacts: &GeneratedArtifacts, source: &str, token: LosslessToken) -> Option<u16> {
    token_mapping::map_token_with(artifacts, token, source, |_, _| None)
}

fn finalize_item<L: SimpleGeneratedLanguage>(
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

fn parse_item<L: SimpleGeneratedLanguage>(
    source: &str,
    tokens: &[LosslessToken],
    start: usize,
    plan: ParsePlan,
    budget: &mut ParseBudget,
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
    outcome = finalize_item::<L>(plan, outcome)?;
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

struct SimpleEntryAdapter<L: SimpleGeneratedLanguage>(PhantomData<fn() -> L>);

impl<L: SimpleGeneratedLanguage> GeneratedEntryAdapter for SimpleEntryAdapter<L> {
    fn table(&self) -> &ParseTable {
        &L::artifacts().table
    }
    fn fused_tables(&self) -> Option<&FusedSemanticTables> {
        Some(&L::artifacts().fused)
    }
    fn binding(&self) -> &GrammarSchemaBinding {
        &L::artifacts().binding
    }
    fn artifacts_already_validated(&self) -> bool {
        true
    }
    fn spec(&self) -> &'static LanguageSpec {
        L::artifacts().spec
    }
    fn raw_item_end(&self, source: &str, tokens: &[LosslessToken], start: usize) -> usize {
        scan_brace_item(
            source,
            tokens,
            start,
            ScanItemConfig {
                collect_cuts: false,
                cut_markers: L::function_cut_markers(),
                standalone_kind: L::standalone_item_kind(),
                aggregate_tail_enabled: L::aggregate_needs_tail_semicolon(),
                macro_style_items: L::item_ends_after_macro_call(),
            },
        )
        .end
    }
    fn map_tokens(
        &self,
        source: &str,
        tokens: &[LosslessToken],
    ) -> Result<Vec<BoundInputToken>, ()> {
        map_tokens_with(L::artifacts(), source, tokens)
    }
    fn finalize_item(
        &self,
        plan: ParsePlan,
        outcome: BoundEntryOutcome,
    ) -> Result<BoundEntryOutcome, &'static str> {
        finalize_item::<L>(plan, outcome)
    }
    fn parse_item_plan(
        &self,
        plan: ParsePlan,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        budget: &mut ParseBudget,
    ) -> Result<Option<ItemParse>, &'static str> {
        if plan == ParsePlan::FullSyntax {
            return Ok(None);
        }
        parse_item::<L>(source, tokens, start, plan, budget).map(Some)
    }
}
impl<L: SimpleGeneratedLanguage> Frontend for SimpleGeneratedFrontend<L> {
    fn spec(&self) -> &'static LanguageSpec {
        L::artifacts().spec
    }
    fn guarantees_tree_invariants(&self) -> bool {
        true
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
        parse_generated_document_with(
            &SimpleDocumentLanguage::<L>::new(),
            source,
            tokens,
            plan,
            budget,
        )
    }
    fn open_session_state(&self) -> Option<Box<dyn SessionParseState>> {
        Some(Box::new(GeneratedEntrySessionState::new(Arc::new(
            SimpleEntryAdapter::<L>(PhantomData),
        ))))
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
