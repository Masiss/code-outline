//! E1 Gate 2 experimental probe: table construction/codegen cost, generated
//! LR vs procedural recognition throughput, fused table build/footprint, malformed recovery, and bounded GLR.

#[allow(dead_code)]
#[path = "../core_perf_probe/alloc.rs"]
mod alloc;
mod fused_table;
#[allow(dead_code)]
#[path = "../core_perf_probe/system.rs"]
mod system;

use code_outline::engine::e1_tooling::{map_tokens, map_tokens_for_tests};
use code_outline::engine::grammar::codegen::{CompactTable, emit_table_module};
use code_outline::engine::grammar::lr::ParseTable;
use code_outline::engine::grammar::lr::{TableAlgorithm, build_table, conflict_counts};
use code_outline::engine::grammar::parse_grammar;
use code_outline::engine::grammar::research::e1_models::{
    E1Language, GLR_AMBIGUOUS_EXPR_SOURCE, GLR_DANGLING_ELSE_SOURCE, grammar_sources,
    malformed_corpus, model_grammar, valid_corpus,
};
use code_outline::engine::grammar::research::e1_procedural::parse_procedural;
use code_outline::engine::grammar::research::runtime::compact::{CompactTables, parse_lr_compact};
use code_outline::engine::grammar::research::runtime::compact_fused::{
    FusedTables, parse_lr_fused,
};
use code_outline::engine::grammar::research::runtime::{
    KernelConfig, KernelTables, LrLimits, LrStatus, parse_lr, parse_lr_kernel,
};
use std::process::ExitCode;
use std::time::Instant;

use system::Args;

fn algorithm_from(value: &str) -> Result<TableAlgorithm, String> {
    match value {
        "lalr1" | "lalr" => Ok(TableAlgorithm::Lalr1),
        "canonical_lr1" | "lr1" => Ok(TableAlgorithm::CanonicalLr1),
        other => Err(format!("unsupported algorithm '{other}'")),
    }
}

fn language_from(value: &str) -> Result<E1Language, String> {
    match value {
        "js_subset" | "js" => Ok(E1Language::JsSubset),
        "python_subset" | "python" | "py" => Ok(E1Language::PythonSubset),
        other => Err(format!("unsupported language '{other}'")),
    }
}

fn lr_status_name(status: LrStatus) -> String {
    match status {
        LrStatus::Complete => "complete".to_owned(),
        LrStatus::Recovered => "recovered".to_owned(),
        LrStatus::Rejected => "rejected".to_owned(),
        LrStatus::Ambiguous(count) => format!("ambiguous:{count}"),
        LrStatus::ResourceExceeded(reason) => format!("resource_exceeded:{reason}"),
    }
}

fn find_grammar_source(name: &str) -> Result<&'static str, String> {
    grammar_sources()
        .into_iter()
        .find(|(candidate, _)| *candidate == name)
        .map(|(_, source)| source)
        .ok_or_else(|| format!("unknown grammar '{name}'"))
}

fn print_table_receipt(grammar_name: &str, algorithm: TableAlgorithm, table: &ParseTable) {
    let compact = CompactTable::from_dense(table);
    let (precedence, glr, unresolved) = conflict_counts(table);
    let codegen_start = Instant::now();
    let emitted = emit_table_module(&format!("{}_{}", grammar_name, algorithm.name()), table);
    let codegen_ns = codegen_start.elapsed().as_nanos() as u64;
    println!("table.grammar={grammar_name}");
    println!("table.algorithm={}", algorithm.name());
    println!("table.states={}", table.state_count);
    println!("table.terminals={}", table.terminal_count);
    println!("table.nonterminals={}", table.nonterminal_count);
    println!("table.productions={}", table.production_count);
    println!("table.dense_bytes={}", table.dense_bytes());
    println!("table.compact_bytes={}", compact.compact_bytes);
    println!(
        "table.compact_to_dense={:.6}",
        compact.compact_bytes as f64 / table.dense_bytes() as f64
    );
    println!("table.conflicts_total={}", table.conflicts.len());
    println!("table.conflicts_precedence={precedence}");
    println!("table.conflicts_glr={glr}");
    println!("table.conflicts_unresolved={unresolved}");
    println!("table.table_digest={}", table.table_digest);
    println!("table.grammar_digest={}", table.grammar_digest);
    println!("codegen.bytes={}", emitted.len());
    println!("codegen.ns={codegen_ns}");
}

