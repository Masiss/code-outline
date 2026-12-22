#![cfg(feature = "grammar-dev")]

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{CoreParseResult, Frontend, ParsePlan, parse};
use code_outline::engine::frontends::{csharp, javascript, rust};
use code_outline::engine::query::{Pattern, SyntaxQuery, query};
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::engine::tree::lossless_yield;

fn frontend(id: &str) -> &'static dyn Frontend {
    find(id).unwrap_or_else(|| panic!("missing frontend {id}"))
}

fn parse_full(id: &str, source: &str) -> CoreParseResult {
    parse(
        frontend(id),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap()
}

fn assert_valid(id: &str, source: &str, result: &CoreParseResult) {
    result.tree.validate_lossless(source).unwrap();
    result.tree.validate_schema(frontend(id).spec()).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
}

#[test]
fn m7_conformance_fixtures_complete_without_opaque_fallback() {
    for (id, path) in [
        (
            "rust-generated",
            "tests/fixtures/m7/conformance/rust/representative.rs",
        ),
        (
            "csharp-generated",
            "tests/fixtures/m7/conformance/csharp/representative.cs",
        ),
        (
            "typescript",
            "tests/fixtures/m7/conformance/typescript/representative.ts",
        ),
    ] {
        let source = std::fs::read_to_string(path).unwrap();
        let result = parse_full(id, &source);
        assert_eq!(
            result.status,
            ParseStatus::Complete,
            "{id}: {:?}",
            result.diagnostics
        );
        assert!(
            result.diagnostics.is_empty(),
            "{id}: {:?}",
            result.diagnostics
        );
        assert!(result.opaque_regions.is_empty(), "{id}");
        assert_valid(id, &source, &result);
    }
}

#[test]
fn m7_recovery_is_lossless_explicit_and_reaches_later_declarations() {
    let cases = [
        (
            "rust-generated",
            "fn broken() { let x = \\; }\nfn later() {}\n",
            rust::RUST_FUNCTION_ITEM,
            "later",
        ),
        (
            "csharp-generated",
            "class Broken { void M() { \\ } }\nclass Later {}\n",
            csharp::CSHARP_CLASS_DECLARATION,
            "Later",
        ),
        (
            "typescript",
            "export function broken() { @ }\nexport function later() {}\n",
            javascript::FUNCTION_DECLARATION,
            "later",
        ),
    ];
    for (id, source, later_kind, marker) in cases {
        let result = parse_full(id, source);
        assert_ne!(result.status, ParseStatus::Complete, "{id}");
        assert!(
            !result.diagnostics.is_empty(),
            "{id} must report a diagnostic"
        );
        assert!(!result.diagnostics.iter().any(|d| d.span.start > d.span.end));
        assert_valid(id, source, &result);
        let later = query(
            &result.tree,
            &SyntaxQuery::single(Pattern::node(later_kind).with_capture("later")),
        );
        assert!(
            later.iter().any(|capture| {
                let span = capture.span;
                let start = span.start as usize;
                let end = span.end as usize;
                source
                    .get(start..end)
                    .is_some_and(|text| text.contains(marker))
            }),
            "{id} must reach later declaration: {later:?}"
        );
    }
}

#[test]
fn m7_incremental_edits_match_fresh_parse_for_all_plans() {
    let cases = [
        (
            "rust-generated",
            "fn first() { let x = 1; }\nfn second() { let y = 2; }\n",
            "second",
            "later",
        ),
        (
            "csharp-generated",
            "class First { void M() { int x = 1; } }\nclass Second { void M() { int y = 2; } }\n",
            "Second",
            "LaterOne",
        ),
        (
            "typescript",
            "export function first() { return 1; }\nexport function second() { return 2; }\n",
            "return 2",
            "return 3",
        ),
    ];
    for (id, source, old, replacement) in cases {
        let fe = frontend(id);
        let start = source.find(old).unwrap() as u32;
        for plan in [
            ParsePlan::FullSyntax,
            ParsePlan::Surface,
            ParsePlan::Outline,
        ] {
            let mut session =
                IncrementalSession::open(fe, plan, source, ParseLimits::default()).unwrap();
            let updated = session
                .apply_edit(Edit::new(start, start + old.len() as u32, replacement))
                .unwrap();
            let new_source = session.source().to_string();
            let fresh = parse(fe, &new_source, plan, ParseLimits::default()).unwrap();
            assert_eq!(
                updated.tree.structural_dump(),
                fresh.tree.structural_dump(),
                "{id} {plan:?}"
            );
            assert_valid(id, &new_source, &updated);
        }
    }
}

#[test]
fn m7_structural_queries_capture_language_nodes_and_ranges() {
    let rust_source = "fn alpha() {}\nstruct Beta<T> { value: T }\n";
    let rust_result = parse_full("rust-generated", rust_source);
    assert_valid("rust-generated", rust_source, &rust_result);
    let rust_fns = query(
        &rust_result.tree,
        &SyntaxQuery::single(Pattern::node(rust::RUST_FUNCTION_ITEM).with_capture("item")),
    );
    assert!(rust_fns.iter().any(|capture| {
        rust_source
            .get(capture.span.start as usize..capture.span.end as usize)
            .is_some_and(|text| text.starts_with("fn alpha"))
    }));

    let cs_source = "class Alpha { public void Run() {} }\nclass Beta {}\n";
    let cs_result = parse_full("csharp-generated", cs_source);
    assert_valid("csharp-generated", cs_source, &cs_result);
    let cs_classes = query(
        &cs_result.tree,
        &SyntaxQuery::single(Pattern::node(csharp::CSHARP_CLASS_DECLARATION).with_capture("item")),
    );
    assert_eq!(cs_classes.len(), 2);
    assert!(cs_classes.iter().all(|capture| {
        cs_source
            .get(capture.span.start as usize..capture.span.end as usize)
            .is_some_and(|text| text.contains("class"))
    }));

    let ts_source = "export class Alpha { run(): void {} }\nexport function beta() {}\n";
    let ts_result = parse_full("typescript", ts_source);
    assert_valid("typescript", ts_source, &ts_result);
    let ts_query =
        SyntaxQuery::single(Pattern::node(javascript::FUNCTION_DECLARATION).with_capture("item"));
    let ts_fns = query(&ts_result.tree, &ts_query);
    assert!(ts_fns.iter().any(|capture| {
        ts_source
            .get(capture.span.start as usize..capture.span.end as usize)
            .is_some_and(|text| text.contains("function beta"))
    }));
}
