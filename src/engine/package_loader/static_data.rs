//! Convert resolved package data and parse tables into immutable static artifacts.

use crate::engine::grammar::codegen::{
    GeneratedDenseTableData, ResolvedAutomaticSemicolonSpec, ResolvedPackage,
};
use crate::engine::grammar::lr::{ParseTable, TableAlgorithm};
use crate::engine::grammar::package::{
    AutomaticSemicolonSpec, PackageData, RecoverySpec, TerminalSpec,
};
use crate::engine::grammar::{Grammar, GrammarMetadata};
use crate::engine::schema::{NodeFlags, TokenFlags};

fn leak_str(value: String) -> &'static str {
    Box::leak(value.into_boxed_str())
}

fn leak_slice<T>(values: Vec<T>) -> &'static [T] {
    Box::leak(values.into_boxed_slice())
}

pub(super) fn leak_package_data(
    resolved: ResolvedPackage,
) -> (&'static PackageData, Option<AutomaticSemicolonSpec>) {
    let id = leak_str(resolved.id);
    let name = leak_str(resolved.name);
    let unsupported = leak_slice(
        resolved
            .unsupported
            .into_iter()
            .map(leak_str)
            .collect::<Vec<_>>(),
    );
    let automatic_semicolon = resolved.automatic_semicolon.map(leak_automatic_semicolon);
    let terminal_specs = leak_slice(
        resolved
            .terminal_specs
            .into_iter()
            .map(|(token_kind, flags, texts, special)| TerminalSpec {
                token_kind,
                flags: TokenFlags(flags),
                texts: leak_slice(texts.into_iter().map(leak_str).collect::<Vec<_>>()),
                special,
            })
            .collect::<Vec<_>>(),
    );
    let fallbacks = leak_slice(resolved.fallbacks);
    let production_kinds = leak_slice(resolved.production_kinds);
    let production_field_offsets = leak_slice(resolved.production_field_offsets);
    let production_fields = leak_slice(resolved.production_fields);
    let extra_node_kinds = leak_slice(resolved.extra_node_kinds);
    let extra_token_kinds = leak_slice(resolved.extra_token_kinds);
    let synchronization_terminals = leak_slice(resolved.synchronization_terminals);
    let flattened_sequence_kinds = leak_slice(resolved.flattened_sequence_kinds);
    let package = Box::leak(Box::new(PackageData {
        id,
        name,
        entry_kind: resolved.entry_kind,
        extra_node_kinds,
        extra_token_kinds,
        unsupported,
        terminal_specs,
        fallbacks,
        production_kinds,
        production_field_offsets,
        production_fields,
        recovery: RecoverySpec {
            error_node_kind: resolved.error_node_kind,
            error_node_flags: NodeFlags(resolved.error_node_flags),
            error_token_kind: resolved.error_token_kind,
            error_token_flags: TokenFlags(resolved.error_token_flags),
            missing_token_kind: resolved.missing_token_kind,
            missing_token_flags: TokenFlags(resolved.missing_token_flags),
            insertion_terminal: resolved.insertion_terminal,
            synchronization_terminals,
            report_sync_token_as_unexpected: resolved.report_sync_token_as_unexpected,
            general_insertion: resolved.general_insertion,
            flattened_sequence_kinds,
        },
    }));
    (package, automatic_semicolon)
}

fn leak_automatic_semicolon(spec: ResolvedAutomaticSemicolonSpec) -> AutomaticSemicolonSpec {
    AutomaticSemicolonSpec {
        terminal: spec.terminal,
        restricted_after: leak_slice(spec.restricted_after),
        forbidden_after: leak_slice(spec.forbidden_after),
        non_terminating_after: leak_slice(spec.non_terminating_after),
        restricted_before: leak_slice(spec.restricted_before),
        forbidden_before: leak_slice(spec.forbidden_before),
    }
}

pub(super) fn leak_grammar_metadata(grammar: &Grammar) -> &'static GrammarMetadata<'static> {
    let terminals = leak_slice(
        grammar
            .terminals
            .iter()
            .cloned()
            .map(leak_str)
            .collect::<Vec<_>>(),
    );
    Box::leak(Box::new(GrammarMetadata {
        name: leak_str(grammar.name.clone()),
        version: grammar.version,
        start: grammar.start,
        production_count: grammar.productions.len(),
        grammar_digest: grammar.grammar_digest,
        terminals,
    }))
}

pub(super) fn leak_dense_table(
    table: &ParseTable,
    algorithm: TableAlgorithm,
) -> GeneratedDenseTableData<'static> {
    let conflict_action_codes = table
        .conflict_actions
        .iter()
        .map(|action| action.encode())
        .collect::<Vec<_>>();
    GeneratedDenseTableData {
        algorithm: algorithm.name(),
        grammar_name: leak_str(table.grammar_name.clone()),
        grammar_version: table.grammar_version,
        grammar_digest: table.grammar_digest,
        table_digest: table.table_digest,
        terminal_count: table.terminal_count,
        nonterminal_count: table.nonterminal_count,
        state_count: table.state_count,
        production_count: table.production_count,
        production_rhs_len: leak_slice(table.production_rhs_len.clone()),
        production_lhs: leak_slice(table.production_lhs.clone()),
        action_codes: leak_slice(table.action_codes.clone()),
        contextual_offsets: leak_slice(table.contextual_offsets.clone()),
        contextual_terminals: leak_slice(table.contextual_terminals.clone()),
        contextual_primary_mask: leak_slice(table.contextual_primary_mask.clone()),
        conflict_cells: leak_slice(table.conflict_cells.clone()),
        conflict_offsets: leak_slice(table.conflict_offsets.clone()),
        conflict_action_codes: leak_slice(conflict_action_codes),
        gotos: leak_slice(table.gotos.clone()),
    }
}