pub fn run(args: &Args) -> Result<(), String> {
    let mode = args.get("mode").unwrap_or("table");
    match mode {
        "table" => mode_table(args),
        "fused_table" => fused_table::run(args),
        "parse" => mode_parse(args),
        "glr" => mode_glr(args),
        other => Err(format!("unsupported E1 probe mode '{other}'")),
    }
}

fn mode_table(args: &Args) -> Result<(), String> {
    let grammar_name = args.required("grammar")?;
    let algorithm = algorithm_from(args.get("algo").unwrap_or("lalr1"))?;
    let source = find_grammar_source(grammar_name)?;
    println!("probe=e1-table");
    println!("grammar={grammar_name}");
    println!("algorithm={}", algorithm.name());
    println!("grammar_source_bytes={}", source.len());
    println!(
        "grammar_source_fnv1a64={}",
        system::fnv1a64(source.as_bytes())
    );
    system::print_process_state("process_before");

    let before = alloc::snapshot();
    let start = Instant::now();
    let grammar =
        parse_grammar(source).map_err(|errors| format!("grammar parse failed: {errors:?}"))?;
    let grammar_parse_ns = start.elapsed().as_nanos() as u64;
    let after_grammar = alloc::snapshot();
    println!("grammar_parse_ns={grammar_parse_ns}");
    println!(
        "grammar_parse_allocated_bytes={}",
        after_grammar
            .total_allocated_bytes
            .saturating_sub(before.total_allocated_bytes)
    );
    println!("grammar_parse_live_bytes={}", after_grammar.live_bytes);

    alloc::reset_peak();
    let before_table = alloc::snapshot();
    let start = Instant::now();
    let table = build_table(&grammar, algorithm);
    let table_build_ns = start.elapsed().as_nanos() as u64;
    let after_table = alloc::snapshot();
    println!("table_build_ns={table_build_ns}");
    println!(
        "table_build_allocated_bytes={}",
        after_table
            .total_allocated_bytes
            .saturating_sub(before_table.total_allocated_bytes)
    );
    println!(
        "table_build_peak_above_baseline_bytes={}",
        after_table
            .peak_bytes
            .saturating_sub(before_table.live_bytes)
    );
    match table {
        Ok(table) => {
            println!("table_built=true");
            print_table_receipt(grammar_name, algorithm, &table);
            println!(
                "table_build_conflicts_unresolved={}",
                conflict_counts(&table).2
            );
        }
        Err(errors) => {
            println!("table_built=false");
            println!("table_errors={}", errors.len());
            println!("table_error_first={:?}", errors.first());
        }
    }
    println!("process_after_live_bytes={}", alloc::snapshot().live_bytes);
    system::print_process_state("process_after");
    Ok(())
}

