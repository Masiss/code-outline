#![cfg(feature = "grammar-dev")]

//! Research probe for semantic-execution/representation attribution.
//!
//! Ignored by default: these are manual, unpinned timing diagnostics on a
//! shared host. Correctness assertions run with the normal grammar-dev tests.

#[allow(dead_code)]
#[path = "../examples/core_perf_probe/alloc.rs"]
mod alloc;

use code_outline::engine::budget::{ParseBudget, ParseLimits};
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::frontends::javascript::{self as js, generated};
use code_outline::engine::grammar::semantics::CoreTreeConstructionProfile;
use code_outline::engine::grammar::semantics::coretree_parser::{
    parse_bound_entry, parse_bound_entry_fused, parse_bound_entry_profiled,
};
use code_outline::engine::tree::{CoreTree, GreenChild, GreenNode};
use std::sync::Arc;
use std::time::Instant;

const BASE_SOURCE: &str = "let answer /* value */ = 40 + 2;\nfunction inc(x) { return x + 1; }\nconst result = inc(answer);\n";

fn green_trees_equal(left: &GreenNode, right: &GreenNode) -> bool {
    let mut pending = vec![(left, right)];
    while let Some((left, right)) = pending.pop() {
        if left.kind != right.kind
            || left.width != right.width
            || left.token_count != right.token_count
            || left.flags != right.flags
            || left.children.len() != right.children.len()
        {
            return false;
        }
        for (left_child, right_child) in left.children.iter().zip(right.children.iter()) {
            match (left_child, right_child) {
                (GreenChild::Token(left), GreenChild::Token(right)) if left == right => {}
                (
                    GreenChild::Node {
                        field: left_field,
                        node: left_node,
                    },
                    GreenChild::Node {
                        field: right_field,
                        node: right_node,
                    },
                ) if left_field == right_field => pending.push((left_node, right_node)),
                _ => return false,
            }
        }
    }
    true
}

fn count_nodes(node: &GreenNode) -> (usize, usize) {
    let mut nodes = 0usize;
    let mut top_items = 0usize;
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        nodes += 1;
        if node.is_top_item() {
            top_items += 1;
        }
        for child in node.children.iter() {
            if let GreenChild::Node { node, .. } = child {
                pending.push(node);
            }
        }
    }
    (nodes, top_items)
}

