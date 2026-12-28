//! Generated Go subset frontend (grammar-dev research instrument). Uses the
//! checked-in `go_subset_lalr` package artifact and the lossless Go lexer, with
//! the shared generated-document, session-checkpoint, and projection paths.

mod binding;
mod boundary;
mod projection;
mod tokens;

use self::binding::{GeneratedArtifacts, artifacts};
use self::boundary::{raw_item_end_at, scan_item_structure};
use super::*;
use crate::engine::budget::ParseBudget;
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind, ParseStatus};
use crate::engine::document::{
    GeneratedDocumentContext, GeneratedDocumentLanguage, parse_generated_document_with,
};
use crate::engine::frontend::{DocumentParse, Frontend, ItemParse};
use crate::engine::frontends::go::lexer::GoLexer;
use crate::engine::grammar::lr::ParseTable;
use crate::engine::grammar::runtime::compact_fused::FusedSemanticTables;
use crate::engine::grammar::semantics::coretree_binding::GrammarSchemaBinding;
use crate::engine::grammar::semantics::coretree_checkpoint_session::{
    GeneratedEntryAdapter, GeneratedEntrySessionState,
};
use crate::engine::grammar::semantics::coretree_parser::{
    BoundAmbiguityResolver, BoundEntryOutcome, BoundInputToken,
    parse_bound_entry_fused_validated_with_resolver, recover_unmapped_entry,
};
use crate::engine::lex::{LexedSource, LosslessToken};
use crate::engine::lex_incremental::{
    IncrementalLex, LexDocument, build_lex_document, incremental_lex_document,
};
use crate::engine::parse_plan::ParsePlan;
use crate::engine::schema::{LanguageSpec, NodeFlags, TokenKindId};
use crate::engine::session_state::SessionParseState;
use crate::engine::source::Edit;
use crate::engine::tree::{AmbiguityForest, GreenChild, GreenNode};
use crate::span::Span;
use std::sync::Arc;

struct GeneratedGoFrontend;

static GENERATED_GO_FRONTEND: GeneratedGoFrontend = GeneratedGoFrontend;

#[must_use]
pub fn frontend() -> &'static dyn Frontend {
    &GENERATED_GO_FRONTEND
}

fn finalize_item(
    _plan: ParsePlan,
    mut outcome: BoundEntryOutcome,
) -> Result<BoundEntryOutcome, &'static str> {
    outcome.node = unwrap_item_node(outcome.node);
    Ok(outcome)
}

pub(super) fn unwrap_item_node(mut node: Arc<GreenNode>) -> Arc<GreenNode> {
    let statements = artifacts().node_kind("generated_statements");
    loop {
        let wrapper = node.kind == PROGRAM || node.kind == statements;
        if wrapper
            && node.children.len() == 1
            && let GreenChild::Node {
                field: 0,
                node: child,
            } = &node.children[0]
        {
            node = Arc::clone(child);
            continue;
        }
        return node;
    }
}

pub(super) fn map_tokens_with(
    source: &str,
    tokens: &[LosslessToken],
) -> Result<Vec<BoundInputToken>, ()> {
    tokens::map_tokens_with(artifacts(), source, tokens)
}

/// Deterministic syntax-only ambiguity policy for Go: when `(*T)(args)` can
/// parse both as a call of a parenthesized pointer expression and as an
/// explicit pointer-type conversion/call, prefer the branch that carries a
/// pointer-type callee. Both branches are lossless and valid Go syntax; this
/// policy keeps output deterministic without claiming semantic type identity.
struct GoConversionPreference;

impl BoundAmbiguityResolver for GoConversionPreference {
    fn select(&self, forest: &AmbiguityForest) -> Option<usize> {
        let call = artifacts().node_kind("call_expression");
        let pointer = artifacts().node_kind("pointer_type");
        let mut best = None;
        let mut best_score = 0usize;
        for (index, alternative) in forest.alternatives.iter().enumerate() {
            let score = pointer_callee_calls(alternative, call, pointer);
            if score > best_score {
                best_score = score;
                best = Some(index);
            }
        }
        best
    }
}

fn pointer_callee_calls(node: &GreenNode, call: u16, pointer: u16) -> usize {
    let mut score = 0;
    for child in node.children.as_slice() {
        if let GreenChild::Node { node: child, .. } = child {
            if node.kind == call
                && node.children.iter().any(|grandchild| {
                    matches!(grandchild, GreenChild::Node { node, .. } if node.kind == pointer)
                })
            {
                score += 1;
            }
            score += pointer_callee_calls(child, call, pointer);
        }
    }
    score
}

pub(super) struct GeneratedGoEntryAdapter;

static GO_CONVERSION_PREFERENCE: GoConversionPreference = GoConversionPreference;

