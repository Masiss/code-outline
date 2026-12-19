#![cfg(feature = "grammar-dev")]

//! Consolidated current-tree benchmark harness for the three-milestone review.
//! Manual only; prints machine-readable raw measurements. Historical source
//! checkpoints are not silently substituted: only the current tree is timed here.

#[allow(dead_code)]
#[path = "../examples/core_perf_probe/alloc.rs"]
mod alloc;
#[allow(dead_code)]
#[path = "../examples/core_perf_probe/system.rs"]
mod measurement_system;

use code_outline::engine::budget::{ParseBudget, ParseLimits};
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{
    CoreParseResult, Frontend, ParsePlan, collect_opaque_regions, parse,
};
use code_outline::engine::frontends::javascript::generated as js_generated;
use code_outline::engine::grammar::codegen::{CompactTable, emit_generated_module};
use code_outline::engine::grammar::generated_tables;
use code_outline::engine::grammar::lr::{TableAlgorithm, build_table, conflict_counts};
use code_outline::engine::grammar::parse_grammar;
use code_outline::engine::grammar::research::runtime::compact_fused::{
    FusedSemanticTables, FusedTables, parse_lr_fused,
};
use code_outline::engine::grammar::research::runtime::{LrLimits, RuntimeToken, parse_lr};
use code_outline::engine::grammar::semantics::CoreTreeConstructionProfile;
use code_outline::engine::grammar::semantics::coretree_parser::parse_bound_entry_profiled;
use code_outline::engine::lex::validate_lossless_tokens;
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::engine::tree::{CoreTree, GreenChild, GreenNode, lossless_yield};
use std::hint::black_box;
use std::sync::Arc;
use std::time::Instant;

const BASE_SOURCE: &str = "let answer /* value */ = 40 + 2;\nfunction inc(x) { return x + 1; }\nconst result = inc(answer);\n";

const JS_SOURCES: &[&str] = &[
    "let total = 0;\nfor (let i = 0; i < 10; i++) { total += i; if (total > 20) { break; } else { continue; } }\n",
    "let i = 0;\ndo { i++; } while (i < 3);\n",
    "switch (x) { case 1: y = 2; break; case 2: y = 3; default: y = 0; }\n",
    "function risky(x) { if (x < 0) { throw new Error(x); } return x; }\ntry { risky(1); } catch (err) { y = err; } finally { done = true; }\n",
    "const f = x => x + 1;\nconst g = x => { return x * 2; };\nconst h = () => 42;\nlet z = typeof f(1);\nlet w = void 0;\n",
    "let a = 1;\nlet b = a > 0 ? a + 1 : a - 1;\na += 2; a -= 1; a *= 3; a /= 2; a %= 2;\na++; --a;\n",
    "let empty = [];\nlet nested = [[1, 2], [3]];\nlet arrowCall = [1, 2].length;\nobj.call(a, b, obj.x[0]);\n",
];

const PY_SOURCES: &[&str] = &[
    "import os, sys as system\nimport pkg.sub.mod\nfrom pkg.sub import a, b as c\nfrom pkg import (x, y as z)\nfrom pkg import *\n",
    "x = 1\ny = 2\nx += y * 2 - 1\nz = ~x & 3 | y ^ 1 << 2\nw = -x ** 2 // 3\n",
    "def defaults(a, b = 2):\n    return a + b\nr = defaults(1, b = 3)\n",
    "d = {\"a\": 1, \"b\": x}\nempty = {}\n",
    "for item in items:\n    if item is None:\n        continue\n    if item not in items or item is not None:\n        break\n",
    "def checked(x):\n    assert x > 0, \"positive\"\n    if x == 0:\n        raise ValueError\n    raise\n",
    "with open() as handle, lock:\n    x = handle\n",
    "try:\n    risky()\nexcept ValueError as err:\n    x = err\nexcept:\n    pass\nelse:\n    x = 1\nfinally:\n    cleanup()\n",
    "vals = [x * 2 for x in items if x]\npairs = [x + y for y in items for x in vals]\n",
];

const PY_PROJECTION_SOURCE: &str = "def alpha(x):\n    hidden = x + 1\n    return hidden\n\nclass Beta:\n    def method(self, y):\n        return y * 2\n\nouter = 1\n";

#[derive(Clone, Copy, Debug, Default)]
struct MemProfile {
    allocated_bytes: u64,
    peak_extra_bytes: u64,
    live_after_bytes: u64,
}

fn sorted(samples: &[u64]) -> Vec<u64> {
    let mut value = samples.to_vec();
    value.sort_unstable();
    value
}

fn percentile(sorted: &[u64], numerator: usize, denominator: usize) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    sorted[((sorted.len() - 1) * numerator) / denominator]
}

fn emit_stats(label: &str, samples: &[u64]) {
    let ordered = sorted(samples);
    let mean = if samples.is_empty() {
        0
    } else {
        samples.iter().sum::<u64>() / samples.len() as u64
    };
    let csv = samples
        .iter()
        .map(u64::to_string)
        .collect::<Vec<_>>()
        .join(",");
    eprintln!(
        "{label} count={} min_ns={} p10_ns={} p50_ns={} p90_ns={} p95_ns={} max_ns={} mean_ns={} samples_ns={}",
        samples.len(),
        ordered.first().copied().unwrap_or(0),
        percentile(&ordered, 10, 100),
        percentile(&ordered, 50, 100),
        percentile(&ordered, 90, 100),
        percentile(&ordered, 95, 100),
        ordered.last().copied().unwrap_or(0),
        mean,
        csv,
    );
}

fn time_calls<F: FnMut()>(f: &mut F, inner: usize) -> u64 {
    let started = Instant::now();
    for _ in 0..inner {
        f();
    }
    (started.elapsed().as_nanos() as u64) / inner.max(1) as u64
}

