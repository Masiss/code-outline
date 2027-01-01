//! Generated JavaScript language-package artifact initialization.

use super::tokens;
use crate::engine::grammar::generated_tables;
use crate::engine::grammar::semantics::coretree_parser::BoundInputToken;
pub(super) use crate::engine::grammar::semantics::{GeneratedArtifacts, build_package_artifacts};
use crate::engine::lex::LosslessToken;
use std::sync::OnceLock;

pub(super) fn artifacts() -> &'static GeneratedArtifacts {
    static ARTIFACTS: OnceLock<GeneratedArtifacts> = OnceLock::new();
    ARTIFACTS.get_or_init(|| {
        build_package_artifacts(
            crate::engine::frontends::javascript::frontend().spec(),
            &generated_tables::js_subset_lalr::GRAMMAR_META,
            generated_tables::js_subset_lalr::DENSE.to_parse_table(),
            &generated_tables::js_subset_lalr::PACKAGE,
            generated_tables::js_subset_lalr::AUTOMATIC_SEMICOLON,
        )
    })
}

pub(super) fn map_tokens_with(
    artifacts: &GeneratedArtifacts,
    source: &str,
    tokens: &[LosslessToken],
) -> Result<Vec<BoundInputToken>, ()> {
    tokens::map_tokens_with(artifacts, source, tokens)
}
