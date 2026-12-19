//! GLR, recovery and incremental-baseline attribution probe (grammar-dev,
//! measurement only). Uses a counting allocator for exact allocation churn.

#[cfg(feature = "grammar-dev")]
#[allow(dead_code)]
#[path = "core_perf_probe/alloc.rs"]
mod alloc;

#[cfg(feature = "grammar-dev")]
fn main() -> std::process::ExitCode {
    use alloc::snapshot;
    use code_outline::engine::e1_tooling::map_tokens;
    use code_outline::engine::grammar::lr::{ParseTable, TableAlgorithm, build_table};
    use code_outline::engine::grammar::parse_grammar;
    use code_outline::engine::grammar::research::e1_models::{
        E1Language, model_grammar, valid_corpus,
    };
    use code_outline::engine::grammar::research::runtime::{LrLimits, RuntimeToken, parse_lr};
    use code_outline::engine::grammar::semantics::{
        SemanticNodeKind, SemanticSpec, parse_semantic, parse_semantic_profiled,
    };
    use code_outline::engine::source::EngineSpan as Span;
    use std::hint::black_box;
    use std::time::Instant;

    let token =
        |grammar: &code_outline::engine::grammar::Grammar, name: &str, start: u32, end: u32| {
            RuntimeToken {
                terminal: grammar.terminal_id(name).expect("terminal"),
                span: Span::new(start, end),
            }
        };
    let token_stream = |grammar: &code_outline::engine::grammar::Grammar,
                        source: &str,
                        names: &[(&str, &str)]|
     -> Vec<RuntimeToken> {
        let mut cursor = 0usize;
        let mut out = Vec::new();
        for (needle, terminal) in names {
            let offset = source[cursor..]
                .find(needle)
                .unwrap_or_else(|| panic!("missing {needle:?} after {cursor}"));
            let start = cursor + offset;
            let end = start + needle.len();
            out.push(token(grammar, terminal, start as u32, end as u32));
            cursor = end;
        }
        out
    };
    let median = |mut times: Vec<u128>| {
        times.sort_unstable();
        times[times.len() / 2]
    };
    let limits = LrLimits::default();

    // ---------------- GLR branch amplification ----------------
    let ambiguous_grammar = parse_grammar(
        "grammar glr_attr version 1 start expr\n\
         token NUMBER\n\
         token PLUS\n\
         rule expr glr : expr PLUS expr | NUMBER ;\n",
    )
    .expect("ambiguous grammar");
    let ambiguous_table =
        build_table(&ambiguous_grammar, TableAlgorithm::Lalr1).expect("ambiguous table");
    let unambiguous_grammar = parse_grammar(
        "grammar glr_base version 1 start expr\n\
         token NUMBER\n\
         token PLUS\n\
         rule expr : expr PLUS NUMBER | NUMBER ;\n",
    )
    .expect("unambiguous grammar");
    let unambiguous_table =
        build_table(&unambiguous_grammar, TableAlgorithm::Lalr1).expect("unambiguous table");
    let run_glr = |label: &str,
                   grammar: &code_outline::engine::grammar::Grammar,
                   table: &ParseTable,
                   expr_count: usize,
                   branch_cap: u32| {
        let source = (0..expr_count).map(|_| "1").collect::<Vec<_>>().join("+");
        let mut names = Vec::new();
        for index in 0..expr_count {
            names.push(("1", "NUMBER"));
            if index + 1 < expr_count {
                names.push(("+", "PLUS"));
            }
        }
        let tokens = token_stream(grammar, &source, &names);
        let spec = SemanticSpec::positional(table);
        let limits = LrLimits {
            max_glr_branches: branch_cap,
            ..limits
        };
        let mut times = Vec::new();
        let mut result = None;
        for _ in 0..3 {
            let start = Instant::now();
            let sem = parse_semantic(table, &tokens, &spec, &source, limits);
            times.push(start.elapsed().as_nanos());
            if result.is_none() {
                result = Some(sem);
            }
        }
        let result = result.expect("glr result");
        let before = snapshot();
        let (alloc_result, profile) =
            parse_semantic_profiled(table, &tokens, &spec, &source, limits);
        let after = snapshot();
        let tree_nodes = alloc_result
            .trees
            .iter()
            .map(|tree| tree.nodes.len())
            .sum::<usize>();
        let roots = alloc_result.trees.len();
        let final_nonroot_nodes = tree_nodes.saturating_sub(roots);
        let reported_minus_final = result.work.nodes_created as i64 - final_nonroot_nodes as i64;
        let retained_live = after.live_bytes - before.live_bytes;
        let parse_ns = median(times);
        println!(
            "glr case={label} exprs={expr_count} cap={branch_cap} status={:?} branches_created={} max_live={} accepted={} trees={} work_nodes_created_reported={} final_nonroot_nodes={final_nonroot_nodes} reported_minus_final={reported_minus_final} branch_clone_count={} branch_clone_nodes={} branch_clone_child_entries={} branch_clone_field_entries={} branch_id_rewrite_nodes={} alloc_calls={} alloc_reallocs={} alloc_bytes={} retained_live_bytes={retained_live} parse_ns={parse_ns}",
            result.status,
            result.work.branches_created,
            result.work.max_live_branches,
            result.work.accepted_branches,
            result.trees.len(),
            result.work.nodes_created,
            profile.branch_clone_count,
            profile.branch_clone_nodes,
            profile.branch_clone_child_entries,
            profile.branch_clone_field_entries,
            profile.branch_id_rewrite_nodes,
            after.alloc_calls - before.alloc_calls,
            after.realloc_calls - before.realloc_calls,
            after.total_allocated_bytes - before.total_allocated_bytes,
        );
        black_box(alloc_result);
    };
    for expr_count in [3usize, 4, 5] {
        run_glr(
            "ambiguous",
            &ambiguous_grammar,
            &ambiguous_table,
            expr_count,
            u32::MAX,
        );
        run_glr(
            "unambiguous",
            &unambiguous_grammar,
            &unambiguous_table,
            expr_count,
            u32::MAX,
        );
    }
    run_glr(
        "ambiguous_capped2",
        &ambiguous_grammar,
        &ambiguous_table,
        5,
        2,
    );
    run_glr(
        "ambiguous_capped4",
        &ambiguous_grammar,
        &ambiguous_table,
        5,
        4,
    );

    // ---------------- Recovery amplification ----------------
    let recovery_grammar = parse_grammar(
        "grammar rec_scale version 1 start program\n\
         token IDENT\n\
         token SEMI\n\
         token PLUS\n\
         rule program : statements ;\n\
         rule statements : statements stmt | %empty ;\n\
         rule stmt : IDENT SEMI ;\n",
    )
    .expect("recovery grammar");
    let recovery_table =
        build_table(&recovery_grammar, TableAlgorithm::Lalr1).expect("recovery table");
    let recovery_spec = SemanticSpec::positional(&recovery_table);
    let run_recovery = |label: &str, statements: usize, error_positions: &[usize]| {
        let mut source = String::new();
        let mut tokens = Vec::new();
        for index in 0..statements {
            let start = source.len();
            source.push('a');
            tokens.push(token(
                &recovery_grammar,
                "IDENT",
                start as u32,
                start as u32 + 1,
            ));
            let is_error = error_positions.contains(&index);
            source.push(if is_error { '+' } else { ';' });
            tokens.push(token(
                &recovery_grammar,
                if is_error { "PLUS" } else { "SEMI" },
                start as u32 + 1,
                start as u32 + 2,
            ));
            if index + 1 < statements {
                source.push(' ');
            }
        }
        let mut times = Vec::new();
        let mut result = None;
        for _ in 0..3 {
            let start = Instant::now();
            let sem = parse_semantic(&recovery_table, &tokens, &recovery_spec, &source, limits);
            times.push(start.elapsed().as_nanos());
            if result.is_none() {
                result = Some(sem);
            }
        }
        let result = result.expect("recovery result");
        let before = snapshot();
        let alloc_result =
            parse_semantic(&recovery_table, &tokens, &recovery_spec, &source, limits);
        let after = snapshot();
        let error_nodes = result
            .trees
            .iter()
            .flat_map(|tree| tree.nodes.iter())
            .filter(|node| node.kind == SemanticNodeKind::Error)
            .count();
        let nodes = result
            .trees
            .iter()
            .map(|tree| tree.nodes.len())
            .sum::<usize>();
        let retained_live = after.live_bytes - before.live_bytes;
        println!(
            "recovery case={label} statements={statements} errors={} status={:?} skipped_tokens={} skipped_bytes={} recovery_attempts={} diagnostics={} error_nodes={error_nodes} nodes={nodes} alloc_calls={} alloc_bytes={} retained_live_bytes={retained_live} parse_ns={}",
            error_positions.len(),
            result.status,
            result.work.skipped_tokens,
            result.work.skipped_bytes,
            result.work.recovery_attempts,
            result.diagnostics.len(),
            after.alloc_calls - before.alloc_calls,
            after.total_allocated_bytes - before.total_allocated_bytes,
            median(times),
        );
        black_box(alloc_result);
    };
    for statements in [4usize, 16, 64] {
        run_recovery("valid", statements, &[]);
        run_recovery("one_error_mid", statements, &[statements / 2]);
        run_recovery("one_error_first", statements, &[0]);
        run_recovery("one_error_last", statements, &[statements - 1]);
    }
    run_recovery("all_errors", 16, &(0..16).collect::<Vec<_>>());

    // Malformed model corpora comparison (JS/Python).
    for language in [E1Language::JsSubset, E1Language::PythonSubset] {
        let grammar = model_grammar(language);
        let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
        let spec = SemanticSpec::positional(&table);
        let valid = valid_corpus(language, 4);
        let valid_tokens = map_tokens(language, &grammar, &valid);
        let valid_start = Instant::now();
        let valid_result = parse_semantic(&table, &valid_tokens, &spec, &valid, limits);
        let valid_elapsed = valid_start.elapsed().as_nanos();
        let valid_errors = valid_result
            .trees
            .iter()
            .flat_map(|tree| tree.nodes.iter())
            .filter(|node| node.kind == SemanticNodeKind::Error)
            .count();
        println!(
            "recovery_model language={} case=valid status={:?} skipped_tokens={} recovery_attempts={} error_nodes={valid_errors} nodes={} parse_ns={valid_elapsed}",
            language.name(),
            valid_result.status,
            valid_result.work.skipped_tokens,
            valid_result.work.recovery_attempts,
            valid_result
                .trees
                .iter()
                .map(|tree| tree.nodes.len())
                .sum::<usize>(),
        );
        for (name, source) in
            code_outline::engine::grammar::research::e1_models::malformed_corpus(language)
        {
            let tokens = map_tokens(language, &grammar, &source);
            let start = Instant::now();
            let result = parse_semantic(&table, &tokens, &spec, &source, limits);
            let elapsed = start.elapsed().as_nanos();
            let error_nodes = result
                .trees
                .iter()
                .flat_map(|tree| tree.nodes.iter())
                .filter(|node| node.kind == SemanticNodeKind::Error)
                .count();
            let nodes = result
                .trees
                .iter()
                .map(|tree| tree.nodes.len())
                .sum::<usize>();
            println!(
                "recovery_model language={} case={name} status={:?} skipped_tokens={} skipped_bytes={} recovery_attempts={} diagnostics={} error_nodes={error_nodes} nodes={nodes} parse_ns={elapsed}",
                language.name(),
                result.status,
                result.work.skipped_tokens,
                result.work.skipped_bytes,
                result.work.recovery_attempts,
                result.diagnostics.len(),
            );
        }
    }

    // ---------------- Incremental baseline ----------------
    let grammar = model_grammar(E1Language::JsSubset);
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
    let spec = SemanticSpec::positional(&table);
    let source = valid_corpus(E1Language::JsSubset, 8);
    let original_tokens = map_tokens(E1Language::JsSubset, &grammar, &source);
    let original = parse_semantic(&table, &original_tokens, &spec, &source, limits);
    let original_tree_nodes = original.trees[0].nodes.len();
    let original_hashed: u64 = original.trees[0]
        .nodes
        .iter()
        .map(|node| {
            source
                .get(node.span.start as usize..node.span.end as usize)
                .map_or(0, |bytes| bytes.len() as u64)
        })
        .sum();
    let mut edited_source = source.clone().into_bytes();
    if let Some(index) = edited_source.iter().position(|byte| byte.is_ascii_digit()) {
        edited_source[index] = b'9';
    }
    let edited_source = String::from_utf8(edited_source).expect("utf8");
    let edited_tokens = map_tokens(E1Language::JsSubset, &grammar, &edited_source);
    let edited = parse_semantic(&table, &edited_tokens, &spec, &edited_source, limits);
    let edited_tree_nodes = edited.trees[0].nodes.len();
    let edited_hashed: u64 = edited.trees[0]
        .nodes
        .iter()
        .map(|node| {
            edited_source
                .get(node.span.start as usize..node.span.end as usize)
                .map_or(0, |bytes| bytes.len() as u64)
        })
        .sum();
    let mut edit_only_nanos = 0u128;
    let before_edit_parse = snapshot();
    let start = Instant::now();
    let edit_result = parse_semantic(&table, &edited_tokens, &spec, &edited_source, limits);
    edit_only_nanos += start.elapsed().as_nanos();
    let after_edit_parse = snapshot();
    let old_retained = original.trees[0].nodes.capacity()
        * std::mem::size_of::<code_outline::engine::grammar::semantics::SemanticNode>()
        + original.trees[0]
            .nodes
            .iter()
            .map(|node| {
                node.children.capacity() * 4
                    + node.fields.capacity() * 12
                    + (node.leading_trivia.capacity() + node.trailing_trivia.capacity()) * 8
            })
            .sum::<usize>();
    let new_retained = edited.trees[0].nodes.capacity()
        * std::mem::size_of::<code_outline::engine::grammar::semantics::SemanticNode>();
    println!(
        "incremental_baseline source_bytes={} edited_same_length={} tokens_before={} tokens_after={} bytes_lexed={} bytes_reparsed={} hashed_bytes_before={} hashed_bytes_after={} nodes_before={} nodes_after={} nodes_created={} reused_subtrees=0 nodes_copied_or_revalidated=0 edit_parse_ns={} edit_alloc_calls={} edit_alloc_bytes={} old_tree_retained_bytes={} new_tree_retained_bytes={} incremental_engine_present=false",
        source.len(),
        source.len() == edited_source.len(),
        original_tokens.len(),
        edited_tokens.len(),
        source.len(),
        edited_source.len(),
        original_hashed,
        edited_hashed,
        original_tree_nodes,
        edited_tree_nodes,
        edit_result.work.nodes_created,
        edit_only_nanos,
        after_edit_parse.alloc_calls - before_edit_parse.alloc_calls,
        after_edit_parse.total_allocated_bytes - before_edit_parse.total_allocated_bytes,
        old_retained,
        new_retained,
    );
    // Drop the one-shot edit results before isolating dual-snapshot cycles.
    drop(edited);
    drop(edited_tokens);
    drop(edit_result);
    // Edit cycle allocation/live behavior while keeping the previous snapshot.
    let mut live_samples = Vec::new();
    let mut cycle_alloc = Vec::new();
    let mut current = original;
    let mut cycle_source = source.clone();
    for cycle in 0..5 {
        if let Some(index) = cycle_source
            .as_bytes()
            .iter()
            .position(|byte| byte.is_ascii_digit())
        {
            let replacement = char::from(b'1' + (cycle as u8 % 8));
            cycle_source.replace_range(index..index + 1, &replacement.to_string());
        }
        let tokens = map_tokens(E1Language::JsSubset, &grammar, &cycle_source);
        let before = snapshot();
        let next = parse_semantic(&table, &tokens, &spec, &cycle_source, limits);
        let after = snapshot();
        cycle_alloc.push((
            after.alloc_calls - before.alloc_calls,
            after.total_allocated_bytes - before.total_allocated_bytes,
        ));
        live_samples.push(after.live_bytes);
        drop(current);
        current = next;
    }
    println!(
        "incremental_cycles count=5 alloc_calls_per_cycle={:?} alloc_bytes_per_cycle={:?} live_bytes_during_dual_snapshot={live_samples:?} final_retained_tree_bytes={}",
        cycle_alloc.iter().map(|pair| pair.0).collect::<Vec<_>>(),
        cycle_alloc.iter().map(|pair| pair.1).collect::<Vec<_>>(),
        current.trees[0].nodes.capacity()
            * std::mem::size_of::<code_outline::engine::grammar::semantics::SemanticNode>(),
    );
    // Recognition reference needs to remain linked for completeness checks.
    let _ = parse_lr(&table, &original_tokens, source.len() as u32, limits);
    std::process::ExitCode::SUCCESS
}

#[cfg(not(feature = "grammar-dev"))]
fn main() -> std::process::ExitCode {
    eprintln!("e1_glr_recovery_incremental requires --features grammar-dev");
    std::process::ExitCode::FAILURE
}