fn single_samples<F: FnMut()>(samples: usize, inner: usize, mut f: F) -> Vec<u64> {
    for _ in 0..2 {
        f();
    }
    (0..samples).map(|_| time_calls(&mut f, inner)).collect()
}

fn paired_samples<F: FnMut(), G: FnMut()>(
    samples: usize,
    inner: usize,
    mut left: F,
    mut right: G,
) -> (Vec<u64>, Vec<u64>) {
    for _ in 0..2 {
        left();
        right();
    }
    let mut left_samples = Vec::with_capacity(samples);
    let mut right_samples = Vec::with_capacity(samples);
    for sample in 0..samples {
        if sample % 2 == 0 {
            left_samples.push(time_calls(&mut left, inner));
            right_samples.push(time_calls(&mut right, inner));
        } else {
            right_samples.push(time_calls(&mut right, inner));
            left_samples.push(time_calls(&mut left, inner));
        }
    }
    (left_samples, right_samples)
}

fn profile<T, F: FnOnce() -> T>(f: F) -> (T, MemProfile) {
    let before = alloc::snapshot();
    alloc::reset_peak();
    let out = f();
    let after = alloc::snapshot();
    let memory = MemProfile {
        allocated_bytes: after
            .total_allocated_bytes
            .saturating_sub(before.total_allocated_bytes),
        peak_extra_bytes: after.peak_bytes.saturating_sub(before.live_bytes),
        live_after_bytes: after.live_bytes.saturating_sub(before.live_bytes),
    };
    (out, memory)
}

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

fn validate_result(front: &dyn Frontend, source: &str, result: &CoreParseResult) {
    result.tree.validate_lossless(source).expect("lossless");
    result
        .tree
        .validate_schema(front.spec())
        .expect("schema valid");
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
}

fn emit_mem(label: &str, memory: MemProfile) {
    eprintln!(
        "{label} allocated_bytes={} peak_extra_bytes={} live_after_bytes={}",
        memory.allocated_bytes, memory.peak_extra_bytes, memory.live_after_bytes
    );
}

fn join_sources(sources: &[&str]) -> String {
    sources.concat()
}

fn parse_and_profile(label: &str, front: &dyn Frontend, source: &str, plan: ParsePlan) {
    let (result, memory) = profile(|| parse(front, source, plan, ParseLimits::default()).unwrap());
    validate_result(front, source, &result);
    let retained = result.tree.retained_bytes();
    let opaque = collect_opaque_regions(&result.tree).len();
    eprintln!(
        "{label} status={:?} diagnostics={} opaque_regions={} retained_tree_bytes={} work_tokens={} work_steps={} work_nodes={} work_reparsed_tokens={} work_bytes_reparsed={} work_reused_nodes={} work_reused_bytes={} work_bytes_lexed={}",
        result.status,
        result.diagnostics.len(),
        opaque,
        retained,
        result.work.tokens,
        result.work.steps,
        result.work.nodes,
        result.work.reparsed_tokens,
        result.work.bytes_reparsed,
        result.work.reused_nodes,
        result.work.reused_bytes,
        result.work.bytes_lexed,
    );
    emit_mem(label, memory);
}

fn measure_table(name: &str, source: &str, algorithm: TableAlgorithm, build_samples: usize) {
    let grammar = parse_grammar(source).expect("benchmark grammar");
    let source_hash = measurement_system::fnv1a64(source.as_bytes());
    let grammar_parse = single_samples(9, 1, || {
        black_box(parse_grammar(source).expect("grammar parse"));
    });
    emit_stats(&format!("artifact.{name}.grammar_parse"), &grammar_parse);
    let grammar_parse_mem = profile(|| parse_grammar(source).expect("grammar parse")).1;
    eprintln!(
        "artifact.{name} grammar_source_bytes={} grammar_source_fnv1a64={}",
        source.len(),
        source_hash
    );
    emit_mem(&format!("artifact.{name}.grammar_parse"), grammar_parse_mem);
    let build = single_samples(build_samples, 1, || {
        black_box(build_table(&grammar, algorithm).expect("build table"));
    });
    emit_stats(&format!("artifact.{name}.table_build"), &build);
    let (built, build_mem) = profile(|| build_table(&grammar, algorithm).expect("build table"));
    emit_mem(&format!("artifact.{name}.table_build"), build_mem);
    let table = built;
    let compact = CompactTable::from_dense(&table);
    let (fused, fused_mem) = profile(|| FusedTables::build(&table));
    let (semantic, semantic_mem) = profile(|| FusedSemanticTables::build(&table));
    let fused_build = single_samples(9, 1, || {
        black_box(FusedTables::build(&table));
    });
    let semantic_build = single_samples(9, 1, || {
        black_box(FusedSemanticTables::build(&table));
    });
    emit_stats(&format!("artifact.{name}.fused_build"), &fused_build);
    emit_stats(&format!("artifact.{name}.semantic_build"), &semantic_build);
    emit_mem(&format!("artifact.{name}.fused_build"), fused_mem);
    emit_mem(&format!("artifact.{name}.semantic_build"), semantic_mem);
    let codegen = single_samples(5, 1, || {
        black_box(emit_generated_module(&[("bench", &table)]));
    });
    emit_stats(&format!("artifact.{name}.codegen"), &codegen);
    let generated = emit_generated_module(&[("bench", &table)]);
    let total_cells = table.state_count as usize * table.terminal_count as usize;
    let (prec, glr, unresolved) = conflict_counts(&table);
    eprintln!(
        "artifact.{name} grammar={} algorithm={} states={} terminals={} nonterminals={} productions={} conflicts={} conflicts_precedence={} conflicts_glr={} conflicts_unresolved={} table_digest={} grammar_digest={} total_cells={} dense_bytes={} compact_bytes={} compact_ratio={:.6} fused_bytes={} fused_cells={} fused_coverage={:.6} unique_cells={} semantic_bytes={} supported={} codegen_bytes={}",
        grammar.name,
        algorithm.name(),
        table.state_count,
        table.terminal_count,
        table.nonterminal_count,
        table.production_count,
        table.conflicts.len(),
        prec,
        glr,
        unresolved,
        table.table_digest,
        table.grammar_digest,
        total_cells,
        table.dense_bytes(),
        compact.compact_bytes,
        compact.compact_bytes as f64 / table.dense_bytes().max(1) as f64,
        fused.storage_bytes(),
        fused.fused_cell_count(),
        fused.fused_cell_count() as f64 / total_cells.max(1) as f64,
        fused.unique_cell_count(),
        semantic.storage_bytes(),
        fused.supported(),
        generated.len(),
    );
    assert_eq!(
        fused.storage_bytes(),
        fused.cell_bytes(),
        "interned storage accounting must equal exact logical cell storage"
    );
}

