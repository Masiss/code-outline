#![cfg(feature = "grammar-dev")]

//! Manual M4 stateful-execution research probe (ignored by default).
//! Prints deterministic work/state counters and timing/alloc summaries for
//! matched three-language clean, projected, and multi-edit session workloads.

#[allow(dead_code)]
#[path = "../examples/core_perf_probe/alloc.rs"]
mod alloc;
#[allow(dead_code)]
#[path = "../examples/core_perf_probe/system.rs"]
mod system;

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use std::time::Instant;

fn js_big(statements: usize) -> String {
    let mut s = String::from("function big(x) {\n    let total = x;\n");
    for i in 0..statements {
        s.push_str(&format!("    total = total + {i};\n"));
    }
    s.push_str("    return total;\n}\n");
    s
}

fn py_big(statements: usize) -> String {
    let mut s = String::from("def big(x):\n    total = x\n");
    for i in 0..statements {
        s.push_str(&format!("    total = total + {i}\n"));
    }
    s.push_str("    return total\n");
    s
}

fn go_big(statements: usize) -> String {
    let mut s = String::from("package demo\n\nfunc big(x int) int {\n\ttotal := x\n");
    for i in 0..statements {
        s.push_str(&format!("\ttotal = total + {i}\n"));
    }
    s.push_str("\treturn total\n}\n");
    s
}

fn js_many(count: usize) -> String {
    let mut s = String::new();
    for i in 0..count {
        s.push_str(&format!(
            "function f{i}(a, b) {{\n    let total = a + b;\n    if (total > 0) {{ total = total - 1; }}\n    return total;\n}}\n"
        ));
    }
    s
}

fn py_many(count: usize) -> String {
    let mut s = String::new();
    for i in 0..count {
        s.push_str(&format!(
            "def f{i}(a, b):\n    total = a + b\n    if total > 0:\n        total = total - 1\n    return total\n"
        ));
    }
    s
}

fn go_many(count: usize) -> String {
    let mut s = String::from("package demo\n\n");
    for i in 0..count {
        s.push_str(&format!(
            "func f{i}(a int, b int) int {{\n\ttotal := a + b\n\tif total > 0 {{\n\t\ttotal = total - 1\n\t}}\n\treturn total\n}}\n\n"
        ));
    }
    s
}

fn measure<F: FnOnce() -> R, R>(f: F) -> (R, f64, alloc::AllocSnapshot) {
    alloc::reset_peak();
    let before = alloc::snapshot();
    let start = Instant::now();
    let result = f();
    let ns = start.elapsed().as_nanos() as f64;
    let after = alloc::snapshot();
    let delta = alloc::AllocSnapshot {
        live_bytes: after.live_bytes,
        peak_bytes: after.peak_bytes,
        total_allocated_bytes: after.total_allocated_bytes - before.total_allocated_bytes,
        alloc_calls: after.alloc_calls - before.alloc_calls,
        realloc_calls: after.realloc_calls - before.realloc_calls,
        free_calls: after.free_calls - before.free_calls,
    };
    (result, ns, delta)
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(|a, b| a.partial_cmp(b).unwrap());
    values[values.len() / 2]
}