fn run_parse_samples(
    table: &ParseTable,
    tokens: &[code_outline::engine::grammar::research::runtime::RuntimeToken],
    source_len: usize,
    repeats: usize,
) -> (String, u64, Vec<u64>) {
    let limits = LrLimits::default();
    let warm = parse_lr(table, tokens, source_len as u32, limits);
    println!("lr.warmup_status={}", lr_status_name(warm.status));
    drop(warm);
    alloc::reset_peak();
    let before = alloc::snapshot();
    let mut samples = Vec::with_capacity(repeats);
    let mut last = None;
    for _ in 0..repeats {
        let start = Instant::now();
        let outcome = parse_lr(table, tokens, source_len as u32, limits);
        samples.push(start.elapsed().as_nanos() as u64);
        last = Some(outcome);
    }
    let after = alloc::snapshot();
    let outcome = last.expect("repeats >= 1");
    let status = lr_status_name(outcome.status);
    println!("lr.steps={}", outcome.steps);
    println!("lr.shifts={}", outcome.shifts);
    println!("lr.reductions={}", outcome.reductions);
    println!("lr.branches_created={}", outcome.branches_created);
    println!("lr.max_live_branches={}", outcome.max_live_branches);
    println!("lr.peak_stack_entries={}", outcome.peak_stack_entries);
    println!("lr.stack_bytes_peak={}", outcome.stack_bytes_peak);
    println!("lr.used_productions={}", outcome.used_productions.len());
    println!("lr.diagnostics={}", outcome.diagnostics.len());
    println!("lr.skipped_tokens={}", outcome.skipped_tokens);
    println!("lr.recovery_attempts={}", outcome.recovery_attempts);
    println!(
        "lr.allocated_delta_bytes={}",
        after
            .total_allocated_bytes
            .saturating_sub(before.total_allocated_bytes)
    );
    println!(
        "lr.peak_above_baseline_bytes={}",
        after.peak_bytes.saturating_sub(before.live_bytes)
    );
    system::print_u64_samples("lr", &samples);
    (status, outcome.used_productions.len() as u64, samples)
}

fn run_kernel_samples(
    label: &str,
    table: &ParseTable,
    kernel: &KernelTables,
    tokens: &[code_outline::engine::grammar::research::runtime::RuntimeToken],
    eof_pos: usize,
    repeats: usize,
) -> (String, u64, Vec<u64>) {
    let limits = LrLimits::default();
    let config = KernelConfig {
        predecode: true,
        constant_goto: true,
        cached_top: true,
    };
    let warm = parse_lr_kernel(table, kernel, tokens, eof_pos as u32, limits, config);
    println!("{label}.warmup_status={}", lr_status_name(warm.status));
    drop(warm);
    alloc::reset_peak();
    let before = alloc::snapshot();
    let mut samples = Vec::with_capacity(repeats);
    let mut last = None;
    for _ in 0..repeats {
        let start = Instant::now();
        let outcome = parse_lr_kernel(table, kernel, tokens, eof_pos as u32, limits, config);
        samples.push(start.elapsed().as_nanos() as u64);
        last = Some(outcome);
    }
    let after = alloc::snapshot();
    let outcome = last.expect("repeats >= 1");
    let status = lr_status_name(outcome.status);
    println!("{label}.steps={}", outcome.steps);
    println!("{label}.shifts={}", outcome.shifts);
    println!("{label}.reductions={}", outcome.reductions);
    println!(
        "{label}.used_productions={}",
        outcome.used_productions.len()
    );
    println!("{label}.diagnostics={}", outcome.diagnostics.len());
    println!(
        "{label}.allocated_delta_bytes={}",
        after
            .total_allocated_bytes
            .saturating_sub(before.total_allocated_bytes)
    );
    println!(
        "{label}.peak_above_baseline_bytes={}",
        after.peak_bytes.saturating_sub(before.live_bytes)
    );
    system::print_u64_samples(label, &samples);
    (status, outcome.used_productions.len() as u64, samples)
}

