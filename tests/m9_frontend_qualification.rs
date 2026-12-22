#![cfg(feature = "grammar-dev")]

//! M9 framework qualification for the C, C++ and Java declaration-subset
//! generated frontends: conformance, frozen corpus invariants, recovery,
//! incremental parity and structural queries.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{CoreParseResult, Frontend, ParsePlan, parse};
use code_outline::engine::frontends::{c, cpp, java};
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
    let frontend = frontend(id);
    result.tree.validate_schema(frontend.spec()).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
    for diagnostic in &result.diagnostics {
        assert!(
            diagnostic.span.start <= diagnostic.span.end,
            "{id}: inverted diagnostic span"
        );
        assert!(
            source.is_char_boundary(diagnostic.span.start as usize)
                && source.is_char_boundary(diagnostic.span.end as usize),
            "{id}: diagnostic off UTF-8 boundary"
        );
    }
}

#[test]
fn m9_conformance_fixtures_complete_without_opaque_fallback() {
    for (id, path) in [
        (
            "c-generated",
            "tests/fixtures/m9/conformance/c/representative.c",
        ),
        (
            "cpp-generated",
            "tests/fixtures/m9/conformance/cpp/representative.cpp",
        ),
        (
            "java-generated",
            "tests/fixtures/m9/conformance/java/Representative.java",
        ),
    ] {
        let source = std::fs::read_to_string(path).unwrap();
        for plan in [
            ParsePlan::FullSyntax,
            ParsePlan::Surface,
            ParsePlan::Outline,
        ] {
            let result = parse(frontend(id), &source, plan, ParseLimits::default()).unwrap();
            assert_eq!(
                result.status,
                ParseStatus::Complete,
                "{id} {plan:?}: {:?}",
                result.diagnostics
            );
            assert!(
                result.diagnostics.is_empty(),
                "{id} {plan:?}: {:?}",
                result.diagnostics
            );
            if plan == ParsePlan::FullSyntax {
                assert!(result.opaque_regions.is_empty(), "{id}");
            }
            assert_valid(id, &source, &result);
        }
    }
}

#[test]
fn m9_frozen_corpus_satisfies_framework_invariants_and_coverage_gate() {
    for (id, dir) in [
        ("c-generated", "tests/fixtures/m9/corpus/c"),
        ("cpp-generated", "tests/fixtures/m9/corpus/cpp"),
        ("java-generated", "tests/fixtures/m9/corpus/java"),
    ] {
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.is_file())
            .collect();
        paths.sort();
        assert_eq!(paths.len(), 12, "{id} frozen corpus size");
        let mut complete = 0usize;
        for path in paths {
            let source = std::fs::read_to_string(&path).unwrap();
            for plan in [
                ParsePlan::FullSyntax,
                ParsePlan::Surface,
                ParsePlan::Outline,
            ] {
                let result = parse(frontend(id), &source, plan, ParseLimits::default()).unwrap();
                assert_valid(id, &source, &result);
                if plan == ParsePlan::FullSyntax {
                    if result.status == ParseStatus::Complete {
                        complete += 1;
                        assert!(result.diagnostics.is_empty());
                    } else {
                        assert!(
                            !result.diagnostics.is_empty(),
                            "{id} {}: incomplete file lacks explicit diagnostics",
                            path.display()
                        );
                    }
                }
            }
        }
        assert!(
            complete >= 9,
            "{id}: frozen corpus Complete {complete}/12 below 9/12 gate"
        );
    }
}

#[test]
fn m9_recovery_is_lossless_explicit_and_reaches_later_declarations() {
    let cases = [
        (
            "c-generated",
            "int broken(void) { return \u{0001}; }\nint later(void) { return 2; }\n",
            c::C_FUNCTION_DEFINITION,
            "later",
        ),
        (
            "cpp-generated",
            "class Broken { void m() { \u{0001} } };\nclass Later {};\n",
            cpp::CPP_CLASS_SPECIFIER,
            "Later",
        ),
        (
            "java-generated",
            "class Broken { void m() { \u{0001} } }\nclass Later { void ok() {} }\n",
            java::JAVA_CLASS_DECLARATION,
            "Later",
        ),
    ];
    for (id, source, later_kind, marker) in cases {
        let result = parse_full(id, source);
        assert_ne!(result.status, ParseStatus::Complete, "{id}");
        assert!(!result.diagnostics.is_empty(), "{id}");
        assert_valid(id, source, &result);
        let later = query(
            &result.tree,
            &SyntaxQuery::single(Pattern::node(later_kind).with_capture("later")),
        );
        assert!(
            later.iter().any(|capture| source
                [capture.span.start as usize..capture.span.end as usize]
                .contains(marker)),
            "{id} must reach later declaration: {later:?}"
        );
    }
}

#[test]
fn m9_incremental_edits_match_fresh_parse_for_all_plans() {
    let cases = [
        (
            "c-generated",
            "int first(void) { return 1; }\nint second(void) { return 2; }\n",
            "second",
            "later",
        ),
        (
            "cpp-generated",
            "class First { void m() { int x = 1; } };\nclass Second { void m() { int y = 2; } };\n",
            "Second",
            "LaterOne",
        ),
        (
            "java-generated",
            "class First { void m() { int x = 1; } }\nclass Second { void m() { int y = 2; } }\n",
            "Second",
            "LaterOne",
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
fn m9_structural_queries_capture_language_nodes_and_ranges() {
    let c_source = "struct Node { int value; };\nint alpha(void) { return 1; }\n";
    let c_result = parse_full("c-generated", c_source);
    assert_valid("c-generated", c_source, &c_result);
    let c_structs = query(
        &c_result.tree,
        &SyntaxQuery::single(Pattern::node(c::C_STRUCT_SPECIFIER).with_capture("item")),
    );
    assert!(c_structs.iter().any(|capture| {
        c_source[capture.span.start as usize..capture.span.end as usize].starts_with("struct Node")
    }));
    let c_fns = query(
        &c_result.tree,
        &SyntaxQuery::single(Pattern::node(c::C_FUNCTION_DEFINITION).with_capture("item")),
    );
    assert!(c_fns.iter().any(|capture| {
        c_source[capture.span.start as usize..capture.span.end as usize].starts_with("int alpha")
    }));

    let cpp_source =
        "namespace demo { template <typename T> class Box { T get() const { return v; } }; }\n";
    let cpp_result = parse_full("cpp-generated", cpp_source);
    assert_valid("cpp-generated", cpp_source, &cpp_result);
    for kind in [cpp::CPP_NAMESPACE_DEFINITION, cpp::CPP_CLASS_SPECIFIER] {
        let captures = query(
            &cpp_result.tree,
            &SyntaxQuery::single(Pattern::node(kind).with_capture("item")),
        );
        assert!(!captures.is_empty());
    }

    let java_source = "class Alpha { void run() { int x = 1; } }\nclass Beta {}\n";
    let java_result = parse_full("java-generated", java_source);
    assert_valid("java-generated", java_source, &java_result);
    let java_classes = query(
        &java_result.tree,
        &SyntaxQuery::single(Pattern::node(java::JAVA_CLASS_DECLARATION).with_capture("item")),
    );
    assert_eq!(java_classes.len(), 2);
    let java_methods = query(
        &java_result.tree,
        &SyntaxQuery::single(Pattern::node(java::JAVA_METHOD_DECLARATION).with_capture("item")),
    );
    assert!(java_methods.iter().any(|capture| {
        java_source[capture.span.start as usize..capture.span.end as usize].contains("void run")
    }));
}
