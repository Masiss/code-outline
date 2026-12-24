#![cfg(feature = "grammar-dev")]

//! Real-world supported fixtures for the generated JavaScript, Python, and Go
//! frontends: full/projection contracts plus incremental edit parity.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::frontends::go as go_lang;
use code_outline::engine::frontends::javascript as js;
use code_outline::engine::frontends::python as py;
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::engine::tree::{GreenChild, GreenNode, lossless_yield};

const JS_SUPPORTED: &str = include_str!("fixtures/real_world/javascript_supported.js");
const JS_MODERN: &str = include_str!("fixtures/real_world/javascript_modern.js");
const JS_GAP: &str = include_str!("fixtures/real_world/javascript_gap.js");
const JS_REMAINING_GAP: &str = include_str!("fixtures/real_world/javascript_remaining_gap.js");
const JS_TEMPLATES: &str = include_str!("fixtures/real_world/javascript_templates.js");
const JS_PATTERNS: &str = include_str!("fixtures/real_world/javascript_patterns.js");
const JS_MODERN2: &str = include_str!("fixtures/real_world/javascript_modern2.js");
const PY_SUPPORTED: &str = include_str!("fixtures/real_world/python_supported.py");
const PY_MODERN: &str = include_str!("fixtures/real_world/python_modern.py");
const PY_FSTRINGS: &str = include_str!("fixtures/real_world/python_fstrings.py");
const PY_MATCH: &str = include_str!("fixtures/real_world/python_match.py");
const PY_MODERN2: &str = include_str!("fixtures/real_world/python_modern2.py");
const PY_GAP: &str = include_str!("fixtures/real_world/python_gap.py");
const PY_CLASS_PATTERNS: &str = include_str!("fixtures/real_world/python_class_patterns.py");
const GO_SUPPORTED: &str = include_str!("fixtures/real_world/go_supported.go");
const GO_FUNCTION_TYPES: &str = include_str!("fixtures/real_world/go_function_types.go");
const GO_GAP: &str = include_str!("fixtures/real_world/go_gap.go");

fn js_generated() -> &'static dyn Frontend {
    find("javascript-generated").expect("generated javascript")
}

fn py_generated() -> &'static dyn Frontend {
    find("python-generated").expect("generated python")
}

fn go_generated() -> &'static dyn Frontend {
    find("go-generated").expect("generated go")
}

