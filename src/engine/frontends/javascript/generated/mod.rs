//! Production-schema generated JavaScript subset frontend (grammar-dev).
//!
//! This frontend integrates the checked-in generated `js_subset` LALR table
//! with the production JavaScript tokenizer, incremental lexer, schema fields,
//! projection-cut contracts, and session-native entry checkpoints. It is a
//! separately registered frontend (`javascript-generated`) bound to the
//! production JavaScript node/token schema; the default `javascript` frontend
//! remains the procedural full-JavaScript parser.

use super::*;
use crate::engine::budget::ParseBudget;
use crate::engine::diagnostics::ParseStatus;
use crate::engine::document::{
    GeneratedDocumentContext, GeneratedDocumentLanguage, parse_generated_document_with,
};
use crate::engine::frontend::{DocumentParse, Frontend, ItemParse};
use crate::engine::grammar::lr::ParseTable;
use crate::engine::grammar::runtime::compact_fused::FusedSemanticTables;
use crate::engine::grammar::semantics::CoreTreeConstructionProfile;
use crate::engine::grammar::semantics::coretree_binding::GrammarSchemaBinding;
use crate::engine::grammar::semantics::coretree_checkpoint_session::{
    GeneratedEntryAdapter, GeneratedEntrySessionState,
};
use crate::engine::grammar::semantics::coretree_parser::{
    BoundEntryOutcome, BoundInputToken, parse_bound_entry_fused_profiled_validated,
    parse_bound_entry_fused_validated, recover_unmapped_entry,
};
use crate::engine::lex::{LexedSource, LosslessToken};
use crate::engine::lex_incremental::{IncrementalLex, LexDocument};
use crate::engine::parse_plan::ParsePlan;
use crate::engine::schema::TokenKindId;
use crate::engine::session_state::SessionParseState;
use crate::engine::source::Edit;
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;
mod binding;
mod boundary;
mod nested;
mod projection;
mod tokens;

use self::boundary::{raw_item_end_at, scan_item_structure};

use self::binding::*;

use std::sync::Arc;

// Generated-grammar internal wrapper kinds, appended after the production JS
// schema kinds (ids 1..=60). Concrete nodes use production JS kinds/fields.
pub struct GeneratedJsFrontend;

static GENERATED_JS_FRONTEND: GeneratedJsFrontend = GeneratedJsFrontend;

#[must_use]
pub fn frontend() -> &'static dyn Frontend {
    &GENERATED_JS_FRONTEND
}

pub(super) fn finalize_outcome(
    _plan: ParsePlan,
    mut outcome: BoundEntryOutcome,
) -> Result<BoundEntryOutcome, &'static str> {
    outcome.node = unwrap_single_entry(outcome.node);
    Ok(outcome)
}

fn unwrap_single_entry(mut node: Arc<GreenNode>) -> Arc<GreenNode> {
    loop {
        if node.children.len() == 1
            && (matches!(node.kind, PROGRAM)
                || node.kind == artifacts().node_kind("generated_statements"))
        {
            match &node.children[0] {
                GreenChild::Node {
                    field: 0,
                    node: child,
                } => {
                    node = Arc::clone(child);
                    continue;
                }
                GreenChild::Node { .. } | GreenChild::Token(_) => {}
            }
        }
        break;
    }
    node
}

fn parse_item_selective(
    artifacts: &'static GeneratedArtifacts,
    plan: ParsePlan,
    source: &str,
    tokens: &[LosslessToken],
    start: usize,
    budget: &mut ParseBudget,
) -> Result<ItemParse, &'static str> {
    let structure = scan_item_structure(source, tokens, start, true);
    let end = structure.end;
    let raw = &tokens[start..end];
    let relative_cuts: Vec<(usize, usize)> = structure
        .cuts
        .iter()
        .map(|&(begin, finish)| (begin.saturating_sub(start), finish.saturating_sub(start)))
        .collect();
    let (input, cuts) = projection::projected_input(artifacts, source, raw, &relative_cuts)?;
    let mut outcome = parse_bound_entry_fused_validated(
        artifacts.validated_entry(),
        source,
        &input,
        budget,
        &artifacts.fused,
    )?;
    outcome.node = unwrap_single_entry(outcome.node);
    if !cuts.is_empty() {
        outcome.node = projection::apply_projection_with_tokens(plan, outcome.node, raw, &cuts)?;
    }
    Ok(ItemParse {
        node: outcome.node,
        next_token: end,
        diagnostics: outcome.diagnostics,
        ambiguity_forests: outcome.ambiguity.into_iter().collect(),
        status: outcome.status,
    })
}

