//! Production-schema binding and terminal mapping for the generated Python
//! subset frontend. This owns Python schema/spec artifacts; document
//! validation and recovery reuse come from the core `parse_generated_document`
//! path.

use super::layout::TOK_LAYOUT_NEWLINE;
use super::tokens::terminal_token_kind;
use crate::engine::frontends::python::*;
use crate::engine::grammar::generated_tables;
use crate::engine::grammar::semantics::coretree_binding::{
    GeneratedRecoveryPolicy, GrammarSchemaBinding, ProductionBinding, RecoveryBinding,
    TerminalBinding,
};
pub(super) use crate::engine::grammar::semantics::{GeneratedArtifacts, build_generated_artifacts};
use crate::engine::schema::{
    Capabilities, LanguageSpec, NodeFlags, NodeKindId, NodeKindSpec, TokenFlags, TokenKindSpec,
};
use std::sync::OnceLock;

#[path = "production_binding.rs"]
mod production_binding;
use production_binding::production_behavior;

pub(super) const GEN_STATEMENTS: NodeKindId = 56;
pub(super) const GEN_PARAM_LIST: NodeKindId = 57;
pub(super) const GEN_ARG_LIST: NodeKindId = 58;
pub(super) const GEN_ELEMENT_LIST: NodeKindId = 59;
pub(super) const GEN_CLASS_BASES: NodeKindId = 60;
pub(super) const GEN_ELIF_CLAUSES: NodeKindId = 61;
pub(super) const GEN_IMPORT_ITEMS: NodeKindId = 62;
pub(super) const GEN_IMPORT_NAMES: NodeKindId = 63;
pub(super) const GEN_WITH_ITEMS: NodeKindId = 64;
pub(super) const GEN_WITH_ITEM: NodeKindId = 65;
pub(super) const GEN_EXCEPT_CLAUSES: NodeKindId = 66;
pub(super) const GEN_COMP_TAIL: NodeKindId = 67;
pub(super) const GEN_DICT_ENTRIES: NodeKindId = 68;
pub(super) const GEN_COMP_OP: NodeKindId = 69;
pub(super) const GEN_DECORATORS: NodeKindId = 70;
pub(super) const GEN_IDENT_LIST: NodeKindId = 71;
pub(super) const GEN_ASYNC_STMT: NodeKindId = 72;
pub(super) const GEN_YIELD_VALUE: NodeKindId = 73;
pub(super) const GEN_TYPE_ALIAS: NodeKindId = 74;
pub(super) const GEN_FSTRING_CHUNK: NodeKindId = 75;

pub(super) fn artifacts() -> &'static GeneratedArtifacts {
    static ARTIFACTS: OnceLock<GeneratedArtifacts> = OnceLock::new();
    ARTIFACTS.get_or_init(build_artifacts)
}

