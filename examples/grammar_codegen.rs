//! Regenerate the checked-in grammar tables with provenance digests.
//!
//! Run with: cargo run --features grammar-dev --example grammar_codegen

use code_outline::engine::grammar::codegen::emit_generated_module_with_grammars;
use code_outline::engine::grammar::lr::{TableAlgorithm, build_table};
use code_outline::engine::grammar::research::e1_models::{E1Language, model_grammar};
use std::fs;
use std::path::PathBuf;

fn main() {
    let mut tables = Vec::new();
    for (language, module_name) in [
        (E1Language::JsSubset, "js_subset_lalr"),
        (E1Language::PythonSubset, "python_subset_lalr"),
    ] {
        let grammar = model_grammar(language);
        let table = build_table(&grammar, TableAlgorithm::Lalr1)
            .unwrap_or_else(|errors| panic!("{}: {errors:?}", language.name()));
        tables.push((module_name.to_owned(), grammar, table));
    }
    let refs: Vec<(
        &str,
        &code_outline::engine::grammar::lr::ParseTable,
        &code_outline::engine::grammar::Grammar,
    )> = tables
        .iter()
        .map(|(name, grammar, table)| (name.as_str(), table, grammar))
        .collect();
    let generated = emit_generated_module_with_grammars(&refs);
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let target = root.join("src/engine/grammar/generated_tables.rs");
    fs::write(&target, generated).expect("write generated tables");
    for (name, _grammar, table) in &tables {
        eprintln!(
            "{name}: states={} terminals={} nonterminals={} dense_bytes={} conflicts={} digest={}",
            table.state_count,
            table.terminal_count,
            table.nonterminal_count,
            table.dense_bytes(),
            table.conflicts.len(),
            table.table_digest
        );
    }
}
