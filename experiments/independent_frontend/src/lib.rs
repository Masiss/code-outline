//! An external, statically registered Sprig syntax frontend.
#![forbid(unsafe_code)]

mod lexer;
mod parser;
pub mod spec;

use code_outline::engine::{
    budget::ParseBudget,
    frontend::{Frontend, ItemParse, ParsePlan},
    lex::{LexedSource, LosslessToken},
    lex_incremental::{IncrementalLex, LexDocument, build_lex_document, incremental_lex_document},
    schema::LanguageSpec,
    source::Edit,
    tree::GreenNode,
};
use lexer::Scanner;

pub struct Sprig;
pub static SPRIG: Sprig = Sprig;

impl Frontend for Sprig {
    fn spec(&self) -> &'static LanguageSpec {
        &spec::SPEC
    }

    fn tokenize(&self, source: &str) -> LexedSource {
        Scanner::scan(source)
    }

    fn tokenize_document(&self, source: &str) -> LexDocument {
        build_lex_document::<Scanner>(source)
            .unwrap_or_else(|_| LexDocument::without_checkpoints(self.tokenize(source)))
    }

    fn lex_incremental(
        &self,
        old_source: &str,
        old: &LexDocument,
        edit: &Edit,
        new_source: &str,
    ) -> Result<IncrementalLex, &'static str> {
        incremental_lex_document::<Scanner>(old_source, old, edit, new_source)
    }

    fn reuse_boundary_safe(
        &self,
        _source: &str,
        tokens: &[LosslessToken],
        after_raw: usize,
        node: &GreenNode,
    ) -> bool {
        // No following token can extend a clean, explicitly closed item.
        let Some(last) = after_raw.checked_sub(1).and_then(|i| tokens.get(i)) else {
            return false;
        };
        matches!(
            (node.kind, last.kind),
            (spec::FUNCTION, spec::RBRACE) | (spec::BINDING, spec::SEMI)
        )
    }

    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        if !self.supports_plan(plan) {
            return Err("unsupported_plan");
        }
        parser::item(source, tokens, start, budget)
    }
}