fn generated_spec() -> &'static LanguageSpec {
    static SPEC: OnceLock<&'static LanguageSpec> = OnceLock::new();
    SPEC.get_or_init(|| {
        let base = frontend().spec();
        let mut nodes = base.node_kinds.to_vec();
        nodes.extend([
            NodeKindSpec {
                id: GEN_STATEMENTS,
                name: "generated_statements",
            },
            NodeKindSpec {
                id: GEN_PARAM_LIST,
                name: "generated_param_list",
            },
            NodeKindSpec {
                id: GEN_ARG_LIST,
                name: "generated_arg_list",
            },
            NodeKindSpec {
                id: GEN_ELEMENT_LIST,
                name: "generated_element_list",
            },
            NodeKindSpec {
                id: GEN_CLASS_BASES,
                name: "generated_class_bases",
            },
            NodeKindSpec {
                id: GEN_ELIF_CLAUSES,
                name: "generated_elif_clauses",
            },
            NodeKindSpec {
                id: GEN_IMPORT_ITEMS,
                name: "generated_import_items",
            },
            NodeKindSpec {
                id: GEN_IMPORT_NAMES,
                name: "generated_import_names",
            },
            NodeKindSpec {
                id: GEN_WITH_ITEMS,
                name: "generated_with_items",
            },
            NodeKindSpec {
                id: GEN_WITH_ITEM,
                name: "generated_with_item",
            },
            NodeKindSpec {
                id: GEN_EXCEPT_CLAUSES,
                name: "generated_except_clauses",
            },
            NodeKindSpec {
                id: GEN_COMP_TAIL,
                name: "generated_comp_tail",
            },
            NodeKindSpec {
                id: GEN_DICT_ENTRIES,
                name: "generated_dict_entries",
            },
            NodeKindSpec {
                id: GEN_COMP_OP,
                name: "generated_comp_op",
            },
            NodeKindSpec {
                id: GEN_DECORATORS,
                name: "generated_decorators",
            },
            NodeKindSpec {
                id: GEN_IDENT_LIST,
                name: "generated_ident_list",
            },
            NodeKindSpec {
                id: GEN_ASYNC_STMT,
                name: "generated_async_stmt",
            },
            NodeKindSpec {
                id: GEN_YIELD_VALUE,
                name: "generated_yield_value",
            },
            NodeKindSpec {
                id: GEN_TYPE_ALIAS,
                name: "generated_type_alias",
            },
            NodeKindSpec {
                id: GEN_FSTRING_CHUNK,
                name: "generated_fstring_chunk",
            },
        ]);
        let nodes = Box::leak(nodes.into_boxed_slice());
        let mut tokens = base.token_kinds.to_vec();
        tokens.push(TokenKindSpec {
            id: TOK_LAYOUT_NEWLINE,
            name: "layout_newline",
            is_trivia: false,
        });
        let tokens = Box::leak(tokens.into_boxed_slice());
        Box::leak(Box::new(LanguageSpec {
            id: "python-generated",
            name: "Python Subset (generated)",
            schema_version: 1,
            grammar_schema_version: 1,
            node_schema_version: 1,
            outline_projection_version: base.outline_projection_version,
            facts_schema_version: base.facts_schema_version,
            frontend_contract_version: base.frontend_contract_version,
            root_kind: MODULE,
            error_kind: ERROR,
            node_kinds: nodes,
            fields: base.fields,
            token_kinds: tokens,
            projection_cuts: base.projection_cuts,
            capabilities: Capabilities {
                full_syntax: true,
                surface_syntax: true,
                incremental: true,
                queries: true,
                recovery: true,
                outline_projection: true,
                facts_projection: false,
            },
            unsupported: &[
                "generated_python_subset_only",
                "full_python_syntax_not_in_subset_grammar",
            ],
        }))
    })
}

fn build_artifacts() -> GeneratedArtifacts {
    let grammar = generated_tables::python_subset_lalr::load_grammar();
    let spec = generated_spec();
    build_generated_artifacts(
        &grammar,
        generated_tables::python_subset_lalr::DENSE,
        spec,
        |grammar, table, spec, terminal_ids| {
            let terminals = grammar
                .terminals
                .iter()
                .map(|terminal| {
                    Some(TerminalBinding {
                        token_kind: terminal_token_kind(terminal),
                        flags: TokenFlags::NONE,
                    })
                })
                .collect::<Vec<_>>();
            let productions = grammar
                .productions
                .iter()
                .map(|production| {
                    let lhs = &grammar.nonterminals[production.lhs as usize];
                    let rhs = production
                        .rhs
                        .iter()
                        .map(|&symbol| match symbol {
                            crate::engine::grammar::SymbolId::Terminal(id) => {
                                grammar.terminals[id as usize].as_str()
                            }
                            crate::engine::grammar::SymbolId::Nonterminal(id) => {
                                grammar.nonterminals[id as usize].as_str()
                            }
                        })
                        .collect::<Vec<_>>();
                    ProductionBinding {
                        behavior: production_behavior(lhs, &rhs),
                    }
                })
                .collect::<Vec<_>>();
            let production_flags = vec![NodeFlags::NONE; grammar.productions.len()];
            GrammarSchemaBinding::bind_entry_with_flags(
                grammar,
                table,
                spec,
                MODULE,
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
            .expect("production Python schema binds generated subset grammar")
            .with_recovery_policy(GeneratedRecoveryPolicy {
                insertion_terminal: terminal_ids["IDENT"],
                synchronization_terminals: vec![terminal_ids["NEWLINE"]],
                report_sync_token_as_unexpected: true,
                general_insertion: true,
            })
            .expect("generated Python recovery policy binds to grammar terminals")
            .with_flattened_sequence_kinds(&[
                GEN_STATEMENTS,
                GEN_PARAM_LIST,
                GEN_ARG_LIST,
                GEN_ELEMENT_LIST,
                GEN_CLASS_BASES,
                GEN_ELIF_CLAUSES,
                GEN_IMPORT_ITEMS,
                GEN_IMPORT_NAMES,
                GEN_WITH_ITEMS,
                GEN_EXCEPT_CLAUSES,
                GEN_COMP_TAIL,
                GEN_DICT_ENTRIES,
                GEN_DECORATORS,
                GEN_IDENT_LIST,
            ])
        },
    )
}