fn run_compact_samples(
    table: &ParseTable,
    compact: &CompactTables,
    tokens: &[code_outline::engine::grammar::research::runtime::RuntimeToken],
    eof_pos: usize,
    repeats: usize,
) -> (String, u64, Vec<u64>) {
    let limits = LrLimits::default();
    let warm = parse_lr_compact(table, compact, tokens, eof_pos as u32, limits);
    println!("compact.warmup_status={}", lr_status_name(warm.status));
    drop(warm);
    alloc::reset_peak();
    let before = alloc::snapshot();
    let mut samples = Vec::with_capacity(repeats);
    let mut last = None;
    for _ in 0..repeats {
        let start = Instant::now();
        let outcome = parse_lr_compact(table, compact, tokens, eof_pos as u32, limits);
        samples.push(start.elapsed().as_nanos() as u64);
        last = Some(outcome);
    }
    let after = alloc::snapshot();
    let outcome = last.expect("repeats >= 1");
    let status = lr_status_name(outcome.status);
    println!("compact.steps={}", outcome.steps);
    println!("compact.shifts={}", outcome.shifts);
    println!("compact.reductions={}", outcome.reductions);
    println!(
        "compact.used_productions={}",
        outcome.used_productions.len()
    );
    println!("compact.diagnostics={}", outcome.diagnostics.len());
    println!(
        "compact.allocated_delta_bytes={}",
        after
            .total_allocated_bytes
            .saturating_sub(before.total_allocated_bytes)
    );
    println!(
        "compact.peak_above_baseline_bytes={}",
        after.peak_bytes.saturating_sub(before.live_bytes)
    );
    system::print_u64_samples("compact", &samples);
    (status, outcome.used_productions.len() as u64, samples)
}

fn run_fused_samples(
    table: &ParseTable,
    fused: &FusedTables,
    tokens: &[code_outline::engine::grammar::research::runtime::RuntimeToken],
    eof_pos: usize,
    repeats: usize,
) -> (String, u64, Vec<u64>) {
    let limits = LrLimits::default();
    let warm = parse_lr_fused(table, fused, tokens, eof_pos as u32, limits);
    println!("fused.warmup_status={}", lr_status_name(warm.status));
    drop(warm);
    alloc::reset_peak();
    let before = alloc::snapshot();
    let mut samples = Vec::with_capacity(repeats);
    let mut last = None;
    for _ in 0..repeats {
        let start = Instant::now();
        let outcome = parse_lr_fused(table, fused, tokens, eof_pos as u32, limits);
        samples.push(start.elapsed().as_nanos() as u64);
        last = Some(outcome);
    }
    let after = alloc::snapshot();
    let outcome = last.expect("repeats >= 1");
    let status = lr_status_name(outcome.status);
    println!("fused.steps={}", outcome.steps);
    println!("fused.shifts={}", outcome.shifts);
    println!("fused.reductions={}", outcome.reductions);
    println!("fused.used_productions={}", outcome.used_productions.len());
    println!("fused.diagnostics={}", outcome.diagnostics.len());
    println!(
        "fused.allocated_delta_bytes={}",
        after
            .total_allocated_bytes
            .saturating_sub(before.total_allocated_bytes)
    );
    println!(
        "fused.peak_above_baseline_bytes={}",
        after.peak_bytes.saturating_sub(before.live_bytes)
    );
    system::print_u64_samples("fused", &samples);
    (status, outcome.used_productions.len() as u64, samples)
}

fn run_procedural_samples(
    language: E1Language,
    grammar: &code_outline::engine::grammar::Grammar,
    tokens: &[code_outline::engine::grammar::research::runtime::RuntimeToken],
    repeats: usize,
) -> (String, u64, Vec<u64>) {
    let limits = LrLimits::default();
    let warm = parse_procedural(language, grammar, tokens, limits);
    println!("procedural.warmup_status={}", lr_status_name(warm.status));
    drop(warm);
    alloc::reset_peak();
    let before = alloc::snapshot();
    let mut samples = Vec::with_capacity(repeats);
    let mut last = None;
    for _ in 0..repeats {
        let start = Instant::now();
        let outcome = parse_procedural(language, grammar, tokens, limits);
        samples.push(start.elapsed().as_nanos() as u64);
        last = Some(outcome);
    }
    let after = alloc::snapshot();
    let outcome = last.expect("repeats >= 1");
    let status = lr_status_name(outcome.status);
    println!("procedural.steps={}", outcome.steps);
    println!("procedural.nodes={}", outcome.nodes);
    println!("procedural.diagnostics={}", outcome.diagnostics.len());
    println!("procedural.skipped_tokens={}", outcome.skipped_tokens);
    println!("procedural.recovery_attempts={}", outcome.recovery_attempts);
    println!(
        "procedural.allocated_delta_bytes={}",
        after
            .total_allocated_bytes
            .saturating_sub(before.total_allocated_bytes)
    );
    system::print_u64_samples("procedural", &samples);
    (status, outcome.nodes, samples)
}