fn count_kind(node: &GreenNode, kind: u16) -> usize {
    let mut count = usize::from(node.kind == kind);
    for child in &node.children {
        if let GreenChild::Node { node, .. } = child {
            count += count_kind(node, kind);
        }
    }
    count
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

#[test]
fn real_world_supported_fixtures_keep_complete_lossless_projection_contracts() {
    for (frontend, source) in [
        (js_generated(), JS_SUPPORTED),
        (js_generated(), JS_MODERN),
        (js_generated(), JS_TEMPLATES),
        (js_generated(), JS_PATTERNS),
        (js_generated(), JS_MODERN2),
        (py_generated(), PY_SUPPORTED),
        (py_generated(), PY_MODERN),
        (py_generated(), PY_FSTRINGS),
        (py_generated(), PY_MATCH),
        (py_generated(), PY_MODERN2),
        (go_generated(), GO_SUPPORTED),
    ] {
        let full = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(full.status, ParseStatus::Complete);
        assert!(full.diagnostics.is_empty());
        full.tree.validate_lossless(source).unwrap();
        full.tree.validate_schema(frontend.spec()).unwrap();
        assert_eq!(lossless_yield(&full.tree, source).as_deref(), Some(source));
        for plan in [ParsePlan::Surface, ParsePlan::Outline] {
            let projected = parse(frontend, source, plan, ParseLimits::default()).unwrap();
            assert_eq!(projected.status, ParseStatus::Complete, "{plan:?}");
            assert!(projected.diagnostics.is_empty(), "{plan:?}");
            projected.tree.validate_lossless(source).unwrap();
            projected.tree.validate_schema(frontend.spec()).unwrap();
            assert_eq!(
                lossless_yield(&projected.tree, source).as_deref(),
                Some(source)
            );
            assert!(projected.work.steps <= full.work.steps);
            assert!(projected.work.steps < full.work.steps);
        }
    }
}

#[test]
fn real_world_supported_fixtures_incremental_edits_match_fresh_parse() {
    for (frontend, source, find_text, replacement) in [
        (js_generated(), JS_SUPPORTED, "result += i;", "result -= i;"),
        (js_generated(), JS_MODERN, "retries: 3", "retries: 5"),
        (
            js_generated(),
            JS_MODERN,
            "return seed + 1;",
            "return seed + 2;",
        ),
        (js_generated(), JS_MODERN, "node:fs", "node:path"),
        (
            js_generated(),
            JS_MODERN,
            "for (const entry of items)",
            "for (const entry of allItems)",
        ),
        (js_generated(), JS_MODERN, "...defaults", "...fallback"),
        (
            js_generated(),
            JS_MODERN,
            "const square = (x) => x * x;",
            "const square = (x) => x * x + 1;",
        ),
        (
            js_generated(),
            JS_MODERN2,
            "const { nested: { value: renamed = 2 }, ...rest } = config;",
            "const { nested: { value: renamed = 5 }, ...remaining } = config;",
        ),
        (
            js_generated(),
            JS_MODERN2,
            "function greet(name = \"world\", ...parts) { return name + parts.length; }",
            "function greet(name = \"hi\", ...rest) { return name + rest.length; }",
        ),
        (
            js_generated(),
            JS_TEMPLATES,
            "const summary = `head ${entry} mid ${config.name} tail`;",
            "const summary = `head ${entry} / ${config.name}`;",
        ),
        (
            js_generated(),
            JS_TEMPLATES,
            "`outer ${`inner ${entry}`} end`",
            "`outer ${`inner ${config.name}`} end`",
        ),
        (
            js_generated(),
            JS_TEMPLATES,
            "return `[${value}]`;",
            "return `(${value})`;",
        ),
        (
            py_generated(),
            PY_FSTRINGS,
            "version_label = f\"v{1}\"",
            "version_label = f\"v{2}\"",
        ),
        (
            py_generated(),
            PY_FSTRINGS,
            "simple = f\"{total}: {best}\"",
            "simple = f\"{total}: {total}\"",
        ),
        (
            py_generated(),
            PY_FSTRINGS,
            "f\"outer {f'inner {total}'} end\"",
            "f\"outer {f'inner {best}'} end\"",
        ),
        (
            py_generated(),
            PY_FSTRINGS,
            "formatted = f\"{total:04d}\"",
            "formatted = f\"{best:04d}\"",
        ),
        (
            py_generated(),
            PY_MATCH,
            "if (n := len(items)) > 0:",
            "if (n := len(items)) >= 0:",
        ),
        (
            py_generated(),
            PY_MATCH,
            "values = [(x := 1), x]",
            "values = [(x := 2), x]",
        ),
        (
            py_generated(),
            PY_MODERN2,
            "return f\"{n:{width}} {m!r:>{width}}\"",
            "return f\"{m:{width}} {n!r:>{width}}\"",
        ),
        (
            py_generated(),
            PY_MODERN2,
            "case [first, *rest]:",
            "case [first, *others]:",
        ),
        (
            py_generated(),
            PY_MODERN2,
            "return [item async for item in values]",
            "return [entry async for entry in values]",
        ),
        (
            py_generated(),
            PY_MODERN2,
            "except* ValueError:",
            "except* TypeError:",
        ),
        (
            py_generated(),
            PY_MODERN2,
            "def generic[T](value: T) -> T:",
            "def generic[T](item: T) -> T:",
        ),
        (
            py_generated(),
            PY_MODERN2,
            "type PairAlias[A, B] = tuple[A, B]",
            "type PairAlias[A, B, C] = tuple[A, B, C]",
        ),
        (
            py_generated(),
            PY_SUPPORTED,
            "result = handle.read(value)",
            "result = handle.read(value, 1)",
        ),
        (
            py_generated(),
            PY_MODERN,
            "return await response.text()",
            "return await response.read()",
        ),
        (
            py_generated(),
            PY_MODERN,
            "total, best = 0, None",
            "total, best = 1, 2",
        ),
        (
            py_generated(),
            PY_MODERN,
            "type Pair = tuple[int, int]",
            "type Pair = tuple[str, str]",
        ),
        (
            py_generated(),
            PY_MODERN,
            "return f\"{total}: {best}\"",
            "return f\"{best}: {total}\"",
        ),
        (
            go_generated(),
            GO_SUPPORTED,
            "total += i",
            "total = total + i",
        ),
        (go_generated(), GO_SUPPORTED, "Port: port", "Port: 8080"),
        (go_generated(), GO_SUPPORTED, "\"zero\"", "\"one\""),
        (go_generated(), GO_SUPPORTED, "return a + b", "return a * b"),
        (
            go_generated(),
            GO_SUPPORTED,
            "Name string",
            "Name string\n\tOwner string",
        ),
        (
            go_generated(),
            GO_FUNCTION_TYPES,
            "atEOF bool",
            "atEOF rune",
        ),
        (
            py_generated(),
            PY_CLASS_PATTERNS,
            "Result(value=1 | 2)",
            "Result(value=1 | 3)",
        ),
    ] {
        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            source,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(session.status(), ParseStatus::Complete);
        let start = source.find(find_text).expect("edit anchor") as u32;
        let end = start + find_text.len() as u32;
        let updated = session
            .apply_edit(Edit::new(start, end, replacement))
            .unwrap();
        let new_source = session.source();
        let fresh = parse(
            frontend,
            new_source.as_ref(),
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(updated.status, ParseStatus::Complete);
        assert!(updated.diagnostics.is_empty(), "{:?}", updated.diagnostics);
        assert!(green_trees_equal(&updated.tree.root, &fresh.tree.root));
        updated.tree.validate_lossless(new_source.as_ref()).unwrap();
        updated.tree.validate_schema(frontend.spec()).unwrap();
        assert_eq!(session.last_fallback_reason(), None);
        assert!(updated.work.reused_nodes > 0, "edit anchor: {find_text}");
    }
}

#[test]
fn real_world_modern_js_binds_contextual_constructs_and_projection_cuts() {
    let frontend = js_generated();
    let full = parse(
        frontend,
        JS_MODERN,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(full.status, ParseStatus::Complete);
    assert!(full.diagnostics.is_empty());
    assert_eq!(count_kind(&full.tree.root, js::IMPORT_STATEMENT), 3);
    assert_eq!(count_kind(&full.tree.root, js::EXPORT_STATEMENT), 6);
    assert_eq!(count_kind(&full.tree.root, js::FUNCTION_EXPRESSION), 1);
    assert_eq!(count_kind(&full.tree.root, js::CLASS_EXPRESSION), 1);
    assert_eq!(count_kind(&full.tree.root, js::ARROW_FUNCTION), 2);
    assert_eq!(count_kind(&full.tree.root, js::OBJECT), 3);
    assert_eq!(count_kind(&full.tree.root, js::SPREAD_ELEMENT), 2);
    assert_eq!(count_kind(&full.tree.root, js::PROPERTY), 7);
    assert_eq!(count_kind(&full.tree.root, js::FOR_STATEMENT), 1);
    assert_eq!(count_kind(&full.tree.root, js::OPAQUE_REGION), 0);

    for plan in [ParsePlan::Surface, ParsePlan::Outline] {
        let projected = parse(frontend, JS_MODERN, plan, ParseLimits::default()).unwrap();
        assert_eq!(projected.status, ParseStatus::Complete, "{plan:?}");
        assert!(projected.diagnostics.is_empty(), "{plan:?}");
        projected.tree.validate_lossless(JS_MODERN).unwrap();
        projected.tree.validate_schema(frontend.spec()).unwrap();
        assert_eq!(count_kind(&projected.tree.root, js::OPAQUE_REGION), 5);
        assert_eq!(count_kind(&projected.tree.root, js::IMPORT_STATEMENT), 3);
        assert_eq!(count_kind(&projected.tree.root, js::EXPORT_STATEMENT), 6);
        assert_eq!(count_kind(&projected.tree.root, js::FUNCTION_EXPRESSION), 1);
        assert_eq!(count_kind(&projected.tree.root, js::CLASS_EXPRESSION), 1);
        assert!(projected.work.steps < full.work.steps);
    }
}

#[test]
fn real_world_modern_js_outline_incremental_edits_match_fresh_parse() {
    let frontend = js_generated();
    for (find_text, replacement) in [
        ("retries: 3", "retries: 9"),
        ("return seed + 1;", "return seed * 3;"),
        ("for (const entry of items)", "for (const entry of records)"),
        (
            "normalize(value) { return value; }",
            "normalize(value) { return value + 1; }",
        ),
    ] {
        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::Outline,
            JS_MODERN,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(session.status(), ParseStatus::Complete);
        let start = JS_MODERN.find(find_text).expect("edit anchor") as u32;
        let end = start + find_text.len() as u32;
        let updated = session
            .apply_edit(Edit::new(start, end, replacement))
            .unwrap();
        let new_source = session.source();
        let fresh = parse(
            frontend,
            new_source.as_ref(),
            ParsePlan::Outline,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(updated.status, ParseStatus::Complete);
        assert!(updated.diagnostics.is_empty(), "{:?}", updated.diagnostics);
        assert!(green_trees_equal(&updated.tree.root, &fresh.tree.root));
        updated.tree.validate_lossless(new_source.as_ref()).unwrap();
        updated.tree.validate_schema(frontend.spec()).unwrap();
        assert_eq!(session.last_fallback_reason(), None);
        assert!(updated.work.reused_nodes > 0, "edit anchor: {find_text}");
    }
}

#[test]
fn real_world_modern_js_recovers_malformed_prefix_and_keeps_later_declaration() {
    let frontend = js_generated();
    let malformed = "export const broken = ;\nexport function after() { return 7; }\n";
    let result = parse(
        frontend,
        malformed,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    result.tree.validate_lossless(malformed).unwrap();
    assert_eq!(count_kind(&result.tree.root, js::FUNCTION_DECLARATION), 1);
    assert!(
        result.status != ParseStatus::Complete || !result.diagnostics.is_empty(),
        "malformed modern JS must not be silently Complete"
    );
}

#[test]
fn real_world_modern_python_binds_contextual_type_async_and_projection_cuts() {
    let frontend = py_generated();
    let full = parse(
        frontend,
        PY_MODERN,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(full.status, ParseStatus::Complete);
    assert!(full.diagnostics.is_empty());
    full.tree.validate_lossless(PY_MODERN).unwrap();
    full.tree.validate_schema(frontend.spec()).unwrap();
    assert_eq!(
        count_kind(
            &full.tree.root,
            code_outline::engine::frontends::python::FUNCTION_DEFINITION
        ),
        3
    );
    assert_eq!(
        count_kind(
            &full.tree.root,
            code_outline::engine::frontends::python::LAMBDA
        ),
        0
    );
    assert_eq!(
        count_kind(
            &full.tree.root,
            code_outline::engine::frontends::python::GENERATOR_EXPRESSION
        ),
        1
    );
    for plan in [ParsePlan::Surface, ParsePlan::Outline] {
        let projected = parse(frontend, PY_MODERN, plan, ParseLimits::default()).unwrap();
        assert_eq!(projected.status, ParseStatus::Complete, "{plan:?}");
        assert!(projected.diagnostics.is_empty(), "{plan:?}");
        projected.tree.validate_lossless(PY_MODERN).unwrap();
        projected.tree.validate_schema(frontend.spec()).unwrap();
        assert!(projected.work.steps < full.work.steps);
    }
}

#[test]
fn real_world_modern_python_outline_incremental_edits_match_fresh_parse() {
    let frontend = py_generated();
    for (find_text, replacement) in [
        (
            "async with session.get(url)",
            "async with session.open(url)",
        ),
        ("type Pair = tuple[int, int]", "type Pair = tuple[str, str]"),
        ("total, best = 0, None", "total, best = 3, 4"),
    ] {
        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::Outline,
            PY_MODERN,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(session.status(), ParseStatus::Complete);
        let start = PY_MODERN.find(find_text).expect("edit anchor") as u32;
        let end = start + find_text.len() as u32;
        let updated = session
            .apply_edit(Edit::new(start, end, replacement))
            .unwrap();
        let new_source = session.source();
        let fresh = parse(
            frontend,
            new_source.as_ref(),
            ParsePlan::Outline,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(updated.status, ParseStatus::Complete);
        assert!(updated.diagnostics.is_empty(), "{:?}", updated.diagnostics);
        assert!(green_trees_equal(&updated.tree.root, &fresh.tree.root));
        updated.tree.validate_lossless(new_source.as_ref()).unwrap();
        updated.tree.validate_schema(frontend.spec()).unwrap();
        assert_eq!(session.last_fallback_reason(), None);
        assert!(updated.work.reused_nodes > 0, "edit anchor: {find_text}");
    }
}

#[test]
fn real_world_js_templates_parse_nested_interpolation_and_project_losslessly() {
    let frontend = js_generated();
    let tokens = frontend.tokenize(JS_TEMPLATES);
    assert!(tokens.diagnostics.is_empty(), "{:?}", tokens.diagnostics);
    let template_tokens: Vec<&str> = tokens
        .tokens
        .iter()
        .filter(|token| token.kind == js::TOK_TEMPLATE)
        .map(|token| token.text(JS_TEMPLATES))
        .collect();
    assert!(
        template_tokens
            .iter()
            .any(|text| text.starts_with('`') && text.ends_with("${")),
        "{template_tokens:?}"
    );
    assert!(
        template_tokens
            .iter()
            .any(|text| text.starts_with('}') && text.ends_with("${")),
        "{template_tokens:?}"
    );
    assert!(
        template_tokens
            .iter()
            .any(|text| text.starts_with('}') && text.ends_with('`')),
        "{template_tokens:?}"
    );
    let full = parse(
        frontend,
        JS_TEMPLATES,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(full.status, ParseStatus::Complete);
    assert!(full.diagnostics.is_empty());
    assert_eq!(count_kind(&full.tree.root, js::TEMPLATE_LITERAL), 7);
    assert_eq!(count_kind(&full.tree.root, js::OPAQUE_REGION), 0);
    full.tree.validate_lossless(JS_TEMPLATES).unwrap();
    full.tree.validate_schema(frontend.spec()).unwrap();
    assert_eq!(
        lossless_yield(&full.tree, JS_TEMPLATES).as_deref(),
        Some(JS_TEMPLATES)
    );
    for plan in [ParsePlan::Surface, ParsePlan::Outline] {
        let projected = parse(frontend, JS_TEMPLATES, plan, ParseLimits::default()).unwrap();
        assert_eq!(projected.status, ParseStatus::Complete, "{plan:?}");
        assert!(projected.diagnostics.is_empty(), "{plan:?}");
        projected.tree.validate_lossless(JS_TEMPLATES).unwrap();
        projected.tree.validate_schema(frontend.spec()).unwrap();
        assert!(projected.work.steps < full.work.steps);
    }
    for (find_text, replacement) in [
        (
            "`head ${entry} mid ${config.name} tail`",
            "`head ${entry} / ${config.name} end`",
        ),
        (
            "`outer ${`inner ${entry}`} end`",
            "`outer ${`inner ${config.name}`}`",
        ),
        ("return `[${value}]`;", "return `(${value})`;"),
    ] {
        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::Outline,
            JS_TEMPLATES,
            ParseLimits::default(),
        )
        .unwrap();
        let start = JS_TEMPLATES.find(find_text).expect("template edit anchor") as u32;
        let end = start + find_text.len() as u32;
        let updated = session
            .apply_edit(Edit::new(start, end, replacement))
            .unwrap();
        let new_source = session.source();
        let fresh = parse(
            frontend,
            new_source.as_ref(),
            ParsePlan::Outline,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(updated.status, ParseStatus::Complete, "{replacement}");
        assert!(updated.diagnostics.is_empty(), "{:?}", updated.diagnostics);
        assert!(green_trees_equal(&updated.tree.root, &fresh.tree.root));
        updated.tree.validate_lossless(new_source.as_ref()).unwrap();
        updated.tree.validate_schema(frontend.spec()).unwrap();
        assert_eq!(session.last_fallback_reason(), None);
        assert!(updated.work.reused_nodes > 0, "edit anchor: {find_text}");
    }
}

#[test]
fn real_world_python_fstrings_parse_nested_interpolation_and_project_losslessly() {
    let frontend = py_generated();
    let tokens = frontend.tokenize(PY_FSTRINGS);
    assert!(tokens.diagnostics.is_empty(), "{:?}", tokens.diagnostics);
    let string_tokens: Vec<&str> = tokens
        .tokens
        .iter()
        .filter(|token| token.kind == py::TOK_STRING)
        .map(|token| token.text(PY_FSTRINGS))
        .collect();
    assert!(
        string_tokens
            .iter()
            .any(|text| text.starts_with('f') && text.ends_with('{')),
        "{string_tokens:?}"
    );
    assert!(
        string_tokens
            .iter()
            .any(|text| text.starts_with(':') || text.starts_with('}') || text.starts_with('!')),
        "{string_tokens:?}"
    );
    for plan in [
        ParsePlan::FullSyntax,
        ParsePlan::Surface,
        ParsePlan::Outline,
    ] {
        let out = parse(frontend, PY_FSTRINGS, plan, ParseLimits::default()).unwrap();
        assert_eq!(out.status, ParseStatus::Complete, "{plan:?}");
        assert!(
            out.diagnostics.is_empty(),
            "{plan:?}: {:?}",
            out.diagnostics
        );
        out.tree.validate_lossless(PY_FSTRINGS).unwrap();
        out.tree.validate_schema(frontend.spec()).unwrap();
        assert_eq!(
            lossless_yield(&out.tree, PY_FSTRINGS).as_deref(),
            Some(PY_FSTRINGS)
        );
        assert!(count_kind(&out.tree.root, 75) > 0);
    }
    for (find_text, replacement) in [
        (
            "simple = f\"{total}: {best}\"",
            "simple = f\"{total}: {total}\"",
        ),
        (
            "f\"outer {f'inner {total}'} end\"",
            "f\"outer {f'inner {best}'} end\"",
        ),
        (
            "formatted = f\"{total:04d}\"",
            "formatted = f\"{best:04d}\"",
        ),
        ("literal {{brace}}", "literal {{marker}}"),
    ] {
        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::Outline,
            PY_FSTRINGS,
            ParseLimits::default(),
        )
        .unwrap();
        let start = PY_FSTRINGS
            .find(find_text)
            .expect("Python f-string edit anchor") as u32;
        let end = start + find_text.len() as u32;
        let updated = session
            .apply_edit(Edit::new(start, end, replacement))
            .unwrap();
        let new_source = session.source();
        let fresh = parse(
            frontend,
            new_source.as_ref(),
            ParsePlan::Outline,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(updated.status, ParseStatus::Complete, "{replacement}");
        assert!(updated.diagnostics.is_empty(), "{:?}", updated.diagnostics);
        assert!(green_trees_equal(&updated.tree.root, &fresh.tree.root));
        updated.tree.validate_lossless(new_source.as_ref()).unwrap();
        updated.tree.validate_schema(frontend.spec()).unwrap();
        assert_eq!(session.last_fallback_reason(), None);
        assert!(updated.work.reused_nodes > 0, "edit anchor: {find_text}");
    }
}

#[test]
fn real_world_gap_fixtures_remain_lossless_and_explicit() {
    let js = parse(
        js_generated(),
        JS_GAP,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(js.tree.validate_lossless(JS_GAP).is_ok());
    assert_eq!(js.status, ParseStatus::Complete);
    assert!(js.diagnostics.is_empty());
    let remaining = parse(
        js_generated(),
        JS_REMAINING_GAP,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(remaining.tree.validate_lossless(JS_REMAINING_GAP).is_ok());
    assert!(
        remaining.status != ParseStatus::Complete || !remaining.diagnostics.is_empty(),
        "JSX/TypeScript remains an explicit gap"
    );

    let py = parse(
        py_generated(),
        PY_GAP,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(py.tree.validate_lossless(PY_GAP).is_ok());
    assert!(py.status != ParseStatus::Complete || !py.diagnostics.is_empty());

    let go_result = parse(
        go_generated(),
        GO_GAP,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(go_result.tree.validate_lossless(GO_GAP).is_ok());
    assert!(go_result.status != ParseStatus::Complete || !go_result.diagnostics.is_empty());
}

#[test]
fn real_world_go_declaration_inventory_matches_supported_fixture() {
    let result = parse(
        go_generated(),
        GO_SUPPORTED,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.diagnostics.is_empty());
    assert_eq!(count_kind(&result.tree.root, go_lang::PACKAGE_CLAUSE), 1);
    assert_eq!(count_kind(&result.tree.root, go_lang::IMPORT_SPEC), 1);
    assert_eq!(count_kind(&result.tree.root, go_lang::CONST_SPEC), 1);
    assert_eq!(count_kind(&result.tree.root, go_lang::VAR_SPEC), 2);
    assert_eq!(count_kind(&result.tree.root, go_lang::TYPE_SPEC), 3);
    assert_eq!(count_kind(&result.tree.root, go_lang::STRUCT_TYPE), 1);
    assert_eq!(count_kind(&result.tree.root, go_lang::INTERFACE_TYPE), 1);
    assert_eq!(
        count_kind(&result.tree.root, go_lang::FUNCTION_DECLARATION),
        1
    );
    assert_eq!(
        count_kind(&result.tree.root, go_lang::METHOD_DECLARATION),
        1
    );
    assert_eq!(count_kind(&result.tree.root, go_lang::COMPOSITE_LITERAL), 2);
    assert_eq!(count_kind(&result.tree.root, go_lang::FOR_STATEMENT), 2);
    assert_eq!(count_kind(&result.tree.root, go_lang::SWITCH_STATEMENT), 1);
}

#[test]
fn go_function_type_signatures_keep_complete_lossless_projection_contracts() {
    let frontend = go_generated();
    let full = parse(
        frontend,
        GO_FUNCTION_TYPES,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(full.status, ParseStatus::Complete);
    assert!(full.diagnostics.is_empty(), "{:?}", full.diagnostics);
    full.tree.validate_lossless(GO_FUNCTION_TYPES).unwrap();
    full.tree.validate_schema(frontend.spec()).unwrap();
    assert_eq!(
        lossless_yield(&full.tree, GO_FUNCTION_TYPES).as_deref(),
        Some(GO_FUNCTION_TYPES)
    );
    assert_eq!(count_kind(&full.tree.root, go_lang::TYPE_SPEC), 5);
    assert_eq!(count_kind(&full.tree.root, go_lang::FUNCTION_TYPE), 7);

    let declarations = full
        .tree
        .walk()
        .filter_map(|item| match item {
            code_outline::engine::tree::WalkItem::Node {
                kind: go_lang::TYPE_SPEC,
                span,
                ..
            } => Some(&GO_FUNCTION_TYPES[span.start as usize..span.end as usize]),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(declarations.len(), 5);
    assert!(declarations[0].starts_with("SplitFunc func(data []byte, atEOF bool)"));
    assert!(declarations[1].starts_with("WalkDirFunc func(path string, d DirEntry, err error)"));
    assert!(declarations[2].starts_with("FilterFunc func(int, string, ...byte)"));
    assert!(declarations[3].starts_with("NestedFunc func(func(int) error)"));
    assert!(declarations[4].starts_with("HandlerSet struct"));

    for plan in [ParsePlan::Surface, ParsePlan::Outline] {
        let projected = parse(frontend, GO_FUNCTION_TYPES, plan, ParseLimits::default()).unwrap();
        assert_eq!(projected.status, ParseStatus::Complete, "{plan:?}");
        assert!(
            projected.diagnostics.is_empty(),
            "{:?}",
            projected.diagnostics
        );
        projected.tree.validate_lossless(GO_FUNCTION_TYPES).unwrap();
        projected.tree.validate_schema(frontend.spec()).unwrap();
        assert_eq!(
            lossless_yield(&projected.tree, GO_FUNCTION_TYPES).as_deref(),
            Some(GO_FUNCTION_TYPES)
        );
        assert_eq!(count_kind(&projected.tree.root, go_lang::TYPE_SPEC), 5);
        assert!(count_kind(&projected.tree.root, go_lang::FUNCTION_TYPE) >= 4);
    }
}

#[test]
fn generated_go_full_syntax_has_no_opaque_regions_to_collect() {
    let frontend = go_generated();
    assert!(!frontend.may_produce_opaque_regions(ParsePlan::FullSyntax));
    assert!(frontend.may_produce_opaque_regions(ParsePlan::Surface));
    assert!(frontend.may_produce_opaque_regions(ParsePlan::Outline));

    for source in [GO_SUPPORTED, GO_FUNCTION_TYPES, GO_GAP] {
        let result = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert!(
            result.opaque_regions.is_empty(),
            "unexpected opaque regions for source: {source}"
        );
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
    }
}

#[test]
fn python_generated_class_patterns_keep_complete_lossless_projection_contracts() {
    let frontend = py_generated();
    let full = parse(
        frontend,
        PY_CLASS_PATTERNS,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(full.status, ParseStatus::Complete);
    assert!(full.diagnostics.is_empty(), "{:?}", full.diagnostics);
    full.tree.validate_lossless(PY_CLASS_PATTERNS).unwrap();
    full.tree.validate_schema(frontend.spec()).unwrap();
    assert_eq!(
        lossless_yield(&full.tree, PY_CLASS_PATTERNS).as_deref(),
        Some(PY_CLASS_PATTERNS)
    );
    let class_kind = frontend
        .spec()
        .node_kinds
        .iter()
        .find(|kind| kind.name == "generated_pattern_class")
        .expect("class pattern node kind")
        .id;
    assert_eq!(count_kind(&full.tree.root, class_kind), 8);

    let ranges = full
        .tree
        .walk()
        .filter_map(|item| match item {
            code_outline::engine::tree::WalkItem::Node { kind, span, .. } if kind == class_kind => {
                Some(&PY_CLASS_PATTERNS[span.start as usize..span.end as usize])
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(ranges.len(), 8);
    assert!(ranges.contains(&"Point(x, y)"));
    assert!(ranges.contains(&"Result(value=1 | 2)"));
    assert!(ranges.contains(&r#"model.Event(name=label, payload={"id": event_id})"#));

    for plan in [ParsePlan::Surface, ParsePlan::Outline] {
        let projected = parse(frontend, PY_CLASS_PATTERNS, plan, ParseLimits::default()).unwrap();
        assert_eq!(projected.status, ParseStatus::Complete, "{plan:?}");
        assert!(
            projected.diagnostics.is_empty(),
            "{:?}",
            projected.diagnostics
        );
        projected.tree.validate_lossless(PY_CLASS_PATTERNS).unwrap();
        projected.tree.validate_schema(frontend.spec()).unwrap();
        assert_eq!(
            lossless_yield(&projected.tree, PY_CLASS_PATTERNS).as_deref(),
            Some(PY_CLASS_PATTERNS)
        );
    }
}
