//! E1 functional qualification probe for generated LR/GLR tables versus the
//! procedural comparison recognizer. Emits deterministic per-grammar/per-table
//! receipts; performance and final backend selection are separate gates.

use code_outline::engine::e1_tooling::map_tokens;
use code_outline::engine::grammar::codegen::CompactTable;
use code_outline::engine::grammar::lr::{TableAlgorithm, build_table};
use code_outline::engine::grammar::research::e1_models::{
    E1Language, build_all_grammars, model_grammar, valid_corpus,
};
use code_outline::engine::grammar::research::e1_procedural::parse_procedural;
use code_outline::engine::grammar::research::runtime::{LrLimits, LrStatus, parse_lr};

fn main() {
    let mut failed = false;
    for report in build_all_grammars() {
        println!(
            "grammar name={} grammar_ok={} canonical_ok={} lalr_ok={}",
            report.name,
            report.grammar.is_ok(),
            report.canonical.is_ok(),
            report.lalr.is_ok()
        );
        if report.grammar.is_err() {
            failed = true;
            println!(
                "grammar_errors name={} errors={:?}",
                report.name,
                report.grammar.err()
            );
        }
    }

    for (language, units) in [
        (E1Language::JsSubset, 3usize),
        (E1Language::PythonSubset, 2usize),
    ] {
        let grammar = model_grammar(language);
        let source = valid_corpus(language, units);
        let tokens = map_tokens(language, &grammar, &source);
        for algorithm in [TableAlgorithm::CanonicalLr1, TableAlgorithm::Lalr1] {
            let table = match build_table(&grammar, algorithm) {
                Ok(table) => table,
                Err(errors) => {
                    failed = true;
                    println!(
                        "table_error language={} algorithm={} errors={errors:?}",
                        language.name(),
                        algorithm.name()
                    );
                    continue;
                }
            };
            let compact = CompactTable::from_dense(&table);
            let outcome = parse_lr(&table, &tokens, source.len() as u32, LrLimits::default());
            println!(
                "table language={} algorithm={} states={} terminals={} nonterminals={} dense_bytes={} compact_bytes={} conflicts={} digest={} parse_status={:?} produced={} skipped={}",
                language.name(),
                algorithm.name(),
                table.state_count,
                table.terminal_count,
                table.nonterminal_count,
                table.dense_bytes(),
                compact.compact_bytes,
                table.conflicts.len(),
                table.table_digest,
                outcome.status,
                outcome.used_productions.len(),
                outcome.skipped_tokens
            );
            if outcome.status != LrStatus::Complete {
                failed = true;
            }
        }
        let procedural = parse_procedural(language, &grammar, &tokens, LrLimits::default());
        println!(
            "procedural language={} parse_status={:?} steps={} nodes={} skipped={} diagnostics={}",
            language.name(),
            procedural.status,
            procedural.steps,
            procedural.nodes,
            procedural.skipped_tokens,
            procedural.diagnostics.len()
        );
        if procedural.status != LrStatus::Complete {
            failed = true;
        }
    }

    if failed {
        eprintln!("e1_qualification: functional qualification failed");
        std::process::exit(1);
    }
}
