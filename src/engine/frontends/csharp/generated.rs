//! Generated C# language-package artifact initialization and frontend.

use super::{CSharpGenerated, CSharpLexer};
use crate::engine::frontend::Frontend;
use crate::engine::frontends::simple_generated::SimpleGeneratedFrontend;
use crate::engine::grammar::generated_tables;
use crate::engine::grammar::semantics::{GeneratedArtifacts, build_package_artifacts};
use std::sync::OnceLock;

static ARTIFACTS: OnceLock<GeneratedArtifacts> = OnceLock::new();

pub(super) fn artifacts() -> &'static GeneratedArtifacts {
    ARTIFACTS.get_or_init(|| {
        build_package_artifacts(
            super::spec(),
            &generated_tables::csharp_subset_lalr::GRAMMAR_META,
            generated_tables::csharp_subset_lalr::DENSE.to_parse_table(),
            &generated_tables::csharp_subset_lalr::PACKAGE,
            None,
        )
    })
}

static CSHARP_FRONTEND: SimpleGeneratedFrontend<CSharpGenerated> = SimpleGeneratedFrontend::new();

#[must_use]
pub fn frontend() -> &'static dyn Frontend {
    &CSHARP_FRONTEND
}

pub(super) fn tokenize(source: &str) -> crate::engine::lex::LexedSource {
    CSharpLexer::tokenize(source)
}

pub(super) fn tokenize_document(source: &str) -> crate::engine::lex_incremental::LexDocument {
    crate::engine::lex_incremental::build_lex_document::<CSharpLexer<'_>>(source).unwrap_or_else(
        |_| {
            crate::engine::lex_incremental::LexDocument::without_checkpoints(CSharpLexer::tokenize(
                source,
            ))
        },
    )
}

pub(super) fn lex_incremental(
    old_source: &str,
    old: &crate::engine::lex_incremental::LexDocument,
    edit: &crate::engine::source::Edit,
    new_source: &str,
) -> Result<crate::engine::lex_incremental::IncrementalLex, &'static str> {
    crate::engine::lex_incremental::incremental_lex_document::<CSharpLexer<'_>>(
        old_source, old, edit, new_source,
    )
}
