//! Dynamic frontend over a validated bounded package's immutable artifacts.

use crate::engine::budget::ParseBudget;
use crate::engine::document::{
    GeneratedDocumentContext, GeneratedDocumentLanguage, parse_generated_document_with,
};
use crate::engine::frontend::{DocumentParse, Frontend, ItemParse};
use crate::engine::frontends::shared::decl_scan::ScanItemConfig;
use crate::engine::frontends::shared::generated::{map_token_with, map_tokens_with};
use crate::engine::frontends::shared::simple_scan::scan_brace_item;
use crate::engine::grammar::semantics::GeneratedArtifacts;
use crate::engine::grammar::semantics::coretree_parser::{
    BoundEntryOutcome, BoundInputToken, parse_bound_entry_fused_validated,
};
use crate::engine::grammar::semantics::coretree_recovery::recover_unmapped_entry;
use crate::engine::lex::{LexedSource, LosslessToken};
use crate::engine::lex_incremental::{IncrementalLex, LexDocument};
use crate::engine::parse_plan::ParsePlan;
use crate::engine::schema::{LanguageSpec, TokenKindId};
use crate::engine::source::Edit;
use crate::engine::tree::GreenChild;
use std::sync::Arc;

pub(super) struct PackageFrontend {
    artifacts: &'static GeneratedArtifacts,
    base: &'static dyn Frontend,
}

impl PackageFrontend {
    pub(super) const fn new(
        artifacts: &'static GeneratedArtifacts,
        base: &'static dyn Frontend,
    ) -> Self {
        Self { artifacts, base }
    }
}

struct PackageDocument {
    artifacts: &'static GeneratedArtifacts,
}

impl GeneratedDocumentLanguage for PackageDocument {
    fn context(&self) -> GeneratedDocumentContext<'_> {
        GeneratedDocumentContext {
            entry: self.artifacts.validated_entry(),
            fused: &self.artifacts.fused,
        }
    }

    fn map_terminal(&self, source: &str, token: LosslessToken) -> Option<u16> {
        map_token_with(self.artifacts, token, source, |_, _| None)
    }

    fn synthetic_kind(&self) -> TokenKindId {
        0
    }
}

fn unwrap_item(
    artifacts: &GeneratedArtifacts,
    mut outcome: BoundEntryOutcome,
) -> BoundEntryOutcome {
    let statements = artifacts
        .spec
        .node_kinds
        .iter()
        .find(|kind| kind.name == "generated_statements")
        .map(|kind| kind.id);
    loop {
        let wrapper =
            outcome.node.kind == artifacts.spec.root_kind || Some(outcome.node.kind) == statements;
        if wrapper
            && outcome.node.children.len() == 1
            && let GreenChild::Node { field: 0, node } = &outcome.node.children[0]
        {
            outcome.node = Arc::clone(node);
            continue;
        }
        return outcome;
    }
}

impl Frontend for PackageFrontend {
    fn spec(&self) -> &'static LanguageSpec {
        self.artifacts.spec
    }

    fn guarantees_tree_invariants(&self) -> bool {
        false
    }

    fn may_produce_opaque_regions(&self, plan: ParsePlan) -> bool {
        plan != ParsePlan::FullSyntax
    }

    fn declaration_lowering(
        &self,
    ) -> Option<&'static dyn crate::engine::facts::DeclarationLowering> {
        self.base.declaration_lowering()
    }

    fn supports_plan(&self, plan: ParsePlan) -> bool {
        plan == ParsePlan::FullSyntax
    }

    fn item_trees_are_trivia_normalized(&self) -> bool {
        true
    }

    fn tokenize(&self, source: &str) -> LexedSource {
        self.base.tokenize(source)
    }

    fn tokenize_document(&self, source: &str) -> LexDocument {
        self.base.tokenize_document(source)
    }

    fn lex_incremental(
        &self,
        old_source: &str,
        old: &LexDocument,
        edit: &Edit,
        new_source: &str,
    ) -> Result<IncrementalLex, &'static str> {
        self.base.lex_incremental(old_source, old, edit, new_source)
    }

    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        if plan != ParsePlan::FullSyntax {
            return Err("package_projection_not_supported");
        }
        let structure = scan_brace_item(
            source,
            tokens,
            start,
            ScanItemConfig {
                collect_cuts: false,
                cut_markers: &[],
                standalone_kind: None,
                aggregate_tail_enabled: false,
                macro_style_items: false,
            },
        );
        let end = structure.end;
        if end <= start || end > tokens.len() {
            return Err("package_item_boundary");
        }
        let raw = &tokens[start..end];
        let mut outcome = match map_tokens_with(self.artifacts, source, raw, |_, _| None) {
            Ok(mapped) => parse_bound_entry_fused_validated(
                self.artifacts.validated_entry(),
                source,
                &mapped,
                budget,
                &self.artifacts.fused,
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
                recover_unmapped_entry(
                    &self.artifacts.binding,
                    self.artifacts.spec,
                    &unmapped,
                    budget,
                )?
            }
        };
        outcome = unwrap_item(self.artifacts, outcome);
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
        if plan != ParsePlan::FullSyntax {
            return None;
        }
        let document = PackageDocument {
            artifacts: self.artifacts,
        };
        parse_generated_document_with(&document, source, tokens, plan, budget)
    }
}