fn probe_big(label: &str, frontend: &'static dyn Frontend, source: String) {
    let fresh_full = parse(
        frontend,
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(
        fresh_full.status.is_success(),
        "{label}: {:?}",
        fresh_full.status
    );
    let fresh_outline = parse(
        frontend,
        &source,
        ParsePlan::Outline,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(
        fresh_outline.status.is_success(),
        "{label}: {:?}",
        fresh_outline.status
    );

    let mut full_ms = Vec::new();
    let mut outline_ms = Vec::new();
    for _ in 0..7 {
        let (_, ns, _) = measure(|| {
            parse(
                frontend,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .unwrap()
        });
        full_ms.push(ns / 1e6);
        let (_, ns, _) = measure(|| {
            parse(
                frontend,
                &source,
                ParsePlan::Outline,
                ParseLimits::default(),
            )
            .unwrap()
        });
        outline_ms.push(ns / 1e6);
    }
    eprintln!(
        "probe.big.{label} source_bytes={} fresh_full_ms={:.3} fresh_outline_ms={:.3} work_tokens={} work_steps={} work_nodes={} outline_steps={}",
        source.len(),
        median(full_ms),
        median(outline_ms),
        fresh_full.work.tokens,
        fresh_full.work.steps,
        fresh_full.work.nodes,
        fresh_outline.work.steps
    );

    // Open session for both plans and perform sequential edits moving forward
    // through one large top-level item.
    let anchors: Vec<String> = (0..8)
        .map(|index| format!("total = total + {};", index * 15))
        .collect();
    let py_anchors: Vec<String> = (0..8)
        .map(|index| format!("total = total + {}", index * 15))
        .collect();
    let go_anchors: Vec<String> = (0..8)
        .map(|index| format!("total = total + {}", index * 15))
        .collect();
    let anchors = match label {
        "js" => anchors,
        "python" => py_anchors,
        _ => go_anchors,
    };
    for plan in [ParsePlan::FullSyntax, ParsePlan::Outline] {
        let mut session =
            IncrementalSession::open(frontend, plan, source.clone(), ParseLimits::default())
                .unwrap();
        let open_stats = session.incremental_state_stats();
        eprintln!(
            "probe.big.{label}.{plan:?}.open checkpoints={} retained_bytes={} items_parsed={} fresh_actions={}",
            open_stats.checkpoint_count,
            open_stats.retained_bytes,
            open_stats.items_parsed,
            open_stats.fresh_actions
        );
        for (index, anchor) in anchors.iter().enumerate() {
            let current = session.source();
            let Some(start) = current.find(anchor) else {
                eprintln!("probe.big.{label}.{plan:?}.edit{index} anchor_missing");
                continue;
            };
            let end = start + anchor.len();
            let replacement = if label == "js" {
                format!("total = total + {};", index * 15 + 1)
            } else {
                format!("total = total + {}", index * 15 + 1)
            };
            let edit = Edit::new(start as u32, end as u32, replacement);
            let (result, ns, delta) = measure(|| session.apply_edit(edit).unwrap());
            let stats = session.incremental_state_stats();
            eprintln!(
                "probe.big.{label}.{plan:?}.edit{index} ms={:.3} status={:?} alloc_bytes={} alloc_calls={} reused_nodes={} reparsed_tokens={} cp_count={} resumes={} invalidations={} raw_reused={} prefix_reused={} fresh_actions={} resumed_actions={} retained_bytes={} peak_retained_bytes={}",
                ns / 1e6,
                result.status,
                delta.total_allocated_bytes,
                delta.alloc_calls,
                result.work.reused_nodes,
                result.work.reparsed_tokens,
                stats.checkpoint_count,
                stats.checkpoint_resumes,
                stats.checkpoint_invalidations,
                stats.raw_tokens_reused,
                stats.prefix_tokens_reused,
                stats.fresh_actions,
                stats.resumed_actions,
                stats.retained_bytes,
                stats.peak_retained_bytes
            );
        }
    }
}

fn probe_many(label: &str, frontend: &'static dyn Frontend, source: String) {
    for plan in [ParsePlan::FullSyntax, ParsePlan::Outline] {
        let fresh = parse(frontend, &source, plan, ParseLimits::default()).unwrap();
        assert!(fresh.status.is_success(), "{label}: {:?}", fresh.status);
        let mut session =
            IncrementalSession::open(frontend, plan, source.clone(), ParseLimits::default())
                .unwrap();
        let open_stats = session.incremental_state_stats();
        // Edit one middle function and one trailing function with same-length
        // replacements so offsets survive across edits.
        let middle = format!("f{}(", 10);
        let trailing = format!("f{}(", 21);
        let mut line = format!(
            "probe.many.{label}.{plan:?} source_bytes={} fresh_steps={} open_cp={} open_items={}",
            source.len(),
            fresh.work.steps,
            open_stats.checkpoint_count,
            open_stats.items_parsed
        );
        for (tag, anchor) in [("mid", middle), ("tail", trailing)] {
            let current = session.source();
            let Some(start) = current.find(&anchor) else {
                continue;
            };
            let edit = Edit::new(start as u32, start as u32, "x");
            let (result, ns, _) = measure(|| session.apply_edit(edit).unwrap());
            let stats = session.incremental_state_stats();
            line.push_str(&format!(
                " {tag}_ms={:.3} {tag}_status={:?} {tag}_reused_nodes={} {tag}_reparsed_tokens={} {tag}_cp={} {tag}_resumes={} {tag}_fresh_actions={}",
                ns / 1e6,
                result.status,
                result.work.reused_nodes,
                result.work.reparsed_tokens,
                stats.checkpoint_count,
                stats.checkpoint_resumes,
                stats.fresh_actions
            ));
        }
        eprintln!("{line}");
    }
}

#[test]
#[ignore = "manual M4 generated artifact initialization probe"]
fn probe_generated_artifact_initialization() {
    let language =
        std::env::var("M4_PROBE_LANG").unwrap_or_else(|_| "javascript-generated".to_owned());
    let frontend = find(&language).unwrap();
    let (spec, ns, delta) = measure(|| frontend.spec());
    eprintln!(
        "probe.artifact_init language={} id={} symbols={} ms={:.3} alloc_bytes={} alloc_calls={} live_after={} peak={}",
        language,
        spec.id,
        spec.node_kinds.len() + spec.token_kinds.len(),
        ns / 1e6,
        delta.total_allocated_bytes,
        delta.alloc_calls,
        delta.live_bytes,
        delta.peak_bytes
    );
}

#[test]
#[ignore = "manual M4 stateful/projection/incremental research probe"]
fn probe_stateful_execution_convergence() {
    system::print_process_state("m4_probe.before");
    let js = find("javascript-generated").unwrap();
    let py = find("python-generated").unwrap();
    let go = find("go-generated").unwrap();
    probe_big("js", js, js_big(160));
    probe_big("python", py, py_big(160));
    probe_big("go", go, go_big(160));
    probe_many("js", js, js_many(24));
    probe_many("python", py, py_many(24));
    probe_many("go", go, go_many(24));
    system::print_process_state("m4_probe.after");
}
