#![cfg(feature = "grammar-dev")]

#[allow(dead_code)]
#[path = "../examples/core_perf_probe/alloc.rs"]
mod alloc;
#[allow(dead_code)]
#[path = "../examples/core_perf_probe/system.rs"]
mod measurement_system;

use code_outline::engine::grammar::codegen::CompactTable;
use code_outline::engine::grammar::lr::{TableAlgorithm, build_table};
use code_outline::engine::grammar::parse_grammar;
use code_outline::engine::grammar::research::runtime::compact_fused::{
    FusedSemanticTables, FusedTables, parse_lr_fused,
};
use code_outline::engine::grammar::research::runtime::{
    LrLimits, LrStatus, RuntimeToken, parse_lr,
};
use code_outline::engine::source::EngineSpan as Span;
use std::hint::black_box;
use std::time::Instant;

const CASES: [(&str, &str, &[&str]); 4] = [
    (
        "rust_stress",
        include_str!("../grammars/stress/rust_stress.gr"),
        &["FN", "IDENT", "LPAREN", "RPAREN", "LBRACE", "RBRACE"],
    ),
    (
        "c_stress",
        include_str!("../grammars/stress/c_stress.gr"),
        &["INT", "IDENT", "SEMI"],
    ),
    (
        "cpp_stress",
        include_str!("../grammars/stress/cpp_stress.gr"),
        &["INT", "IDENT", "SEMI"],
    ),
    (
        "csharp_stress",
        include_str!("../grammars/stress/csharp_stress.gr"),
        &["CLASS", "IDENT", "LBRACE", "RBRACE"],
    ),
];

fn runtime_tokens(
    grammar: &code_outline::engine::grammar::Grammar,
    names: &[&str],
) -> Vec<RuntimeToken> {
    let ids = names
        .iter()
        .map(|name| {
            grammar
                .terminal_id(name)
                .unwrap_or_else(|| panic!("missing terminal {name}"))
        })
        .collect::<Vec<_>>();
    ids.into_iter()
        .enumerate()
        .map(|(index, terminal)| RuntimeToken {
            terminal,
            span: Span::new(index as u32, index as u32 + 1),
        })
        .collect()
}

