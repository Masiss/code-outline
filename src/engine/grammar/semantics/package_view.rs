//! Package-view schema construction and terminal-id indexing.

use std::borrow::Cow;
use std::collections::HashMap;

use crate::engine::grammar::package::PackageView;
use crate::engine::grammar::{GrammarMetadata, TerminalId};
use crate::engine::schema::LanguageSpec;

pub(crate) fn build_package_spec(base: &LanguageSpec, package: &impl PackageView) -> LanguageSpec {
    let mut node_kinds = base.node_kinds.to_vec();
    node_kinds.extend(package.extra_node_kinds().iter().cloned());
    let mut token_kinds = base.token_kinds.to_vec();
    token_kinds.extend(package.extra_token_kinds().iter().cloned());
    LanguageSpec {
        id: package.id(),
        name: package.name(),
        schema_version: base.schema_version,
        grammar_schema_version: base.grammar_schema_version,
        node_schema_version: base.node_schema_version,
        outline_projection_version: base.outline_projection_version,
        facts_schema_version: base.facts_schema_version,
        frontend_contract_version: base.frontend_contract_version,
        root_kind: base.root_kind,
        error_kind: base.error_kind,
        node_kinds: Cow::Owned(node_kinds),
        fields: base.fields.clone(),
        token_kinds: Cow::Owned(token_kinds),
        projection_cuts: base.projection_cuts.clone(),
        capabilities: base.capabilities,
        unsupported: Cow::Owned(package.unsupported()),
    }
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
