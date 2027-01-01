//! Generated Go language-package artifact initialization.

use crate::engine::grammar::generated_tables;
pub(super) use crate::engine::grammar::semantics::{GeneratedArtifacts, build_package_artifacts};
use std::sync::OnceLock;

pub(super) fn artifacts() -> &'static GeneratedArtifacts {
    static ARTIFACTS: OnceLock<GeneratedArtifacts> = OnceLock::new();
    ARTIFACTS.get_or_init(|| {
        build_package_artifacts(
            crate::engine::frontends::go::spec(),
            &generated_tables::go_subset_lalr::GRAMMAR_META,
            generated_tables::go_subset_lalr::DENSE.to_parse_table(),
            &generated_tables::go_subset_lalr::PACKAGE,
            generated_tables::go_subset_lalr::AUTOMATIC_SEMICOLON,
        )
    })
}
