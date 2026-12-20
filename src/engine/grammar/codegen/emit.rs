//! Rust source emission for generated grammar tables and language packages.

use super::dense;
use super::{
    CompactTable, Grammar, ParseTable, ResolvedPackage, emit_package_data, provenance_digest,
};
use std::fmt::Write;

fn push_slice<T: std::fmt::Display>(out: &mut String, name: &str, ty: &str, values: &[T]) {
    let _ = writeln!(out, "    pub const {name}: &[{ty}] = &[");
    const LINE_WIDTH: usize = 99;
    const INDENT: &str = "        ";
    if ty == "i32" {
        // Signed entries include negative literals, which rustfmt lays out
        // one item per line in mixed-sign arrays. Match that stable layout.
        for value in values {
            let _ = writeln!(out, "{INDENT}{value},");
        }
        out.push_str("    ];\n");
        return;
    }
    let mut line = String::from(INDENT);
    for value in values {
        let rendered = value.to_string();
        let separator = if line.len() == INDENT.len() { 0 } else { 2 };
        // Keep one column for the trailing comma when checking the line width.
        if line.len() + separator + rendered.len() + 1 > LINE_WIDTH && line.len() > INDENT.len() {
            line.push(',');
            line.push('\n');
            out.push_str(&line);
            line.clear();
            line.push_str(INDENT);
        } else if separator > 0 {
            line.push_str(", ");
        }
        line.push_str(&rendered);
    }
    if line.len() > INDENT.len() {
        line.push(',');
        line.push('\n');
        out.push_str(&line);
    }
    out.push_str("    ];\n");
}

/// Emit a deterministic Rust module for one table with provenance digests.
#[must_use]
pub fn emit_table_module(module_name: &str, table: &ParseTable) -> String {
    emit_table_module_inner(module_name, table, None, None)
}

/// Emit a table module together with immutable grammar metadata so generated
/// bindings can initialize without parsing grammar source at runtime.
#[must_use]
pub fn emit_table_module_with_grammar(
    module_name: &str,
    table: &ParseTable,
    grammar: &Grammar,
) -> String {
    emit_table_module_inner(module_name, table, Some(grammar), None)
}

/// Emit a table module with grammar metadata and resolved language-package
/// metadata.
#[must_use]
pub fn emit_table_module_with_package(
    module_name: &str,
    table: &ParseTable,
    grammar: &Grammar,
    package: &ResolvedPackage,
) -> String {
    emit_table_module_inner(module_name, table, Some(grammar), Some(package))
}

