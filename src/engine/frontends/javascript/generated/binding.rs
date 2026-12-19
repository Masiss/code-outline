//! Production-schema binding and token mapping for the generated JS subset.

use super::production_binding::production_binding;
use super::tokens::{fallback_terminal, generated_terminal_token_kind, map_terminal};
use super::wrapper_kinds::*;
use super::*;
use crate::engine::grammar::generated_tables;
use crate::engine::grammar::semantics::coretree_binding::{
    GeneratedRecoveryPolicy, RecoveryBinding, TerminalBinding,
};
pub(super) use crate::engine::grammar::semantics::{GeneratedArtifacts, build_generated_artifacts};
use crate::engine::schema::{LanguageSpec, NodeFlags, NodeKindSpec, TokenFlags};
use std::sync::OnceLock;

pub(super) fn artifacts() -> &'static GeneratedArtifacts {
    static ARTIFACTS: OnceLock<GeneratedArtifacts> = OnceLock::new();
    ARTIFACTS.get_or_init(build_artifacts)
}

fn generated_spec() -> &'static LanguageSpec {
    static SPEC: OnceLock<&'static LanguageSpec> = OnceLock::new();
    SPEC.get_or_init(|| {
        let production = super::super::frontend().spec();
        let mut node_kinds = production.node_kinds.to_vec();
        node_kinds.extend_from_slice(&GENERATED_WRAPPER_KINDS);
        let node_kinds: &'static [NodeKindSpec] = Box::leak(node_kinds.into_boxed_slice());
        let capabilities = production.capabilities;
        Box::leak(Box::new(LanguageSpec {
            id: "javascript-generated",
            name: "JavaScript generated subset",
            schema_version: production.schema_version,
            grammar_schema_version: production.grammar_schema_version,
            node_schema_version: production.node_schema_version,
            outline_projection_version: production.outline_projection_version,
            facts_schema_version: production.facts_schema_version,
            frontend_contract_version: production.frontend_contract_version,
            root_kind: production.root_kind,
            error_kind: production.error_kind,
            node_kinds,
            fields: production.fields,
            token_kinds: production.token_kinds,
            projection_cuts: production.projection_cuts,
            capabilities,
            unsupported: &[
                "generated_subset_grammar_only",
                "asi_not_in_generated_grammar",
                "jsx_not_in_generated_grammar",
                "typescript_not_in_generated_grammar",
            ],
        }))
    })
}

fn build_artifacts() -> GeneratedArtifacts {
    let grammar = generated_tables::js_subset_lalr::load_grammar();
    let spec = generated_spec();
    build_generated_artifacts(
        &grammar,
        generated_tables::js_subset_lalr::DENSE,
        spec,
        |grammar, table, spec, terminal_ids| {
            let terminals = grammar
                .terminals
                .iter()
                .map(|terminal| {
                    Some(TerminalBinding {
                        token_kind: generated_terminal_token_kind(terminal),
                        flags: TokenFlags::NONE,
                    })
                })
                .collect::<Vec<_>>();
            let productions = grammar
                .productions
                .iter()
                .enumerate()
                .map(|(index, production)| production_binding(grammar, index, production))
                .collect::<Vec<_>>();
            let production_flags = vec![NodeFlags::NONE; grammar.productions.len()];
            GrammarSchemaBinding::bind_entry_with_flags(
                grammar,
                table,
                spec,
                PROGRAM,
                terminals,
                productions,
                production_flags,
                RecoveryBinding {
                    error_node_kind: ERROR,
                    error_node_flags: NodeFlags::ERROR,
                    error_token_kind: TOK_PUNCT,
                    error_token_flags: TokenFlags::ERROR,
                    missing_token_kind: TOK_PUNCT,
                    missing_token_flags: TokenFlags::MISSING,
                },
            )
            .expect("production JavaScript schema binds generated subset grammar")
            .with_recovery_policy(GeneratedRecoveryPolicy {
                insertion_terminal: terminal_ids["IDENT"],
                synchronization_terminals: vec![terminal_ids["SEMI"]],
                report_sync_token_as_unexpected: true,
                general_insertion: true,
            })
            .expect("generated recovery policy binds to grammar terminals")
            .with_flattened_sequence_kinds(&[
                GENERATED_STATEMENTS,
                GENERATED_BINDING_LIST,
                GENERATED_PARAM_LIST,
                GENERATED_CLASS_MEMBERS,
                GENERATED_ARG_LIST,
                GENERATED_ELEMENTS,
                GENERATED_ELEMENT_LIST,
                GENERATED_SWITCH_CASES,
                GENERATED_CATCH_CLAUSES,
                GENERATED_OBJECT_ENTRIES,
                GENERATED_OBJECT_ENTRY_LIST,
                GENERATED_IMPORT_CLAUSE,
                GENERATED_IMPORT_SPECS,
                GENERATED_IMPORT_SPEC_LIST,
                GENERATED_IMPORT_SPEC,
                GENERATED_EXPORT_SPECS,
                GENERATED_EXPORT_SPEC_LIST,
                GENERATED_EXPORT_SPEC,
            ])
        },
    )
}

pub(super) fn map_tokens_with(
    artifacts: &GeneratedArtifacts,
    source: &str,
    tokens: &[LosslessToken],
) -> Result<Vec<BoundInputToken>, ()> {
    let mut mapped = Vec::with_capacity(tokens.len());
    for token in tokens.iter().copied() {
        if token.is_trivia() {
            mapped.push(BoundInputToken {
                terminal: None,
                token,
            });
            continue;
        }
        let mut token = token;
        let terminal = match map_terminal(&artifacts.terminal_ids, token, source) {
            Some(terminal) => terminal,
            None => {
                let terminal = fallback_terminal(&artifacts.terminal_ids, token).ok_or(())?;
                token.flags |= TokenFlags::ERROR;
                terminal
            }
        };
        mapped.push(BoundInputToken {
            terminal: Some(terminal),
            token,
        });
    }
    Ok(mapped)
}
