#![cfg(feature = "grammar-dev")]

#[allow(dead_code)]
#[path = "../examples/core_perf_probe/alloc.rs"]
mod alloc;
#[allow(dead_code)]
#[path = "../examples/core_perf_probe/system.rs"]
mod measurement_system;

use code_outline::engine::budget::{ParseBudget, ParseLimits};
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::frontends::javascript::generated;
use code_outline::engine::grammar::research::runtime::compact_fused::{
    FusedTables, parse_lr_fused,
};
use code_outline::engine::grammar::research::runtime::{LrLimits, RuntimeToken, parse_lr};
use code_outline::engine::grammar::semantics::CoreTreeConstructionProfile;
use code_outline::engine::grammar::semantics::coretree_parser::{
    parse_bound_entry, parse_bound_entry_profiled,
};
use std::time::Instant;

#[test]
#[ignore = "manual CoreTree 24 KB boundary diagnosis; use PHASE12_DIAG_MAX_STEPS to bound runs"]
fn diagnose_f3_24kb_reference_vs_production_paths() {
    const UNIT: &str = "let answer /* value */ = 40 + 2;\nfunction inc(x) { return x + 1; }\nconst result = inc(answer);\n";
    let units = std::env::var("PHASE12_DIAG_UNITS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(256);
    let source = UNIT.repeat(units);
    let source = source.as_str();
    eprintln!(
        "[DEBUG-F324K] source_bytes={} source_fnv1a64={:016x} units={units}",
        source.len(),
        measurement_system::fnv1a64(source.as_bytes()),
    );
    let generated_impl = generated::GeneratedJsFrontend::new();
    let _ = generated_impl.spec();

    if std::env::var_os("PHASE12_DIAG_SKIP_PRODUCTION").is_none() {
        let production_before = alloc::snapshot();
        alloc::reset_peak();
        let started = Instant::now();
        let production = parse(
            generated::frontend(),
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("production generated full parse");
        let production_elapsed_ns = started.elapsed().as_nanos();
        let production_after = alloc::snapshot();
        eprintln!(
            "[DEBUG-F324K] production_path=registered_generated_full_syntax elapsed_ns={} status={:?} steps={} tokens={} nodes={} tree_nodes={} diagnostics={} allocated_bytes={} peak_extra_bytes={} live_growth_bytes={}",
            production_elapsed_ns,
            production.status,
            production.work.steps,
            production.work.tokens,
            production.work.nodes,
            production.tree.stats().nodes,
            production.diagnostics.len(),
            production_after
                .total_allocated_bytes
                .saturating_sub(production_before.total_allocated_bytes),
            production_after
                .peak_bytes
                .saturating_sub(production_before.live_bytes),
            production_after
                .live_bytes
                .saturating_sub(production_before.live_bytes),
        );
        assert_eq!(
            production.status,
            code_outline::engine::diagnostics::ParseStatus::Complete
        );
    }

    let lexed = generated_impl.tokenize(source);
    let input = generated_impl
        .map_tokens(source, &lexed.tokens)
        .expect("map same production token stream");
    if std::env::var_os("PHASE12_DIAG_RECOGNITION_PRELUDE").is_some() {
        const RUNS: usize = 64;
        let allocation_prelude_started = Instant::now();
        for _ in 0..RUNS {
            std::hint::black_box(generated_impl.tokenize(source));
        }
        for _ in 0..RUNS {
            std::hint::black_box(
                generated_impl
                    .map_tokens(source, &lexed.tokens)
                    .expect("recognition prelude token mapping"),
            );
        }
        eprintln!(
            "[DEBUG-F324K] token_mapping_prelude=complete elapsed_ns={}",
            allocation_prelude_started.elapsed().as_nanos(),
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
        let tables = FusedTables::build(generated_impl.table());
        assert!(tables.supported());
        let limits = LrLimits::default();
        let started = Instant::now();
        let reference = parse_lr(
            generated_impl.table(),
            &runtime_tokens,
            source.len() as u32,
            limits,
        );
        let fused = parse_lr_fused(
            generated_impl.table(),
            &tables,
            &runtime_tokens,
            source.len() as u32,
            limits,
        );
        assert_eq!(reference, fused);
        for _ in 0..8 {
            std::hint::black_box(parse_lr(
                generated_impl.table(),
                &runtime_tokens,
                source.len() as u32,
                limits,
            ));
            std::hint::black_box(parse_lr_fused(
                generated_impl.table(),
                &tables,
                &runtime_tokens,
                source.len() as u32,
                limits,
            ));
        }
        let mut last_reference = None;
        for _ in 0..RUNS {
            last_reference = Some(parse_lr(
                generated_impl.table(),
                &runtime_tokens,
                source.len() as u32,
                limits,
            ));
        }
        let mut last_fused = None;
        for _ in 0..RUNS {
            last_fused = Some(parse_lr_fused(
                generated_impl.table(),
                &tables,
                &runtime_tokens,
                source.len() as u32,
                limits,
            ));
        }
        assert_eq!(last_reference.unwrap(), last_fused.unwrap());
        eprintln!(
            "[DEBUG-F324K] recognition_prelude=complete elapsed_ns={} tokens={} steps={}",
            started.elapsed().as_nanos(),
            runtime_tokens.len(),
            reference.steps,
        );
    }
    let max_steps = std::env::var("PHASE12_DIAG_MAX_STEPS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(100_000);
    let limits = ParseLimits {
        max_steps,
        ..ParseLimits::default()
    };
    for profiled in [false, true] {
        let mut budget = ParseBudget::new(limits, source.len());
        let mut profile = CoreTreeConstructionProfile::default();
        let before = alloc::snapshot();
        alloc::reset_peak();
        let started = Instant::now();
        let result = if profiled {
            parse_bound_entry_profiled(
                generated_impl.table(),
                generated_impl.binding(),
                generated_impl.spec(),
                source,
                &input,
                &mut budget,
                &mut profile,
            )
        } else {
            parse_bound_entry(
                generated_impl.table(),
                generated_impl.binding(),
                generated_impl.spec(),
                source,
                &input,
                &mut budget,
            )
        };
        let elapsed_ns = started.elapsed().as_nanos();
        let after = alloc::snapshot();
        let counters = budget.counters();
        eprintln!(
            "[DEBUG-F324K] path={} max_steps={} result={} halt_reason={:?} status={:?} elapsed_ns={} steps={} speculative_steps={} tokens={} nodes={} max_depth={} profile_logical_actions={} reductions={} physical_dispatches={} branch_forks={} state_slots_cloned={} value_slots_cloned={} materialized_nodes={} state_stack_peak={} value_stack_peak={} allocated_bytes={} peak_extra_bytes={} live_growth_bytes={}",
            if profiled {
                "reference_coretree_profiled"
            } else {
                "reference_coretree_unprofiled"
            },
            max_steps,
            result
                .as_ref()
                .map_or_else(|error| error.to_string(), |_| "ok".to_owned()),
            budget.halt_reason(),
            budget.status(),
            elapsed_ns,
            counters.steps,
            counters.speculative_steps,
            counters.tokens,
            counters.nodes,
            counters.max_depth,
            profile.logical_actions,
            profile.reductions,
            profile.physical_dispatches,
            profile.branch_forks,
            profile.branch_state_slots_cloned,
            profile.branch_value_slots_cloned,
            profile.materialized_nodes,
            profile.state_stack_entries_peak,
            profile.value_stack_entries_peak,
            after
                .total_allocated_bytes
                .saturating_sub(before.total_allocated_bytes),
            after.peak_bytes.saturating_sub(before.live_bytes),
            after.live_bytes.saturating_sub(before.live_bytes),
        );
        assert!(elapsed_ns < 30_000_000_000, "diagnostic cap exceeded 30 s");
        match result {
            Ok(outcome) => {
                eprintln!(
                    "[DEBUG-F324K] reference_result=ok profiled={profiled} status={:?} nodes={} parser_stack_depth={} tree_height={}",
                    outcome.status,
                    budget.counters().nodes,
                    budget.counters().max_depth,
                    code_outline::engine::tree::CoreTree::new(outcome.node.clone())
                        .stats()
                        .max_depth,
                );
                assert_eq!(
                    budget.status(),
                    code_outline::engine::diagnostics::ParseStatus::Complete
                );
            }
            Err(reason) => {
                assert_eq!(reason, "resource_limit");
                assert_ne!(
                    budget.halt_reason(),
                    Some("max_depth"),
                    "materialized tree height must not consume parser execution depth"
                );
            }
        }
    }
}
