//! F3 three-workload measurement probe (grammar-dev).
//!
//! Measures:
//! 1. recognition-only (reference runtime and shared kernel H),
//! 2. recognition + semantic construction (existing semantic spike with
//!    positional fields, spans, trivia and work counters),
//! 3. production lossless tree (not yet integrated; reports explicit gap).
//!
//! Also records basic token-stream size/conversion cost so deeper token
//! redesign is driven by data rather than assumptions.

#[cfg(feature = "grammar-dev")]
fn main() -> std::process::ExitCode {
    use code_outline::engine::e1_tooling::map_tokens;
    use code_outline::engine::grammar::lr::{TableAlgorithm, build_table};
    use code_outline::engine::grammar::research::e1_models::{
        E1Language, model_grammar, valid_corpus,
    };
    use code_outline::engine::grammar::research::runtime::{
        KernelConfig, KernelTables, LrLimits, RuntimeToken, parse_lr, parse_lr_kernel,
    };
    use code_outline::engine::grammar::semantics::{SemanticSpec, parse_semantic};
    use std::time::Instant;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut language = E1Language::JsSubset;
    let mut units = 8usize;
    let mut iters = 11usize;
    let mut index = 0;
    while index < args.len() {
        let key = args[index].as_str();
        let value = args.get(index + 1).cloned().unwrap_or_default();
        match key {
            "--language" => {
                language = match value.as_str() {
                    "js" => E1Language::JsSubset,
                    "python" | "py" => E1Language::PythonSubset,
                    other => {
                        eprintln!("unknown language {other}");
                        return std::process::ExitCode::FAILURE;
                    }
                }
            }
            "--units" => units = value.parse().unwrap_or(8),
            "--iters" => iters = value.parse().unwrap_or(11).max(1),
            _ => {
                eprintln!("unknown arg {key}");
                return std::process::ExitCode::FAILURE;
            }
        }
        index += 2;
    }
    let grammar = model_grammar(language);
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("model table");
    let source = valid_corpus(language, units);
    let eof_pos = source.len() as u32;
    let limits = LrLimits::default();

    // Token-stream conversion profile (model scanner; not a production lexer).
    let mut token_samples = Vec::with_capacity(iters);
    let mut tokens: Vec<RuntimeToken> = Vec::new();
    for _ in 0..iters {
        let start = Instant::now();
        tokens = map_tokens(language, &grammar, &source);
        token_samples.push(start.elapsed().as_nanos());
    }
    token_samples.sort_unstable();
    let token_median = token_samples[token_samples.len() / 2];
    let token_count = tokens.len();

    let kernel = KernelTables::build(&table);
    let kernel_h_config = KernelConfig {
        predecode: true,
        constant_goto: true,
        cached_top: true,
    };
    let reference = parse_lr(&table, &tokens, eof_pos, limits);
    let kernel_outcome =
        parse_lr_kernel(&table, &kernel, &tokens, eof_pos, limits, kernel_h_config);
    if reference != kernel_outcome {
        eprintln!("F3 probe recognition exactness mismatch");
        return std::process::ExitCode::FAILURE;
    }

    let spec = SemanticSpec::positional(&table);
    let semantic_result = parse_semantic(&table, &tokens, &spec, &source, limits);
    if semantic_result.status != reference.status {
        eprintln!(
            "F3 semantic status mismatch: {:?} != {:?}",
            semantic_result.status, reference.status
        );
        return std::process::ExitCode::FAILURE;
    }
    if let Err(error) = semantic_result.validate_ownership() {
        eprintln!("F3 semantic ownership validation failed: {error}");
        return std::process::ExitCode::FAILURE;
    }

    let mut recognition_samples = Vec::with_capacity(iters);
    let mut kernel_samples = Vec::with_capacity(iters);
    let mut semantic_samples = Vec::with_capacity(iters);
    let mut validation_samples = Vec::with_capacity(iters);
    for _ in 0..iters {
        let start = Instant::now();
        let outcome = parse_lr(&table, &tokens, eof_pos, limits);
        recognition_samples.push(start.elapsed().as_nanos());
        if outcome != reference {
            eprintln!("recognition reference mismatch");
            return std::process::ExitCode::FAILURE;
        }
        let start = Instant::now();
        let outcome = parse_lr_kernel(&table, &kernel, &tokens, eof_pos, limits, kernel_h_config);
        kernel_samples.push(start.elapsed().as_nanos());
        if outcome != reference {
            eprintln!("recognition kernel mismatch");
            return std::process::ExitCode::FAILURE;
        }
        let start = Instant::now();
        let result = parse_semantic(&table, &tokens, &spec, &source, limits);
        semantic_samples.push(start.elapsed().as_nanos());
        if result.status != reference.status {
            eprintln!("semantic status mismatch");
            return std::process::ExitCode::FAILURE;
        }
        let start = Instant::now();
        if let Err(error) = result.validate_ownership() {
            eprintln!("ownership validation failed: {error}");
            return std::process::ExitCode::FAILURE;
        }
        validation_samples.push(start.elapsed().as_nanos());
    }
    for values in [
        &mut recognition_samples,
        &mut kernel_samples,
        &mut semantic_samples,
        &mut validation_samples,
    ] {
        values.sort_unstable();
    }
    let median = |values: &[u128]| values[values.len() / 2];
    let nodes: usize = semantic_result
        .trees
        .iter()
        .map(|tree| tree.nodes.len())
        .sum();
    let children: usize = semantic_result
        .trees
        .iter()
        .flat_map(|tree| tree.nodes.iter())
        .map(|node| node.children.len())
        .sum();
    let fields: usize = semantic_result
        .trees
        .iter()
        .flat_map(|tree| tree.nodes.iter())
        .map(|node| node.fields.len())
        .sum();
    let trivia: usize = semantic_result
        .trees
        .iter()
        .flat_map(|tree| tree.nodes.iter())
        .map(|node| node.leading_trivia.len() + node.trailing_trivia.len())
        .sum();

    println!(
        "grammar={} units={} source_bytes={} tokens={} token_struct_bytes={} tokenization_median_ns={} token_stream_bytes={}",
        grammar.name,
        units,
        source.len(),
        token_count,
        std::mem::size_of::<RuntimeToken>(),
        token_median,
        token_count * std::mem::size_of::<RuntimeToken>()
    );
    println!(
        "recognition: reference_median_ns={} kernelH_median_ns={} steps={} shifts={} reductions={} peak_stack={}",
        median(&recognition_samples),
        median(&kernel_samples),
        reference.steps,
        reference.shifts,
        reference.reductions,
        reference.peak_stack_entries
    );
    println!(
        "semantic: parse_median_ns={} validate_median_ns={} trees={} nodes={} children={} fields={} trivia={} nodes_created={} semantic_frames_peak={} semantic_stack_bytes_peak={} parse_peak_stack={}",
        median(&semantic_samples),
        median(&validation_samples),
        semantic_result.trees.len(),
        nodes,
        children,
        fields,
        trivia,
        semantic_result.work.nodes_created,
        semantic_result.work.semantic_frames_peak,
        semantic_result.work.semantic_stack_bytes_peak,
        semantic_result.work.peak_stack_entries
    );
    println!(
        "production_tree: available=false reason=grammar_backend_not_integrated_with_CoreTree_Frontend"
    );
    std::process::ExitCode::SUCCESS
}

#[cfg(not(feature = "grammar-dev"))]
fn main() -> std::process::ExitCode {
    eprintln!("e1_f3_modes requires --features grammar-dev");
    std::process::ExitCode::FAILURE
}
