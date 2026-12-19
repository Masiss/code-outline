#![cfg(feature = "grammar-dev")]

use code_outline::engine::budget::{ParseBudget, ParseLimits};
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::frontends::javascript::generated;
use code_outline::engine::frontends::python;
use code_outline::engine::grammar::semantics::CoreTreeConstructionProfile;
use code_outline::engine::grammar::semantics::coretree_parser::parse_bound_entry_profiled;
use code_outline::engine::tree::{CoreTree, GreenChild, GreenNode};
use std::time::Instant;

fn green_trees_equal(left: &GreenNode, right: &GreenNode) -> bool {
    let mut stack = vec![(left, right)];
    while let Some((left, right)) = stack.pop() {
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
                        node: left,
                    },
                    GreenChild::Node {
                        field: right_field,
                        node: right,
                    },
                ) if left_field == right_field => stack.push((left, right)),
                _ => return false,
            }
        }
    }
    true
}

fn js_source(shape: &str, n: usize) -> String {
    match shape {
        "flat" => "let answer /* value */ = 40 + 2;\n".repeat(n),
        "function" => format!("function work() {{\n{} }}\n", "let value = 1;\n".repeat(n)),
        "expression" => format!("const value = {};\n", vec!["1"; n].join(" + ")),
        "arguments" => format!("const value = call({});\n", vec!["1"; n].join(", ")),
        "array" => format!("const value = [{}];\n", vec!["1"; n].join(", ")),
        "nested" => format!("const value = {}1{};\n", "(".repeat(n), ")".repeat(n)),
        other => panic!("unknown JS depth shape {other}"),
    }
}

fn python_source(shape: &str, n: usize) -> String {
    match shape {
        "flat" => "value = 1\n".repeat(n),
        "function" => format!("def work():\n{}", "    value = 1\n".repeat(n)),
        "expression" => format!("value = {}\n", vec!["1"; n].join(" + ")),
        "nested" => format!("value = {}1{}\n", "(".repeat(n), ")".repeat(n)),
        other => panic!("unknown Python depth shape {other}"),
    }
}

