//! Generated C# subset frontend (grammar-dev): shared simple-generated adapter,
//! lossless lexer, schema and checked-in package artifact.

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
pub use lexer::CSharpLexer;
pub use schema::*;

#[must_use]
pub fn spec() -> &'static crate::engine::schema::LanguageSpec {
    &schema::SPEC
}

pub struct CSharpGenerated;

impl SimpleGeneratedLanguage for CSharpGenerated {
    fn artifacts() -> &'static GeneratedArtifacts {
        generated::artifacts()
    }
    fn function_cut_markers() -> &'static [&'static str] {
        &["("]
    }
    fn cut_parent_kinds() -> &'static [&'static str] {
        &["method_declaration"]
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
    fn validation_diagnostics(
        source: &str,
        tokens: &[crate::engine::lex::LosslessToken],
    ) -> Vec<crate::engine::diagnostics::CoreDiagnostic> {
        crate::engine::frontends::shared::decl_scan::trailing_operator_diagnostics(
            source, tokens, false,
        )
    }

    fn session_checkpoints_enabled() -> bool {
        true
    }

    fn local_validation_policy()
    -> Option<crate::engine::frontends::shared::decl_validate::LocalValidationPolicy> {
        Some(
            crate::engine::frontends::shared::decl_validate::LocalValidationPolicy {
                preprocessor: false,
                invalid_at: false,
                unmatched_brackets: false,
                trailing_operators: true,
            },
        )
    }

    fn synthetic_kind() -> TokenKindId {
        TOK_WHITESPACE
    }

    fn recovery_member_wrapper() -> Option<(&'static str, &'static str)> {
        Some(("class __Recovery {", "}"))
    }

    fn member_container_kind_names() -> &'static [&'static str] {
        &[
            "namespace_declaration",
            "class_declaration",
            "struct_declaration",
            "interface_declaration",
            "record_declaration",
        ]
    }

    fn member_kind_names() -> &'static [&'static str] {
        &[
            "class_declaration",
            "struct_declaration",
            "interface_declaration",
            "enum_declaration",
            "record_declaration",
            "delegate_declaration",
            "method_declaration",
            "property_declaration",
            "field_declaration",
        ]
    }

    fn structural_language()
    -> Option<&'static dyn crate::engine::frontends::shared::structural::StructuralLanguage> {
        Some(&structural::LANGUAGE)
    }

    fn declaration_lowering() -> Option<&'static dyn crate::engine::facts::DeclarationLowering> {
        Some(&declarations::CSHARP_DECLARATION_LOWERING)
    }
}
