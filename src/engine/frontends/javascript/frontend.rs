//! `Frontend` trait wiring for the JavaScript/TypeScript frontend.

use super::core::JsParser;
use super::*;
use crate::engine::facts::DeclarationLowering;
use crate::engine::frontend::ParsePlan;
use crate::engine::lex_incremental::{
    IncrementalLex, IncrementalLexInPlace, LexDocument, PrefixPreservingLex, build_lex_document,
    incremental_lex_document, incremental_lex_document_in_place,
    incremental_lex_document_prefix_in_place,
};
use crate::engine::source::Edit;

impl Frontend for JsFrontend {
    fn spec(&self) -> &'static LanguageSpec {
        self.spec
    }

    fn declaration_lowering(&self) -> Option<&'static dyn DeclarationLowering> {
        Some(&super::declarations::JS_DECLARATION_LOWERING)
    }

    fn guarantees_tree_invariants(&self) -> bool {
        true
    }

    fn localized_region_owns_diagnostics(&self) -> bool {
        true
    }

    fn localized_region_owns_validation_diagnostics(&self) -> bool {
        true
    }

    fn localized_region_can_trim_prefix_boundary(&self) -> bool {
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
            self.spec,
            old_tokens,
            edit,
            &["number", "string", "comment", "doc_comment", "whitespace"],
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
            self.spec, old_source, new_source, old_tokens, new_tokens, edit,
        )
    }

    fn may_produce_opaque_regions_with_tokens(
        &self,
        plan: ParsePlan,
        tokens: &[LosslessToken],
    ) -> bool {
        if plan == ParsePlan::FullSyntax {
            tokens.iter().any(|token| {
                token
                    .flags
                    .contains(crate::engine::schema::TokenFlags::OPAQUE)
            })
        } else {
            true
        }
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

    fn document_validation_diagnostics(
        &self,
        source: &str,
        tokens: &[LosslessToken],
    ) -> Vec<crate::engine::diagnostics::CoreDiagnostic> {
        let mut diagnostics = Vec::new();
        for token in tokens {
            if token.is_trivia() || token.text(source) != "@" {
                continue;
            }
            let start = token.span.start as usize;
            if start > 0 && source.as_bytes().get(start - 1) == Some(&b'@') {
                diagnostics.push(crate::engine::diagnostics::CoreDiagnostic::new(
                    crate::engine::diagnostics::DiagnosticKind::UnexpectedToken,
                    token.span,
                ));
            }
        }
        diagnostics
    }

    fn tokenize(&self, source: &str) -> LexedSource {
        self.tokenize_impl(source)
    }

    fn tokenize_document(&self, source: &str) -> LexDocument {
        if self._typescript {
            build_lex_document::<super::lexer::TsLexer<'_>>(source)
                .unwrap_or_else(|_| LexDocument::without_checkpoints(self.tokenize_impl(source)))
        } else {
            build_lex_document::<super::lexer::JsLexer<'_>>(source)
                .unwrap_or_else(|_| LexDocument::without_checkpoints(self.tokenize_impl(source)))
        }
    }

    fn lex_incremental(
        &self,
        old_source: &str,
        old: &LexDocument,
        edit: &Edit,
        new_source: &str,
    ) -> Result<IncrementalLex, &'static str> {
        if self._typescript {
            incremental_lex_document::<super::lexer::TsLexer<'_>>(old_source, old, edit, new_source)
        } else {
            incremental_lex_document::<super::lexer::JsLexer<'_>>(old_source, old, edit, new_source)
        }
    }

    fn lex_incremental_in_place(
        &self,
        old_source: &str,
        old: &mut LexDocument,
        edit: &Edit,
        new_source: &str,
    ) -> Result<Option<IncrementalLexInPlace>, &'static str> {
        let result = if self._typescript {
            incremental_lex_document_in_place::<super::lexer::TsLexer<'_>>(
                old_source, old, edit, new_source,
            )?
        } else {
            incremental_lex_document_in_place::<super::lexer::JsLexer<'_>>(
                old_source, old, edit, new_source,
            )?
        };
        Ok(Some(result))
    }

    fn lex_prefix_in_place(
        &self,
        old_source: &str,
        old: &mut LexDocument,
        edit: &Edit,
        new_source: &str,
    ) -> Result<Option<PrefixPreservingLex>, &'static str> {
        let mut result = if self._typescript {
            incremental_lex_document_prefix_in_place::<super::lexer::TsLexer<'_>>(
                old_source, old, edit, new_source,
            )?
        } else {
            incremental_lex_document_prefix_in_place::<super::lexer::JsLexer<'_>>(
                old_source, old, edit, new_source,
            )?
        };
        if let Some(result) = result.as_mut()
            && result.document_unchanged
            && edit_touches_only_parse_invariant_literals(&old.lexed.tokens, edit)
        {
            result.parse_tree_invariant = true;
        }
        Ok(result)
    }

    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        parse_frontend_top_item(
            source,
            tokens,
            start,
            plan,
            budget,
            self._typescript,
            None,
            false,
        )
    }

    fn parse_top_item_summary(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        parse_frontend_top_item(
            source,
            tokens,
            start,
            plan,
            budget,
            self._typescript,
            None,
            true,
        )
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
        parse_frontend_top_item(
            source,
            tokens,
            start,
            plan,
            budget,
            self._typescript,
            Some(reuse),
            false,
        )
    }

    fn item_trees_are_trivia_normalized(&self) -> bool {
        true
    }

    fn reuse_statement_parent_kinds(&self) -> &'static [crate::engine::schema::NodeKindId] {
        &[super::STATEMENT_BLOCK]
    }
}