impl GeneratedJsFrontend {
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    #[must_use]
    pub fn table(&self) -> &'static ParseTable {
        &artifacts().table
    }

    #[must_use]
    pub fn binding(&self) -> &'static GrammarSchemaBinding {
        &artifacts().binding
    }

    /// Shared fused semantic tables for attribution/qualification probes.
    #[must_use]
    pub fn fused_tables(&self) -> &'static FusedSemanticTables {
        &artifacts().fused
    }

    #[must_use]
    pub fn terminal_id(&self, name: &str) -> Option<u16> {
        artifacts().terminal_ids.get(name).copied()
    }

    pub fn map_tokens(
        &self,
        source: &str,
        tokens: &[LosslessToken],
    ) -> Result<Vec<BoundInputToken>, &'static str> {
        map_tokens_with(artifacts(), source, tokens).map_err(|()| "generated_token_mapping_failed")
    }

    pub fn parse_tokens_profiled(
        &self,
        source: &str,
        input: &[BoundInputToken],
        budget: &mut ParseBudget,
        profile: &mut CoreTreeConstructionProfile,
    ) -> Result<BoundEntryOutcome, &'static str> {
        let artifacts = artifacts();
        parse_bound_entry_fused_profiled_validated(
            artifacts.validated_entry(),
            source,
            input,
            budget,
            profile,
            &artifacts.fused,
        )
    }
}

impl Default for GeneratedJsFrontend {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy)]
pub struct GeneratedJsEntryAdapter {
    artifacts: &'static GeneratedArtifacts,
}

impl GeneratedJsEntryAdapter {
    fn new() -> Self {
        Self {
            artifacts: artifacts(),
        }
    }
}

impl GeneratedEntryAdapter for GeneratedJsEntryAdapter {
    fn table(&self) -> &ParseTable {
        &self.artifacts.table
    }

    fn binding(&self) -> &GrammarSchemaBinding {
        &self.artifacts.binding
    }

    fn artifacts_already_validated(&self) -> bool {
        true
    }

    fn fused_tables(&self) -> Option<&FusedSemanticTables> {
        Some(&self.artifacts.fused)
    }

    fn spec(&self) -> &'static LanguageSpec {
        self.artifacts.spec
    }

    fn raw_item_end(&self, source: &str, tokens: &[LosslessToken], start: usize) -> usize {
        raw_item_end_at(source, tokens, start)
    }

    fn map_tokens(
        &self,
        source: &str,
        tokens: &[LosslessToken],
    ) -> Result<Vec<BoundInputToken>, ()> {
        map_tokens_with(self.artifacts, source, tokens)
    }

    fn finalize_item(
        &self,
        plan: ParsePlan,
        outcome: BoundEntryOutcome,
    ) -> Result<BoundEntryOutcome, &'static str> {
        finalize_outcome(plan, outcome)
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
        parse_item_selective(self.artifacts, plan, source, tokens, start, budget).map(Some)
    }
}

