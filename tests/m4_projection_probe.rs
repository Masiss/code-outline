#![cfg(feature = "grammar-dev")]

//! Manual M4 attribution probe for per-edit projection and session allocations.

#[allow(dead_code)]
#[path = "../examples/core_perf_probe/alloc.rs"]
mod alloc;

use code_outline::engine::budget::{ParseBudget, ParseLimits};
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use std::time::Instant;

fn source_for(lang: &str) -> String {
    let is_js = matches!(lang, "js" | "javascript");
    let is_py = matches!(lang, "py" | "python");
    let mut s = if is_js {
        String::from("function big(x) {\n    let total = x;\n")
    } else if is_py {
        String::from("def big(x):\n    total = x\n")
    } else {
        String::from("package demo\n\nfunc big(x int) int {\n\ttotal := x\n")
    };
    let indent = if is_js || is_py { "    " } else { "\t" };
    let semi = if is_js { ";" } else { "" };
    for i in 0..80 {
        s.push_str(&format!("{indent}total = total + {i}{semi}\n"));
    }
    if is_js {
        s.push_str("    return total;\n}\n");
    } else if is_py {
        s.push_str("    return total\n");
    } else {
        s.push_str("\treturn total\n}\n");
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

fn fmt_delta(prefix: &str, ns: f64, d: &alloc::AllocSnapshot) -> String {
    format!(
        "{prefix} ms={:.3} alloc_bytes={} alloc_calls={} realloc_calls={} peak={} live_end={}",
        ns / 1e6,
        d.total_allocated_bytes,
        d.alloc_calls,
        d.realloc_calls,
        d.peak_bytes,
        d.live_bytes
    )
}

#[test]
#[ignore = "manual M4 attribution probe"]
fn probe_projection_and_session_allocations() {
    for (label, id) in [
        ("js", "javascript-generated"),
        ("python", "python-generated"),
        ("go", "go-generated"),
    ] {
        let source = source_for(label);
        let frontend = find(id).unwrap();
        let edit_anchor = "total = total + 40";
        let start_byte = source.find(edit_anchor).unwrap();
        let replace = if label == "js" {
            "total = total + 7;"
        } else {
            "total = total + 7"
        };
        let edit = Edit::new(
            start_byte as u32,
            (start_byte + edit_anchor.len()) as u32,
            replace,
        );
        let new_source = edit.apply(&source).unwrap();

        let (full, ns, d) = measure(|| {
            parse(
                frontend,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .unwrap()
        });
        eprintln!(
            "{} full_steps={} full_tokens={} full_nodes={}",
            fmt_delta(&format!("probe.attr.{label}.fresh_full"), ns, &d),
            full.work.steps,
            full.work.tokens,
            full.work.nodes
        );
        drop(full);
        let (outline, ns, d) = measure(|| {
            parse(
                frontend,
                &source,
                ParsePlan::Outline,
                ParseLimits::default(),
            )
            .unwrap()
        });
        eprintln!(
            "{} outline_steps={}",
            fmt_delta(&format!("probe.attr.{label}.fresh_outline"), ns, &d),
            outline.work.steps
        );
        drop(outline);

        let (tokens, ns, d) = measure(|| frontend.tokenize(&source));
        eprintln!(
            "{} tokens={}",
            fmt_delta(&format!("probe.attr.{label}.tokenize"), ns, &d),
            tokens.tokens.len()
        );
        let item_start = if label == "go" {
            let func_offset = source.find("func big").unwrap() as u32;
            tokens
                .tokens
                .iter()
                .position(|token| token.span.start >= func_offset)
                .unwrap_or(0)
        } else {
            0
        };
        let (doc, ns, d) = measure(|| frontend.tokenize_document(&source));
        eprintln!(
            "{}",
            fmt_delta(&format!("probe.attr.{label}.tokenize_document"), ns, &d)
        );
        let (inc_lex, ns, d) = measure(|| {
            frontend
                .lex_incremental(&source, &doc, &edit, &new_source)
                .unwrap()
        });
        eprintln!(
            "{} tokens={}",
            fmt_delta(&format!("probe.attr.{label}.lex_incremental"), ns, &d),
            inc_lex.document.lexed.tokens.len()
        );
        let new_tokens = inc_lex.document.lexed.tokens.clone();
        drop(inc_lex);
        drop(doc);

        let (item_full, ns, d) = measure(|| {
            let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
            frontend
                .parse_top_item(
                    &source,
                    &tokens.tokens,
                    item_start,
                    ParsePlan::FullSyntax,
                    &mut budget,
                )
                .unwrap()
        });
        eprintln!(
            "{} width={}",
            fmt_delta(&format!("probe.attr.{label}.item_full"), ns, &d),
            item_full.node.width
        );
        drop(item_full);

        let (item_outline, ns, d) = measure(|| {
            let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
            frontend
                .parse_top_item(
                    &source,
                    &tokens.tokens,
                    item_start,
                    ParsePlan::Outline,
                    &mut budget,
                )
                .unwrap()
        });
        eprintln!(
            "{} width={}",
            fmt_delta(&format!("probe.attr.{label}.item_outline"), ns, &d),
            item_outline.node.width
        );
        drop(item_outline);

        let (item_outline_edit, ns, d) = measure(|| {
            let mut budget = ParseBudget::new(ParseLimits::default(), new_source.len());
            frontend
                .parse_top_item(
                    &new_source,
                    &new_tokens,
                    item_start,
                    ParsePlan::Outline,
                    &mut budget,
                )
                .unwrap()
        });
        eprintln!(
            "{} width={}",
            fmt_delta(&format!("probe.attr.{label}.item_outline_edit"), ns, &d),
            item_outline_edit.node.width
        );
        drop(item_outline_edit);

        for plan in [ParsePlan::FullSyntax, ParsePlan::Outline] {
            let (mut session, ns, d) = measure(|| {
                IncrementalSession::open(frontend, plan, source.clone(), ParseLimits::default())
                    .unwrap()
            });
            let stats = session.incremental_state_stats();
            eprintln!(
                "{} cp={} retained={} peak_retained={}",
                fmt_delta(&format!("probe.attr.{label}.{plan:?}.open"), ns, &d),
                stats.checkpoint_count,
                stats.retained_bytes,
                stats.peak_retained_bytes
            );
            let (res, ns, d) = measure(|| session.apply_edit(edit.clone()).unwrap());
            let stats = session.incremental_state_stats();
            eprintln!(
                "{} status={:?} steps={} cp={} retained={} resumes={} resumed_actions={}",
                fmt_delta(&format!("probe.attr.{label}.{plan:?}.edit"), ns, &d),
                res.status,
                res.work.steps,
                stats.checkpoint_count,
                stats.retained_bytes,
                stats.checkpoint_resumes,
                stats.resumed_actions
            );
        }
    }
}