fn mode_parse(args: &Args) -> Result<(), String> {
    let language = language_from(args.required("language")?)?;
    let algorithm = algorithm_from(args.get("algo").unwrap_or("lalr1"))?;
    let units = args.usize_or("units", 256)?;
    let repeats = args.usize_or("repeats", 5)?;
    if repeats == 0 {
        return Err("repeats must be >= 1".to_owned());
    }
    let grammar = model_grammar(language);
    alloc::reset_peak();
    let before_table = alloc::snapshot();
    let table_start = Instant::now();
    let table =
        build_table(&grammar, algorithm).map_err(|errors| format!("table failed: {errors:?}"))?;
    let table_build_ns = table_start.elapsed().as_nanos() as u64;
    let after_table = alloc::snapshot();
    println!("probe=e1-parse");
    println!("language={}", language.name());
    println!("algorithm={}", algorithm.name());
    println!("units={units}");
    println!("repeats={repeats}");
    println!("table_build_ns={table_build_ns}");
    println!(
        "table_build_allocated_bytes={}",
        after_table
            .total_allocated_bytes
            .saturating_sub(before_table.total_allocated_bytes)
    );
    print_table_receipt(language.name(), algorithm, &table);
    let before_kernel_h = alloc::snapshot();
    let kernel_h_start = Instant::now();
    let kernel_h = KernelTables::build(&table);
    let kernel_h_build_ns = kernel_h_start.elapsed().as_nanos() as u64;
    let after_kernel_h = alloc::snapshot();
    let before_closure = alloc::snapshot();
    let closure_start = Instant::now();
    let kernel_closure = KernelTables::build_with_unary_reduction_closures(&table);
    let closure_build_ns = closure_start.elapsed().as_nanos() as u64;
    let after_closure = alloc::snapshot();
    println!("kernel_h.build_ns={kernel_h_build_ns}");
    println!(
        "kernel_h.build_allocated_bytes={}",
        after_kernel_h
            .total_allocated_bytes
            .saturating_sub(before_kernel_h.total_allocated_bytes)
    );
    println!("kernel_h.predecoded_bytes={}", kernel_h.predecoded_bytes());
    println!("kernel_closure.build_ns={closure_build_ns}");
    println!(
        "kernel_closure.build_allocated_bytes={}",
        after_closure
            .total_allocated_bytes
            .saturating_sub(before_closure.total_allocated_bytes)
    );
    println!(
        "kernel_closure.predecoded_bytes={}",
        kernel_closure.predecoded_bytes()
    );
    println!(
        "kernel_closure.sidecar_bytes={}",
        kernel_closure.reduction_chain_bytes()
    );
    println!(
        "kernel_closure.chain_count={}",
        kernel_closure.reduction_chain_count()
    );
    println!(
        "kernel_closure.chain_steps={}",
        kernel_closure.reduction_chain_step_count()
    );
    println!(
        "grammar_source_bytes={}",
        model_grammar_source(language).len()
    );

    let source_start = Instant::now();
    let source = valid_corpus(language, units);
    let source_gen_ns = source_start.elapsed().as_nanos() as u64;
    println!("corpus_gen_ns={source_gen_ns}");
    println!("source_bytes={}", source.len());
    println!("source_fnv1a64={}", system::fnv1a64(source.as_bytes()));
    println!("source_units={units}");
    let map_start = Instant::now();
    let tokens = map_tokens(language, &grammar, &source);
    let map_ns = map_start.elapsed().as_nanos() as u64;
    println!("map_tokens_ns={map_ns}");
    println!("tokens={}", tokens.len());
    println!(
        "token_coverage={}",
        code_outline::engine::grammar::research::e1_models::terminal_coverage(&tokens).len()
    );

    let compact_start = Instant::now();
    let compact = CompactTables::build(&table);
    let compact_build_ns = compact_start.elapsed().as_nanos() as u64;
    println!("compact.supported={}", compact.supported());
    println!("compact.build_ns={compact_build_ns}");
    println!("compact.cell_bytes={}", compact.cell_bytes());
    println!(
        "compact.reduce_cells_const_dynamic={:?}",
        compact.reduce_cell_counts()
    );
    let fused_start = Instant::now();
    let fused = FusedTables::build(&table);
    let fused_build_ns = fused_start.elapsed().as_nanos() as u64;
    println!("fused.supported={}", fused.supported());
    println!("fused.build_ns={fused_build_ns}");
    println!("fused.cell_bytes={}", fused.cell_bytes());
    println!("fused.fused_cells={}", fused.fused_cell_count());

    println!("--- lr ---");
    let (lr_status, lr_productions, _) = run_parse_samples(&table, &tokens, source.len(), repeats);
    println!("--- compact ---");
    let (compact_status, compact_productions, _) =
        run_compact_samples(&table, &compact, &tokens, source.len(), repeats);
    println!("--- fused ---");
    let (fused_status, fused_productions, _) =
        run_fused_samples(&table, &fused, &tokens, source.len(), repeats);
    println!("--- kernel_h ---");
    let (kernel_h_status, kernel_h_productions, _) = run_kernel_samples(
        "kernel_h",
        &table,
        &kernel_h,
        &tokens,
        source.len(),
        repeats,
    );
    println!("--- kernel_closure ---");
    let (closure_status, closure_productions, _) = run_kernel_samples(
        "kernel_closure",
        &table,
        &kernel_closure,
        &tokens,
        source.len(),
        repeats,
    );
    println!("--- procedural ---");
    let (procedural_status, procedural_nodes, _) =
        run_procedural_samples(language, &grammar, &tokens, repeats);
    println!("valid.lr_status={lr_status}");
    println!("valid.kernel_h_status={kernel_h_status}");
    println!("valid.kernel_closure_status={closure_status}");
    println!("valid.compact_status={compact_status}");
    println!("valid.fused_status={fused_status}");
    println!("valid.procedural_status={procedural_status}");
    println!("valid.lr_used_productions={lr_productions}");
    println!("valid.kernel_h_used_productions={kernel_h_productions}");
    println!("valid.kernel_closure_used_productions={closure_productions}");
    println!("valid.compact_used_productions={compact_productions}");
    println!("valid.fused_used_productions={fused_productions}");
    println!("valid.procedural_nodes={procedural_nodes}");
    if lr_status != "complete"
        || kernel_h_status != lr_status
        || closure_status != lr_status
        || compact_status != lr_status
        || fused_status != lr_status
        || kernel_h_productions != lr_productions
        || closure_productions != lr_productions
        || compact_productions != lr_productions
        || fused_productions != lr_productions
        || procedural_status != "complete"
    {
        return Err(format!(
            "valid corpus not complete: lr={lr_status} procedural={procedural_status}"
        ));
    }

    println!("--- malformed ---");
    let limits = LrLimits::default();
    let mut malformed_complete = 0usize;
    for (name, source) in malformed_corpus(language) {
        let tokens = map_tokens(language, &grammar, &source);
        let lr = parse_lr(&table, &tokens, source.len() as u32, limits);
        let procedural = parse_procedural(language, &grammar, &tokens, limits);
        let lr_name = lr_status_name(lr.status);
        let procedural_name = lr_status_name(procedural.status);
        if lr.status == LrStatus::Complete || procedural.status == LrStatus::Complete {
            malformed_complete += 1;
        }
        println!(
            "malformed.name={name} bytes={} tokens={} lr_status={lr_name} lr_diagnostics={} lr_skipped_tokens={} lr_skipped_bytes={} lr_recovery_attempts={} lr_steps={} procedural_status={procedural_name} procedural_diagnostics={} procedural_skipped_tokens={} procedural_steps={} procedural_nodes={}",
            source.len(),
            tokens.len(),
            lr.diagnostics.len(),
            lr.skipped_tokens,
            lr.skipped_bytes,
            lr.recovery_attempts,
            lr.steps,
            procedural.diagnostics.len(),
            procedural.skipped_tokens,
            procedural.steps,
            procedural.nodes,
        );
    }
    println!("malformed.complete_count={malformed_complete}");
    if malformed_complete > 0 {
        return Err(format!(
            "{malformed_complete} malformed corpus case(s) reported Complete"
        ));
    }
    system::print_process_state("process_after");
    Ok(())
}

