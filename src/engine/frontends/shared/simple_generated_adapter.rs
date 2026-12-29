//! Shared `GeneratedEntrySessionState` adapter for SimpleGenerated frontends.

use super::decl_scan::ScanItemConfig;
use super::simple_generated::{
    SimpleGeneratedLanguage, finalize_full_item, finalize_item, map_tokens_with, parse_item,
};
use super::simple_scan::{SimpleItemStructure, scan_brace_item};
use crate::engine::grammar::lr::ParseTable;
use crate::engine::grammar::runtime::compact_fused::FusedSemanticTables;
use crate::engine::grammar::semantics::coretree_binding::GrammarSchemaBinding;
use crate::engine::grammar::semantics::coretree_checkpoint_session::{
    GeneratedEntryAdapter, GeneratedEntrySessionState,
};
use crate::engine::grammar::semantics::coretree_parser::{BoundEntryOutcome, BoundInputToken};
use crate::engine::lex::LosslessToken;
use crate::engine::parse_plan::ParsePlan;
use crate::engine::schema::LanguageSpec;
use crate::engine::session_state::SessionParseState;
use std::marker::PhantomData;
use std::sync::Arc;

fn item_structure<L: SimpleGeneratedLanguage>(
    source: &str,
    tokens: &[LosslessToken],
    start: usize,
    plan: ParsePlan,
) -> SimpleItemStructure {
    scan_brace_item(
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
    )
}

struct SimpleGeneratedEntryAdapter<L: SimpleGeneratedLanguage> {
    marker: PhantomData<fn() -> L>,
}

impl<L: SimpleGeneratedLanguage> SimpleGeneratedEntryAdapter<L> {
    const fn new() -> Self {
        Self {
            marker: PhantomData,
        }
    }
}

impl<L: SimpleGeneratedLanguage> GeneratedEntryAdapter for SimpleGeneratedEntryAdapter<L> {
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
        item_structure::<L>(source, tokens, start, ParsePlan::FullSyntax).end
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

    fn finalize_item_with_raw(
        &self,
        _plan: ParsePlan,
        source: &str,
        raw: &[LosslessToken],
        budget: &mut crate::engine::budget::ParseBudget,
        outcome: BoundEntryOutcome,
    ) -> Result<BoundEntryOutcome, &'static str> {
        finalize_full_item::<L>(source, raw, budget, outcome)
    }

    fn parse_item_plan(
        &self,
        plan: ParsePlan,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        budget: &mut crate::engine::budget::ParseBudget,
    ) -> Result<Option<crate::engine::frontend::ItemParse>, &'static str> {
        if plan == ParsePlan::FullSyntax {
            return Ok(None);
        }
        parse_item::<L>(source, tokens, start, plan, budget).map(Some)
    }
}

pub(super) fn session_state<L: SimpleGeneratedLanguage>() -> Box<dyn SessionParseState> {
    Box::new(GeneratedEntrySessionState::new(Arc::new(
        SimpleGeneratedEntryAdapter::<L>::new(),
    )))
}