fn measure_artifacts() {
    let js_grammar = include_str!("../grammars/js_subset.gr");
    let py_grammar = include_str!("../grammars/python_subset.gr");
    for algorithm in [TableAlgorithm::Lalr1, TableAlgorithm::CanonicalLr1] {
        measure_table("js_subset", js_grammar, algorithm, 3);
        measure_table("python_subset", py_grammar, algorithm, 3);
    }
    let js_front = js_generated::GeneratedJsFrontend::new();
    let js_grammar_struct = parse_grammar(js_grammar).expect("js grammar");
    let py_table = generated_tables::python_subset_lalr::DENSE.to_parse_table();
    let py_compact = CompactTable::from_dense(&py_table);
    let py_grammar_struct2 = parse_grammar(py_grammar).expect("py grammar");
    let _ = py_grammar_struct2;
    eprintln!(
        "artifact.generated_checked_in js_table_digest={} py_table_digest={} js_states={} py_states={} py_dense_bytes={} py_compact_bytes={}",
        js_front.table().table_digest,
        py_table.table_digest,
        js_front.table().state_count,
        py_table.state_count,
        py_table.dense_bytes(),
        py_compact.compact_bytes,
    );
    let _ = js_grammar_struct;
    for (name, source) in [
        (
            "rust_stress",
            include_str!("../grammars/stress/rust_stress.gr"),
        ),
        ("c_stress", include_str!("../grammars/stress/c_stress.gr")),
        (
            "cpp_stress",
            include_str!("../grammars/stress/cpp_stress.gr"),
        ),
        (
            "csharp_stress",
            include_str!("../grammars/stress/csharp_stress.gr"),
        ),
    ] {
        measure_table(name, source, TableAlgorithm::Lalr1, 2);
    }
}