#[test]
fn generated_program_entry_accepts_multiple_items_and_preserves_items() {
    let source = BASE_SOURCE.repeat(4);
    let frontend = generated::GeneratedJsFrontend::new();
    let lexed = frontend.tokenize(&source);
    let mapped = frontend.map_tokens(&source, &lexed.tokens).unwrap();
    let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
    let outcome = parse_bound_entry_fused(
        frontend.table(),
        frontend.binding(),
        frontend.spec(),
        &source,
        &mapped,
        &mut budget,
        frontend.fused_tables(),
    )
    .unwrap();
    assert_eq!(
        outcome.node.kind,
        frontend.spec().root_kind,
        "entry kind is program"
    );
    let result = parse(
        generated::frontend(),
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    let (tree_nodes, top_items) = count_nodes(&result.tree.root);
    let (program_nodes, _) = count_nodes(&outcome.node);
    let program_child_kinds = outcome
        .node
        .children
        .iter()
        .map(|child| match child {
            GreenChild::Node { node, .. } => u32::from(node.kind),
            GreenChild::Token(token) => 100_000 + u32::from(token.kind),
        })
        .collect::<Vec<_>>();
    let full_child_kinds = result
        .tree
        .root
        .children
        .iter()
        .map(|child| match child {
            GreenChild::Node { node, .. } => u32::from(node.kind),
            GreenChild::Token(token) => 100_000 + u32::from(token.kind),
        })
        .collect::<Vec<_>>();
    eprintln!(
        "program_entry source_bytes={} program_nodes={} full_tree_nodes={} top_items={} program_children={:?} full_children={:?}",
        source.len(),
        program_nodes,
        tree_nodes,
        top_items,
        program_child_kinds,
        full_child_kinds,
    );
    assert!(program_nodes > 20, "multi-item program nodes");
}

#[test]
#[ignore = "manual unpinned attribution probe"]
fn measure_semantic_representation_attribution() {
    const RUNS: usize = 64;
    let source = BASE_SOURCE.repeat(256);
    let frontend = generated::GeneratedJsFrontend::new();
    let generated_frontend = generated::frontend();
    let procedural_frontend = js::frontend();

    // Stage 1: tokenization and mapping once.
    let lexed = frontend.tokenize(&source);
    let mapped = frontend.map_tokens(&source, &lexed.tokens).unwrap();
    let mut tokenize_total = 0u128;
    let mut map_total = 0u128;
    for _ in 0..8 {
        let started = Instant::now();
        std::hint::black_box(frontend.tokenize(&source));
        tokenize_total += started.elapsed().as_nanos();
        let started = Instant::now();
        std::hint::black_box(frontend.map_tokens(&source, &lexed.tokens).unwrap());
        map_total += started.elapsed().as_nanos();
    }
    eprintln!(
        "probe_stage source_bytes={} lexed_tokens={} mapped_tokens={} tokenize_ns={} map_ns={} focused_cells_bytes={} fused_cells_bytes={} action_table_bytes={}",
        source.len(),
        lexed.tokens.len(),
        mapped.len(),
        tokenize_total / 8,
        map_total / 8,
        frontend.table().action_codes.len() * std::mem::size_of::<i32>(),
        frontend.fused_tables().storage_bytes(),
        frontend.table().gotos.len() * std::mem::size_of::<u32>(),
    );

    // Baseline full-tree parse (module driver per top item).
    for _ in 0..8 {
        std::hint::black_box(parse(
            generated_frontend,
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        ))
        .unwrap();
        std::hint::black_box(parse(
            procedural_frontend,
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        ))
        .unwrap();
    }
    let before = alloc::snapshot();
    alloc::reset_peak();
    let started = Instant::now();
    let mut last_generated = None;
    for _ in 0..RUNS {
        last_generated = Some(
            parse(
                generated_frontend,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .unwrap(),
        );
    }
    let generated_full_ns = started.elapsed().as_nanos() / RUNS as u128;
    let after_generated = alloc::snapshot();
    let before_proc = alloc::snapshot();
    alloc::reset_peak();
    let started = Instant::now();
    let mut last_procedural = None;
    for _ in 0..RUNS {
        last_procedural = Some(
            parse(
                procedural_frontend,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .unwrap(),
        );
    }
    let procedural_full_ns = started.elapsed().as_nanos() / RUNS as u128;
    let after_proc = alloc::snapshot();
    let last_generated = last_generated.unwrap();
    let (generated_nodes, generated_items) = count_nodes(&last_generated.tree.root);
    eprintln!(
        "probe_full generated_ns={} procedural_ns={} generated_alloc_bytes={} procedural_alloc_bytes={} generated_peak={} procedural_peak={} generated_nodes={} generated_items={} generated_retained={} procedural_retained={}",
        generated_full_ns,
        procedural_full_ns,
        after_generated
            .total_allocated_bytes
            .saturating_sub(before.total_allocated_bytes)
            / RUNS as u64,
        after_proc
            .total_allocated_bytes
            .saturating_sub(before_proc.total_allocated_bytes)
            / RUNS as u64,
        after_generated.peak_bytes.saturating_sub(before.live_bytes),
        after_proc.peak_bytes.saturating_sub(before_proc.live_bytes),
        generated_nodes,
        generated_items,
        last_generated.tree.retained_bytes(),
        last_procedural.unwrap().tree.retained_bytes(),
    );

    let before_single = alloc::snapshot();
    alloc::reset_peak();
    let single_generated = parse(
        generated_frontend,
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    let after_single_generated = alloc::snapshot();
    let single_generated_peak = after_single_generated
        .peak_bytes
        .saturating_sub(before_single.live_bytes);
    let single_generated_retained = after_single_generated
        .live_bytes
        .saturating_sub(before_single.live_bytes);
    drop(single_generated);
    let before_single = alloc::snapshot();
    alloc::reset_peak();
    let single_procedural = parse(
        procedural_frontend,
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    let after_single_procedural = alloc::snapshot();
    let single_procedural_peak = after_single_procedural
        .peak_bytes
        .saturating_sub(before_single.live_bytes);
    let single_procedural_retained = after_single_procedural
        .live_bytes
        .saturating_sub(before_single.live_bytes);
    drop(single_procedural);
    let baseline_driver = BaselineFrontend(generated::frontend());
    let before_single = alloc::snapshot();
    alloc::reset_peak();
    let single_baseline = parse(
        &baseline_driver,
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    let after_single_baseline = alloc::snapshot();
    let single_baseline_peak = after_single_baseline
        .peak_bytes
        .saturating_sub(before_single.live_bytes);
    let single_baseline_retained = after_single_baseline
        .live_bytes
        .saturating_sub(before_single.live_bytes);
    drop(single_baseline);
    eprintln!(
        "probe_single_parse_peak generated_live_peak={} baseline_item_live_peak={} procedural_live_peak={} generated_retained={} baseline_item_retained={} procedural_retained={}",
        single_generated_peak,
        single_baseline_peak,
        single_procedural_peak,
        single_generated_retained,
        single_baseline_retained,
        single_procedural_retained,
    );

    // Interleaved full-parse timing cancels most shared-host drift.
    let mut interleaved_generated = 0u128;
    let mut interleaved_procedural = 0u128;
    for round in 0..RUNS {
        let (first_gen, second_gen) = if round % 2 == 0 {
            (true, false)
        } else {
            (false, true)
        };
        let _ = (first_gen, second_gen);
        let started = Instant::now();
        std::hint::black_box(
            parse(
                generated_frontend,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .unwrap(),
        );
        interleaved_generated += started.elapsed().as_nanos();
        let started = Instant::now();
        std::hint::black_box(
            parse(
                procedural_frontend,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .unwrap(),
        );
        interleaved_procedural += started.elapsed().as_nanos();
    }
    eprintln!(
        "probe_full_interleaved generated_ns={} procedural_ns={} ratio={:.4}",
        interleaved_generated / RUNS as u128,
        interleaved_procedural / RUNS as u128,
        interleaved_generated as f64 / interleaved_procedural as f64,
    );

    // Semantic reference vs fused, no profile.
    let tables = frontend.table();
    let binding = frontend.binding();
    let spec = frontend.spec();
    let fused = frontend.fused_tables();
    for _ in 0..8 {
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        let _ = parse_bound_entry(tables, binding, spec, &source, &mapped, &mut budget).unwrap();
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        let _ =
            parse_bound_entry_fused(tables, binding, spec, &source, &mapped, &mut budget, fused)
                .unwrap();
    }
    let before = alloc::snapshot();
    alloc::reset_peak();
    let started = Instant::now();
    let mut last_ref = None;
    for _ in 0..RUNS {
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        last_ref =
            Some(parse_bound_entry(tables, binding, spec, &source, &mapped, &mut budget).unwrap());
    }
    let unprofiled_ref_ns = started.elapsed().as_nanos() / RUNS as u128;
    let after_ref = alloc::snapshot();
    let before_fused = alloc::snapshot();
    alloc::reset_peak();
    let started = Instant::now();
    let mut last_fused = None;
    for _ in 0..RUNS {
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        last_fused = Some(
            parse_bound_entry_fused(tables, binding, spec, &source, &mapped, &mut budget, fused)
                .unwrap(),
        );
    }
    let unprofiled_fused_ns = started.elapsed().as_nanos() / RUNS as u128;
    let after_fused = alloc::snapshot();
    let last_ref = last_ref.unwrap();
    let last_fused = last_fused.unwrap();
    assert!(green_trees_equal(&last_ref.node, &last_fused.node));
    eprintln!(
        "probe_semantic_unprofiled ref_ns={} fused_ns={} ratio={:.4} ref_alloc={} fused_alloc={} ref_peak={} fused_peak={} ref_retained={} fused_retained={} reductions={} nodes={}",
        unprofiled_ref_ns,
        unprofiled_fused_ns,
        unprofiled_fused_ns as f64 / unprofiled_ref_ns as f64,
        after_ref
            .total_allocated_bytes
            .saturating_sub(before.total_allocated_bytes)
            / RUNS as u64,
        after_fused
            .total_allocated_bytes
            .saturating_sub(before_fused.total_allocated_bytes)
            / RUNS as u64,
        after_ref.peak_bytes.saturating_sub(before.live_bytes),
        after_fused
            .peak_bytes
            .saturating_sub(before_fused.live_bytes),
        CoreTree::new(Arc::clone(&last_ref.node)).retained_bytes(),
        CoreTree::new(Arc::clone(&last_fused.node)).retained_bytes(),
        last_ref.node.token_count,
        count_nodes(&last_ref.node).0,
    );

    let mut interleaved_ref = 0u128;
    let mut interleaved_fused = 0u128;
    for _ in 0..RUNS {
        let started = Instant::now();
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        std::hint::black_box(
            parse_bound_entry(tables, binding, spec, &source, &mapped, &mut budget).unwrap(),
        );
        interleaved_ref += started.elapsed().as_nanos();
        let started = Instant::now();
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        std::hint::black_box(
            parse_bound_entry_fused(tables, binding, spec, &source, &mapped, &mut budget, fused)
                .unwrap(),
        );
        interleaved_fused += started.elapsed().as_nanos();
    }
    eprintln!(
        "probe_semantic_unprofiled_interleaved ref_ns={} fused_ns={} ratio={:.4}",
        interleaved_ref / RUNS as u128,
        interleaved_fused / RUNS as u128,
        interleaved_fused as f64 / interleaved_ref as f64,
    );

    // Profiled semantic comparison (the existing F3 contract).
    let mut aggregate_profile = CoreTreeConstructionProfile::default();
    for _ in 0..8 {
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        let mut profile = CoreTreeConstructionProfile::default();
        let _ = parse_bound_entry_profiled(
            tables,
            binding,
            spec,
            &source,
            &mapped,
            &mut budget,
            &mut profile,
        )
        .unwrap();
    }
    let started = Instant::now();
    let mut last_profile = CoreTreeConstructionProfile::default();
    for _ in 0..RUNS {
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        let mut profile = CoreTreeConstructionProfile::default();
        let _ = parse_bound_entry_profiled(
            tables,
            binding,
            spec,
            &source,
            &mapped,
            &mut budget,
            &mut profile,
        )
        .unwrap();
        last_profile = profile;
    }
    let profiled_ref_ns = started.elapsed().as_nanos() / RUNS as u128;
    let started = Instant::now();
    for _ in 0..RUNS {
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        let mut profile = CoreTreeConstructionProfile::default();
        let _ = frontend
            .parse_tokens_profiled(&source, &mapped, &mut budget, &mut profile)
            .unwrap();
        aggregate_profile = profile;
    }
    let profiled_fused_ns = started.elapsed().as_nanos() / RUNS as u128;
    eprintln!(
        "probe_semantic_profiled ref_ns={} fused_ns={} ratio={:.4} reductions={} materialized_nodes={} inline_nodes={} boxed_nodes={} children={} physical_dispatches={} logical_actions={} transparent={} fused_batches={} fused_actions={}",
        profiled_ref_ns,
        profiled_fused_ns,
        profiled_fused_ns as f64 / profiled_ref_ns as f64,
        aggregate_profile.reductions,
        aggregate_profile.materialized_nodes,
        aggregate_profile.inline_child_nodes,
        aggregate_profile.boxed_child_nodes,
        aggregate_profile.child_entries,
        aggregate_profile.physical_dispatches,
        aggregate_profile.logical_actions,
        aggregate_profile.transparent_reductions,
        aggregate_profile.fused_batches,
        aggregate_profile.fused_actions,
    );
    let _ = last_profile;
    let _ = generated_frontend;
}

struct BaselineFrontend(&'static dyn Frontend);

impl Frontend for BaselineFrontend {
    fn spec(&self) -> &'static code_outline::engine::schema::LanguageSpec {
        self.0.spec()
    }

    fn tokenize(&self, source: &str) -> code_outline::engine::lex::LexedSource {
        self.0.tokenize(source)
    }

    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[code_outline::engine::lex::LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<code_outline::engine::frontend::ItemParse, &'static str> {
        self.0.parse_top_item(source, tokens, start, plan, budget)
    }

    fn supports_plan(&self, plan: ParsePlan) -> bool {
        self.0.supports_plan(plan)
    }

    fn item_trees_are_trivia_normalized(&self) -> bool {
        self.0.item_trees_are_trivia_normalized()
    }

    fn tokenize_document(
        &self,
        source: &str,
    ) -> code_outline::engine::lex_incremental::LexDocument {
        self.0.tokenize_document(source)
    }

    fn lex_incremental(
        &self,
        old_source: &str,
        old: &code_outline::engine::lex_incremental::LexDocument,
        edit: &code_outline::engine::source::Edit,
        new_source: &str,
    ) -> Result<code_outline::engine::lex_incremental::IncrementalLex, &'static str> {
        self.0.lex_incremental(old_source, old, edit, new_source)
    }

    fn open_session_state(
        &self,
    ) -> Option<Box<dyn code_outline::engine::session_state::SessionParseState>> {
        self.0.open_session_state()
    }

    fn parse_top_item_with_reuse<'a>(
        &self,
        source: &'a str,
        tokens: &'a [code_outline::engine::lex::LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
        reuse: &'a mut code_outline::engine::frontend::ReuseCandidates,
    ) -> Result<code_outline::engine::frontend::ItemParse, &'static str> {
        self.0
            .parse_top_item_with_reuse(source, tokens, start, plan, budget, reuse)
    }

    fn reuse_statement_parent_kinds(&self) -> &'static [code_outline::engine::schema::NodeKindId] {
        self.0.reuse_statement_parent_kinds()
    }

    fn reuse_boundary_safe(
        &self,
        source: &str,
        tokens: &[code_outline::engine::lex::LosslessToken],
        after_raw: usize,
        node: &GreenNode,
    ) -> bool {
        self.0.reuse_boundary_safe(source, tokens, after_raw, node)
    }
}

#[test]
fn whole_document_fast_path_matches_canonical_item_driver() {
    let baseline = BaselineFrontend(generated::frontend());
    let fast = generated::frontend();
    let sources = [
        BASE_SOURCE.to_owned(),
        BASE_SOURCE.repeat(4),
        "  /* head */ let x = 1;\n\nfunction f(a, b) { return a + b; }\n".to_owned(),
        "let xs = [1, 2, 3];\nclass C extends B { m(x) { return x; } }\n".to_owned(),
        "  \n /* empty */ \n".to_owned(),
        "let x = 1;".to_owned(),
        "let x = ;\nlet ok = 1;\n".to_owned(),
    ];
    for source in sources {
        let fast_result =
            parse(fast, &source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
        let baseline_result = parse(
            &baseline,
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(fast_result.status, baseline_result.status, "{source:?}");
        assert_eq!(
            fast_result.diagnostics, baseline_result.diagnostics,
            "{source:?}"
        );
        assert!(
            green_trees_equal(&fast_result.tree.root, &baseline_result.tree.root),
            "{source:?}"
        );
        fast_result.tree.validate_lossless(&source).unwrap();
        fast_result.tree.validate_schema(fast.spec()).unwrap();
        assert_eq!(
            fast_result.work.tokens, baseline_result.work.tokens,
            "{source:?}"
        );
        assert_eq!(
            fast_result.work.bytes_reparsed, baseline_result.work.bytes_reparsed,
            "{source:?}"
        );
        if fast_result.status == code_outline::engine::diagnostics::ParseStatus::Complete {
            assert_eq!(
                fast_result.work.reparsed_tokens, baseline_result.work.reparsed_tokens,
                "{source:?}"
            );
            assert!(
                fast_result.work.nodes <= baseline_result.work.nodes,
                "{source:?}"
            );
        } else {
            assert_eq!(
                fast_result.work.tokens, baseline_result.work.tokens,
                "{source:?}"
            );
            assert_eq!(
                fast_result.work.bytes_reparsed, baseline_result.work.bytes_reparsed,
                "{source:?}"
            );
            assert_eq!(
                fast_result.work.reparsed_tokens, baseline_result.work.reparsed_tokens,
                "{source:?}"
            );
            assert_eq!(
                fast_result.work.diagnostics_stored, baseline_result.work.diagnostics_stored,
                "{source:?}"
            );
            assert_eq!(
                fast_result.work.diagnostics_suppressed,
                baseline_result.work.diagnostics_suppressed,
                "{source:?}"
            );
            assert_eq!(
                fast_result.work.recovery_attempts, baseline_result.work.recovery_attempts,
                "{source:?}"
            );
            assert!(
                fast_result.work.nodes <= baseline_result.work.nodes,
                "{source:?}"
            );
            assert!(
                fast_result.work.steps <= baseline_result.work.steps,
                "{source:?}"
            );
        }
    }
}

fn malformed_sources() -> Vec<(&'static str, String)> {
    let prefix = BASE_SOURCE.repeat(256);
    vec![
        ("clean", format!("{prefix}let tail = 1;\n")),
        ("error_end", format!("{prefix}let x = ;\n")),
        (
            "error_before_last",
            format!("{prefix}let x = ;\nlet y = 2;\n"),
        ),
        ("invalid_brace_end", format!("{prefix}}}\n")),
        (
            "incomplete_fn_end",
            format!("{prefix}function broken(a) {{ return a;\n"),
        ),
        ("missing_let_end", format!("{prefix}let = 2;\n")),
        ("eof_expr", format!("{prefix}let x = 1 + \n")),
        (
            "many_errors",
            format!("{prefix}let = 1;\nlet = 2;\nlet ok = 3;\n"),
        ),
        ("error_at_start_then_clean", format!("let x = ;\n{prefix}")),
        (
            "middle_error_with_suffix",
            format!("{}let x = ;\n{prefix}", BASE_SOURCE.repeat(128)),
        ),
        (
            "middle_invalid_brace",
            format!("{} }}\n{prefix}", BASE_SOURCE.repeat(128)),
        ),
        (
            "recovered_then_unrecoverable",
            format!("{}let x = ;\n{prefix}}}\n", BASE_SOURCE.repeat(128)),
        ),
    ]
}

#[test]
#[ignore = "manual unpinned fallback/prefix-reuse cost probe"]
fn measure_document_fallback_costs() {
    const RUNS: usize = 16;
    let baseline = BaselineFrontend(generated::frontend());
    let fast = generated::frontend();
    for (name, source) in malformed_sources() {
        // Warm both paths once.
        let _ = parse(
            &baseline,
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        let _ = parse(fast, &source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
        let baseline_result = parse(
            &baseline,
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        let fast_result =
            parse(fast, &source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
        let mut baseline_ns = 0u128;
        let mut fast_ns = 0u128;
        for run in 0..RUNS {
            if run % 2 == 0 {
                let t = Instant::now();
                std::hint::black_box(
                    parse(
                        &baseline,
                        &source,
                        ParsePlan::FullSyntax,
                        ParseLimits::default(),
                    )
                    .unwrap(),
                );
                baseline_ns += t.elapsed().as_nanos();
                let t = Instant::now();
                std::hint::black_box(
                    parse(fast, &source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap(),
                );
                fast_ns += t.elapsed().as_nanos();
            } else {
                let t = Instant::now();
                std::hint::black_box(
                    parse(fast, &source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap(),
                );
                fast_ns += t.elapsed().as_nanos();
                let t = Instant::now();
                std::hint::black_box(
                    parse(
                        &baseline,
                        &source,
                        ParsePlan::FullSyntax,
                        ParseLimits::default(),
                    )
                    .unwrap(),
                );
                baseline_ns += t.elapsed().as_nanos();
            }
        }
        let before = alloc::snapshot();
        alloc::reset_peak();
        let baseline_single = parse(
            &baseline,
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        let after_baseline = alloc::snapshot();
        let before_fast = alloc::snapshot();
        alloc::reset_peak();
        let fast_single =
            parse(fast, &source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
        let after_fast = alloc::snapshot();
        eprintln!(
            "fallback case={name} bytes={} baseline_ns={} fast_ns={} ratio={:.3} baseline_alloc={} fast_alloc={} baseline_peak_extra={} fast_peak_extra={} baseline_work_tokens={} fast_work_tokens={} baseline_work_steps={} fast_work_steps={} baseline_work_nodes={} fast_work_nodes={} baseline_reparsed_tokens={} fast_reparsed_tokens={} baseline_reparsed_bytes={} fast_reparsed_bytes={} parity_tree={} parity_status={:?} parity_diags={}",
            source.len(),
            baseline_ns / RUNS as u128,
            fast_ns / RUNS as u128,
            fast_ns as f64 / baseline_ns.max(1) as f64,
            after_baseline
                .total_allocated_bytes
                .saturating_sub(before.total_allocated_bytes),
            after_fast
                .total_allocated_bytes
                .saturating_sub(before_fast.total_allocated_bytes),
            after_baseline.peak_bytes.saturating_sub(before.live_bytes),
            after_fast.peak_bytes.saturating_sub(before_fast.live_bytes),
            baseline_result.work.tokens,
            fast_result.work.tokens,
            baseline_result.work.steps,
            fast_result.work.steps,
            baseline_result.work.nodes,
            fast_result.work.nodes,
            baseline_result.work.reparsed_tokens,
            fast_result.work.reparsed_tokens,
            baseline_result.work.bytes_reparsed,
            fast_result.work.bytes_reparsed,
            green_trees_equal(&baseline_result.tree.root, &fast_single.tree.root),
            fast_single.status,
            fast_single.diagnostics == baseline_single.diagnostics,
        );
    }
}

#[test]
#[ignore = "manual unpinned zero-copy input A/B probe"]
fn measure_zero_copy_input_ab() {
    const RUNS: usize = 64;
    let source = BASE_SOURCE.repeat(64);
    let frontend = generated::GeneratedJsFrontend::new();
    let lexed = frontend.tokenize(&source);
    let mut budgets_owned = Vec::new();
    let mut budgets_borrowed = Vec::new();

    let owned_once = || {
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        let mapped = frontend.map_tokens(&source, &lexed.tokens).unwrap();
        let outcome = parse_bound_entry(
            frontend.table(),
            frontend.binding(),
            frontend.spec(),
            &source,
            &mapped,
            &mut budget,
        )
        .unwrap();
        (budget, outcome)
    };
    let borrowed_once = || {
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        let document = frontend
            .parse_document(&source, &lexed.tokens, ParsePlan::FullSyntax, &mut budget)
            .unwrap()
            .unwrap();
        (budget, document)
    };
    // Warm and verify same structural child count/width.
    let (_, owned_outcome) = owned_once();
    let (_, borrowed_doc) = borrowed_once();
    assert_eq!(
        owned_outcome.node.children.len(),
        borrowed_doc.children.len()
    );
    let owned_width: u32 = owned_outcome
        .node
        .children
        .iter()
        .map(|c| match c {
            GreenChild::Token(t) => t.width,
            GreenChild::Node { node, .. } => node.width,
        })
        .sum();
    let borrowed_width: u32 = borrowed_doc
        .children
        .iter()
        .map(|c| match c {
            GreenChild::Token(t) => t.width,
            GreenChild::Node { node, .. } => node.width,
        })
        .sum();
    assert_eq!(owned_width, borrowed_width);

    let mut owned_total = 0u128;
    let mut borrowed_total = 0u128;
    for run in 0..RUNS {
        if run % 2 == 0 {
            let t = Instant::now();
            let _ = std::hint::black_box(owned_once());
            owned_total += t.elapsed().as_nanos();
            let t = Instant::now();
            let _ = std::hint::black_box(borrowed_once());
            borrowed_total += t.elapsed().as_nanos();
        } else {
            let t = Instant::now();
            let _ = std::hint::black_box(borrowed_once());
            borrowed_total += t.elapsed().as_nanos();
            let t = Instant::now();
            let _ = std::hint::black_box(owned_once());
            owned_total += t.elapsed().as_nanos();
        }
    }
    let before_owned = alloc::snapshot();
    alloc::reset_peak();
    budgets_owned.push(owned_once());
    let after_owned = alloc::snapshot();
    let before_borrowed = alloc::snapshot();
    alloc::reset_peak();
    budgets_borrowed.push(borrowed_once());
    let after_borrowed = alloc::snapshot();
    let owned_work = budgets_owned[0].0.counters();
    let borrowed_work = budgets_borrowed[0].0.counters();
    eprintln!(
        "zero_copy_ab source_bytes={} runs={} owned_ns={} borrowed_ns={} ratio={:.3} owned_alloc={} borrowed_alloc={} owned_peak_extra={} borrowed_peak_extra={} owned_work_tokens={} borrowed_work_tokens={} owned_work_steps={} borrowed_work_steps={} owned_work_nodes={} borrowed_work_nodes={}",
        source.len(),
        RUNS,
        owned_total / RUNS as u128,
        borrowed_total / RUNS as u128,
        borrowed_total as f64 / owned_total.max(1) as f64,
        after_owned
            .total_allocated_bytes
            .saturating_sub(before_owned.total_allocated_bytes),
        after_borrowed
            .total_allocated_bytes
            .saturating_sub(before_borrowed.total_allocated_bytes),
        after_owned
            .peak_bytes
            .saturating_sub(before_owned.live_bytes),
        after_borrowed
            .peak_bytes
            .saturating_sub(before_borrowed.live_bytes),
        owned_work.tokens,
        borrowed_work.tokens,
        owned_work.steps,
        borrowed_work.steps,
        owned_work.nodes,
        borrowed_work.nodes,
    );
}

#[test]
fn prefix_reuse_matches_canonical_on_malformed_inputs() {
    let baseline = BaselineFrontend(generated::frontend());
    let fast = generated::frontend();
    let prefix = BASE_SOURCE.repeat(8);
    let half = BASE_SOURCE.repeat(4);
    let cases = [
        ("error_end", format!("{prefix}let x = ;\n")),
        (
            "error_before_last",
            format!("{prefix}let x = ;\nlet y = 2;\n"),
        ),
        ("invalid_brace_end", format!("{prefix}}}\n")),
        (
            "incomplete_fn_end",
            format!("{prefix}function broken(a) {{ return a;\n"),
        ),
        ("missing_let_end", format!("{prefix}let = 2;\n")),
        ("eof_expr", format!("{prefix}let x = 1 + \n")),
        (
            "many_errors",
            format!("{prefix}let = 1;\nlet = 2;\nlet ok = 3;\n"),
        ),
        (
            "leading_trivia_error_end",
            format!("  /* lead */\n{prefix}let x = ;\n"),
        ),
        (
            "leading_trivia_invalid_brace",
            format!("  /* lead */\n{prefix}}}\n"),
        ),
        (
            "middle_error_with_suffix",
            format!("{half}let x = ;\n{half}"),
        ),
        (
            "recovery_then_unrecoverable",
            format!("{half}let x = ;\n{half}}}\n"),
        ),
        ("error_at_start_then_clean", format!("let x = ;\n{prefix}")),
        ("only_error", "let x = ;\n".to_owned()),
    ];
    for (name, source) in cases {
        let fast_result =
            parse(fast, &source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
        let baseline_result = parse(
            &baseline,
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(fast_result.status, baseline_result.status, "{name}");
        assert_eq!(
            fast_result.diagnostics, baseline_result.diagnostics,
            "{name}"
        );
        assert!(
            green_trees_equal(&fast_result.tree.root, &baseline_result.tree.root),
            "{name}"
        );
        fast_result.tree.validate_lossless(&source).unwrap();
        fast_result.tree.validate_schema(fast.spec()).unwrap();
        assert_eq!(
            fast_result.work.tokens, baseline_result.work.tokens,
            "{name}"
        );
        assert_eq!(
            fast_result.work.bytes_reparsed, baseline_result.work.bytes_reparsed,
            "{name}"
        );
        assert_eq!(
            fast_result.work.reparsed_tokens, baseline_result.work.reparsed_tokens,
            "{name}"
        );
        if matches!(
            name,
            "error_end"
                | "error_before_last"
                | "invalid_brace_end"
                | "incomplete_fn_end"
                | "missing_let_end"
                | "eof_expr"
                | "many_errors"
                | "leading_trivia_error_end"
                | "leading_trivia_invalid_brace"
        ) {
            assert!(
                fast_result.work.nodes < baseline_result.work.nodes,
                "{name}: expected near-end clean prefix reuse to reduce node work"
            );
            assert!(
                fast_result.work.steps < baseline_result.work.steps,
                "{name}: expected near-end clean prefix reuse to reduce step work"
            );
        } else {
            // Middle errors reparse a trailing clean suffix through the canonical
            // driver; committed counters include both the speculative suffix
            // that was discarded and the canonical suffix work.
            assert!(fast_result.work.nodes <= baseline_result.work.nodes.saturating_mul(2));
            assert!(fast_result.work.steps <= baseline_result.work.steps.saturating_mul(2));
        }
    }
}

#[test]
fn recovered_document_fast_path_matches_baseline_on_mutations() {
    let baseline = BaselineFrontend(generated::frontend());
    let fast = generated::frontend();
    let bases = [
        "let x = 1;\nfunction f(a) { return a; }\nconst y = f(x);\n",
        "if (x) { x = 1; }\nwhile (x) { x = 2; }\n",
        "let x = ;\nlet y = 2;\n",
    ];
    let mut checked = 0usize;
    for (base_index, base) in bases.into_iter().enumerate() {
        let mut sources = vec![(format!("base{base_index}"), base.to_owned())];
        for (byte, ch) in base.char_indices() {
            if !ch.is_ascii() {
                continue;
            }
            let mut mutated = String::with_capacity(base.len());
            mutated.push_str(&base[..byte]);
            mutated.push_str(&base[byte + ch.len_utf8()..]);
            sources.push((format!("del{base_index}_{byte}"), mutated));
        }
        for (name, source) in sources {
            let lexed = fast.tokenize(&source);
            if !lexed.diagnostics.is_empty() {
                continue;
            }
            let fast_result =
                parse(fast, &source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
            let baseline_result = parse(
                &baseline,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .unwrap();
            assert_eq!(
                fast_result.status, baseline_result.status,
                "{name}: {source:?}"
            );
            assert_eq!(
                fast_result.diagnostics, baseline_result.diagnostics,
                "{name}: {source:?}"
            );
            assert!(
                green_trees_equal(&fast_result.tree.root, &baseline_result.tree.root),
                "{name}: {source:?}"
            );
            fast_result.tree.validate_lossless(&source).unwrap();
            fast_result.tree.validate_schema(fast.spec()).unwrap();
            assert_eq!(
                fast_result.work.tokens, baseline_result.work.tokens,
                "{name}: {source:?}"
            );
            assert_eq!(
                fast_result.work.bytes_reparsed, baseline_result.work.bytes_reparsed,
                "{name}: {source:?}"
            );
            assert_eq!(
                fast_result.work.reparsed_tokens, baseline_result.work.reparsed_tokens,
                "{name}: {source:?}"
            );
            assert_eq!(
                fast_result.work.diagnostics_stored, baseline_result.work.diagnostics_stored,
                "{name}: {source:?}"
            );
            assert!(
                fast_result.work.recovery_attempts
                    <= baseline_result.work.recovery_attempts.saturating_add(2),
                "{name}: {source:?} fast_recovery={} base_recovery={}",
                fast_result.work.recovery_attempts,
                baseline_result.work.recovery_attempts
            );
            assert!(
                fast_result.work.steps <= baseline_result.work.steps.saturating_mul(3),
                "{name}: {source:?} fast_steps={} base_steps={}",
                fast_result.work.steps,
                baseline_result.work.steps
            );
            assert!(
                fast_result.work.nodes <= baseline_result.work.nodes.saturating_mul(3),
                "{name}: {source:?} fast_nodes={} base_nodes={}",
                fast_result.work.nodes,
                baseline_result.work.nodes
            );
            checked += 1;
        }
    }
    assert!(checked > 60, "too few mutation cases: {checked}");
}
