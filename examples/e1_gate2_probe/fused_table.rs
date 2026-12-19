//! One-shot/repeated construction and retained-capacity probe for fused tables.

use super::system::{self, Args};
use crate::alloc;
use code_outline::engine::grammar::Grammar;
use code_outline::engine::grammar::codegen::CompactTable;
use code_outline::engine::grammar::lr::{TableAlgorithm, build_table};
use code_outline::engine::grammar::parse_grammar;
use code_outline::engine::grammar::research::e1_models::{
    E1Language, grammar_sources, model_grammar,
};
use code_outline::engine::grammar::research::runtime::compact_fused::{
    FusedSemanticTables, FusedTables,
};
use std::hint::black_box;
use std::mem::size_of;
use std::time::Instant;

struct Sample {
    table_build_ns: u64,
    fused_build_ns: u64,
    states: u32,
    terminals: u16,
    nonterminals: u16,
    productions: u32,
    table_digest: u64,
    semantic_build_ns: u64,
    table_bytes: usize,
    compact_bytes: usize,
    fused_cells: usize,
    fused_storage_bytes: usize,
    semantic_storage_bytes: usize,
    table_allocated_bytes: u64,
    fused_allocated_bytes: u64,
    semantic_allocated_bytes: u64,
    peak_above_baseline_bytes: u64,
    fused_supported: bool,
    semantic_supported: bool,
}

fn long_chain_grammar(rules: usize) -> String {
    let mut source = String::from("grammar long_chain version 1 start n0\n");
    for terminal in 0..16 {
        source.push_str(&format!("token T{terminal}\n"));
    }
    for index in 0..rules {
        let terminal = index % 16;
        if index + 1 < rules {
            source.push_str(&format!("rule n{index} : T{terminal} n{} ;\n", index + 1));
        } else {
            source.push_str(&format!("rule n{index} : T{terminal} ;\n"));
        }
    }
    source
}

fn measure(grammar: &Grammar, algorithm: TableAlgorithm) -> Result<Sample, String> {
    alloc::reset_peak();
    let baseline = alloc::snapshot();
    let table_start = Instant::now();
    let table =
        build_table(grammar, algorithm).map_err(|errors| format!("table build: {errors:?}"))?;
    let table_build_ns = table_start.elapsed().as_nanos() as u64;
    let after_table = alloc::snapshot();
    let fused_start = Instant::now();
    let fused = FusedTables::build(&table);
    let fused_build_ns = fused_start.elapsed().as_nanos() as u64;
    let after_fused = alloc::snapshot();
    let semantic_start = Instant::now();
    let semantic = FusedSemanticTables::build(&table);
    let semantic_build_ns = semantic_start.elapsed().as_nanos() as u64;
    let after_semantic = alloc::snapshot();
    let compact = CompactTable::from_dense(&table);
    let sample = Sample {
        table_build_ns,
        fused_build_ns,
        states: table.state_count,
        terminals: table.terminal_count,
        nonterminals: table.nonterminal_count,
        productions: table.production_count,
        table_digest: table.table_digest,
        semantic_build_ns,
        table_bytes: table.dense_bytes(),
        compact_bytes: compact.compact_bytes,
        fused_cells: fused.fused_cell_count(),
        fused_storage_bytes: fused.storage_bytes(),
        semantic_storage_bytes: semantic.storage_bytes(),
        table_allocated_bytes: after_table
            .total_allocated_bytes
            .saturating_sub(baseline.total_allocated_bytes),
        fused_allocated_bytes: after_fused
            .total_allocated_bytes
            .saturating_sub(after_table.total_allocated_bytes),
        semantic_allocated_bytes: after_semantic
            .total_allocated_bytes
            .saturating_sub(after_fused.total_allocated_bytes),
        peak_above_baseline_bytes: after_semantic
            .peak_bytes
            .saturating_sub(baseline.live_bytes),
        fused_supported: fused.supported() && fused.structure_valid(),
        semantic_supported: semantic.supported() && semantic.structure_valid(),
    };
    black_box((&table, &fused, &semantic));
    if !sample.fused_supported || !sample.semantic_supported {
        return Err("fused or semantic table rejected a measured grammar".to_owned());
    }
    Ok(sample)
}

