//! Generated c subset frontend (grammar-dev): shared declaration lexer,
//! schema, checked-in package artifact and simple-generated adapter.

mod declarations;
pub mod generated;
pub mod lexer;
pub mod schema;

mod structural;
use crate::engine::frontends::simple_generated::SimpleGeneratedLanguage;
use crate::engine::grammar::semantics::GeneratedArtifacts;
use crate::engine::lex::LexedSource;
use crate::engine::lex_incremental::{IncrementalLex, LexDocument};
use crate::engine::schema::TokenKindId;
use crate::engine::source::Edit;
pub use lexer::{CLexer, tokenize};
pub use schema::*;

#[must_use]
pub fn spec() -> &'static crate::engine::schema::LanguageSpec {
    &schema::SPEC
}

pub struct CGenerated;

impl SimpleGeneratedLanguage for CGenerated {
    fn artifacts() -> &'static GeneratedArtifacts {
        generated::artifacts()
    }

    fn function_cut_markers() -> &'static [&'static str] {
        &[")"]
    }

    fn cut_parent_kinds() -> &'static [&'static str] {
        &["function_definition"]
    }

    fn tokenize(source: &str) -> LexedSource {
        generated::tokenize(source)
    }

    fn tokenize_document(source: &str) -> LexDocument {
        generated::tokenize_document(source)
    }

    fn lex_incremental(
        old_source: &str,
        old: &LexDocument,
        edit: &Edit,
        new_source: &str,
    ) -> Result<IncrementalLex, &'static str> {
        generated::lex_incremental(old_source, old, edit, new_source)
    }

    fn synthetic_kind() -> TokenKindId {
        TOK_WHITESPACE
    }

    fn validation_diagnostics(
        source: &str,
        tokens: &[crate::engine::lex::LosslessToken],
    ) -> Vec<crate::engine::diagnostics::CoreDiagnostic> {
        let mut diagnostics =
            crate::engine::frontends::shared::decl_scan::preprocessor_diagnostics(source, tokens);
        diagnostics.extend(
            crate::engine::frontends::shared::decl_scan::trailing_operator_diagnostics(
                source, tokens, true,
            ),
        );
        diagnostics.extend(
            crate::engine::frontends::shared::decl_validate::invalid_at_token_diagnostics(
                source, tokens,
            ),
        );
        diagnostics.extend(
            crate::engine::frontends::shared::decl_scan::unmatched_bracket_diagnostics(
                source, tokens,
            ),
        );
        diagnostics
    }

    fn local_validation_policy()
    -> Option<crate::engine::frontends::shared::decl_validate::LocalValidationPolicy> {
        Some(
            crate::engine::frontends::shared::decl_validate::LocalValidationPolicy {
                preprocessor: true,
                invalid_at: true,
                unmatched_brackets: true,
                trailing_operators: true,
            },
        )
    }

    fn structural_language()
    -> Option<&'static dyn crate::engine::frontends::shared::structural::StructuralLanguage> {
        Some(&structural::LANGUAGE)
    }

    fn declaration_lowering() -> Option<&'static dyn crate::engine::facts::DeclarationLowering> {
        Some(&declarations::C_DECLARATION_LOWERING)
    }

    fn aggregate_needs_tail_semicolon() -> bool {
        true
    }

    fn item_ends_after_macro_call() -> bool {
        true
    }
}