impl GeneratedEntryAdapter for GeneratedGoEntryAdapter {
    fn ambiguity_resolver(&self) -> Option<&'static dyn BoundAmbiguityResolver> {
        Some(&GO_CONVERSION_PREFERENCE)
    }

    fn table(&self) -> &ParseTable {
        &artifacts().table
    }

    fn fused_tables(&self) -> Option<&FusedSemanticTables> {
        Some(&artifacts().fused)
    }

    fn binding(&self) -> &GrammarSchemaBinding {
        &artifacts().binding
    }

    fn artifacts_already_validated(&self) -> bool {
        true
    }

    fn spec(&self) -> &'static LanguageSpec {
        artifacts().spec
    }

    fn raw_item_end(&self, source: &str, tokens: &[LosslessToken], start: usize) -> usize {
        raw_item_end_at(source, tokens, start)
    }

    fn map_tokens(
        &self,
        source: &str,
        tokens: &[LosslessToken],
    ) -> Result<Vec<BoundInputToken>, ()> {
        map_tokens_with(source, tokens)
    }

    fn finalize_item(
        &self,
        plan: ParsePlan,
        outcome: BoundEntryOutcome,
    ) -> Result<BoundEntryOutcome, &'static str> {
        finalize_item(plan, outcome)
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
        GENERATED_GO_FRONTEND
            .parse_item(source, tokens, start, plan, budget)
            .map(Some)
    }
}

impl GeneratedGoFrontend {
    fn parse_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        let artifacts = artifacts();
        let structure = scan_item_structure(source, tokens, start, plan != ParsePlan::FullSyntax);
        let end = structure.end;
        if end <= start || end > tokens.len() {
            return Err("go_generated_item_boundary");
        }
        let raw = &tokens[start..end];
        let mut cut_tokens = Vec::new();
        let mut outcome = if plan == ParsePlan::FullSyntax {
            match map_tokens_with(source, raw) {
                Ok(mapped) => parse_bound_entry_fused_validated_with_resolver(
                    artifacts.validated_entry(),
                    source,
                    &mapped,
                    budget,
                    &artifacts.fused,
                    Some(&GO_CONVERSION_PREFERENCE),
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
            let (projected, cuts) =
                projection::projected_input(artifacts, source, raw, &relative_cuts)?;
            cut_tokens = cuts;
            parse_bound_entry_fused_validated_with_resolver(
                artifacts.validated_entry(),
                source,
                &projected,
                budget,
                &artifacts.fused,
                Some(&GO_CONVERSION_PREFERENCE),
            )?
        };
        outcome = finalize_item(plan, outcome)?;
        if plan == ParsePlan::FullSyntax
            && outcome.status != ParseStatus::Complete
            && outcome.node.kind == artifacts.binding.recovery.error_node_kind
            && let Some(closes) =
                crate::engine::frontends::shared::recovery_tokens::unmatched_closing_tokens(
                    artifacts,
                    source,
                    raw,
                    |text| GoLexer::tokenize(text),
                )
                .map_err(|()| "go_generated_recovery_mapping")?
            && let Ok(mut mapped) = map_tokens_with(source, raw)
        {
            mapped.extend(closes);
            let closed = parse_bound_entry_fused_validated_with_resolver(
                artifacts.validated_entry(),
                source,
                &mapped,
                budget,
                &artifacts.fused,
                Some(&GO_CONVERSION_PREFERENCE),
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
                outcome = finalize_item(plan, closed)?;
                if outcome.status == ParseStatus::Complete {
                    outcome.status = ParseStatus::Recovered;
                    outcome.diagnostics.push(CoreDiagnostic::new(
                        DiagnosticKind::MissingToken,
                        Span::new(
                            raw.last().map_or(0, |token| token.span.end),
                            raw.last().map_or(0, |token| token.span.end),
                        ),
                    ));
                }
            }
        }
        if plan == ParsePlan::FullSyntax
            && outcome.status != ParseStatus::Complete
            && outcome.node.kind == artifacts.binding.recovery.error_node_kind
        {
            let mut syntax = raw
                .iter()
                .filter(|token| !token.is_trivia())
                .map(|token| token.text(source));
            if syntax.next() == Some("func") {
                let kind = if syntax.next() == Some("(") {
                    artifacts.node_kind("method_declaration")
                } else {
                    artifacts.node_kind("function_declaration")
                };
                let flags = outcome.node.flags | NodeFlags::RECOVERED;
                outcome.node = Arc::new(GreenNode::new(
                    kind,
                    outcome.node.width,
                    flags,
                    outcome.node.children.clone(),
                ));
            }
        }
        if plan == ParsePlan::FullSyntax
            && outcome.status == ParseStatus::Complete
            && outcome.ambiguity.is_none()
        {
            let language = GoDocumentLanguage { artifacts };
            let validation = language.validation_diagnostics(source, raw);
            if !validation.is_empty() {
                outcome.status = ParseStatus::Recovered;
                for diagnostic in validation {
                    if budget.diagnostic_slot() {
                        outcome.diagnostics.push(diagnostic);
                    }
                }
                let added = NodeFlags::TOP_ITEM | NodeFlags::RECOVERED;
                if !outcome.node.flags.contains(added) {
                    if let Some(inner) = Arc::get_mut(&mut outcome.node) {
                        inner.flags |= added;
                    } else {
                        outcome.node = Arc::new(GreenNode::new(
                            outcome.node.kind,
                            outcome.node.width,
                            outcome.node.flags | added,
                            outcome.node.children.clone(),
                        ));
                    }
                }
            }
        }
        outcome.node =
            projection::apply_projection_with_tokens(plan, outcome.node, raw, &cut_tokens)?;
        Ok(ItemParse {
            node: outcome.node,
            next_token: end,
            diagnostics: outcome.diagnostics,
            ambiguity_forests: outcome.ambiguity.into_iter().collect(),
            status: outcome.status,
        })
    }
}

impl Frontend for GeneratedGoFrontend {
    fn spec(&self) -> &'static LanguageSpec {
        artifacts().spec
    }

