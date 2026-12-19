//! Generated Python subset frontend (grammar-dev). Uses the checked-in
//! `python_subset_lalr` artifact and the lossless procedural Python lexer, with
//! Python-owned schema/binding and the shared core generated-document path.
//! Supports FullSyntax plus Python Surface/Outline projection plans.

mod binding;
mod layout;
mod nested;
mod projection;
mod structure;
mod tokens;

use self::binding::{GeneratedArtifacts, artifacts};
use self::structure::raw_item_end;
use self::tokens::{fallback_terminal, map_terminal};
use crate::engine::budget::ParseBudget;
use crate::engine::document::{
    GeneratedDocumentContext, GeneratedDocumentLanguage, parse_generated_document_with,
};
use crate::engine::frontend::{DocumentParse, Frontend, ItemParse};
use crate::engine::grammar::lr::ParseTable;
use crate::engine::grammar::runtime::compact_fused::FusedSemanticTables;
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
use crate::engine::schema::TokenKindId;
use crate::engine::schema::{LanguageSpec, TokenFlags};
use crate::engine::session_state::SessionParseState;
use crate::engine::source::Edit;
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;
use std::sync::Arc;

struct GeneratedPyFrontend;

static GENERATED_PY_FRONTEND: GeneratedPyFrontend = GeneratedPyFrontend;

/// Token kind used for normalized logical line breaks by generated Python lexing.
#[must_use]
pub const fn layout_newline_token_kind() -> u16 {
    layout::TOK_LAYOUT_NEWLINE
}

#[must_use]
pub fn frontend() -> &'static dyn Frontend {
    &GENERATED_PY_FRONTEND
}

fn finalize_item(
    _plan: ParsePlan,
    mut outcome: BoundEntryOutcome,
) -> Result<BoundEntryOutcome, &'static str> {
    outcome.node = unwrap_item_node(outcome.node);
    Ok(outcome)
}

pub(super) fn unwrap_item_node(mut node: Arc<GreenNode>) -> Arc<GreenNode> {
    loop {
        let wrapper = node.kind == super::MODULE || node.kind == 56;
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
    let artifacts = artifacts();
    let mut mapped = Vec::with_capacity(tokens.len());
    for token in tokens.iter().copied() {
        if token.is_trivia() {
            mapped.push(BoundInputToken {
                terminal: None,
                token,
            });
            continue;
        }
        let mut token = token;
        let terminal = match map_terminal(&artifacts.terminal_ids, token, source) {
            Some(terminal) => terminal,
            None => {
                let terminal = fallback_terminal(&artifacts.terminal_ids, token).ok_or(())?;
                token.flags |= TokenFlags::ERROR;
                terminal
            }
        };
        mapped.push(BoundInputToken {
            terminal: Some(terminal),
            token,
        });
    }
    Ok(mapped)
}

pub(super) struct GeneratedPyEntryAdapter;

impl GeneratedEntryAdapter for GeneratedPyEntryAdapter {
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
        raw_item_end(source, tokens, start)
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
        GENERATED_PY_FRONTEND
            .parse_item(source, tokens, start, plan, budget)
            .map(Some)
    }
}

impl GeneratedPyFrontend {
    fn parse_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        let artifacts = artifacts();
        let structure = structure::scan_item(source, tokens, start, plan != ParsePlan::FullSyntax);
        let end = structure.end;
        if end <= start || end > tokens.len() {
            return Err("python_generated_item_boundary");
        }
        let raw = &tokens[start..end];
        let mut cut_tokens = Vec::new();
        let mut outcome = if plan == ParsePlan::FullSyntax {
            match map_tokens_with(source, raw) {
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
            let (projected, cuts) = projection::projected_input(source, raw, &relative_cuts)?;
            cut_tokens = cuts;
            parse_bound_entry_fused_validated(
                artifacts.validated_entry(),
                source,
                &projected,
                budget,
                &artifacts.fused,
            )?
        };
        outcome = finalize_item(plan, outcome)?;
        outcome.node = projection::apply_projection(plan, outcome.node, raw, &cut_tokens)?;
        Ok(ItemParse {
            node: outcome.node,
            next_token: end,
            diagnostics: outcome.diagnostics,
            ambiguity_forests: outcome.ambiguity.into_iter().collect(),
            status: outcome.status,
        })
    }
}

impl Frontend for GeneratedPyFrontend {
    fn spec(&self) -> &'static LanguageSpec {
        artifacts().spec
    }

    fn guarantees_tree_invariants(&self) -> bool {
        true
    }

    fn tokenize(&self, source: &str) -> LexedSource {
        if nested::may_have_fstring(source) {
            nested::tokenize(source)
        } else {
            layout::normalize_tokens(source)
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
        _source: &str,
        tokens: &[LosslessToken],
        after_raw: usize,
        _node: &GreenNode,
    ) -> bool {
        if after_raw >= tokens.len() {
            return true;
        }
        let previous = after_raw
            .checked_sub(1)
            .and_then(|index| tokens.get(index))
            .map(|token| token.kind);
        let next = tokens[after_raw..]
            .iter()
            .find(|token| !token.is_trivia())
            .map(|token| token.kind);
        matches!(
            previous,
            Some(layout::TOK_LAYOUT_NEWLINE | super::TOK_DEDENT)
        ) && next.is_some_and(|kind| {
            kind != layout::TOK_LAYOUT_NEWLINE
                && kind != super::TOK_INDENT
                && kind != super::TOK_DEDENT
        })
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
        let language = PyDocumentLanguage {
            artifacts: artifacts(),
        };
        parse_generated_document_with(&language, source, tokens, plan, budget)
    }

    fn open_session_state(&self) -> Option<Box<dyn SessionParseState>> {
        Some(Box::new(GeneratedEntrySessionState::new(Arc::new(
            GeneratedPyEntryAdapter,
        ))))
    }

    fn tokenize_document(&self, source: &str) -> LexDocument {
        if nested::may_have_fstring(source) {
            nested::build_document(source)
        } else {
            layout::build_document(source)
        }
    }

    fn lex_incremental(
        &self,
        old_source: &str,
        old: &LexDocument,
        edit: &Edit,
        new_source: &str,
    ) -> Result<IncrementalLex, &'static str> {
        if nested::may_have_fstring(old_source) || nested::may_have_fstring(new_source) {
            nested::lex_incremental(old_source, old, edit, new_source)
        } else {
            layout::lex_incremental(old_source, old, edit, new_source)
        }
    }
}

struct PyDocumentLanguage {
    artifacts: &'static GeneratedArtifacts,
}

impl GeneratedDocumentLanguage for PyDocumentLanguage {
    fn context(&self) -> GeneratedDocumentContext<'_> {
        GeneratedDocumentContext {
            entry: self.artifacts.validated_entry(),
            fused: &self.artifacts.fused,
        }
    }

    fn map_terminal(&self, source: &str, token: LosslessToken) -> Option<u16> {
        tokens::map_terminal(&self.artifacts.terminal_ids, token, source)
    }

    fn cut_ranges(&self, source: &str, tokens: &[LosslessToken]) -> Vec<(usize, usize)> {
        structure::cut_ranges(source, tokens)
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
        projection::apply_projection_pruned(plan, node, tokens, cut_spans, cuts)
    }
}
