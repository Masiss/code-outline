use super::core::PyParser;
use super::*;
use crate::engine::facts::DeclarationLowering;
use crate::engine::frontend::ParsePlan;
use crate::engine::lex_incremental::{
    IncrementalLex, IncrementalLexInPlace, LexDocument, build_lex_document,
    incremental_lex_document, incremental_lex_document_in_place,
};
use crate::engine::source::Edit;

impl Frontend for PyFrontend {
    fn spec(&self) -> &'static LanguageSpec {
        &PY_SPEC
    }

    fn guarantees_tree_invariants(&self) -> bool {
        true
    }

    fn localized_region_owns_diagnostics(&self) -> bool {
        true
    }

    fn prefer_out_of_place_lex(
        &self,
        _old_source: &str,
        old_tokens: &[LosslessToken],
        edit: &Edit,
        _new_source: &str,
    ) -> bool {
        crate::engine::frontends::shared::parse_invariance::edit_inside_flexible_token(
            self.spec(),
            old_tokens,
            edit,
            &["number", "string", "comment", "whitespace"],
        )
    }

    fn parse_tree_invariant_after_edit(
        &self,
        old_source: &str,
        new_source: &str,
        old_tokens: &[LosslessToken],
        new_tokens: &[LosslessToken],
        edit: &Edit,
    ) -> bool {
        crate::engine::frontends::shared::parse_invariance::script_tokens_are_parse_invariant(
            self.spec(),
            old_source,
            new_source,
            old_tokens,
            new_tokens,
            edit,
        )
    }

    fn reuse_boundary_safe(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        after_raw: usize,
        node: &GreenNode,
    ) -> bool {
        self.reuse_boundary_impl(source, tokens, after_raw, node)
    }

    fn tokenize(&self, source: &str) -> LexedSource {
        self.tokenize_impl(source)
    }

    fn tokenize_document(&self, source: &str) -> LexDocument {
        build_lex_document::<super::lexer::PyLexer<'_>>(source)
            .unwrap_or_else(|_| LexDocument::without_checkpoints(self.tokenize_impl(source)))
    }

    fn lex_incremental(
        &self,
        old_source: &str,
        old: &LexDocument,
        edit: &Edit,
        new_source: &str,
    ) -> Result<IncrementalLex, &'static str> {
        incremental_lex_document::<super::lexer::PyLexer<'_>>(old_source, old, edit, new_source)
    }

    fn lex_incremental_in_place(
        &self,
        old_source: &str,
        old: &mut LexDocument,
        edit: &Edit,
        new_source: &str,
    ) -> Result<Option<IncrementalLexInPlace>, &'static str> {
        incremental_lex_document_in_place::<super::lexer::PyLexer<'_>>(
            old_source, old, edit, new_source,
        )
        .map(Some)
    }

    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        parse_frontend_top_item(source, tokens, start, plan, budget, None)
    }

    fn parse_top_item_with_reuse<'a>(
        &self,
        source: &'a str,
        tokens: &'a [LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
        reuse: &'a mut crate::engine::frontend::ReuseCandidates,
    ) -> Result<ItemParse, &'static str> {
        parse_frontend_top_item(source, tokens, start, plan, budget, Some(reuse))
    }

    fn declaration_lowering(&self) -> Option<&'static dyn DeclarationLowering> {
        Some(&super::declarations::PY_DECLARATION_LOWERING)
    }

    fn item_trees_are_trivia_normalized(&self) -> bool {
        true
    }

    fn is_item_boundary_layout_token(&self, token: LosslessToken) -> bool {
        matches!(token.kind, super::TOK_INDENT | super::TOK_DEDENT)
    }

    fn reuse_statement_parent_kinds(&self) -> &'static [crate::engine::schema::NodeKindId] {
        &[super::BLOCK]
    }
}

fn parse_frontend_top_item<'a>(
    source: &'a str,
    tokens: &'a [LosslessToken],
    start: usize,
    plan: ParsePlan,
    budget: &mut ParseBudget,
    reuse: Option<&'a mut crate::engine::frontend::ReuseCandidates>,
) -> Result<ItemParse, &'static str> {
    let mut parser = PyParser {
        cursor: TokenCursor::new(source, tokens, start),
        depth: 0,
        pending_diagnostics: Vec::new(),
        pending_recovered: false,
        full_syntax: matches!(plan, ParsePlan::FullSyntax),
        reuse,
    };
    let mut buffer = EventBuffer::new();
    parser.parse_top_level(&mut buffer, budget);
    let node = event_buffer_to_green(&buffer).map_err(|_| "unbalanced_events")?;
    let diagnostics = std::mem::take(&mut parser.pending_diagnostics);
    Ok(crate::engine::frontends::common::finish_item(
        node,
        diagnostics,
        parser.pending_recovered,
        budget,
        parser.cursor.source_pos(),
    ))
}

impl<'a> PyParser<'a> {
    // Statements and expressions are grouped into domain submodules below.
}

mod collection;
mod decl;
mod expr;
mod stmt;