fn emit_table_module_inner(
    module_name: &str,
    table: &ParseTable,
    grammar: Option<&Grammar>,
    package: Option<&ResolvedPackage>,
) -> String {
    let compact = CompactTable::from_dense(table);
    let mut out = String::new();
    let _ = writeln!(out, "pub mod {module_name} {{");
    if grammar.is_some() {
        out.push_str("    use crate::engine::grammar::codegen::GeneratedDenseTableData;\n");
    } else {
        out.push_str("    use crate::engine::grammar::codegen::GeneratedTableData;\n");
    }
    let _ = writeln!(
        out,
        "    pub const GRAMMAR_DIGEST: u64 = {};",
        compact.grammar_digest
    );
    let _ = writeln!(
        out,
        "    pub const TABLE_DIGEST: u64 = {};",
        compact.table_digest
    );
    let _ = writeln!(
        out,
        "    pub const STATE_COUNT: u32 = {};",
        compact.state_count
    );
    let _ = writeln!(
        out,
        "    pub const DENSE_BYTES: usize = {};",
        compact.dense_bytes
    );
    let _ = writeln!(
        out,
        "    pub const COMPACT_BYTES: usize = {};",
        compact.compact_bytes
    );
    if grammar.is_some() {
        dense::emit_dense_manifest(&mut out, table);
    } else {
        push_slice(
            &mut out,
            "PRODUCTION_RHS_LEN",
            "u32",
            &compact.production_rhs_len,
        );
        push_slice(&mut out, "PRODUCTION_LHS", "u16", &compact.production_lhs);
        push_slice(&mut out, "ACTION_DEFAULT", "u32", &compact.action_default);
        push_slice(
            &mut out,
            "ACTION_ROW_OFFSETS",
            "u32",
            &compact.action_row_offsets,
        );
        push_slice(
            &mut out,
            "ACTION_EXCEPTION_TERM",
            "u16",
            &compact.action_exception_term,
        );
        push_slice(
            &mut out,
            "ACTION_EXCEPTION_CELL",
            "u32",
            &compact.action_exception_cell,
        );
        push_slice(&mut out, "CELL_OFFSETS", "u32", &compact.cell_offsets);
        push_slice(&mut out, "CELL_ACTIONS", "i32", &compact.cell_actions);
        push_slice(&mut out, "GOTO_DEFAULT", "u32", &compact.goto_default);
        push_slice(
            &mut out,
            "GOTO_ROW_OFFSETS",
            "u32",
            &compact.goto_row_offsets,
        );
        push_slice(
            &mut out,
            "GOTO_EXCEPTION_NT",
            "u16",
            &compact.goto_exception_nt,
        );
        push_slice(
            &mut out,
            "GOTO_EXCEPTION_STATE",
            "u32",
            &compact.goto_exception_state,
        );
        out.push_str("    pub const DATA: GeneratedTableData<'static> = GeneratedTableData {\n");
        let _ = writeln!(out, "        algorithm: \"{}\",", compact.algorithm.name());
        let _ = writeln!(out, "        grammar_name: \"{}\",", compact.grammar_name);
        let _ = writeln!(out, "        grammar_version: {},", compact.grammar_version);
        out.push_str("        grammar_digest: GRAMMAR_DIGEST,\n");
        out.push_str("        table_digest: TABLE_DIGEST,\n");
        let _ = writeln!(out, "        terminal_count: {},", compact.terminal_count);
        let _ = writeln!(
            out,
            "        nonterminal_count: {},",
            compact.nonterminal_count
        );
        out.push_str("        state_count: STATE_COUNT,\n");
        let _ = writeln!(
            out,
            "        production_count: {},",
            compact.production_count
        );
        for (field, constant) in [
            ("production_rhs_len", "PRODUCTION_RHS_LEN"),
            ("production_lhs", "PRODUCTION_LHS"),
            ("action_default", "ACTION_DEFAULT"),
            ("action_row_offsets", "ACTION_ROW_OFFSETS"),
            ("action_exception_term", "ACTION_EXCEPTION_TERM"),
            ("action_exception_cell", "ACTION_EXCEPTION_CELL"),
            ("cell_offsets", "CELL_OFFSETS"),
            ("cell_actions", "CELL_ACTIONS"),
            ("goto_default", "GOTO_DEFAULT"),
            ("goto_row_offsets", "GOTO_ROW_OFFSETS"),
            ("goto_exception_nt", "GOTO_EXCEPTION_NT"),
            ("goto_exception_state", "GOTO_EXCEPTION_STATE"),
        ] {
            let _ = writeln!(out, "        {field}: {constant},");
        }
        out.push_str("    };\n");
    }
    if let Some(grammar) = grammar {
        emit_grammar_metadata(&mut out, grammar);
    }
    if let Some(package) = package {
        out.push('\n');
        out.push_str(&emit_package_data(package));
    }
    out.push_str("}\n");
    out
}

fn emit_grammar_metadata(out: &mut String, grammar: &Grammar) {
    out.push_str("\n    #[rustfmt::skip]\n    pub const GRAMMAR_TERMINALS: &[&str] = &[\n");
    for terminal in &grammar.terminals {
        let _ = writeln!(out, "        {:?},", terminal);
    }
    out.push_str("    ];\n");
    out.push_str("    #[rustfmt::skip]\n    pub const GRAMMAR_META: crate::engine::grammar::GrammarMetadata<'static> =\n");
    out.push_str("        crate::engine::grammar::GrammarMetadata {\n");
    let _ = writeln!(out, "            name: {:?},", grammar.name);
    let _ = writeln!(out, "            version: {},", grammar.version);
    let _ = writeln!(out, "            start: {},", grammar.start);
    let _ = writeln!(
        out,
        "            production_count: {},",
        grammar.productions.len()
    );
    out.push_str("            grammar_digest: GRAMMAR_DIGEST,\n");
    out.push_str("            terminals: GRAMMAR_TERMINALS,\n        };\n");
}

