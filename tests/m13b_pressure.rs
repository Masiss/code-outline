#![cfg(feature = "grammar-dev")]

//! Focused pressure regressions for M13-B's bounded grammar experiment.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::frontends::go;
use code_outline::engine::tree::{WalkItem, lossless_yield};

#[test]
fn go_function_literal_has_lossless_schema_valid_structure() {
    let source = "package p\nfunc f() { g := func(x int) int { return x }; _ = g(1) }\n";
    let frontend = go::frontend();
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("Go function-literal fixture is within limits");

    assert_eq!(
        result.status,
        ParseStatus::Complete,
        "{:?}",
        result.diagnostics
    );
    assert!(result.diagnostics.is_empty());
    result.tree.validate_lossless(source).unwrap();
    result.tree.validate_schema(frontend.spec()).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );

    let literals = result
        .tree
        .walk()
        .filter_map(|item| match item {
            WalkItem::Node {
                depth, kind, span, ..
            } if kind == go::FUNCTION_LITERAL => Some((depth, span)),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(
        literals.len(),
        1,
        "expected exactly one function-literal node"
    );
    let (literal_depth, literal_span) = literals[0];
    let literal_source = &source[literal_span.start as usize..literal_span.end as usize];
    assert!(literal_source.starts_with("func(x int) int {"));
    assert!(literal_source.ends_with('}'));

    let descendants = result
        .tree
        .walk()
        .filter_map(|item| match item {
            WalkItem::Node {
                depth,
                field,
                kind,
                span,
                ..
            } if depth > literal_depth
                && span.start >= literal_span.start
                && span.end <= literal_span.end =>
            {
                Some((depth, field, Some(kind)))
            }
            WalkItem::Token {
                depth, field, span, ..
            } if depth > literal_depth
                && span.start >= literal_span.start
                && span.end <= literal_span.end =>
            {
                Some((depth, field, None))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert!(
        descendants
            .iter()
            .any(|(_, field, _)| *field == go::FIELD_TYPE)
    );
    assert!(
        descendants
            .iter()
            .any(|(_, field, _)| *field == go::FIELD_BODY)
    );
    assert!(
        descendants
            .iter()
            .any(|(_, field, _)| *field == go::FIELD_PARAMETERS)
    );
    assert!(
        descendants
            .iter()
            .any(|(_, field, _)| *field == go::FIELD_RESULT)
    );
    assert!(
        descendants
            .iter()
            .any(|(_, _, kind)| *kind == Some(go::FUNCTION_TYPE))
    );
}

#[test]
fn go_generic_instantiation_parses_syntactically_without_generic_semantics() {
    let source = "package p\nfunc id[T any](x T) T { return x }\nfunc f() { _ = id[int](1) }\n";
    let frontend = go::frontend();
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("Go generic fixture is within limits");

    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    result.tree.validate_lossless(source).unwrap();
    result.tree.validate_schema(frontend.spec()).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
}

#[test]
fn go_types_and_control_headers_remain_complete_after_literal_extension() {
    let source = "package p\ntype Item struct { value int }\nfunc f() { if x := 1; x > 0 { _ = x }; for i := 0; i < 2; i++ { _ = i } }\n";
    let frontend = go::frontend();
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("Go type/control-header fixture is within limits");

    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    result.tree.validate_lossless(source).unwrap();
    result.tree.validate_schema(frontend.spec()).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
}