impl Frontend for GeneratedJsFrontend {
    fn spec(&self) -> &'static LanguageSpec {
        artifacts().spec
    }

    fn guarantees_tree_invariants(&self) -> bool {
        true
    }

    fn localized_region_owns_diagnostics(&self) -> bool {
        true
    }

    fn tokenize(&self, source: &str) -> LexedSource {
        if source.as_bytes().contains(&b'`') {
            nested::tokenize(source)
        } else {
            super::frontend().tokenize(source)
        }
    }

    fn tokenize_document(&self, source: &str) -> LexDocument {
        if source.as_bytes().contains(&b'`') {
            nested::build_document(source)
        } else {
            super::frontend().tokenize_document(source)
        }
    }

    fn lex_incremental(
        &self,
        old_source: &str,
        old: &LexDocument,
        edit: &Edit,
        new_source: &str,
    ) -> Result<IncrementalLex, &'static str> {
        if old_source.as_bytes().contains(&b'`') || new_source.as_bytes().contains(&b'`') {
            nested::lex_incremental(old_source, old, edit, new_source)
        } else {
            super::frontend().lex_incremental(old_source, old, edit, new_source)
        }
    }

    fn supports_plan(&self, _plan: ParsePlan) -> bool {
        true
    }

    fn item_trees_are_trivia_normalized(&self) -> bool {
        true
    }

    fn reuse_boundary_safe(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        after_raw: usize,
        _node: &GreenNode,
    ) -> bool {
        if after_raw == tokens.len() {
            return true;
        }
        match tokens
            .get(after_raw.wrapping_sub(1))
            .map(|token| token.text(source))
        {
            Some(";") => true,
            Some("}") => !tokens
                .iter()
                .skip(after_raw)
                .find(|token| !token.is_trivia())
                .is_some_and(|token| token.text(source) == "else"),
            _ => false,
        }
    }

    fn open_session_state(&self) -> Option<Box<dyn SessionParseState>> {
        Some(Box::new(GeneratedEntrySessionState::new(Arc::new(
            GeneratedJsEntryAdapter::new(),
        ))))
    }

    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        let artifacts = artifacts();
        if plan != ParsePlan::FullSyntax {
            return parse_item_selective(artifacts, plan, source, tokens, start, budget);
        }
        let end = raw_item_end_at(source, tokens, start);
        let raw = &tokens[start..end];
        let mut outcome = match map_tokens_with(artifacts, source, raw) {
            Ok(input) => parse_bound_entry_fused_validated(
                artifacts.validated_entry(),
                source,
                &input,
                budget,
                &artifacts.fused,
            )?,
            Err(()) => {
                let input = raw
                    .iter()
                    .copied()
                    .map(|token| BoundInputToken {
                        terminal: None,
                        token,
                    })
                    .collect::<Vec<_>>();
                recover_unmapped_entry(&artifacts.binding, artifacts.spec, &input, budget)?
            }
        };
        outcome = finalize_outcome(plan, outcome)?;
        if outcome.status != ParseStatus::Complete
            && outcome.node.kind == artifacts.binding.recovery.error_node_kind
            && let Some(closes) =
                crate::engine::frontends::shared::recovery_tokens::unmatched_closing_tokens(
                    artifacts,
                    source,
                    raw,
                    |text| super::frontend().tokenize(text),
                )
                .map_err(|()| "js_generated_recovery_mapping")?
            && let Ok(mut mapped) = map_tokens_with(artifacts, source, raw)
        {
            mapped.extend(closes);
            let closed = parse_bound_entry_fused_validated(
                artifacts.validated_entry(),
                source,
                &mapped,
                budget,
                &artifacts.fused,
            )?;
            let width = raw
                .iter()
                .try_fold(0u32, |sum, token| sum.checked_add(token.width()));
            if width == Some(closed.node.width)
                && closed.node.kind != artifacts.binding.recovery.error_node_kind
                && closed.ambiguity.is_none()
                && !matches!(
                    closed.status,
                    ParseStatus::Partial(_)
                        | ParseStatus::Cancelled
                        | ParseStatus::ResourceExceeded(_)
                )
            {
                outcome = finalize_outcome(plan, closed)?;
                if outcome.status == ParseStatus::Complete {
                    outcome.status = ParseStatus::Recovered;
                    outcome
                        .diagnostics
                        .push(crate::engine::diagnostics::CoreDiagnostic::new(
                            crate::engine::diagnostics::DiagnosticKind::MissingToken,
                            Span::new(
                                raw.last().map_or(0, |token| token.span.end),
                                raw.last().map_or(0, |token| token.span.end),
                            ),
                        ));
                }
            }
        }
        Ok(ItemParse {
            node: outcome.node,
            next_token: end,
            diagnostics: outcome.diagnostics,
            ambiguity_forests: outcome.ambiguity.into_iter().collect(),
            status: outcome.status,
        })
    }

    fn parse_document(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Option<Result<DocumentParse, &'static str>> {
        let language = JsDocumentLanguage {
            artifacts: artifacts(),
        };
        parse_generated_document_with(&language, source, tokens, plan, budget)
    }
}

struct JsDocumentLanguage {
    artifacts: &'static GeneratedArtifacts,
}

impl GeneratedDocumentLanguage for JsDocumentLanguage {
    fn context(&self) -> GeneratedDocumentContext<'_> {
        GeneratedDocumentContext {
            entry: self.artifacts.validated_entry(),
            fused: &self.artifacts.fused,
        }
    }

    fn map_terminal(&self, source: &str, token: LosslessToken) -> Option<u16> {
        tokens::map_terminal(self.artifacts, token, source)
    }

    fn cut_ranges(&self, source: &str, tokens: &[LosslessToken]) -> Vec<(usize, usize)> {
        boundary::cut_ranges(source, tokens)
    }

    fn synthetic_kind(&self) -> TokenKindId {
        super::TOK_WHITESPACE
    }

    fn apply_projection(
        &self,
        plan: ParsePlan,
        node: Arc<GreenNode>,
        tokens: &[LosslessToken],
        cut_spans: &[Span],
        cuts: &[(usize, usize)],
    ) -> Result<Arc<GreenNode>, &'static str> {
        projection::apply_projection_with_tokens_pruned(plan, node, tokens, cut_spans, cuts)
    }
}
