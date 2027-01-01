//! Package-view schema construction and terminal-id indexing.

use std::collections::HashMap;

use crate::engine::grammar::package::PackageView;
use crate::engine::grammar::{GrammarMetadata, TerminalId};
use crate::engine::schema::LanguageSpec;

pub(crate) fn build_package_spec(
    base: &'static LanguageSpec,
    package: &impl PackageView,
) -> &'static LanguageSpec {
    let mut node_kinds = base.node_kinds.to_vec();
    node_kinds.extend_from_slice(package.extra_node_kinds());
    let node_kinds: &'static [crate::engine::schema::NodeKindSpec] =
        Box::leak(node_kinds.into_boxed_slice());
    let mut token_kinds = base.token_kinds.to_vec();
    token_kinds.extend_from_slice(package.extra_token_kinds());
    let token_kinds: &'static [crate::engine::schema::TokenKindSpec] =
        Box::leak(token_kinds.into_boxed_slice());
    let unsupported: &'static [&'static str] = Box::leak(
        package
            .unsupported()
            .into_iter()
            .map(|value| match value {
                std::borrow::Cow::Borrowed(value) => value,
                std::borrow::Cow::Owned(value) => Box::leak(value.into_boxed_str()) as &'static str,
            })
            .collect::<Vec<_>>()
            .into_boxed_slice(),
    );
    let id = match package.id() {
        std::borrow::Cow::Borrowed(value) => value,
        std::borrow::Cow::Owned(value) => Box::leak(value.into_boxed_str()) as &'static str,
    };
    let name = match package.name() {
        std::borrow::Cow::Borrowed(value) => value,
        std::borrow::Cow::Owned(value) => Box::leak(value.into_boxed_str()) as &'static str,
    };
    Box::leak(Box::new(LanguageSpec {
        id,
        name,
        schema_version: base.schema_version,
        grammar_schema_version: base.grammar_schema_version,
        node_schema_version: base.node_schema_version,
        outline_projection_version: base.outline_projection_version,
        facts_schema_version: base.facts_schema_version,
        frontend_contract_version: base.frontend_contract_version,
        root_kind: base.root_kind,
        error_kind: base.error_kind,
        node_kinds,
        fields: base.fields,
        token_kinds,
        projection_cuts: base.projection_cuts,
        capabilities: base.capabilities,
        unsupported,
    }))
}

pub(super) fn terminal_ids(grammar: &GrammarMetadata<'_>) -> HashMap<String, TerminalId> {
    let mut ids = HashMap::with_capacity(grammar.terminals.len());
    for (index, name) in grammar.terminals.iter().enumerate() {
        if let Ok(terminal) = TerminalId::try_from(index) {
            ids.insert((*name).to_owned(), terminal);
        }
    }
    ids
}
