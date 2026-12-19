#![cfg(feature = "grammar-dev")]

#[allow(dead_code)]
#[path = "../examples/core_perf_probe/alloc.rs"]
mod alloc;

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::frontends::javascript::{self as js, generated};
use std::sync::Arc;
use std::time::Instant;

#[test]
#[ignore = "manual unpinned shared-table and multi-frontend memory lifecycle probe"]
fn measure_unpinned_multi_frontend_lifecycle() {
    use code_outline::engine::frontends::python;
    use std::sync::Barrier;
    use std::thread;

    const JS_UNIT: &str = "let answer /* value */ = 40 + 2;\nfunction inc(x) { return x + 1; }\nconst result = inc(answer);\n";
    const PYTHON_UNIT: &str = "def inc(x):\n    return x + 1\n\n";
    let js_source: Arc<str> = Arc::from(JS_UNIT.repeat(256));
    let python_source: Arc<str> = Arc::from(PYTHON_UNIT.repeat(256));

    let tables_before = alloc::snapshot();
    let generated_a = generated::GeneratedJsFrontend::new();
    let table_a = generated_a.table();
    let tables_after_first = alloc::snapshot();
    let generated_b = generated::GeneratedJsFrontend::new();
    let table_b = generated_b.table();
    let tables_after_second = alloc::snapshot();
    assert!(std::ptr::eq(table_a, table_b));
    eprintln!(
        "[DEBUG-MULTIFRONTEND] generated_table_shared=true frontend_instance_size={} table_ptr={:p} states={} terminals={} nonterminals={} productions={} dense_bytes={} first_init_allocated_bytes={} first_init_live_growth_bytes={} second_instance_allocated_bytes={} static_live_growth_after_second={} cpuset_unpinned=process-default",
        std::mem::size_of::<generated::GeneratedJsFrontend>(),
        table_a,
        table_a.state_count,
        table_a.terminal_count,
        table_a.nonterminal_count,
        table_a.production_count,
        table_a.dense_bytes(),
        tables_after_first
            .total_allocated_bytes
            .saturating_sub(tables_before.total_allocated_bytes),
        tables_after_first
            .live_bytes
            .saturating_sub(tables_before.live_bytes),
        tables_after_second
            .total_allocated_bytes
            .saturating_sub(tables_after_first.total_allocated_bytes),
        tables_after_second
            .live_bytes
            .saturating_sub(tables_before.live_bytes),
    );

    let js_procedural = js::frontend();
    let python_frontend = python::frontend();
    for (frontend, source) in [
        (generated::frontend(), js_source.as_ref()),
        (js_procedural, js_source.as_ref()),
        (python_frontend, python_source.as_ref()),
    ] {
        let warm = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("warm frontend before lifecycle measurement");
        assert_eq!(
            warm.status,
            code_outline::engine::diagnostics::ParseStatus::Complete
        );
        drop(warm);
    }

    let sequential_before = alloc::snapshot();
    alloc::reset_peak();
    let sequential_started = Instant::now();
    let sequential_results = vec![
        parse(
            &generated_a,
            js_source.as_ref(),
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("sequential generated frontend A"),
        parse(
            &generated_b,
            js_source.as_ref(),
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("sequential generated frontend B"),
        parse(
            js_procedural,
            js_source.as_ref(),
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("sequential procedural JavaScript frontend"),
        parse(
            python_frontend,
            python_source.as_ref(),
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("sequential Python frontend"),
    ];
    let sequential_elapsed_ns = sequential_started.elapsed().as_nanos();
    assert!(sequential_results.iter().all(|result| result.status == code_outline::engine::diagnostics::ParseStatus::Complete));
    let sequential_held = alloc::snapshot();
    eprintln!(
        "[DEBUG-MULTIFRONTEND] mode=sequential frontend_count=4 elapsed_ns={} allocated_bytes={} peak_extra_bytes={} live_growth_while_results_held={} tree_nodes={:?}",
        sequential_elapsed_ns,
        sequential_held
            .total_allocated_bytes
            .saturating_sub(sequential_before.total_allocated_bytes),
        sequential_held
            .peak_bytes
            .saturating_sub(sequential_before.live_bytes),
        sequential_held
            .live_bytes
            .saturating_sub(sequential_before.live_bytes),
        sequential_results
            .iter()
            .map(|result| result.tree.stats().nodes)
            .collect::<Vec<_>>(),
    );
    drop(sequential_results);
    let sequential_dropped = alloc::snapshot();
    eprintln!(
        "[DEBUG-MULTIFRONTEND] mode=sequential after_drop_live_delta={}",
        sequential_dropped
            .live_bytes
            .saturating_sub(sequential_before.live_bytes),
    );

    for batch in 0..3 {
        let concurrent_before = alloc::snapshot();
        alloc::reset_peak();
        let barrier = Arc::new(Barrier::new(5));
        let mut workers = Vec::with_capacity(4);
        for lane in 0..4 {
            let barrier = Arc::clone(&barrier);
            let js_source = Arc::clone(&js_source);
            let python_source = Arc::clone(&python_source);
            workers.push(thread::spawn(move || {
                let started = Instant::now();
                barrier.wait();
                let result = match lane {
                    0 => {
                        let frontend = generated::GeneratedJsFrontend::new();
                        parse(
                            &frontend,
                            js_source.as_ref(),
                            ParsePlan::FullSyntax,
                            ParseLimits::default(),
                        )
                    }
                    1 => {
                        let frontend = generated::GeneratedJsFrontend::new();
                        parse(
                            &frontend,
                            js_source.as_ref(),
                            ParsePlan::FullSyntax,
                            ParseLimits::default(),
                        )
                    }
                    2 => parse(
                        js::frontend(),
                        js_source.as_ref(),
                        ParsePlan::FullSyntax,
                        ParseLimits::default(),
                    ),
                    _ => parse(
                        python::frontend(),
                        python_source.as_ref(),
                        ParsePlan::FullSyntax,
                        ParseLimits::default(),
                    ),
                }
                .expect("concurrent frontend parse");
                (started.elapsed().as_nanos(), result)
            }));
        }
        let concurrent_started = Instant::now();
        barrier.wait();
        let mut worker_results = Vec::with_capacity(4);
        for worker in workers {
            worker_results.push(worker.join().expect("frontend worker panicked"));
        }
        let concurrent_elapsed_ns = concurrent_started.elapsed().as_nanos();
        assert!(
            worker_results.iter().all(|(_, result)| result.status
                == code_outline::engine::diagnostics::ParseStatus::Complete)
        );
        let concurrent_held = alloc::snapshot();
        eprintln!(
            "[DEBUG-MULTIFRONTEND] mode=concurrent batch={} frontend_count=4 elapsed_ns={} worker_ns={:?} allocated_bytes={} peak_extra_bytes={} live_growth_while_results_held={} tree_nodes={:?}",
            batch + 1,
            concurrent_elapsed_ns,
            worker_results
                .iter()
                .map(|(elapsed, _)| *elapsed)
                .collect::<Vec<_>>(),
            concurrent_held
                .total_allocated_bytes
                .saturating_sub(concurrent_before.total_allocated_bytes),
            concurrent_held
                .peak_bytes
                .saturating_sub(concurrent_before.live_bytes),
            concurrent_held
                .live_bytes
                .saturating_sub(concurrent_before.live_bytes),
            worker_results
                .iter()
                .map(|(_, result)| result.tree.stats().nodes)
                .collect::<Vec<_>>(),
        );
        drop(worker_results);
        let concurrent_dropped = alloc::snapshot();
        eprintln!(
            "[DEBUG-MULTIFRONTEND] mode=concurrent batch={} after_drop_live_delta={}",
            batch + 1,
            concurrent_dropped
                .live_bytes
                .saturating_sub(concurrent_before.live_bytes),
        );
    }
}

#[test]
#[ignore = "manual unpinned concurrent deep-tree lifecycle and reclamation measurement"]
fn measure_unpinned_concurrent_deep_frontend_lifecycle() {
    use code_outline::engine::diagnostics::ParseStatus;
    use code_outline::engine::frontends::python;
    use std::sync::Barrier;
    use std::thread;

    const UNITS: usize = 1_200;
    let mut js_function = String::from("function work() {\n");
    for index in 0..UNITS {
        js_function.push_str(&format!("let value{index} = {index};\n"));
    }
    js_function.push_str("}\n");
    let js_function: Arc<str> = Arc::from(js_function);
    let js_expression: Arc<str> =
        Arc::from(format!("const value = {};\n", vec!["1"; UNITS].join(" + ")));
    let python_expression: Arc<str> =
        Arc::from(format!("value = {}\n", vec!["1"; UNITS].join(" + ")));

    let shared_before = alloc::snapshot();
    let generated_a = generated::GeneratedJsFrontend::new();
    let table_a = generated_a.table();
    let shared_after_first = alloc::snapshot();
    let generated_b = generated::GeneratedJsFrontend::new();
    let table_b = generated_b.table();
    let shared_after_second = alloc::snapshot();
    assert!(std::ptr::eq(table_a, table_b));
    eprintln!(
        "[DEBUG-DEEP-LIFECYCLE] generated_table_shared=true first_init_allocated_bytes={} second_instance_allocated_bytes={} live_after_second={} units={UNITS}",
        shared_after_first
            .total_allocated_bytes
            .saturating_sub(shared_before.total_allocated_bytes),
        shared_after_second
            .total_allocated_bytes
            .saturating_sub(shared_after_first.total_allocated_bytes),
        shared_after_second
            .live_bytes
            .saturating_sub(shared_before.live_bytes),
    );

    let frontends: [(
        &'static str,
        &'static dyn code_outline::engine::frontend::Frontend,
        Arc<str>,
    ); 4] = [
        (
            "generated_a_function",
            generated::frontend(),
            Arc::clone(&js_function),
        ),
        (
            "generated_b_function",
            generated::frontend(),
            Arc::clone(&js_function),
        ),
        (
            "procedural_js_expression",
            js::frontend(),
            Arc::clone(&js_expression),
        ),
        (
            "python_expression",
            python::frontend(),
            Arc::clone(&python_expression),
        ),
    ];
    for batch in 0..3 {
        let before = alloc::snapshot();
        alloc::reset_peak();
        let barrier = Arc::new(Barrier::new(frontends.len() + 1));
        let workers = frontends
            .iter()
            .map(|(name, frontend, source)| {
                let name = *name;
                let frontend = *frontend;
                let source = Arc::clone(source);
                let barrier = Arc::clone(&barrier);
                thread::spawn(move || {
                    barrier.wait();
                    let started = Instant::now();
                    let result = parse(
                        frontend,
                        source.as_ref(),
                        ParsePlan::FullSyntax,
                        ParseLimits::default(),
                    )
                    .expect("concurrent deep frontend parse");
                    (name, started.elapsed().as_nanos(), result)
                })
            })
            .collect::<Vec<_>>();
        let started = Instant::now();
        barrier.wait();
        let results = workers
            .into_iter()
            .map(|worker| worker.join().expect("deep frontend worker"))
            .collect::<Vec<_>>();
        let elapsed = started.elapsed().as_nanos();
        assert!(
            results
                .iter()
                .all(|(_, _, result)| result.status == ParseStatus::Complete)
        );
        for (name, _, result) in &results {
            let source = match *name {
                "generated_a_function" | "generated_b_function" => js_function.as_ref(),
                "procedural_js_expression" => js_expression.as_ref(),
                _ => python_expression.as_ref(),
            };
            result.tree.validate_lossless(source).unwrap();
        }
        let held = alloc::snapshot();
        eprintln!(
            "[DEBUG-DEEP-LIFECYCLE] batch={} frontend_count={} wall_ns={} worker_ns={:?} allocated_bytes={} peak_extra_bytes={} live_held_bytes={} tree_nodes={:?} tree_depths={:?}",
            batch + 1,
            results.len(),
            elapsed,
            results.iter().map(|(_, ns, _)| *ns).collect::<Vec<_>>(),
            held.total_allocated_bytes
                .saturating_sub(before.total_allocated_bytes),
            held.peak_bytes.saturating_sub(before.live_bytes),
            held.live_bytes.saturating_sub(before.live_bytes),
            results
                .iter()
                .map(|(_, _, result)| result.tree.stats().nodes)
                .collect::<Vec<_>>(),
            results
                .iter()
                .map(|(_, _, result)| result.tree.stats().max_depth)
                .collect::<Vec<_>>(),
        );
        drop(results);
        let dropped = alloc::snapshot();
        eprintln!(
            "[DEBUG-DEEP-LIFECYCLE] batch={} after_drop_live_delta={}",
            batch + 1,
            dropped.live_bytes.saturating_sub(before.live_bytes),
        );
    }
}