    fn guarantees_tree_invariants(&self) -> bool {
        true
    }

    fn declaration_lowering(
        &self,
    ) -> Option<&'static dyn crate::engine::facts::DeclarationLowering> {
        Some(super::declarations::lowering())
    }

    fn may_produce_opaque_regions(&self, plan: ParsePlan) -> bool {
        // FullSyntax never projects bodies and the Go lexer/grammar emit no
        // opaque tokens/nodes; non-full plans insert projection cuts.
        plan != ParsePlan::FullSyntax
    }

    fn tokenize(&self, source: &str) -> LexedSource {
        GoLexer::tokenize(source)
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
        self.parse_item(source, tokens, start, plan, budget)
    }

    fn parse_document(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Option<Result<DocumentParse, &'static str>> {
        let language = GoDocumentLanguage {
            artifacts: artifacts(),
        };
        parse_generated_document_with(&language, source, tokens, plan, budget)
    }

    fn open_session_state(&self) -> Option<Box<dyn SessionParseState>> {
        Some(Box::new(GeneratedEntrySessionState::new(Arc::new(
            GeneratedGoEntryAdapter,
        ))))
    }

    fn tokenize_document(&self, source: &str) -> LexDocument {
        build_lex_document::<GoLexer<'_>>(source)
            .unwrap_or_else(|_| LexDocument::without_checkpoints(GoLexer::tokenize(source)))
    }

    fn lex_incremental(
        &self,
        old_source: &str,
        old: &LexDocument,
        edit: &Edit,
        new_source: &str,
    ) -> Result<IncrementalLex, &'static str> {
        incremental_lex_document::<GoLexer<'_>>(old_source, old, edit, new_source)
    }
}

struct GoDocumentLanguage {
    artifacts: &'static GeneratedArtifacts,
}

impl GeneratedDocumentLanguage for GoDocumentLanguage {
    fn context(&self) -> GeneratedDocumentContext<'_> {
        GeneratedDocumentContext {
            entry: self.artifacts.validated_entry(),
            fused: &self.artifacts.fused,
        }
    }

    fn map_terminal(&self, source: &str, token: LosslessToken) -> Option<u16> {
        tokens::map_terminal(self.artifacts, token, source)
    }

    fn validation_diagnostics(
        &self,
        source: &str,
        tokens: &[LosslessToken],
    ) -> Vec<CoreDiagnostic> {
        let syntax: Vec<&LosslessToken> =
            tokens.iter().filter(|token| !token.is_trivia()).collect();
        let mut diagnostics = Vec::new();
        for window in syntax.windows(2) {
            let left = window[0].text(source);
            let right = window[1].text(source);
            let operator = matches!(
                left,
                "+" | "-"
                    | "*"
                    | "/"
                    | "%"
                    | "&"
                    | "|"
                    | "^"
                    | "<<"
                    | ">>"
                    | "&&"
                    | "||"
                    | "=="
                    | "!="
                    | "<"
                    | "<="
                    | ">"
                    | ">="
                    | "="
                    | ":="
                    | "+="
                    | "-="
                    | "*="
                    | "/="
                    | "%="
                    | "&="
                    | "|="
                    | "^="
                    | "<<="
                    | ">>="
                    | "&^="
            );
            let missing_rhs = matches!(right, "}" | ")" | "]" | "," | ":" | ";");
            if operator && missing_rhs {
                diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::UnexpectedToken,
                    window[0].span,
                ));
            }
        }
        if let Some(last) = syntax.last() {
            let text = last.text(source);
            if matches!(
                text,
                "+" | "-"
                    | "*"
                    | "/"
                    | "%"
                    | "&"
                    | "|"
                    | "^"
                    | "<<"
                    | ">>"
                    | "&&"
                    | "||"
                    | "=="
                    | "!="
                    | "<"
                    | "<="
                    | ">"
                    | ">="
                    | "="
                    | ":="
            ) {
                diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::UnexpectedToken,
                    last.span,
                ));
            }
        }
        diagnostics
    }

    fn cut_ranges(&self, source: &str, tokens: &[LosslessToken]) -> Vec<(usize, usize)> {
        boundary::cut_ranges(source, tokens)
    }

    fn synthetic_kind(&self) -> TokenKindId {
        TOK_WHITESPACE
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
