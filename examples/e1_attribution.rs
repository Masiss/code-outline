//! Attribution probe for token-stream conversion and semantic construction
//! (grammar-dev, measurement only; no layout redesign).

#[cfg(feature = "grammar-dev")]
#[allow(dead_code)]
#[path = "core_perf_probe/alloc.rs"]
mod alloc;

#[cfg(feature = "grammar-dev")]
fn main() -> std::process::ExitCode {
    use alloc::snapshot;
    use code_outline::engine::e1_tooling::map_tokens;
    use code_outline::engine::frontends::javascript;
    use code_outline::engine::frontends::python;
    use code_outline::engine::grammar::lr::{TableAlgorithm, build_table};
    use code_outline::engine::grammar::provenance_digest;
    use code_outline::engine::grammar::research::e1_models::{
        E1Language, model_grammar, valid_corpus,
    };
    use code_outline::engine::grammar::research::runtime::{
        KernelConfig, KernelTables, LrLimits, parse_lr, parse_lr_kernel,
    };
    use code_outline::engine::grammar::semantics::{
        SemanticNodeKind, SemanticSpec, parse_semantic, parse_semantic_profiled,
    };
    use std::hint::black_box;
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
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
    let source = valid_corpus(language, units);
    let eof_pos = source.len() as u32;
    let limits = LrLimits::default();
    let spec = SemanticSpec::positional(&table);
    let kernel = KernelTables::build(&table);
    let kernel_h = KernelConfig {
        predecode: true,
        constant_goto: true,
        cached_top: true,
    };
    let tokens = map_tokens(language, &grammar, &source);

    // ---------------- token stream attribution ----------------
    let n = tokens.len();
    let mut scan_times = Vec::with_capacity(iters);
    let mut map_times = Vec::with_capacity(iters);
    let mut span_times = Vec::with_capacity(iters);
    let mut terminal_lookup_times = Vec::with_capacity(iters);
    let mut push_times = Vec::with_capacity(iters);
    let mut scan_count = 0usize;
    for _ in 0..iters {
        let start = Instant::now();
        let lexed = match language {
            E1Language::JsSubset => javascript::frontend().tokenize(&source),
            E1Language::PythonSubset => python::frontend().tokenize(&source),
        };
        scan_times.push(start.elapsed().as_nanos());
        scan_count = lexed.tokens.len();
        drop(lexed);

        let start = Instant::now();
        let mapped = map_tokens(language, &grammar, &source);
        map_times.push(start.elapsed().as_nanos());
        black_box(mapped);

        let start = Instant::now();
        let mut checksum = 0u64;
        for token in &tokens {
            if !token.span.is_valid(source.len())
                || source
                    .get(token.span.start as usize..token.span.end as usize)
                    .is_none()
            {
                checksum ^= 1;
            }
        }
        span_times.push(start.elapsed().as_nanos());
        black_box(checksum);

        let start = Instant::now();
        let mut found = 0u64;
        for token in &tokens {
            if let Some(name) = grammar.terminals.get(token.terminal as usize)
                && grammar.terminal_id(name).is_some()
            {
                found += 1;
            }
        }
        terminal_lookup_times.push(start.elapsed().as_nanos());
        black_box(found);

        let start = Instant::now();
        let mut copy = Vec::with_capacity(tokens.len());
        for token in &tokens {
            copy.push(*token);
        }
        push_times.push(start.elapsed().as_nanos());
        black_box(copy);
    }

    let before_scan = snapshot();
    let lexed = match language {
        E1Language::JsSubset => javascript::frontend().tokenize(&source),
        E1Language::PythonSubset => python::frontend().tokenize(&source),
    };
    let after_scan = snapshot();
    drop(lexed);
    let before_map = snapshot();
    let mapped = map_tokens(language, &grammar, &source);
    let after_map = snapshot();
    drop(mapped);

    let sort_median = |values: &mut Vec<u128>| {
        values.sort_unstable();
        values[values.len() / 2]
    };
    let scan_median = sort_median(&mut scan_times);
    let map_median = sort_median(&mut map_times);
    let span_median = sort_median(&mut span_times);
    let terminal_median = sort_median(&mut terminal_lookup_times);
    let push_median = sort_median(&mut push_times);
    let conversion_est = map_median.saturating_sub(scan_median);
    println!(
        "token_attribution: language={} source_bytes={} tokens={} lexed_entries={} token_struct_bytes={} stream_bytes={}",
        grammar.name,
        source.len(),
        n,
        scan_count,
        std::mem::size_of::<code_outline::engine::grammar::research::runtime::RuntimeToken>(),
        n * std::mem::size_of::<code_outline::engine::grammar::research::runtime::RuntimeToken>()
    );
    println!(
        "token_timing_ns: scan={} map_total={} conversion_est={} span_and_text_check={} terminal_linear_lookup={} output_push_copy={}",
        scan_median, map_median, conversion_est, span_median, terminal_median, push_median
    );
    println!(
        "token_alloc: scan_calls={} scan_reallocs={} scan_bytes={} map_calls={} map_reallocs={} map_bytes={} conversion_calls_est={} conversion_reallocs_est={} conversion_bytes_est={}",
        after_scan.alloc_calls - before_scan.alloc_calls,
        after_scan.realloc_calls - before_scan.realloc_calls,
        after_scan.total_allocated_bytes - before_scan.total_allocated_bytes,
        after_map.alloc_calls - before_map.alloc_calls,
        after_map.realloc_calls - before_map.realloc_calls,
        after_map.total_allocated_bytes - before_map.total_allocated_bytes,
        (after_map.alloc_calls - before_map.alloc_calls)
            .saturating_sub(after_scan.alloc_calls - before_scan.alloc_calls),
        (after_map.realloc_calls - before_map.realloc_calls)
            .saturating_sub(after_scan.realloc_calls - before_scan.realloc_calls),
        (after_map.total_allocated_bytes - before_map.total_allocated_bytes)
            .saturating_sub(after_scan.total_allocated_bytes - before_scan.total_allocated_bytes)
    );

    // ---------------- recognition vs semantic attribution ----------------
    let reference = parse_lr(&table, &tokens, eof_pos, limits);
    let kernel_outcome = parse_lr_kernel(&table, &kernel, &tokens, eof_pos, limits, kernel_h);
    assert_eq!(reference, kernel_outcome);

    let mut ref_times = Vec::with_capacity(iters);
    let mut kernel_times = Vec::with_capacity(iters);
    let mut sem_times = Vec::with_capacity(iters);
    let mut validation_times = Vec::with_capacity(iters);
    let mut rehash_times = Vec::with_capacity(iters);
    let mut clone_times = Vec::with_capacity(iters);
    let (semantic_result, semantic_profile) =
        parse_semantic_profiled(&table, &tokens, &spec, &source, limits);
    assert_eq!(semantic_result.status, reference.status);
    let mut total_hashed_bytes = 0u64;
    let mut terminal_hashed_bytes = 0u64;
    let mut production_hashed_bytes = 0u64;
    {
        let tree = &semantic_result.trees[0];
        for node in &tree.nodes {
            let bytes = source
                .get(node.span.start as usize..node.span.end as usize)
                .map_or(0, str::len) as u64;
            total_hashed_bytes += bytes;
            match node.kind {
                SemanticNodeKind::Terminal(_) | SemanticNodeKind::Error => {
                    terminal_hashed_bytes += bytes;
                }
                SemanticNodeKind::Production(_) | SemanticNodeKind::Root => {
                    production_hashed_bytes += bytes;
                }
            }
        }
    }
    for _ in 0..iters {
        let start = Instant::now();
        let outcome = parse_lr(&table, &tokens, eof_pos, limits);
        ref_times.push(start.elapsed().as_nanos());
        black_box(outcome);
        let start = Instant::now();
        let outcome = parse_lr_kernel(&table, &kernel, &tokens, eof_pos, limits, kernel_h);
        kernel_times.push(start.elapsed().as_nanos());
        black_box(outcome);
        let start = Instant::now();
        let result = parse_semantic(&table, &tokens, &spec, &source, limits);
        sem_times.push(start.elapsed().as_nanos());
        black_box(result);
        let start = Instant::now();
        let outcome = semantic_result.validate_ownership();
        validation_times.push(start.elapsed().as_nanos());
        if let Err(error) = outcome {
            eprintln!("validation error: {error}");
            return std::process::ExitCode::FAILURE;
        }
        let start = Instant::now();
        let mut hash = 0u64;
        if let Some(tree) = semantic_result.trees.first() {
            for node in &tree.nodes {
                if let Some(bytes) = source.get(node.span.start as usize..node.span.end as usize) {
                    hash ^= provenance_digest(bytes.as_bytes());
                }
            }
        }
        rehash_times.push(start.elapsed().as_nanos());
        black_box(hash);
        let start = Instant::now();
        let cloned = semantic_result.trees.first().cloned();
        clone_times.push(start.elapsed().as_nanos());
        black_box(cloned);
    }
    let ref_median = sort_median(&mut ref_times);
    let kernel_median = sort_median(&mut kernel_times);
    let sem_median = sort_median(&mut sem_times);
    let validation_median = sort_median(&mut validation_times);
    let rehash_median = sort_median(&mut rehash_times);
    let clone_median = sort_median(&mut clone_times);

    let before_ref = snapshot();
    let ref_result = parse_lr(&table, &tokens, eof_pos, limits);
    let after_ref = snapshot();
    black_box(ref_result);
    let before_sem = snapshot();
    let sem_alloc_result = parse_semantic(&table, &tokens, &spec, &source, limits);
    let after_sem = snapshot();
    let before_validate = snapshot();
    let (validation_result, validation_profile) =
        semantic_result.trees[0].validate_ownership_profiled();
    validation_result.expect("ownership");
    let after_validate = snapshot();
    let before_clone = snapshot();
    let cloned = semantic_result.trees.first().cloned();
    let after_clone = snapshot();
    drop(cloned);
    black_box(sem_alloc_result);

    let tree = &semantic_result.trees[0];
    let nodes = &tree.nodes;
    let mut production_nodes = 0usize;
    let mut terminal_nodes = 0usize;
    let mut error_nodes = 0usize;
    let mut child_entries = 0usize;
    let mut field_entries = 0usize;
    let mut trivia_entries = 0usize;
    let mut children_capacity = 0usize;
    let mut fields_capacity = 0usize;
    let mut trivia_capacity = 0usize;
    let mut flexible_nodes_with_vec_alloc = 0usize;
    for node in nodes {
        match node.kind {
            SemanticNodeKind::Production(_) => {
                production_nodes += 1;
                child_entries += node.children.len();
            }
            SemanticNodeKind::Terminal(_) => terminal_nodes += 1,
            SemanticNodeKind::Error => error_nodes += 1,
            SemanticNodeKind::Root => {}
        }
        field_entries += node.fields.len();
        children_capacity += node.children.capacity();
        fields_capacity += node.fields.capacity();
        trivia_capacity += node.leading_trivia.capacity() + node.trailing_trivia.capacity();
        trivia_entries += node.leading_trivia.len() + node.trailing_trivia.len();
        if node.children.capacity() > 0
            || node.fields.capacity() > 0
            || node.leading_trivia.capacity() > 0
            || node.trailing_trivia.capacity() > 0
        {
            flexible_nodes_with_vec_alloc += 1;
        }
    }

    println!(
        "recognition_timing_ns: reference={} kernelH={} semantic_parse={} semantic_vs_ref_ratio={:.2} semantic_vs_kernelH_ratio={:.2}",
        ref_median,
        kernel_median,
        sem_median,
        sem_median as f64 / ref_median.max(1) as f64,
        sem_median as f64 / kernel_median.max(1) as f64
    );
    println!(
        "semantic_timing_ns: parse={} ownership_validation={} rehash_all_node_spans={} clone_tree_proxy={} validation_pct_of_parse={:.1} rehash_pct_of_parse={:.1} clone_pct_of_parse={:.1}",
        sem_median,
        validation_median,
        rehash_median,
        clone_median,
        100.0 * validation_median as f64 / sem_median.max(1) as f64,
        100.0 * rehash_median as f64 / sem_median.max(1) as f64,
        100.0 * clone_median as f64 / sem_median.max(1) as f64
    );
    println!(
        "semantic_alloc: ref_calls={} ref_reallocs={} ref_bytes={} parse_calls={} parse_reallocs={} parse_bytes={} retained_live_bytes={} validate_calls={} validate_reallocs={} validate_bytes={} clone_calls={} clone_reallocs={} clone_bytes={}",
        after_ref.alloc_calls - before_ref.alloc_calls,
        after_ref.realloc_calls - before_ref.realloc_calls,
        after_ref.total_allocated_bytes - before_ref.total_allocated_bytes,
        after_sem.alloc_calls - before_sem.alloc_calls,
        after_sem.realloc_calls - before_sem.realloc_calls,
        after_sem.total_allocated_bytes - before_sem.total_allocated_bytes,
        after_sem.live_bytes - before_sem.live_bytes,
        after_validate.alloc_calls - before_validate.alloc_calls,
        after_validate.realloc_calls - before_validate.realloc_calls,
        after_validate.total_allocated_bytes - before_validate.total_allocated_bytes,
        after_clone.alloc_calls - before_clone.alloc_calls,
        after_clone.realloc_calls - before_clone.realloc_calls,
        after_clone.total_allocated_bytes - before_clone.total_allocated_bytes
    );
    println!(
        "semantic_profile: digest_calls={} digest_bytes={} child_scan_visits={} field_lookup_calls={} node_index_accesses={} used_production_inserts={} error_nodes_created={} branch_clone_count={} branch_clone_nodes={} branch_clone_child_entries={} branch_clone_field_entries={} branch_clone_trivia_entries={} branch_clone_used_productions={} branch_id_rewrite_nodes={} validation_owner_entries={} validation_child_visits={} validation_field_checks={} validation_trivia_clones={} validation_leaf_fold_entries={}",
        semantic_profile.content_digest_calls,
        semantic_profile.content_digest_bytes_hashed,
        semantic_profile.child_scan_visits,
        semantic_profile.field_lookup_calls,
        semantic_profile.node_index_accesses,
        semantic_profile.used_production_inserts,
        semantic_profile.error_nodes_created,
        semantic_profile.branch_clone_count,
        semantic_profile.branch_clone_nodes,
        semantic_profile.branch_clone_child_entries,
        semantic_profile.branch_clone_field_entries,
        semantic_profile.branch_clone_trivia_entries,
        semantic_profile.branch_clone_used_productions,
        semantic_profile.branch_id_rewrite_nodes,
        validation_profile.ownership_validation_owner_entries,
        validation_profile.ownership_validation_child_visits,
        validation_profile.ownership_validation_field_checks,
        validation_profile.ownership_validation_trivia_clones,
        validation_profile.ownership_validation_leaf_fold_entries,
    );
    println!(
        "semantic_structure: nodes={} production_nodes={} terminal_nodes={} error_nodes={} child_entries={} field_entries={} trivia_entries={} children_capacity={} fields_capacity={} trivia_capacity={} nodes_with_vec_capacity={} node_struct_bytes={} semantic_frames_peak={} semantic_stack_bytes_peak={} stack_bytes_per_frame_est={:.1}",
        nodes.len(),
        production_nodes,
        terminal_nodes,
        error_nodes,
        child_entries,
        field_entries,
        trivia_entries,
        children_capacity,
        fields_capacity,
        trivia_capacity,
        flexible_nodes_with_vec_alloc,
        std::mem::size_of::<code_outline::engine::grammar::semantics::SemanticNode>(),
        semantic_result.work.semantic_frames_peak,
        semantic_result.work.semantic_stack_bytes_peak,
        semantic_result.work.semantic_stack_bytes_peak as f64
            / semantic_result.work.semantic_frames_peak.max(1) as f64
    );
    println!(
        "span_digest_work: source_bytes={} total_hashed_bytes={} hashed_over_source={:.1}x terminal_node_hashed_bytes={} production_and_root_hashed_bytes={} build_child_scan_passes_est={} validation_child_scan_passes_est={}",
        source.len(),
        total_hashed_bytes,
        total_hashed_bytes as f64 / source.len().max(1) as f64,
        terminal_hashed_bytes,
        production_hashed_bytes,
        child_entries * 5,
        child_entries * 2
    );
    std::process::ExitCode::SUCCESS
}

#[cfg(not(feature = "grammar-dev"))]
fn main() -> std::process::ExitCode {
    eprintln!("e1_attribution requires --features grammar-dev");
    std::process::ExitCode::FAILURE
}