/// Emit all generated grammar modules in deterministic sorted module order.
#[must_use]
pub fn emit_generated_module(entries: &[(&str, &ParseTable)]) -> String {
    let mut sorted: Vec<&(&str, &ParseTable)> = entries.iter().collect();
    sorted.sort_by_key(|(name, _)| *name);
    let mut out = String::new();
    out.push_str("// @generated by grammar-dev codegen; do not edit by hand.\n");
    out.push_str(
        "// Regenerate with: cargo run --features grammar-dev --example grammar_codegen\n",
    );
    let mut digest_input = String::new();
    for (name, table) in &sorted {
        digest_input.push_str(name);
        digest_input.push(':');
        digest_input.push_str(&table.table_digest.to_string());
        digest_input.push('\n');
    }
    let _ = writeln!(
        out,
        "// aggregate_digest = {}",
        provenance_digest(digest_input.as_bytes())
    );
    for (name, table) in sorted {
        out.push('\n');
        out.push_str(&emit_table_module(name, table));
    }
    out
}

/// Emit generated table modules with immutable grammar metadata for runtime
/// artifact initialization without grammar-source parsing.
#[must_use]
pub fn emit_generated_module_with_grammars(entries: &[(&str, &ParseTable, &Grammar)]) -> String {
    let mut sorted: Vec<&(&str, &ParseTable, &Grammar)> = entries.iter().collect();
    sorted.sort_by_key(|(name, _, _)| *name);
    let mut out = String::new();
    out.push_str("// @generated by grammar-dev codegen; do not edit by hand.\n");
    out.push_str(
        "// Regenerate with: cargo run --features grammar-dev --example grammar_codegen\n",
    );
    let mut digest_input = String::new();
    for (name, table, _) in &sorted {
        digest_input.push_str(name);
        digest_input.push(':');
        digest_input.push_str(&table.table_digest.to_string());
        digest_input.push('\n');
    }
    let _ = writeln!(
        out,
        "// aggregate_digest = {}",
        provenance_digest(digest_input.as_bytes())
    );
    for (name, table, grammar) in sorted {
        out.push('\n');
        out.push_str(&emit_table_module_with_grammar(name, table, grammar));
    }
    out
}

/// One generated language module input for package-aware code generation.
pub struct GeneratedModuleInput<'a> {
    pub module_name: &'a str,
    pub table: &'a ParseTable,
    pub grammar: &'a Grammar,
    pub package: &'a ResolvedPackage,
}

/// Emit generated modules with grammar and language-package metadata in
/// deterministic sorted module order.
#[must_use]
pub fn emit_generated_module_with_packages(entries: &[GeneratedModuleInput<'_>]) -> String {
    let mut sorted: Vec<&GeneratedModuleInput<'_>> = entries.iter().collect();
    sorted.sort_by_key(|entry| entry.module_name);
    let mut out = String::new();
    out.push_str("// @generated by grammar-dev codegen; do not edit by hand.\n");
    out.push_str(
        "// Regenerate with: cargo run --features grammar-dev --example grammar_codegen\n",
    );
    let mut digest_input = String::new();
    for entry in &sorted {
        digest_input.push_str(entry.module_name);
        digest_input.push(':');
        digest_input.push_str(&entry.table.table_digest.to_string());
        digest_input.push(':');
        let package_bytes = emit_package_data(entry.package);
        digest_input.push_str(&provenance_digest(package_bytes.as_bytes()).to_string());
        digest_input.push('\n');
    }
    let _ = writeln!(
        out,
        "// aggregate_digest = {}",
        provenance_digest(digest_input.as_bytes())
    );
    for entry in sorted {
        out.push('\n');
        out.push_str(&emit_table_module_with_package(
            entry.module_name,
            entry.table,
            entry.grammar,
            entry.package,
        ));
    }
    out
}