#[test]
#[ignore = "manual unpinned parser depth-shape diagnostic; set PHASE12_DEPTH_LANGUAGE/SHAPE/UNITS"]
fn measure_parser_depth_contract_shapes() {
    let language = std::env::var("PHASE12_DEPTH_LANGUAGE").unwrap_or_else(|_| "js".to_owned());
    let shape = std::env::var("PHASE12_DEPTH_SHAPE").unwrap_or_else(|_| "flat".to_owned());
    let n = std::env::var("PHASE12_DEPTH_UNITS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(256usize);
    let source = if language == "js" {
        js_source(&shape, n)
    } else {
        python_source(&shape, n)
    };
    let plan = ParsePlan::FullSyntax;
    let limits = ParseLimits::default();
    eprintln!(
        "depth_shape language={language} shape={shape} units={n} source_bytes={}",
        source.len()
    );

    let frontend = if language == "js" {
        generated::frontend()
    } else {
        python::frontend()
    };
    let started = Instant::now();
    let result = parse(frontend, &source, plan, limits).expect("registered full parse");
    eprintln!(
        "depth_full language={language} shape={shape} status={:?} elapsed_ns={} work_max_depth={} steps={} nodes={} tree_nodes={} tree_max_depth={} diagnostics={}",
        result.status,
        started.elapsed().as_nanos(),
        result.work.max_depth,
        result.work.steps,
        result.work.nodes,
        result.tree.stats().nodes,
        result.tree.stats().max_depth,
        result.diagnostics.len(),
    );

    if language == "js" {
        let implementation = generated::GeneratedJsFrontend::new();
        let lexed = implementation.tokenize(&source);
        let mapped = implementation
            .map_tokens(&source, &lexed.tokens)
            .expect("generated token mapping");
        let mut budget = ParseBudget::new(limits, source.len());
        let mut profile = CoreTreeConstructionProfile::default();
        let started = Instant::now();
        let semantic = parse_bound_entry_profiled(
            implementation.table(),
            implementation.binding(),
            implementation.spec(),
            &source,
            &mapped,
            &mut budget,
            &mut profile,
        );
        let tree_depth = semantic
            .as_ref()
            .ok()
            .map(|outcome| CoreTree::new(outcome.node.clone()).stats().max_depth);
        eprintln!(
            "depth_entry shape={shape} status={:?} error={:?} elapsed_ns={} work_max_depth={} stack_states={} stack_values={} steps={} reductions={} nodes={} tree_max_depth={tree_depth:?}",
            budget.status(),
            semantic.as_ref().err(),
            started.elapsed().as_nanos(),
            budget.counters().max_depth,
            profile.state_stack_entries_peak,
            profile.value_stack_entries_peak,
            budget.counters().steps,
            profile.reductions,
            budget.counters().nodes,
        );
        if let Ok(outcome) = semantic {
            assert_eq!(outcome.status, ParseStatus::Complete);
        }
    }
}

#[test]
fn generated_coretree_tree_height_is_not_parser_execution_depth() {
    use code_outline::engine::diagnostics::ParseStatus;
    for shape in ["function", "expression", "arguments", "array"] {
        let source = js_source(shape, 1_200);
        let limits = ParseLimits::default();
        let registered = parse(
            generated::frontend(),
            &source,
            ParsePlan::FullSyntax,
            limits,
        )
        .expect("registered generated parse");
        assert_eq!(registered.status, ParseStatus::Complete, "shape={shape}");
        assert!(
            registered.work.max_depth < limits.max_depth,
            "shape={shape}"
        );
        registered
            .tree
            .validate_lossless(&source)
            .expect("generated output remains lossless");

        let implementation = generated::GeneratedJsFrontend::new();
        let lexed = implementation.tokenize(&source);
        let mapped = implementation
            .map_tokens(&source, &lexed.tokens)
            .expect("token mapping");
        let mut reference_budget = ParseBudget::new(limits, source.len());
        let mut reference_profile = CoreTreeConstructionProfile::default();
        let reference = parse_bound_entry_profiled(
            implementation.table(),
            implementation.binding(),
            implementation.spec(),
            &source,
            &mapped,
            &mut reference_budget,
            &mut reference_profile,
        )
        .expect("reference CoreTree parse");
        let mut fused_budget = ParseBudget::new(limits, source.len());
        let mut fused_profile = CoreTreeConstructionProfile::default();
        let fused = implementation
            .parse_tokens_profiled(&source, &mapped, &mut fused_budget, &mut fused_profile)
            .expect("fused CoreTree parse");
        assert_eq!(reference.status, ParseStatus::Complete, "shape={shape}");
        assert_eq!(fused.status, reference.status, "shape={shape}");
        assert!(
            green_trees_equal(&reference.node, &fused.node),
            "reference/fused tree mismatch for {shape}"
        );
        // Sequence-wrapper productions are now accumulated directly into their
        // parent, so the list-shaped inputs (`function`, `arguments`, `array`)
        // are LR-flat trees. The left-deep binary expression still exercises a
        // constructed tree deeper than the parser execution ceiling.
        let tree_depth = CoreTree::new(reference.node.clone()).stats().max_depth;
        if shape == "expression" {
            assert!(
                tree_depth > limits.max_depth as usize,
                "test input must exceed the parser depth ceiling: {shape}"
            );
        }
        assert!(reference_budget.counters().max_depth < limits.max_depth);
        assert!(fused_budget.counters().max_depth < limits.max_depth);
    }
}

#[test]
fn generated_coretree_nested_syntax_still_obeys_execution_depth_limit() {
    use code_outline::engine::diagnostics::ParseStatus;

    let source = js_source("nested", 520);
    let result = parse(
        generated::frontend(),
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("bounded nested parse result");
    assert_eq!(result.status, ParseStatus::ResourceExceeded("max_depth"));
    result
        .tree
        .validate_lossless(&source)
        .expect("resource-limited result remains lossless");
    assert_eq!(result.work.max_depth, 512);
}

#[test]
fn procedural_javascript_recursion_obeys_native_stack_ceiling() {
    use code_outline::engine::diagnostics::ParseStatus;
    use code_outline::engine::frontends::javascript;

    let source = js_source("nested", 520);
    let result = parse(
        javascript::frontend(),
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("bounded procedural JavaScript parse result");
    assert_eq!(result.status, ParseStatus::ResourceExceeded("max_depth"));
    assert_eq!(result.work.max_depth, 128);
    result.tree.validate_lossless(&source).unwrap();
}

#[test]
fn python_parser_depth_is_independent_of_expression_tree_height() {
    use code_outline::engine::diagnostics::ParseStatus;

    let source = python_source("expression", 1_200);
    let result = parse(
        python::frontend(),
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("Python full parse");
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.work.max_depth < ParseLimits::default().max_depth);
    assert!(result.tree.stats().max_depth > ParseLimits::default().max_depth as usize);
    result.tree.validate_lossless(&source).unwrap();
}

#[test]
fn python_flat_and_function_shapes_stay_below_execution_depth_limit() {
    use code_outline::engine::diagnostics::ParseStatus;

    for shape in ["flat", "function"] {
        let source = python_source(shape, 1_200);
        let result = parse(
            python::frontend(),
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("Python full parse");
        assert_eq!(result.status, ParseStatus::Complete, "shape={shape}");
        assert!(result.work.max_depth < ParseLimits::default().max_depth);
        result.tree.validate_lossless(&source).unwrap();
    }
}

#[test]
fn python_nested_syntax_still_obeys_execution_depth_limit() {
    use code_outline::engine::diagnostics::ParseStatus;

    let source = python_source("nested", 520);
    let result = parse(
        python::frontend(),
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("bounded Python parse result");
    assert_eq!(result.status, ParseStatus::ResourceExceeded("max_depth"));
    assert_eq!(result.work.max_depth, 128);
    result.tree.validate_lossless(&source).unwrap();
}