#[test]
#[ignore = "manual production-like cross-language large-grammar scalability measurement"]
fn measure_cross_language_stress_grammar_lifecycle_and_throughput() {
    const RUNS: usize = 128;
    measurement_system::print_process_state("stress_measurement.start");
    for (name, source, valid_names) in CASES {
        let grammar = parse_grammar(source).unwrap_or_else(|errors| panic!("{name}: {errors:?}"));
        let lifecycle_before = alloc::snapshot();
        alloc::reset_peak();
        let mut table_build_ns = Vec::new();
        let mut fused_build_ns = Vec::new();
        let mut semantic_build_ns = Vec::new();
        for _ in 0..3 {
            let started = Instant::now();
            let table = build_table(&grammar, TableAlgorithm::Lalr1)
                .unwrap_or_else(|errors| panic!("{name} table: {errors:?}"));
            table_build_ns.push(started.elapsed().as_nanos() as u64);
            let started = Instant::now();
            let fused = FusedTables::build(&table);
            fused_build_ns.push(started.elapsed().as_nanos() as u64);
            let started = Instant::now();
            let semantic = FusedSemanticTables::build(&table);
            semantic_build_ns.push(started.elapsed().as_nanos() as u64);
            assert!(fused.supported() && fused.structure_valid(), "{name}");
            assert!(semantic.supported() && semantic.structure_valid(), "{name}");
            black_box((&table, &fused, &semantic));
        }
        let lifecycle_after = alloc::snapshot();
        let table = build_table(&grammar, TableAlgorithm::Lalr1)
            .unwrap_or_else(|errors| panic!("{name} table: {errors:?}"));
        let fused = FusedTables::build(&table);
        let semantic = FusedSemanticTables::build(&table);
        let compact = CompactTable::from_dense(&table);
        let dense_bytes = table.dense_bytes();
        let compact_bytes = compact.compact_bytes;
        let fused_bytes = fused.storage_bytes();
        let semantic_bytes = semantic.storage_bytes();
        let total_cells = table.state_count as usize * usize::from(table.terminal_count);
        eprintln!(
            "stress_grammar_table grammar={name} terminals={} nonterminals={} productions={} states={} conflicts={} dense_bytes={dense_bytes} compact_bytes={compact_bytes} fused_bytes={fused_bytes} semantic_bytes={semantic_bytes} fused_cells={} total_cells={total_cells} fusion_coverage={:.6} unique_cells={} base_grid_bytes={} recipe_pool_bytes={} goto_column_bytes={} lifecycle_build_ns={:?} lifecycle_fused_build_ns={:?} lifecycle_semantic_build_ns={:?} lifecycle_allocated_bytes={} lifecycle_peak_extra_bytes={} live_after_lifecycle_bytes={}",
            table.terminal_count,
            table.nonterminal_count,
            table.production_count,
            table.state_count,
            table.conflicts.len(),
            fused.fused_cell_count(),
            fused.fused_cell_count() as f64 / total_cells.max(1) as f64,
            fused.unique_cell_count(),
            fused.base_grid_bytes(),
            fused.recipe_pool_bytes(),
            usize::from(table.nonterminal_count)
                * table.state_count as usize
                * std::mem::size_of::<u16>(),
            table_build_ns,
            fused_build_ns,
            semantic_build_ns,
            lifecycle_after
                .total_allocated_bytes
                .saturating_sub(lifecycle_before.total_allocated_bytes),
            lifecycle_after
                .peak_bytes
                .saturating_sub(lifecycle_before.live_bytes),
            lifecycle_after.live_bytes,
        );

        for multiplier in [1usize, 8, 32] {
            let names = (0..multiplier)
                .flat_map(|_| valid_names.iter().copied())
                .collect::<Vec<_>>();
            let tokens = runtime_tokens(&grammar, &names);
            let source_len = tokens.len() as u32;
            let limits = LrLimits::default();
            let reference = parse_lr(&table, &tokens, source_len, limits);
            let fused_outcome = parse_lr_fused(&table, &fused, &tokens, source_len, limits);
            assert_eq!(reference.status, LrStatus::Complete, "{name} x{multiplier}");
            assert_eq!(reference, fused_outcome, "{name} x{multiplier}");
            for _ in 0..8 {
                black_box(parse_lr(&table, &tokens, source_len, limits));
                black_box(parse_lr_fused(&table, &fused, &tokens, source_len, limits));
            }
            let started = Instant::now();
            for _ in 0..RUNS {
                black_box(parse_lr(&table, &tokens, source_len, limits));
            }
            let reference_ns = started.elapsed().as_nanos() / RUNS as u128;
            let started = Instant::now();
            for _ in 0..RUNS {
                black_box(parse_lr_fused(&table, &fused, &tokens, source_len, limits));
            }
            let fused_ns = started.elapsed().as_nanos() / RUNS as u128;
            eprintln!(
                "stress_grammar_parse grammar={name} multiplier={multiplier} tokens={} runs={RUNS} reference_status={:?} fused_status={:?} reference_steps={} fused_steps={} reference_ns_per_parse={reference_ns} fused_ns_per_parse={fused_ns} reference_ns_per_token={} fused_ns_per_token={} reference_tokens_per_sec={} fused_tokens_per_sec={}",
                tokens.len(),
                reference.status,
                fused_outcome.status,
                reference.steps,
                fused_outcome.steps,
                reference_ns / tokens.len().max(1) as u128,
                fused_ns / tokens.len().max(1) as u128,
                tokens.len() as u128 * 1_000_000_000 / reference_ns.max(1),
                tokens.len() as u128 * 1_000_000_000 / fused_ns.max(1),
            );
        }
        drop((semantic, fused, table));
        measurement_system::print_process_state(&format!("stress_measurement.{name}.after"));
    }
}