pub fn run(args: &Args) -> Result<(), String> {
    let name = args.required("grammar")?;
    let algorithm = match args.get("algo").unwrap_or("lalr1") {
        "lalr1" | "lalr" => TableAlgorithm::Lalr1,
        "canonical_lr1" | "lr1" => TableAlgorithm::CanonicalLr1,
        other => return Err(format!("unsupported algorithm '{other}'")),
    };
    let rules = args.usize_or("rules", 160)?;
    let repeats = args.usize_or("repeats", 3)?.clamp(1, 9);
    let generated_source;
    let grammar = match name {
        "js_subset" => model_grammar(E1Language::JsSubset),
        "python_subset" => model_grammar(E1Language::PythonSubset),
        "long_chain" => {
            generated_source = long_chain_grammar(rules);
            parse_grammar(&generated_source)
                .map_err(|errors| format!("grammar parse: {errors:?}"))?
        }
        other => {
            let source = grammar_sources()
                .into_iter()
                .find(|(candidate, _)| *candidate == other)
                .map(|(_, source)| source)
                .ok_or_else(|| format!("unknown grammar '{other}'"))?;
            parse_grammar(source).map_err(|errors| format!("grammar parse: {errors:?}"))?
        }
    };
    println!("probe=fused-table-build");
    println!("grammar={name}");
    println!("algorithm={}", algorithm.name());
    println!("productions={}", grammar.productions.len());
    if name == "long_chain" {
        println!("stress_rules={rules}");
    }
    println!("repeats={repeats}");
    println!("fused_table_struct_bytes={}", size_of::<FusedTables>());
    println!(
        "semantic_table_struct_bytes={}",
        size_of::<FusedSemanticTables>()
    );
    system::print_process_state("process_before");

    system::print_process_state("process.warmup_before");
    let warm = measure(&grammar, algorithm)?;
    black_box(warm);
    system::print_process_state("process.warmup_after");
    let mut samples = Vec::with_capacity(repeats);
    for index in 0..repeats {
        system::print_process_state(&format!("process.sample.{index}_before"));
        let sample = measure(&grammar, algorithm)?;
        system::print_process_state(&format!("process.sample.{index}_after"));
        samples.push(sample);
    }
    for (index, sample) in samples.iter().enumerate() {
        println!("sample.{index}.table_states={}", sample.states);
        println!("sample.{index}.terminals={}", sample.terminals);
        println!("sample.{index}.nonterminals={}", sample.nonterminals);
        println!("sample.{index}.productions={}", sample.productions);
        println!("sample.{index}.table_digest={}", sample.table_digest);
        println!("sample.{index}.table_build_ns={}", sample.table_build_ns);
        println!("sample.{index}.fused_build_ns={}", sample.fused_build_ns);
        println!(
            "sample.{index}.semantic_build_ns={}",
            sample.semantic_build_ns
        );
        println!("sample.{index}.dense_bytes={}", sample.table_bytes);
        println!("sample.{index}.compact_bytes={}", sample.compact_bytes);
        println!("sample.{index}.fused_cells={}", sample.fused_cells);
        println!(
            "sample.{index}.fused_storage_bytes={}",
            sample.fused_storage_bytes
        );
        println!(
            "sample.{index}.semantic_storage_bytes={}",
            sample.semantic_storage_bytes
        );
        println!(
            "sample.{index}.table_allocated_bytes={}",
            sample.table_allocated_bytes
        );
        println!(
            "sample.{index}.fused_allocated_bytes={}",
            sample.fused_allocated_bytes
        );
        println!(
            "sample.{index}.semantic_allocated_bytes={}",
            sample.semantic_allocated_bytes
        );
        println!(
            "sample.{index}.peak_above_baseline_bytes={}",
            sample.peak_above_baseline_bytes
        );
        println!("sample.{index}.fused_supported={}", sample.fused_supported);
    }
    for (field, values) in [
        (
            "table_build",
            samples.iter().map(|s| s.table_build_ns).collect::<Vec<_>>(),
        ),
        (
            "fused_build",
            samples.iter().map(|s| s.fused_build_ns).collect::<Vec<_>>(),
        ),
        (
            "semantic_build",
            samples
                .iter()
                .map(|s| s.semantic_build_ns)
                .collect::<Vec<_>>(),
        ),
    ] {
        system::print_u64_samples(field, &values);
    }
    let first = samples.first().ok_or("no measurement samples")?;
    println!("fused_storage_bytes={}", first.fused_storage_bytes);
    println!("semantic_storage_bytes={}", first.semantic_storage_bytes);
    println!("fused_cells={}", first.fused_cells);
    system::print_process_state("process_after");
    Ok(())
}