fn measure_common_js() {
    let source = BASE_SOURCE.repeat(256);
    let generated = find("javascript-generated").expect("generated js");
    let procedural = find("javascript").expect("procedural js");
    let gen_initial = parse(
        generated,
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    let proc_initial = parse(
        procedural,
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(gen_initial.status, ParseStatus::Complete);
    assert_eq!(proc_initial.status, ParseStatus::Complete);
    assert!(gen_initial.diagnostics.is_empty());
    assert!(proc_initial.diagnostics.is_empty());
    validate_result(generated, &source, &gen_initial);
    validate_result(procedural, &source, &proc_initial);
    eprintln!(
        "common_js source_bytes={} lexed_tokens={} tree_nodes={} generated_retained={} procedural_retained={}",
        source.len(),
        gen_initial.work.tokens,
        gen_initial.tree.stats().nodes,
        gen_initial.tree.retained_bytes(),
        proc_initial.tree.retained_bytes(),
    );
    let mut generated_full = || {
        let result = parse(
            generated,
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        black_box(result.status);
    };
    let mut procedural_full = || {
        let result = parse(
            procedural,
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        black_box(result.status);
    };
    let (gen_ns, proc_ns) = paired_samples(21, 1, &mut generated_full, &mut procedural_full);
    eprintln!("common_js.full generated_procedural order=interleaved");
    emit_stats("common_js.full.generated", &gen_ns);
    emit_stats("common_js.full.procedural", &proc_ns);
    parse_and_profile(
        "common_js.full.generated",
        generated,
        &source,
        ParsePlan::FullSyntax,
    );
    parse_and_profile(
        "common_js.full.procedural",
        procedural,
        &source,
        ParsePlan::FullSyntax,
    );
    for plan in [ParsePlan::Outline, ParsePlan::Surface] {
        let label = if plan == ParsePlan::Outline {
            "outline"
        } else {
            "surface"
        };
        assert!(generated.supports_plan(plan));
        assert!(procedural.supports_plan(plan));
        let gen_plan = parse(generated, &source, plan, ParseLimits::default()).unwrap();
        let proc_plan = parse(procedural, &source, plan, ParseLimits::default()).unwrap();
        validate_result(generated, &source, &gen_plan);
        validate_result(procedural, &source, &proc_plan);
        eprintln!(
            "common_js.{label} generated_status={:?} procedural_status={:?} generated_opaque={} procedural_opaque={}",
            gen_plan.status,
            proc_plan.status,
            collect_opaque_regions(&gen_plan.tree).len(),
            collect_opaque_regions(&proc_plan.tree).len()
        );
        let mut gen_plan_closure = || {
            let result = parse(generated, &source, plan, ParseLimits::default()).unwrap();
            black_box(result.status);
        };
        let mut proc_plan_closure = || {
            let result = parse(procedural, &source, plan, ParseLimits::default()).unwrap();
            black_box(result.status);
        };
        let (gen_samples, proc_samples) =
            paired_samples(15, 1, &mut gen_plan_closure, &mut proc_plan_closure);
        emit_stats(&format!("common_js.{label}.generated"), &gen_samples);
        emit_stats(&format!("common_js.{label}.procedural"), &proc_samples);
        parse_and_profile(
            &format!("common_js.{label}.generated"),
            generated,
            &source,
            plan,
        );
        parse_and_profile(
            &format!("common_js.{label}.procedural"),
            procedural,
            &source,
            plan,
        );
    }
    measure_js_stages(generated, &source);
}

fn measure_js_stages(frontend: &dyn Frontend, source: &str) {
    let generated = js_generated::GeneratedJsFrontend::new();
    let tokenize = single_samples(15, 4, || {
        black_box(generated.tokenize(source));
    });
    emit_stats("common_js.stage.tokenize", &tokenize);
    let lexed = generated.tokenize(source);
    let map = single_samples(15, 4, || {
        black_box(generated.map_tokens(source, &lexed.tokens).expect("map"));
    });
    emit_stats("common_js.stage.map_tokens", &map);
    let input = generated
        .map_tokens(source, &lexed.tokens)
        .expect("map tokens");
    let runtime_tokens = input
        .iter()
        .filter_map(|item| {
            item.terminal.map(|terminal| RuntimeToken {
                terminal,
                span: item.token.span,
            })
        })
        .collect::<Vec<_>>();
    let (runtime_tokens_count, mapped_tokens) = (runtime_tokens.len(), input.len());
    let fused = FusedTables::build(generated.table());
    let limits = LrLimits::default();
    let reference = parse_lr(
        generated.table(),
        &runtime_tokens,
        source.len() as u32,
        limits,
    );
    let fused_outcome = parse_lr_fused(
        generated.table(),
        &fused,
        &runtime_tokens,
        source.len() as u32,
        limits,
    );
    assert_eq!(reference, fused_outcome, "recognition parity");
    let mut recognition_ref = || {
        black_box(parse_lr(
            generated.table(),
            &runtime_tokens,
            source.len() as u32,
            limits,
        ));
    };
    let mut recognition_fused = || {
        black_box(parse_lr_fused(
            generated.table(),
            &fused,
            &runtime_tokens,
            source.len() as u32,
            limits,
        ));
    };
    let (rec_ref, rec_fused) = paired_samples(15, 4, &mut recognition_ref, &mut recognition_fused);
    eprintln!(
        "common_js.stage.recognition mapped_tokens={} runtime_tokens={runtime_tokens_count} order=interleaved",
        mapped_tokens
    );
    emit_stats("common_js.stage.recognition.reference", &rec_ref);
    emit_stats("common_js.stage.recognition.fused", &rec_fused);
    let (_, rec_ref_mem) = profile(|| {
        parse_lr(
            generated.table(),
            &runtime_tokens,
            source.len() as u32,
            limits,
        )
    });
    let (_, rec_fused_mem) = profile(|| {
        parse_lr_fused(
            generated.table(),
            &fused,
            &runtime_tokens,
            source.len() as u32,
            limits,
        )
    });
    emit_mem("common_js.stage.recognition.reference", rec_ref_mem);
    emit_mem("common_js.stage.recognition.fused", rec_fused_mem);

    let reference_outcome = {
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        let mut construction = CoreTreeConstructionProfile::default();
        parse_bound_entry_profiled(
            generated.table(),
            generated.binding(),
            generated.spec(),
            source,
            &input,
            &mut budget,
            &mut construction,
        )
        .expect("reference semantic")
    };
    let fused_outcome = {
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        let mut construction = CoreTreeConstructionProfile::default();
        generated
            .parse_tokens_profiled(source, &input, &mut budget, &mut construction)
            .expect("fused semantic")
    };
    assert_eq!(reference_outcome.status, fused_outcome.status);
    assert_eq!(reference_outcome.diagnostics, fused_outcome.diagnostics);
    assert!(green_trees_equal(
        &reference_outcome.node,
        &fused_outcome.node
    ));
    let mut semantic_ref = || {
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        let mut construction = CoreTreeConstructionProfile::default();
        black_box(
            parse_bound_entry_profiled(
                generated.table(),
                generated.binding(),
                generated.spec(),
                source,
                &input,
                &mut budget,
                &mut construction,
            )
            .expect("reference semantic"),
        );
    };
    let mut semantic_fused = || {
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        let mut construction = CoreTreeConstructionProfile::default();
        black_box(
            generated
                .parse_tokens_profiled(source, &input, &mut budget, &mut construction)
                .expect("fused semantic"),
        );
    };
    let (sem_ref, sem_fused) = paired_samples(15, 1, &mut semantic_ref, &mut semantic_fused);
    eprintln!("common_js.stage.semantic order=interleaved");
    emit_stats("common_js.stage.semantic.reference", &sem_ref);
    emit_stats("common_js.stage.semantic.fused", &sem_fused);
    let (ref_profile, sem_ref_mem) = profile(|| {
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        let mut construction = CoreTreeConstructionProfile::default();
        let outcome = parse_bound_entry_profiled(
            generated.table(),
            generated.binding(),
            generated.spec(),
            source,
            &input,
            &mut budget,
            &mut construction,
        )
        .expect("reference semantic");
        (
            outcome,
            construction.logical_actions,
            construction.physical_dispatches,
            construction.fused_batches,
            construction.reductions,
        )
    });
    let (fused_profile, sem_fused_mem) = profile(|| {
        let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
        let mut construction = CoreTreeConstructionProfile::default();
        let outcome = generated
            .parse_tokens_profiled(source, &input, &mut budget, &mut construction)
            .expect("fused semantic");
        let stats = (
            outcome,
            construction.logical_actions,
            construction.physical_dispatches,
            construction.fused_batches,
            construction.reductions,
        );
        let retained = CoreTree::new(Arc::clone(&stats.0.node)).retained_bytes();
        eprintln!(
            "common_js.stage.semantic.fused_profile logical_actions={} physical_dispatches={} fused_batches={} reductions={} materialized_nodes={} retained_tree_bytes={}",
            construction.logical_actions,
            construction.physical_dispatches,
            construction.fused_batches,
            construction.reductions,
            construction.materialized_nodes,
            retained
        );
        stats
    });
    eprintln!(
        "common_js.stage.semantic.reference_profile logical_actions={} physical_dispatches={} fused_batches={} reductions={}",
        ref_profile.1, ref_profile.2, ref_profile.3, ref_profile.4
    );
    eprintln!(
        "common_js.stage.semantic.fused_profile_summary logical_actions={} physical_dispatches={} fused_batches={} reductions={}",
        fused_profile.1, fused_profile.2, fused_profile.3, fused_profile.4
    );
    emit_mem("common_js.stage.semantic.reference", sem_ref_mem);
    emit_mem("common_js.stage.semantic.fused", sem_fused_mem);
    let _ = frontend;
}

fn measure_common_python() {
    let source = "x = 1\ny = x + 2\n".repeat(256);
    let generated = find("python-generated").expect("generated py");
    let procedural = find("python").expect("procedural py");
    for plan in [ParsePlan::FullSyntax, ParsePlan::Outline] {
        let label = if plan == ParsePlan::FullSyntax {
            "full"
        } else if plan == ParsePlan::Outline {
            "outline"
        } else {
            "surface"
        };
        let gen_result = parse(generated, &source, plan, ParseLimits::default()).unwrap();
        let proc_result = parse(procedural, &source, plan, ParseLimits::default()).unwrap();
        validate_result(generated, &source, &gen_result);
        validate_result(procedural, &source, &proc_result);
        assert_eq!(gen_result.status, ParseStatus::Complete);
        assert_eq!(proc_result.status, ParseStatus::Complete);
        let mut gen_closure = || {
            let result = parse(generated, &source, plan, ParseLimits::default()).unwrap();
            black_box(result.status);
        };
        let mut proc_closure = || {
            let result = parse(procedural, &source, plan, ParseLimits::default()).unwrap();
            black_box(result.status);
        };
        let (gen_samples, proc_samples) =
            paired_samples(15, 1, &mut gen_closure, &mut proc_closure);
        eprintln!(
            "common_python.{label} source_bytes={} generated_opaque={} procedural_opaque={} order=interleaved",
            source.len(),
            collect_opaque_regions(&gen_result.tree).len(),
            collect_opaque_regions(&proc_result.tree).len()
        );
        emit_stats(&format!("common_python.{label}.generated"), &gen_samples);
        emit_stats(&format!("common_python.{label}.procedural"), &proc_samples);
        parse_and_profile(
            &format!("common_python.{label}.generated"),
            generated,
            &source,
            plan,
        );
        parse_and_profile(
            &format!("common_python.{label}.procedural"),
            procedural,
            &source,
            plan,
        );
    }
}

fn measure_expanded(js_unit: &str, py_unit: &str) {
    for (label, front_generated_name, front_procedural_name, unit, multipliers) in [
        (
            "expanded_js",
            "javascript-generated",
            "javascript",
            js_unit,
            &[1usize, 32][..],
        ),
        (
            "expanded_python",
            "python-generated",
            "python",
            py_unit,
            &[1usize, 16][..],
        ),
    ] {
        let generated = find(front_generated_name).expect("generated");
        let procedural = find(front_procedural_name).expect("procedural");
        for multiplier in multipliers {
            let source = unit.repeat(*multiplier);
            for (kind, front) in [("generated", generated), ("procedural", procedural)] {
                let result = parse(
                    front,
                    &source,
                    ParsePlan::FullSyntax,
                    ParseLimits::default(),
                )
                .unwrap_or_else(|error| panic!("{label} {kind}: {error:?}"));
                assert_eq!(
                    result.status,
                    ParseStatus::Complete,
                    "{label} {kind} size={}",
                    source.len()
                );
                assert!(result.diagnostics.is_empty(), "{label} {kind}");
                validate_result(front, &source, &result);
            }
            let mut gen_closure = || {
                let result = parse(
                    generated,
                    &source,
                    ParsePlan::FullSyntax,
                    ParseLimits::default(),
                )
                .unwrap();
                black_box(result.status);
            };
            let mut proc_closure = || {
                let result = parse(
                    procedural,
                    &source,
                    ParsePlan::FullSyntax,
                    ParseLimits::default(),
                )
                .unwrap();
                black_box(result.status);
            };
            let (gen_samples, proc_samples) =
                paired_samples(15, 1, &mut gen_closure, &mut proc_closure);
            eprintln!(
                "{label} size_bytes={} multiplier={multiplier} order=interleaved",
                source.len()
            );
            emit_stats(&format!("{label}.generated"), &gen_samples);
            emit_stats(&format!("{label}.procedural"), &proc_samples);
            parse_and_profile(
                &format!("{label}.generated"),
                generated,
                &source,
                ParsePlan::FullSyntax,
            );
            parse_and_profile(
                &format!("{label}.procedural"),
                procedural,
                &source,
                ParsePlan::FullSyntax,
            );
        }
        let source = unit.to_owned();
        for plan in [ParsePlan::Outline, ParsePlan::Surface] {
            let label_plan = if plan == ParsePlan::Outline {
                "outline"
            } else {
                "surface"
            };
            assert!(generated.supports_plan(plan));
            let gen_result = parse(generated, &source, plan, ParseLimits::default()).unwrap();
            validate_result(generated, &source, &gen_result);
            eprintln!(
                "{label}.{label_plan}.generated status={:?} opaque={} retained={}",
                gen_result.status,
                collect_opaque_regions(&gen_result.tree).len(),
                gen_result.tree.retained_bytes()
            );
            parse_and_profile(
                &format!("{label}.{label_plan}.generated"),
                generated,
                &source,
                plan,
            );
            if procedural.supports_plan(plan) {
                let proc_result = parse(procedural, &source, plan, ParseLimits::default()).unwrap();
                validate_result(procedural, &source, &proc_result);
                let mut gen_closure = || {
                    let result = parse(generated, &source, plan, ParseLimits::default()).unwrap();
                    black_box(result.status);
                };
                let mut proc_closure = || {
                    let result = parse(procedural, &source, plan, ParseLimits::default()).unwrap();
                    black_box(result.status);
                };
                let (gen_samples, proc_samples) =
                    paired_samples(11, 1, &mut gen_closure, &mut proc_closure);
                emit_stats(&format!("{label}.{label_plan}.generated"), &gen_samples);
                emit_stats(&format!("{label}.{label_plan}.procedural"), &proc_samples);
                parse_and_profile(
                    &format!("{label}.{label_plan}.procedural"),
                    procedural,
                    &source,
                    plan,
                );
            }
        }
    }
}

fn measure_recovery(js_unit: &str, py_unit: &str) {
    let cases: Vec<(&str, &dyn Frontend, String, ParsePlan)> = vec![
        (
            "common_js_eof_expr",
            find("javascript-generated").unwrap(),
            format!("{}let x = 1 + \n", BASE_SOURCE.repeat(255)),
            ParsePlan::FullSyntax,
        ),
        (
            "common_js_middle_invalid_brace",
            find("javascript-generated").unwrap(),
            format!("{} }}\n{}", BASE_SOURCE.repeat(128), BASE_SOURCE),
            ParsePlan::FullSyntax,
        ),
        (
            "expanded_js_missing_semicolon",
            find("javascript-generated").unwrap(),
            format!("{js_unit}let bad = ;\n{js_unit}"),
            ParsePlan::FullSyntax,
        ),
        (
            "expanded_python_missing_expr",
            find("python-generated").unwrap(),
            format!("{py_unit}x = \n{py_unit}"),
            ParsePlan::FullSyntax,
        ),
        (
            "expanded_python_outline_malformed",
            find("python-generated").unwrap(),
            format!("{PY_PROJECTION_SOURCE}bad = \n"),
            ParsePlan::Outline,
        ),
    ];
    for (name, frontend, source, plan) in cases {
        let result =
            parse(frontend, &source, plan, ParseLimits::default()).unwrap_or_else(|error| {
                panic!("{name}: {error:?}");
            });
        assert_ne!(
            result.status,
            ParseStatus::Complete,
            "{name} must not silently complete"
        );
        validate_result(frontend, &source, &result);
        let (_, memory) = profile(|| {
            parse(frontend, &source, plan, ParseLimits::default()).expect("recovery parse")
        });
        let result_retained = result.tree.retained_bytes();
        let mut closure = || {
            let outcome = parse(frontend, &source, plan, ParseLimits::default()).unwrap();
            black_box(outcome.status);
        };
        let samples = single_samples(11, 1, &mut closure);
        eprintln!(
            "recovery.{name} source_bytes={} status={:?} diagnostics={} opaque={} retained_tree_bytes={} work_tokens={} work_steps={} work_nodes={} work_reparsed_tokens={} work_bytes_reparsed={}",
            source.len(),
            result.status,
            result.diagnostics.len(),
            collect_opaque_regions(&result.tree).len(),
            result_retained,
            result.work.tokens,
            result.work.steps,
            result.work.nodes,
            result.work.reparsed_tokens,
            result.work.bytes_reparsed,
        );
        emit_mem(&format!("recovery.{name}"), memory);
        emit_stats(&format!("recovery.{name}.latency"), &samples);
    }
}

fn measure_incremental(_js_unit: &str, py_unit: &str) {
    // Incremental parse sessions, alternating the edit direction to avoid one-way cache effects.
    // The expanded JS corpus currently exposes a session-path contract gap (see report);
    // benchmark the common workload here and keep expanded projection separate.
    let js_source = BASE_SOURCE.repeat(256);
    let js_input = js_source
        .find("40 + 2")
        .map(|start| start + "40 + ".len())
        .expect("js target");
    measure_incremental_parse_session(
        "incremental.js_full",
        find("javascript-generated").unwrap(),
        ParsePlan::FullSyntax,
        &js_source,
        js_input,
        "2",
        "3",
    );
    // Expanded Python corpus exposes the same session boundary gap; use the
    // representative class/function projection source for session timings.
    let py_source = PY_PROJECTION_SOURCE.to_owned();
    let py_input = py_source.find("outer = 1").expect("py target") + "outer = ".len();
    measure_incremental_parse_session(
        "incremental.python_full",
        find("python-generated").unwrap(),
        ParsePlan::FullSyntax,
        &py_source,
        py_input,
        "1",
        "2",
    );
    let outline_input = PY_PROJECTION_SOURCE
        .find("outer = 1")
        .expect("outline target")
        + "outer = ".len();
    measure_incremental_parse_session(
        "incremental.python_outline",
        find("python-generated").unwrap(),
        ParsePlan::Outline,
        PY_PROJECTION_SOURCE,
        outline_input,
        "1",
        "2",
    );

    // Incremental lexing only, measured against a fresh tokenize_document.
    let js_edit = js_input;
    measure_incremental_lex(
        "incremental_lex.js",
        find("javascript-generated").unwrap(),
        &js_source,
        js_edit,
        "2",
        "3",
    );
    let py_expanded = py_unit.repeat(4);
    let py_lex_input = py_expanded.find("x = 1").expect("py lex target") + "x = ".len();
    measure_incremental_lex(
        "incremental_lex.python",
        find("python-generated").unwrap(),
        &py_expanded,
        py_lex_input,
        "1",
        "2",
    );
}

fn measure_incremental_parse_session(
    label: &str,
    frontend: &'static dyn Frontend,
    plan: ParsePlan,
    source: &str,
    edit_start: usize,
    first: &str,
    second: &str,
) {
    assert!(
        first.len() == second.len(),
        "alternating edits must preserve length for this probe"
    );
    let mut session =
        IncrementalSession::open(frontend, plan, source, ParseLimits::default()).unwrap();
    let initial = parse(frontend, source, plan, ParseLimits::default()).unwrap();
    validate_result(frontend, source, &initial);
    let initial_tree_matches_fresh = green_trees_equal(&session.tree().root, &initial.tree.root);
    eprintln!("{label} initial_tree_matches_fresh={initial_tree_matches_fresh}");
    let mut incremental_samples = Vec::new();
    let mut fresh_samples = Vec::new();
    let mut bytes_lexed_total = 0u64;
    let mut reused_nodes_total = 0u64;
    let mut reparsed_tokens_total = 0u64;
    let samples = 15usize;
    for sample in 0..samples {
        let replacement = if sample % 2 == 0 { first } else { second };
        let edit = Edit::new(
            edit_start as u32,
            edit_start as u32 + first.len() as u32,
            replacement,
        );
        let expected = edit.apply(session.source().as_ref()).unwrap();
        let (incremental_ns, fresh_ns, updated, fresh) = if sample % 2 == 0 {
            let started = Instant::now();
            let updated = session.apply_edit(edit).unwrap();
            let incremental_ns = started.elapsed().as_nanos() as u64;
            let new_source = session.source();
            let started = Instant::now();
            let fresh = parse(frontend, &new_source, plan, ParseLimits::default()).unwrap();
            let fresh_ns = started.elapsed().as_nanos() as u64;
            (incremental_ns, fresh_ns, updated, fresh)
        } else {
            let new_source = edit.apply(session.source().as_ref()).unwrap();
            let started = Instant::now();
            let fresh = parse(frontend, &new_source, plan, ParseLimits::default()).unwrap();
            let fresh_ns = started.elapsed().as_nanos() as u64;
            let started = Instant::now();
            let updated = session.apply_edit(edit).unwrap();
            let incremental_ns = started.elapsed().as_nanos() as u64;
            (incremental_ns, fresh_ns, updated, fresh)
        };
        let new_source = session.source();
        assert_eq!(new_source.as_ref(), expected);
        assert_eq!(updated.status, fresh.status);
        assert_eq!(updated.diagnostics, fresh.diagnostics);
        assert!(green_trees_equal(&updated.tree.root, &fresh.tree.root));
        validate_result(frontend, new_source.as_ref(), &updated);
        assert_eq!(session.last_fallback_reason(), None);
        bytes_lexed_total += updated.work.bytes_lexed;
        reused_nodes_total += updated.work.reused_nodes;
        reparsed_tokens_total += updated.work.reparsed_tokens;
        incremental_samples.push(incremental_ns);
        fresh_samples.push(fresh_ns);
    }
    let source_bytes = session.source().len() as u64;
    eprintln!(
        "{label} source_bytes={} samples={samples} avg_bytes_lexed={} avg_bytes_lexed_ratio={:.6} avg_reused_nodes={} avg_reparsed_tokens={} fallback=none order=interleaved",
        session.source().len(),
        bytes_lexed_total / samples as u64,
        (bytes_lexed_total as f64 / samples as f64) / source_bytes.max(1) as f64,
        reused_nodes_total / samples as u64,
        reparsed_tokens_total / samples as u64,
    );
    emit_stats(&format!("{label}.incremental"), &incremental_samples);
    emit_stats(&format!("{label}.fresh"), &fresh_samples);
    session.reset_incremental_state();
}

fn measure_incremental_lex(
    label: &str,
    frontend: &dyn Frontend,
    source: &str,
    edit_start: usize,
    first: &str,
    second: &str,
) {
    let alternate = {
        let mut bytes = source.as_bytes().to_vec();
        let start = edit_start;
        let end = start + first.len();
        bytes[start..end].copy_from_slice(second.as_bytes());
        String::from_utf8(bytes).unwrap()
    };
    let doc_a = frontend.tokenize_document(source);
    let doc_b = frontend.tokenize_document(&alternate);
    let edit_a = Edit::new(
        edit_start as u32,
        edit_start as u32 + first.len() as u32,
        second,
    );
    let edit_b = Edit::new(
        edit_start as u32,
        edit_start as u32 + first.len() as u32,
        first,
    );
    let warmed = frontend
        .lex_incremental(source, &doc_a, &edit_a, &alternate)
        .expect("incremental lex warm");
    assert!(warmed.converged);
    assert_eq!(warmed.document.lexed.tokens, doc_b.lexed.tokens);
    validate_lossless_tokens(&alternate, &warmed.document.lexed.tokens).unwrap();
    let mut inc_samples = Vec::new();
    let mut fresh_samples = Vec::new();
    let samples = 15usize;
    let mut scanned = Vec::new();
    for sample in 0..samples {
        let (old_source, old_doc, edit, new_source) = if sample % 2 == 0 {
            (source, &doc_a, edit_a.clone(), alternate.as_str())
        } else {
            (alternate.as_str(), &doc_b, edit_b.clone(), source)
        };
        let (inc_ns, fresh_ns) = if sample % 2 == 0 {
            let started = Instant::now();
            let lexed = frontend
                .lex_incremental(old_source, old_doc, &edit, new_source)
                .expect("incremental lex");
            let inc_ns = started.elapsed().as_nanos() as u64;
            let started = Instant::now();
            let fresh = frontend.tokenize_document(new_source);
            let fresh_ns = started.elapsed().as_nanos() as u64;
            assert!(lexed.converged);
            assert_eq!(lexed.document.lexed.tokens, fresh.lexed.tokens);
            scanned.push((
                lexed.bytes_scanned,
                lexed.reused_prefix_tokens,
                lexed.reused_tail_tokens,
                lexed.reused_segments.len(),
            ));
            (inc_ns, fresh_ns)
        } else {
            let started = Instant::now();
            let fresh = frontend.tokenize_document(new_source);
            let fresh_ns = started.elapsed().as_nanos() as u64;
            let started = Instant::now();
            let lexed = frontend
                .lex_incremental(old_source, old_doc, &edit, new_source)
                .expect("incremental lex");
            let inc_ns = started.elapsed().as_nanos() as u64;
            assert!(lexed.converged);
            assert_eq!(lexed.document.lexed.tokens, fresh.lexed.tokens);
            scanned.push((
                lexed.bytes_scanned,
                lexed.reused_prefix_tokens,
                lexed.reused_tail_tokens,
                lexed.reused_segments.len(),
            ));
            (inc_ns, fresh_ns)
        };
        inc_samples.push(inc_ns);
        fresh_samples.push(fresh_ns);
    }
    let avg_scanned = scanned.iter().map(|x| x.0).sum::<u64>() / samples as u64;
    let avg_tail = scanned.iter().map(|x| x.2).sum::<u64>() / samples as u64;
    let avg_segments = scanned.iter().map(|x| x.3 as u64).sum::<u64>() / samples as u64;
    eprintln!(
        "{label} source_bytes={} samples={samples} avg_bytes_scanned={} avg_source_ratio={:.6} avg_reused_tail_tokens={} avg_reused_segments={} order=interleaved",
        source.len(),
        avg_scanned,
        avg_scanned as f64 / source.len().max(1) as f64,
        avg_tail,
        avg_segments,
    );
    emit_stats(&format!("{label}.incremental"), &inc_samples);
    emit_stats(&format!("{label}.fresh"), &fresh_samples);
}

fn measure_memory_lifecycle(js_unit: &str, py_unit: &str) {
    let cases: Vec<(&str, &dyn Frontend, String, ParsePlan)> = vec![
        (
            "memory.js_generated_common",
            find("javascript-generated").unwrap(),
            BASE_SOURCE.repeat(256),
            ParsePlan::FullSyntax,
        ),
        (
            "memory.js_generated_expanded",
            find("javascript-generated").unwrap(),
            js_unit.to_owned(),
            ParsePlan::FullSyntax,
        ),
        (
            "memory.python_generated_expanded",
            find("python-generated").unwrap(),
            py_unit.to_owned(),
            ParsePlan::FullSyntax,
        ),
        (
            "memory.python_generated_outline",
            find("python-generated").unwrap(),
            PY_PROJECTION_SOURCE.to_owned(),
            ParsePlan::Outline,
        ),
    ];
    for (label, frontend, source, plan) in cases {
        let warm = parse(frontend, &source, plan, ParseLimits::default()).unwrap();
        validate_result(frontend, &source, &warm);
        drop(warm);
        let baseline = alloc::snapshot();
        let mut peak_extra = Vec::new();
        let mut retained = Vec::new();
        let mut live_after = Vec::new();
        for _ in 0..8 {
            alloc::reset_peak();
            let result = parse(frontend, &source, plan, ParseLimits::default()).unwrap();
            retained.push(result.tree.retained_bytes() as u64);
            drop(result);
            let after = alloc::snapshot();
            peak_extra.push(after.peak_bytes.saturating_sub(baseline.live_bytes));
            live_after.push(after.live_bytes.saturating_sub(baseline.live_bytes));
        }
        let max_live = live_after.iter().copied().max().unwrap_or(0);
        let max_peak = peak_extra.iter().copied().max().unwrap_or(0);
        let retained_bytes = retained.first().copied().unwrap_or(0);
        eprintln!(
            "{label} source_bytes={} cycles=8 max_peak_extra_bytes={} max_live_after_drop_bytes={} retained_tree_bytes={}",
            source.len(),
            max_peak,
            max_live,
            retained_bytes
        );
        emit_stats(&format!("{label}.peak_extra"), &peak_extra);
        emit_stats(&format!("{label}.live_after_drop"), &live_after);
    }
}

#[test]
#[ignore = "manual consolidated current-tree benchmark; requires release and quiet/shared-host accounting"]
fn measure_consolidated_milestones() {
    let js_unit = join_sources(JS_SOURCES);
    let py_unit = join_sources(PY_SOURCES);
    measurement_system::print_process_state("benchmark.before");
    eprintln!(
        "benchmark_config profile=release feature=grammar-dev threads=1 scheduling=normal host_note=shared_unpinned samples=interleaved",
    );
    measure_artifacts();
    measure_common_js();
    measure_common_python();
    measure_expanded(&js_unit, &py_unit);
    measure_recovery(&js_unit, &py_unit);
    measure_incremental(&js_unit, &py_unit);
    measure_memory_lifecycle(&js_unit, &py_unit);
    measurement_system::print_process_state("benchmark.after");
    eprintln!("benchmark_done assertions=ok");
}