#[allow(clippy::too_many_arguments)]
fn parse_frontend_top_item<'a>(
    source: &'a str,
    tokens: &'a [LosslessToken],
    start: usize,
    plan: ParsePlan,
    budget: &mut ParseBudget,
    typescript: bool,
    reuse: Option<&'a mut crate::engine::frontend::ReuseCandidates>,
    summary: bool,
) -> Result<ItemParse, &'static str> {
    let mut parser = JsParser {
        cursor: TokenCursor::new(source, tokens, start),
        depth: 0,
        pending_diagnostics: Vec::new(),
        pending_recovered: false,
        full_syntax: matches!(plan, ParsePlan::FullSyntax),
        summary,
        summary_trim_suppressed: false,
        discard_nodes: false,
        typescript,
        reuse,
    };
    let mut buffer = EventBuffer::new();
    parser.parse_top_level(&mut buffer, budget);
    let node = if summary {
        crate::engine::events::event_buffer_to_green_summary(&buffer, |kind, parent| {
            kind == super::STATEMENT_BLOCK
                && matches!(
                    parent,
                    Some(
                        super::FUNCTION_DECLARATION
                            | super::METHOD_DEFINITION
                            | super::FUNCTION_EXPRESSION
                            | super::ARROW_FUNCTION
                    )
                )
        })
    } else {
        event_buffer_to_green(&buffer)
    }
    .map_err(|_| "unbalanced_events")?;
    let diagnostics = std::mem::take(&mut parser.pending_diagnostics);
    Ok(crate::engine::frontends::common::finish_item(
        node,
        diagnostics,
        parser.pending_recovered,
        budget,
        parser.cursor.source_pos(),
    ))
}

fn edit_touches_only_parse_invariant_literals(tokens: &[LosslessToken], edit: &Edit) -> bool {
    if edit.end <= edit.start {
        return false;
    }
    let start_index = tokens.partition_point(|token| token.span.end <= edit.start);
    let mut found = false;
    for token in &tokens[start_index..] {
        if token.span.start >= edit.end {
            break;
        }
        found = true;
        if !matches!(token.kind, TOK_NUMBER | TOK_STRING | TOK_REGEX) {
            return false;
        }
    }
    found
}