fn model_grammar_source(language: E1Language) -> &'static str {
    match language {
        E1Language::JsSubset => {
            code_outline::engine::grammar::research::e1_models::JS_GRAMMAR_SOURCE
        }
        E1Language::PythonSubset => {
            code_outline::engine::grammar::research::e1_models::PYTHON_GRAMMAR_SOURCE
        }
    }
}

fn mode_glr(args: &Args) -> Result<(), String> {
    let fixture = args.required("fixture")?;
    let (source_grammar, source_tokens, max_branches) = match fixture {
        "glr_dangling_else" => (GLR_DANGLING_ELSE_SOURCE, "if (x) if (y) a; else b;\n", None),
        "glr_ambiguous_expr" => (
            GLR_AMBIGUOUS_EXPR_SOURCE,
            "1 + 2 + 3 + 4 + 5 + 6 + 7 + 8 + 9 + 10;\n",
            Some(4u32),
        ),
        other => return Err(format!("unknown GLR fixture '{other}'")),
    };
    println!("probe=e1-glr");
    println!("fixture={fixture}");
    let grammar =
        parse_grammar(source_grammar).map_err(|errors| format!("grammar failed: {errors:?}"))?;
    let table = build_table(&grammar, TableAlgorithm::Lalr1)
        .map_err(|errors| format!("lalr table failed: {errors:?}"))?;
    print_table_receipt(fixture, TableAlgorithm::Lalr1, &table);
    let tokens = map_tokens_for_tests(E1Language::JsSubset, &grammar, source_tokens);
    let mut limits = LrLimits::default();
    if let Some(branches) = max_branches {
        limits.max_glr_branches = branches;
    }
    let start = Instant::now();
    let outcome = parse_lr(&table, &tokens, source_tokens.len() as u32, limits);
    let elapsed = start.elapsed().as_nanos() as u64;
    let status = lr_status_name(outcome.status);
    println!("glr.status={status}");
    println!("glr.elapsed_ns={elapsed}");
    println!("glr.steps={}", outcome.steps);
    println!("glr.branches_created={}", outcome.branches_created);
    println!("glr.max_live_branches={}", outcome.max_live_branches);
    println!("glr.accepted_branches={}", outcome.accepted_branches);
    println!("glr.diagnostics={}", outcome.diagnostics.len());
    println!("glr.skipped_tokens={}", outcome.skipped_tokens);
    if fixture == "glr_dangling_else" && !matches!(outcome.status, LrStatus::Ambiguous(n) if n >= 2)
    {
        return Err(format!("expected explicit ambiguity, got {status}"));
    }
    if fixture == "glr_ambiguous_expr"
        && outcome.status != LrStatus::ResourceExceeded("max_glr_branches")
    {
        return Err(format!(
            "expected bounded GLR resource status, got {status}"
        ));
    }
    Ok(())
}

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let outcome = Args::parse(&raw)
        .map_err(|error| format!("argument error: {error}"))
        .and_then(|args| run(&args));
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("e1_gate2_probe error: {error}");
            ExitCode::FAILURE
        }
    }
}
