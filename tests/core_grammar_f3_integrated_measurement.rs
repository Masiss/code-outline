#![cfg(feature = "grammar-dev")]

#[allow(dead_code)]
#[path = "../examples/core_perf_probe/alloc.rs"]
mod alloc;
#[allow(dead_code)]
#[path = "../examples/core_perf_probe/system.rs"]
mod measurement_system;

use code_outline::engine::budget::{ParseBudget, ParseLimits};
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::frontends::javascript::{self as js, generated};
use code_outline::engine::grammar::research::runtime::compact_fused::{
    FusedTables, parse_lr_fused,
};
use code_outline::engine::grammar::research::runtime::{LrLimits, RuntimeToken, parse_lr};
use code_outline::engine::grammar::semantics::CoreTreeConstructionProfile;
use code_outline::engine::grammar::semantics::coretree_parser::parse_bound_entry_profiled;
use code_outline::engine::tree::{CoreTree, GreenChild, GreenNode};
use std::sync::Arc;
use std::time::Instant;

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
                ) if left_field == right_field => {
                    pending.push((left_node, right_node));
                }
                _ => return false,
            }
        }
    }
    true
}

#[test]
#[ignore = "manual one-shot F3 recognition/semantic/full-tree attribution measurement"]
fn measure_integrated_fused_f3_workloads() {
    const RUNS: usize = 64;
    const BASE_SOURCE: &str = "let answer /* value */ = 40 + 2;\nfunction inc(x) { return x + 1; }\nconst result = inc(answer);\n";
    let mut multipliers = std::env::var("PHASE12_F3_ONLY_UNITS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .map_or_else(|| vec![1, 4, 16, 64], |units| vec![units]);
    if std::env::var_os("PHASE12_F3_INCLUDE_EMPTY").is_some() && !multipliers.contains(&0) {
        multipliers.insert(0, 0);
    }
    if std::env::var_os("PHASE12_F3_INCLUDE_24K").is_some() && !multipliers.contains(&256) {
        multipliers.push(256);
    }
    for multiplier in multipliers {
        let source = BASE_SOURCE.repeat(multiplier);
        let source = source.as_str();
        let generated_impl = generated::GeneratedJsFrontend::new();
        let tokenize_started = Instant::now();
        for _ in 0..RUNS {
            std::hint::black_box(generated_impl.tokenize(source));
        }
        let tokenize_ns = tokenize_started.elapsed().as_nanos() / RUNS as u128;
        let lexed = generated_impl.tokenize(source);
        let map_started = Instant::now();
        for _ in 0..RUNS {
            std::hint::black_box(
                generated_impl
                    .map_tokens(source, &lexed.tokens)
                    .expect("generated token mapping"),
            );
        }
        let map_ns = map_started.elapsed().as_nanos() / RUNS as u128;
        let input = generated_impl
            .map_tokens(source, &lexed.tokens)
            .expect("generated token mapping");
        eprintln!(
            "f3_frontend_stages source_bytes={} runs={} lexed_tokens={} tokenize_ns_per_parse={} map_tokens_ns_per_parse={} tokenize_ns_per_lexed_token={} map_ns_per_mapped_token={}",
            source.len(),
            RUNS,
            lexed.tokens.len(),
            tokenize_ns,
            map_ns,
            tokenize_ns / lexed.tokens.len().max(1) as u128,
            map_ns / input.len().max(1) as u128,
        );
        let runtime_tokens = input
            .iter()
            .filter_map(|item| {
                item.terminal.map(|terminal| RuntimeToken {
                    terminal,
                    span: item.token.span,
                })
            })
            .collect::<Vec<_>>();
        let fused_tables = FusedTables::build(generated_impl.table());
        assert!(fused_tables.supported());
        let limits = LrLimits::default();

        // Workload 1: fixed, already-mapped token stream; recognition only.
        let reference = parse_lr(
            generated_impl.table(),
            &runtime_tokens,
            source.len() as u32,
            limits,
        );
        let fused = parse_lr_fused(
            generated_impl.table(),
            &fused_tables,
            &runtime_tokens,
            source.len() as u32,
            limits,
        );
        assert_eq!(reference, fused, "recognition result parity");
        for _ in 0..8 {
            std::hint::black_box(parse_lr(
                generated_impl.table(),
                &runtime_tokens,
                source.len() as u32,
                limits,
            ));
            std::hint::black_box(parse_lr_fused(
                generated_impl.table(),
                &fused_tables,
                &runtime_tokens,
                source.len() as u32,
                limits,
            ));
        }
        measurement_system::print_process_state("recognition.before");
        let before = alloc::snapshot();
        alloc::reset_peak();
        let started = Instant::now();
        let mut last_reference = None;
        for _ in 0..RUNS {
            last_reference = Some(parse_lr(
                generated_impl.table(),
                &runtime_tokens,
                source.len() as u32,
                limits,
            ));
        }
        let reference_ns = started.elapsed().as_nanos() / RUNS as u128;
        let after_reference = alloc::snapshot();
        let fused_before = alloc::snapshot();
        alloc::reset_peak();
        let started = Instant::now();
        let mut last_fused = None;
        for _ in 0..RUNS {
            last_fused = Some(parse_lr_fused(
                generated_impl.table(),
                &fused_tables,
                &runtime_tokens,
                source.len() as u32,
                limits,
            ));
        }
        let fused_ns = started.elapsed().as_nanos() / RUNS as u128;
        let after_fused = alloc::snapshot();
        assert_eq!(last_reference.unwrap(), last_fused.unwrap());
        eprintln!(
            "f3_recognition source_bytes={} tokens={} runs={} reference_ns_per_parse={} fused_ns_per_parse={} reference_steps={} fused_steps={} reference_allocated_bytes_per_parse={} fused_allocated_bytes_per_parse={} reference_peak_extra_bytes={} fused_peak_extra_bytes={}",
            source.len(),
            runtime_tokens.len(),
            RUNS,
            reference_ns,
            fused_ns,
            reference.steps,
            fused.steps,
            after_reference
                .total_allocated_bytes
                .saturating_sub(before.total_allocated_bytes)
                / RUNS as u64,
            after_fused
                .total_allocated_bytes
                .saturating_sub(fused_before.total_allocated_bytes)
                / RUNS as u64,
            after_reference.peak_bytes.saturating_sub(before.live_bytes),
            after_fused
                .peak_bytes
                .saturating_sub(fused_before.live_bytes),
        );
        measurement_system::print_process_state("recognition.after");
        let _ = before;

        if source.len() <= 24_320 {
            // Workload 2: same source/tokens/schema/limits, CoreTree construction only.
            let mut reference_budget = ParseBudget::new(ParseLimits::default(), source.len());
            let mut reference_profile = CoreTreeConstructionProfile::default();
            let reference = parse_bound_entry_profiled(
                generated_impl.table(),
                generated_impl.binding(),
                generated_impl.spec(),
                source,
                &input,
                &mut reference_budget,
                &mut reference_profile,
            )
            .expect("reference semantic parse");
            let mut fused_budget = ParseBudget::new(ParseLimits::default(), source.len());
            let mut fused_profile = CoreTreeConstructionProfile::default();
            let fused = generated_impl
                .parse_tokens_profiled(source, &input, &mut fused_budget, &mut fused_profile)
                .expect("fused semantic parse");
            assert_eq!(fused.status, reference.status);
            assert_eq!(fused.diagnostics, reference.diagnostics);
            assert!(green_trees_equal(&fused.node, &reference.node));
            assert_eq!(
                fused_profile.used_productions,
                reference_profile.used_productions
            );
            assert_eq!(fused_budget.counters(), reference_budget.counters());
            for _ in 0..8 {
                let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
                let mut profile = CoreTreeConstructionProfile::default();
                std::hint::black_box(
                    parse_bound_entry_profiled(
                        generated_impl.table(),
                        generated_impl.binding(),
                        generated_impl.spec(),
                        source,
                        &input,
                        &mut budget,
                        &mut profile,
                    )
                    .expect("warm reference semantic parse"),
                );
                let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
                let mut profile = CoreTreeConstructionProfile::default();
                std::hint::black_box(
                    generated_impl
                        .parse_tokens_profiled(source, &input, &mut budget, &mut profile)
                        .expect("warm fused semantic parse"),
                );
            }
            measurement_system::print_process_state("semantic.before");
            let before = alloc::snapshot();
            alloc::reset_peak();
            let started = Instant::now();
            for _ in 0..RUNS {
                let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
                let mut profile = CoreTreeConstructionProfile::default();
                std::hint::black_box(
                    parse_bound_entry_profiled(
                        generated_impl.table(),
                        generated_impl.binding(),
                        generated_impl.spec(),
                        source,
                        &input,
                        &mut budget,
                        &mut profile,
                    )
                    .expect("reference semantic parse"),
                );
            }
            let reference_ns = started.elapsed().as_nanos() / RUNS as u128;
            let after_reference = alloc::snapshot();
            let fused_before = alloc::snapshot();
            alloc::reset_peak();
            let started = Instant::now();
            let mut last_profile = CoreTreeConstructionProfile::default();
            let mut last_fused = None;
            for _ in 0..RUNS {
                let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
                let mut profile = CoreTreeConstructionProfile::default();
                last_fused = Some(generated_impl.parse_tokens_profiled(
                    source,
                    &input,
                    &mut budget,
                    &mut profile,
                ));
                last_profile = profile;
            }
            let fused_ns = started.elapsed().as_nanos() / RUNS as u128;
            let after_fused = alloc::snapshot();
            let last_fused = last_fused.unwrap().expect("fused semantic result");
            assert_eq!(last_fused.status, reference.status);
            assert_eq!(last_fused.diagnostics, reference.diagnostics);
            assert!(green_trees_equal(&last_fused.node, &reference.node));
            assert_eq!(
                last_profile.used_productions,
                fused_profile.used_productions
            );
            let retained = CoreTree::new(Arc::clone(&last_fused.node)).retained_bytes();
            let reference_shape_budget = {
                let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
                let mut profile = CoreTreeConstructionProfile::default();
                let outcome = parse_bound_entry_profiled(
                    generated_impl.table(),
                    generated_impl.binding(),
                    generated_impl.spec(),
                    source,
                    &input,
                    &mut budget,
                    &mut profile,
                )
                .expect("reference shape observation");
                (
                    budget.counters().max_depth,
                    CoreTree::new(outcome.node).stats().max_depth,
                )
            };
            let fused_shape_budget = {
                let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
                let mut profile = CoreTreeConstructionProfile::default();
                let outcome = generated_impl
                    .parse_tokens_profiled(source, &input, &mut budget, &mut profile)
                    .expect("fused shape observation");
                (
                    budget.counters().max_depth,
                    CoreTree::new(outcome.node).stats().max_depth,
                )
            };
            eprintln!(
                "f3_semantic source_bytes={} mapped_tokens={} runs={} reference_ns_per_parse={} fused_ns_per_parse={} reference_parser_depth={} fused_parser_depth={} reference_tree_height={} fused_tree_height={} logical_actions={} reductions={} physical_dispatches={} fused_batches={} fused_actions={} used_productions={} materialized_nodes={} inline_child_nodes={} boxed_child_nodes={} child_entries={} routed_field_entries={} reference_ns_per_reduction={} fused_ns_per_reduction={} reference_ns_per_node={} fused_ns_per_node={} retained_tree_bytes={} reference_allocated_bytes_per_parse={} fused_allocated_bytes_per_parse={} reference_peak_extra_bytes={} fused_peak_extra_bytes={}",
                source.len(),
                input.len(),
                RUNS,
                reference_ns,
                fused_ns,
                reference_shape_budget.0,
                fused_shape_budget.0,
                reference_shape_budget.1,
                fused_shape_budget.1,
                last_profile.logical_actions,
                last_profile.reductions,
                last_profile.physical_dispatches,
                last_profile.fused_batches,
                last_profile.fused_actions,
                last_profile.used_productions.len(),
                last_profile.materialized_nodes,
                last_profile.inline_child_nodes,
                last_profile.boxed_child_nodes,
                last_profile.child_entries,
                last_profile.routed_field_entries,
                reference_ns / reference_profile.reductions.max(1) as u128,
                fused_ns / last_profile.reductions.max(1) as u128,
                reference_ns / reference_profile.materialized_nodes.max(1) as u128,
                fused_ns / last_profile.materialized_nodes.max(1) as u128,
                retained,
                after_reference
                    .total_allocated_bytes
                    .saturating_sub(before.total_allocated_bytes)
                    / RUNS as u64,
                after_fused
                    .total_allocated_bytes
                    .saturating_sub(after_reference.total_allocated_bytes)
                    / RUNS as u64,
                after_reference.peak_bytes.saturating_sub(before.live_bytes),
                after_fused
                    .peak_bytes
                    .saturating_sub(fused_before.live_bytes),
            );
        } else {
            // Inputs beyond this predeclared matrix remain a separate workload;
            // all qualified sizes through 24.32 KB use matched one-entry semantic
            // parsing and continue to the full-pipeline run.
            let mut reference_budget = ParseBudget::new(ParseLimits::default(), source.len());
            let mut reference_profile = CoreTreeConstructionProfile::default();
            let started = Instant::now();
            let reference = parse_bound_entry_profiled(
                generated_impl.table(),
                generated_impl.binding(),
                generated_impl.spec(),
                source,
                &input,
                &mut reference_budget,
                &mut reference_profile,
            );
            let reference_ns = started.elapsed().as_nanos();
            let mut fused_budget = ParseBudget::new(ParseLimits::default(), source.len());
            let mut fused_profile = CoreTreeConstructionProfile::default();
            let started = Instant::now();
            let fused = generated_impl.parse_tokens_profiled(
                source,
                &input,
                &mut fused_budget,
                &mut fused_profile,
            );
            let fused_ns = started.elapsed().as_nanos();
            assert_eq!(reference.unwrap_err(), "resource_limit");
            assert_eq!(fused.unwrap_err(), "resource_limit");
            assert_eq!(reference_budget.halt_reason(), Some("max_depth"));
            assert_eq!(fused_budget.halt_reason(), Some("max_depth"));
            assert_eq!(reference_budget.counters(), fused_budget.counters());
            eprintln!(
                "f3_semantic_boundary source_bytes={} mapped_tokens={} reference_result=resource_limit reference_reason={:?} reference_ns={} steps={} reductions={} nodes={} semantic_depth={} reference_branch_forks={} fused_result=resource_limit fused_reason={:?} fused_ns={} fused_steps={} fused_reductions={} fused_nodes={} fused_semantic_depth={}",
                source.len(),
                input.len(),
                reference_budget.halt_reason(),
                reference_ns,
                reference_budget.counters().steps,
                reference_profile.reductions,
                reference_budget.counters().nodes,
                reference_budget.counters().max_depth,
                reference_profile.branch_forks,
                fused_budget.halt_reason(),
                fused_ns,
                fused_budget.counters().steps,
                fused_profile.reductions,
                fused_budget.counters().nodes,
                fused_budget.counters().max_depth,
            );
        }
        measurement_system::print_process_state("semantic.after");

        // Workload 3: full, source-associated lossless frontend result including
        // lexing, mapping, tree stitching, schema validation costs, and status.
        let generated_frontend = generated::frontend();
        let procedural_frontend = js::frontend();
        let generated = parse(
            generated_frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("generated full parse");
        let procedural = parse(
            procedural_frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("procedural full parse");
        assert_eq!(generated.status, procedural.status);
        assert_eq!(generated.diagnostics, procedural.diagnostics);
        generated.tree.validate_lossless(source).unwrap();
        generated
            .tree
            .validate_schema(generated_frontend.spec())
            .unwrap();
        procedural.tree.validate_lossless(source).unwrap();
        procedural
            .tree
            .validate_schema(procedural_frontend.spec())
            .unwrap();
        for _ in 0..8 {
            std::hint::black_box(
                parse(
                    generated_frontend,
                    source,
                    ParsePlan::FullSyntax,
                    ParseLimits::default(),
                )
                .expect("warm generated full parse"),
            );
            std::hint::black_box(
                parse(
                    procedural_frontend,
                    source,
                    ParsePlan::FullSyntax,
                    ParseLimits::default(),
                )
                .expect("warm procedural full parse"),
            );
        }
        measurement_system::print_process_state("full_tree.before");
        let before = alloc::snapshot();
        alloc::reset_peak();
        let started = Instant::now();
        let mut last_generated = None;
        for _ in 0..RUNS {
            last_generated = Some(parse(
                generated_frontend,
                source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            ));
        }
        let generated_ns = started.elapsed().as_nanos() / RUNS as u128;
        let after_generated = alloc::snapshot();
        let procedural_before = alloc::snapshot();
        alloc::reset_peak();
        let started = Instant::now();
        let mut last_procedural = None;
        for _ in 0..RUNS {
            last_procedural = Some(parse(
                procedural_frontend,
                source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            ));
        }
        let procedural_ns = started.elapsed().as_nanos() / RUNS as u128;
        let after_procedural = alloc::snapshot();
        let last_generated = last_generated.unwrap().expect("generated result");
        let last_procedural = last_procedural.unwrap().expect("procedural result");
        assert_eq!(last_generated.status, last_procedural.status);
        assert_eq!(last_generated.diagnostics, last_procedural.diagnostics);
        last_generated.tree.validate_lossless(source).unwrap();
        last_procedural.tree.validate_lossless(source).unwrap();
        let generated_top_items = last_generated
            .tree
            .root
            .children
            .iter()
            .filter_map(|child| match child {
                GreenChild::Node { node, .. } if node.is_top_item() => {
                    Some((node.kind, node.width))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let procedural_top_items = last_procedural
            .tree
            .root
            .children
            .iter()
            .filter_map(|child| match child {
                GreenChild::Node { node, .. } if node.is_top_item() => {
                    Some((node.kind, node.width))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(generated_top_items, procedural_top_items);
        eprintln!(
            "f3_full_tree source_bytes={} runs={} generated_ns_per_parse={} procedural_ns_per_parse={} generated_retained_tree_bytes={} procedural_retained_tree_bytes={} generated_allocated_bytes_per_parse={} procedural_allocated_bytes_per_parse={} generated_peak_extra_bytes={} procedural_peak_extra_bytes={} top_items={}",
            source.len(),
            RUNS,
            generated_ns,
            procedural_ns,
            last_generated.tree.retained_bytes(),
            last_procedural.tree.retained_bytes(),
            after_generated
                .total_allocated_bytes
                .saturating_sub(before.total_allocated_bytes)
                / RUNS as u64,
            after_procedural
                .total_allocated_bytes
                .saturating_sub(after_generated.total_allocated_bytes)
                / RUNS as u64,
            after_generated.peak_bytes.saturating_sub(before.live_bytes),
            after_procedural
                .peak_bytes
                .saturating_sub(procedural_before.live_bytes),
            generated_top_items.len(),
        );
        measurement_system::print_process_state("full_tree.after");
    }
}
