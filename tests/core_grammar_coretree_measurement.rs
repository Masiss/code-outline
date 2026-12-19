#![cfg(feature = "grammar-dev")]

#[allow(dead_code)]
#[path = "../examples/core_perf_probe/alloc.rs"]
mod alloc;
#[allow(dead_code)]
#[path = "support/coretree_stress_frontend.rs"]
mod stress_frontend;

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use std::time::Instant;
use stress_frontend::{StressFrontend, canonical_line};

#[test]
#[ignore = "manual one-shot CoreTree allocation/timing measurement"]
fn measure_generated_coretree_parse_cost() {
    let frontend = Box::leak(Box::new(StressFrontend::build(include_str!(
        "../grammars/stress/javascript_context.gr"
    ))));
    let statements: [&[&str]; 3] = [
        &[
            "LET", "LBRACKET", "IDENT", "COMMA", "IDENT", "RBRACKET", "ASSIGN", "LBRACKET",
            "IDENT", "COMMA", "IDENT", "RBRACKET", "SEMI",
        ],
        &[
            "LET",
            "IDENT",
            "ASSIGN",
            "ASYNC",
            "LPAREN",
            "IDENT",
            "RPAREN",
            "ARROW",
            "TEMPLATE_OPEN",
            "TEMPLATE_TEXT",
            "TEMPLATE_EXPR_OPEN",
            "IDENT",
            "SLASH",
            "IDENT",
            "TEMPLATE_EXPR_CLOSE",
            "TEMPLATE_CLOSE",
            "SEMI",
        ],
        &["LET", "IDENT", "ASSIGN", "REGEX_LITERAL", "SEMI"],
    ];
    let source = statements
        .iter()
        .map(|statement| canonical_line(statement))
        .collect::<Vec<_>>()
        .join("\n");
    for _ in 0..8 {
        let warmup = parse(
            frontend,
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(warmup.status, ParseStatus::Complete);
    }

    let before = alloc::snapshot();
    alloc::reset_peak();
    let start = Instant::now();
    let mut last = None;
    for _ in 0..64 {
        last = Some(
            parse(
                frontend,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .unwrap(),
        );
    }
    let elapsed = start.elapsed();
    let after = alloc::snapshot();
    let result = last.expect("measured parse result");
    assert_eq!(result.status, ParseStatus::Complete);
    result.tree.validate_lossless(&source).unwrap();
    result.tree.validate_schema(frontend.spec()).unwrap();

    eprintln!(
        "stage6_coretree_measurement source_bytes={} runs=64 total_ns={} ns_per_parse={} retained_tree_bytes={} allocations={} allocated_bytes={} peak_extra_bytes={} nodes={} tokens={} reparsed_bytes={}",
        source.len(),
        elapsed.as_nanos(),
        elapsed.as_nanos() / 64,
        result.tree.retained_bytes(),
        after.alloc_calls.saturating_sub(before.alloc_calls),
        after
            .total_allocated_bytes
            .saturating_sub(before.total_allocated_bytes),
        after.peak_bytes.saturating_sub(before.live_bytes),
        result.tree.stats().nodes,
        result.tree.stats().tokens,
        result.work.bytes_reparsed,
    );
}

#[allow(dead_code)]
#[path = "support/coretree_real_js_frontend.rs"]
mod real_js_frontend;

use code_outline::engine::budget::ParseBudget;
use code_outline::engine::grammar::semantics::CoreTreeConstructionProfile;
use code_outline::engine::tree::CoreTree;
use real_js_frontend::GeneratedJsSubsetFrontend;

#[test]
#[ignore = "manual direct CoreTree construction and GLR attribution measurement"]
fn measure_real_js_coretree_construction_attribution() {
    let frontend = Box::leak(Box::new(GeneratedJsSubsetFrontend::new()));
    let source = "let answer /* value */ = 40 + 2;\nfunction inc(x) { return x + 1; }\nconst label = \"ready\";\nconst result = inc(answer);\n";
    let lexed = frontend.tokenize(source);
    let input = frontend.map_tokens(source, &lexed.tokens).unwrap();
    for _ in 0..8 {
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        let mut profile = CoreTreeConstructionProfile::default();
        let result = frontend
            .parse_tokens_profiled(source, &input, &mut budget, &mut profile)
            .unwrap();
        assert_eq!(result.status, ParseStatus::Complete);
    }

    let before = alloc::snapshot();
    alloc::reset_peak();
    let started = Instant::now();
    let mut aggregate = CoreTreeConstructionProfile::default();
    let mut last = None;
    const RUNS: u64 = 64;
    for _ in 0..RUNS {
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        let mut profile = CoreTreeConstructionProfile::default();
        let result = frontend
            .parse_tokens_profiled(source, &input, &mut budget, &mut profile)
            .unwrap();
        assert_eq!(result.status, ParseStatus::Complete);
        aggregate.merge(&profile);
        last = Some((result, profile, budget.counters()));
    }
    let elapsed = started.elapsed();
    let after = alloc::snapshot();
    let (result, last_profile, work) = last.expect("profiled parse result");
    let tree = CoreTree::new(std::sync::Arc::clone(&result.node));
    let validation_before = alloc::snapshot();
    alloc::reset_peak();
    let validation_started = Instant::now();
    tree.validate_lossless(source).unwrap();
    tree.validate_schema(frontend.spec()).unwrap();
    let validation_elapsed = validation_started.elapsed();
    let validation_after = alloc::snapshot();
    eprintln!(
        "coretree_validation source_bytes={} elapsed_ns={} allocated_bytes={} alloc_calls={} realloc_calls={} peak_extra_bytes={}",
        source.len(),
        validation_elapsed.as_nanos(),
        validation_after
            .total_allocated_bytes
            .saturating_sub(validation_before.total_allocated_bytes),
        validation_after
            .alloc_calls
            .saturating_sub(validation_before.alloc_calls),
        validation_after
            .realloc_calls
            .saturating_sub(validation_before.realloc_calls),
        validation_after
            .peak_bytes
            .saturating_sub(validation_before.live_bytes),
    );

    let generated_full = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    let procedural = parse(
        code_outline::engine::frontends::javascript::frontend(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(generated_full.status, ParseStatus::Complete);
    assert_eq!(procedural.status, ParseStatus::Complete);
    generated_full.tree.validate_lossless(source).unwrap();
    procedural.tree.validate_lossless(source).unwrap();

    eprintln!(
        "coretree_construct_profile source_bytes={} tokens={} runs={} mean_ns={} retained_tree_bytes={} alloc_calls_per_parse={} realloc_calls_per_parse={} allocated_bytes_per_parse={} peak_extra_bytes={} reductions={} nodes_materialized={} inline_child_nodes={} boxed_child_nodes={} child_entries={} child_nodes={} child_tokens={} fields={} leading_trivia={} trailing_trivia={} value_stack_peak={} state_stack_peak={} branch_forks={} branch_state_slots={} branch_value_slots={} branch_trivia={} parser_steps={} recovery_attempts={}",
        source.len(),
        input.len(),
        RUNS,
        elapsed.as_nanos() / u128::from(RUNS),
        tree.retained_bytes(),
        after.alloc_calls.saturating_sub(before.alloc_calls) / RUNS,
        after.realloc_calls.saturating_sub(before.realloc_calls) / RUNS,
        after
            .total_allocated_bytes
            .saturating_sub(before.total_allocated_bytes)
            / RUNS,
        after.peak_bytes.saturating_sub(before.live_bytes),
        aggregate.reductions / RUNS,
        aggregate.materialized_nodes / RUNS,
        aggregate.inline_child_nodes / RUNS,
        aggregate.boxed_child_nodes / RUNS,
        aggregate.child_entries / RUNS,
        aggregate.routed_node_children / RUNS,
        aggregate.routed_token_children / RUNS,
        aggregate.routed_field_entries / RUNS,
        aggregate.routed_leading_trivia / RUNS,
        aggregate.routed_trailing_trivia / RUNS,
        last_profile.value_stack_entries_peak,
        last_profile.state_stack_entries_peak,
        aggregate.branch_forks / RUNS,
        aggregate.branch_state_slots_cloned / RUNS,
        aggregate.branch_value_slots_cloned / RUNS,
        aggregate.branch_leading_trivia_cloned / RUNS,
        work.steps,
        work.recovery_attempts,
    );
}
