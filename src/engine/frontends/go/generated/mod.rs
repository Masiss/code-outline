//! Generated Go subset frontend (grammar-dev research instrument). Uses the
//! checked-in `go_subset_lalr` package artifact and the lossless Go lexer, with
//! the shared generated-document, session-checkpoint, and projection paths.

mod binding;
mod boundary;
mod projection;
mod recovery;
mod tokens;

use self::binding::{GeneratedArtifacts, artifacts};
use self::boundary::scan_item_structure;
use super::*;
use crate::engine::budget::ParseBudget;
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind, ParseStatus};
use crate::engine::document::{
    GeneratedDocumentContext, GeneratedDocumentLanguage, parse_generated_document_with,
};
use crate::engine::frontend::{DocumentParse, Frontend, ItemParse};
use crate::engine::frontends::go::lexer::GoLexer;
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

fn is_go_operator(text: &str) -> bool {
    matches!(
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
    )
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
        if std::env::var_os("GO_NO_RESOLVE").is_some() {
            return None;
        }
        let call = artifacts().node_kind("call_expression");
        let pointer = artifacts().node_kind("pointer_type");
        let generic = artifacts().node_kind("generic_type_args");
        let mut best = None;
        let mut best_pointer = 0usize;
        let mut best_generic = usize::MAX;
        for (index, alternative) in forest.alternatives.iter().enumerate() {
            let pointer_score = pointer_callee_calls(alternative, call, pointer);
            if pointer_score < best_pointer {
                continue;
            }
            let generic_score = node_count(alternative, generic);
            if pointer_score > best_pointer || generic_score < best_generic {
                best_pointer = pointer_score;
                best_generic = generic_score;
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

static GO_CONVERSION_PREFERENCE: GoConversionPreference = GoConversionPreference;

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
        outcome = recovery::finalize_with_recovery(plan, source, raw, budget, outcome)?;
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
    fn localized_region_owns_diagnostics(&self) -> bool {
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

    fn document_validation_diagnostics(
        &self,
        source: &str,
        tokens: &[LosslessToken],
    ) -> Vec<CoreDiagnostic> {
        let language = GoDocumentLanguage {
            artifacts: artifacts(),
        };
        language.validation_diagnostics(source, tokens)
    }

    fn parse_tree_invariant_after_edit(
        &self,
        old_source: &str,
        new_source: &str,
        old_tokens: &[LosslessToken],
        new_tokens: &[LosslessToken],
        edit: &Edit,
    ) -> bool {
        crate::engine::frontends::shared::parse_invariance::tokens_are_parse_invariant(
            artifacts().spec,
            old_source,
            new_source,
            old_tokens,
            new_tokens,
            edit,
            |token, source| tokens::map_terminal(artifacts(), token, source),
        )
    }

    fn document_validation_has_findings_after_edit(
        &self,
        source: &str,
        new_tokens: &[LosslessToken],
        _old_tokens: Option<&[LosslessToken]>,
        _segments: &[crate::engine::lex_incremental::ReusedTokenSegment],
        edit: &Edit,
        previous_clean_complete: bool,
        _lexed_diagnostics_empty: bool,
    ) -> bool {
        if new_tokens.is_empty() {
            return !self
                .document_validation_diagnostics(source, new_tokens)
                .is_empty();
        }
        let edit_start = edit.start as usize;
        let edit_end = edit_start.saturating_add(edit.replacement.len());
        let changed_start =
            new_tokens.partition_point(|token| token.span.end as usize <= edit_start);
        let changed_end =
            new_tokens.partition_point(|token| (token.span.start as usize) < edit_end);
        let first_syntax = new_tokens.iter().find(|token| !token.is_trivia());
        let check_package = previous_clean_complete
            || first_syntax.is_none_or(|token| edit_start <= token.span.end as usize);
        if check_package
            && new_tokens.first().is_none_or(|token| token.span.start == 0)
            && first_syntax.map(|token| token.text(source)) != Some("package")
        {
            return true;
        }
        // Check the local syntax-token sequence around the changed token range.
        let mut previous: Option<&LosslessToken> = None;
        let previous_index = new_tokens[..changed_start.min(new_tokens.len())]
            .iter()
            .rposition(|token| !token.is_trivia());
        let next_after_changed = new_tokens[changed_end.min(new_tokens.len())..]
            .iter()
            .find(|token| !token.is_trivia());
        if let Some(index) = previous_index {
            previous = Some(&new_tokens[index]);
        }
        for token in new_tokens
            [changed_start.min(new_tokens.len())..changed_end.min(new_tokens.len())]
            .iter()
            .filter(|token| !token.is_trivia())
        {
            if let Some(left) = previous {
                let right = token.text(source);
                if matches!(right, "}" | ")" | "]" | "," | ":" | ";")
                    && is_go_operator(left.text(source))
                {
                    return true;
                }
            }
            previous = Some(token);
        }
        if let Some(next) = next_after_changed
            && let Some(left) = previous
        {
            let right = next.text(source);
            if matches!(right, "}" | ")" | "]" | "," | ":" | ";")
                && is_go_operator(left.text(source))
            {
                return true;
            }
        }
        // EOF dangling-operator validation only depends on the final syntax token.
        let last_syntax = new_tokens.iter().rev().find(|token| !token.is_trivia());
        let check_eof = previous_clean_complete
            || last_syntax.is_none_or(|token| edit_end >= token.span.start as usize);
        if check_eof
            && let Some(last) = last_syntax
            && is_go_operator(last.text(source))
        {
            return true;
        }
        false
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
        let mut diagnostics = Vec::new();
        // A package clause is required only at the start of a document/item
        // slice; per-item validation receives slices starting after it.
        let starts_document = tokens.first().is_none_or(|token| token.span.start == 0);
        let mut first: Option<&LosslessToken> = None;
        let mut previous: Option<&LosslessToken> = None;
        for token in tokens.iter().filter(|token| !token.is_trivia()) {
            first.get_or_insert(token);
            if let Some(left) = previous {
                let right = token.text(source);
                if matches!(right, "}" | ")" | "]" | "," | ":" | ";")
                    && is_go_operator(left.text(source))
                {
                    diagnostics.push(CoreDiagnostic::new(
                        DiagnosticKind::UnexpectedToken,
                        left.span,
                    ));
                }
            }
            previous = Some(token);
        }
        if starts_document && first.map(|token| token.text(source)) != Some("package") {
            let span = first.map_or_else(|| Span::new(0, 0), |token| token.span);
            diagnostics.push(CoreDiagnostic::new(DiagnosticKind::MissingToken, span));
        }
        if let Some(last) = previous
            && is_go_operator(last.text(source))
        {
            diagnostics.push(CoreDiagnostic::new(
                DiagnosticKind::UnexpectedToken,
                last.span,
            ));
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

fn node_count(node: &GreenNode, kind: u16) -> usize {
    let mut count = usize::from(node.kind == kind);
    for child in node.children.as_slice() {
        if let GreenChild::Node { node: child, .. } = child {
            count = count.saturating_add(node_count(child, kind));
        }
    }
    count
}
