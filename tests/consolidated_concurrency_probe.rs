#![cfg(feature = "grammar-dev")]

//! Concurrency throughput probe without allocation instrumentation; manual only.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::registry::find;
use std::hint::black_box;
use std::sync::Barrier;
use std::time::Instant;

const JS_COMMON: &str = "let answer /* value */ = 40 + 2;\nfunction inc(x) { return x + 1; }\nconst result = inc(answer);\n";
const JS_EXPANDED: &str = "let total = 0;\nfor (let i = 0; i < 10; i++) { total += i; if (total > 20) { break; } else { continue; } }\nlet i = 0;\ndo { i++; } while (i < 3);\nswitch (x) { case 1: y = 2; break; case 2: y = 3; default: y = 0; }\nfunction risky(x) { if (x < 0) { throw new Error(x); } return x; }\ntry { risky(1); } catch (err) { y = err; } finally { done = true; }\nconst f = x => x + 1;\nconst g = x => { return x * 2; };\nconst h = () => 42;\nlet z = typeof f(1);\nlet w = void 0;\nlet a = 1;\nlet b = a > 0 ? a + 1 : a - 1;\na += 2; a -= 1; a *= 3; a /= 2; a %= 2;\na++; --a;\n";
const PY_EXPANDED: &str = "import os, sys as system\nimport pkg.sub.mod\nfrom pkg.sub import a, b as c\nfrom pkg import (x, y as z)\nfrom pkg import *\nx = 1\ny = 2\nx += y * 2 - 1\nz = ~x & 3 | y ^ 1 << 2\nw = -x ** 2 // 3\ndef defaults(a, b = 2):\n    return a + b\nr = defaults(1, b = 3)\nd = {\"a\": 1, \"b\": x}\nempty = {}\nfor item in items:\n    if item is None:\n        continue\n    if item not in items or item is not None:\n        break\n";

fn median(mut samples: Vec<u64>) -> u64 {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

fn run_round(frontend: &'static dyn Frontend, source: &str, threads: usize, loops: usize) -> u64 {
    let barrier = Barrier::new(threads);
    let mut durations = Vec::new();
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                let barrier = &barrier;
                scope.spawn(move || {
                    barrier.wait();
                    let started = Instant::now();
                    for _ in 0..loops {
                        let result = parse(
                            frontend,
                            source,
                            ParsePlan::FullSyntax,
                            ParseLimits::default(),
                        )
                        .unwrap();
                        black_box(result.status);
                    }
                    started.elapsed().as_nanos() as u64
                })
            })
            .collect();
        for handle in handles {
            durations.push(handle.join().expect("concurrency worker"));
        }
    });
    durations.into_iter().max().unwrap_or(0)
}

fn measure_workload(label: &str, frontend: &'static dyn Frontend, source: &str, loops: usize) {
    let warm = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(
        warm.status.is_success(),
        "{label} warm status={:?}",
        warm.status
    );
    for threads in [1usize, 2, 4] {
        let mut rounds = Vec::new();
        let mut round_wall = Vec::new();
        for _ in 0..5 {
            let started = Instant::now();
            let wall = run_round(frontend, source, threads, loops);
            let elapsed = started.elapsed().as_nanos() as u64;
            rounds.push(wall);
            round_wall.push(elapsed);
        }
        let total_ops = threads * loops;
        let median_wall = median(rounds.clone());
        let median_scope = median(round_wall);
        let ns_per_op = median_wall / total_ops as u64;
        let ops_per_second = (total_ops as f64) * 1_000_000_000.0 / median_wall.max(1) as f64;
        eprintln!(
            "concurrency.{label} source_bytes={} threads={} loops_per_thread={} total_ops={} median_wall_ns={} median_scope_ns={} ns_per_op={} ops_per_second={:.1} round_wall_ns={}",
            source.len(),
            threads,
            loops,
            total_ops,
            median_wall,
            median_scope,
            ns_per_op,
            ops_per_second,
            rounds
                .iter()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join(",")
        );
    }
}

fn measure_mixed_generated(loops: usize) {
    let js_front = find("javascript-generated").expect("generated js");
    let py_front = find("python-generated").expect("generated py");
    let js_source = JS_COMMON.repeat(256);
    let py_source = PY_EXPANDED.repeat(4);
    for threads in [1usize, 2, 4] {
        let mut rounds = Vec::new();
        let mut scopes = Vec::new();
        for _ in 0..5 {
            let barrier = Barrier::new(threads);
            let started_scope = Instant::now();
            let mut durations = Vec::new();
            let js_ref = js_source.as_str();
            let py_ref = py_source.as_str();
            std::thread::scope(|scope| {
                let handles: Vec<_> = (0..threads)
                    .map(|index| {
                        let barrier = &barrier;
                        scope.spawn(move || {
                            let (frontend, source) = if index % 2 == 0 {
                                (js_front, js_ref)
                            } else {
                                (py_front, py_ref)
                            };
                            barrier.wait();
                            let started = Instant::now();
                            for _ in 0..loops {
                                let result = parse(
                                    frontend,
                                    source,
                                    ParsePlan::FullSyntax,
                                    ParseLimits::default(),
                                )
                                .unwrap();
                                black_box(result.status);
                            }
                            started.elapsed().as_nanos() as u64
                        })
                    })
                    .collect();
                for handle in handles {
                    durations.push(handle.join().expect("mixed worker"));
                }
            });
            scopes.push(started_scope.elapsed().as_nanos() as u64);
            rounds.push(durations.into_iter().max().unwrap_or(0));
        }
        let total_ops = threads * loops;
        let median_wall = median(rounds.clone());
        eprintln!(
            "concurrency.mixed_generated source_js_bytes={} source_python_bytes={} threads={} loops_per_thread={} total_ops={} median_wall_ns={} median_scope_ns={} ns_per_op={} ops_per_second={:.1}",
            js_source.len(),
            py_source.len(),
            threads,
            loops,
            total_ops,
            median_wall,
            median(scopes),
            median_wall / total_ops as u64,
            (total_ops as f64) * 1_000_000_000.0 / median_wall.max(1) as f64
        );
    }
}

#[test]
#[ignore = "manual concurrency throughput probe; normal shared-host scheduling"]
fn measure_consolidated_concurrency() {
    let js_generated = find("javascript-generated").expect("generated js");
    let js_procedural = find("javascript").expect("procedural js");
    let py_generated = find("python-generated").expect("generated py");
    let py_procedural = find("python").expect("procedural py");
    let js_common = JS_COMMON.repeat(256);
    let py_expanded = PY_EXPANDED.repeat(4);
    let js_expanded = JS_EXPANDED.repeat(4);
    measure_workload("js_generated_common", js_generated, &js_common, 4);
    measure_workload("js_procedural_common", js_procedural, &js_common, 4);
    measure_workload("python_generated_expanded", py_generated, &py_expanded, 4);
    measure_workload("python_procedural_expanded", py_procedural, &py_expanded, 4);
    measure_workload("js_generated_expanded", js_generated, &js_expanded, 4);
    measure_mixed_generated(4);
}
