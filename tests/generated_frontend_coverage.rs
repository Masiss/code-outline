#![cfg(feature = "grammar-dev")]

//! Representative real-world syntax coverage for both generated frontends
//! (JavaScript and Python subsets), including recovery, lossless/schema
//! invariants and projection cuts on the expanded grammars.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::frontends::{javascript, python};
use code_outline::engine::query::{Pattern, SyntaxQuery, query};
use code_outline::engine::registry::find;
use code_outline::engine::tree::{WalkItem, lossless_yield};

#[allow(dead_code)]
#[path = "../examples/core_perf_probe/alloc.rs"]
mod alloc;

fn js_generated() -> &'static dyn Frontend {
    find("javascript-generated").expect("generated javascript")
}

fn py_generated() -> &'static dyn Frontend {
    find("python-generated").expect("generated python")
}

const JS_SOURCES: &[&str] = &[
    "let total = 0;\nfor (let i = 0; i < 10; i++) { total += i; if (total > 20) { break; } else { continue; } }\n",
    "let i = 0;\ndo { i++; } while (i < 3);\n",
    "switch (x) { case 1: y = 2; break; case 2: y = 3; default: y = 0; }\n",
    "function risky(x) { if (x < 0) { throw new Error(x); } return x; }\ntry { risky(1); } catch (err) { y = err; } finally { done = true; }\n",
    "const f = x => x + 1;\nconst g = x => { return x * 2; };\nconst h = () => 42;\nlet z = typeof f(1);\nlet w = void 0;\n",
    "let a = 1;\nlet b = a > 0 ? a + 1 : a - 1;\na += 2; a -= 1; a *= 3; a /= 2; a %= 2;\na++; --a;\n",
    "let empty = [];\nlet nested = [[1, 2], [3]];\nlet arrowCall = [1, 2].length;\nobj.call(a, b, obj.x[0]);\n",
    "const pattern = /ab+c/gi;\nconst matches = pattern.test(input);\n",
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
    "def pair(a, b = 2):\n    return a, b + 1\n\n@trace\n@tag(1)\ndef wrapped(x):\n    return lambda y: x + y\n\nclass Holder:\n    @mark\n    def run(self, value):\n        return value\n",
];

fn assert_clean_sources(frontend: &dyn Frontend, sources: &[&str]) {
    for source in sources {
        let result = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap_or_else(|error| panic!("{source:?}: {error:?}"));
        assert_eq!(result.status, ParseStatus::Complete, "{source:?}");
        assert!(result.diagnostics.is_empty(), "{source:?}");
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
        assert_eq!(
            lossless_yield(&result.tree, source).as_deref(),
            Some(*source),
            "{source:?}"
        );
    }
}

#[test]
fn generated_js_and_python_expanded_corpora_parse_completely_and_losslessly() {
    assert_clean_sources(js_generated(), JS_SOURCES);
    assert_clean_sources(py_generated(), PY_SOURCES);
}

#[test]
fn generated_python_parses_single_line_compound_suites() {
    let source =
        "if enabled: pass\nelse: result = 1\nclass Empty: pass\ndef value(): return 1\nlater = 2\n";
    let result = parse(
        py_generated(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(
        result.status,
        ParseStatus::Complete,
        "{:?}",
        result.diagnostics
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    result.tree.validate_lossless(source).unwrap();
    result.tree.validate_schema(py_generated().spec()).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
    assert_eq!(
        query(
            &result.tree,
            &SyntaxQuery::single(Pattern::node(python::CLASS_DEFINITION).with_capture("class")),
        )
        .len(),
        1
    );
    assert_eq!(
        query(
            &result.tree,
            &SyntaxQuery::single(Pattern::node(python::FUNCTION_DEFINITION).with_capture("fn")),
        )
        .len(),
        1
    );
}

#[test]
fn expanded_grammars_still_recover_malformed_input_and_reach_later_declarations() {
    let js_bad = "function broken(x) { let a = x + ;\nlet later = 2;\n";
    let js_result = parse(
        js_generated(),
        js_bad,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(js_result.status.is_success(), "{:?}", js_result.status);
    js_result.tree.validate_lossless(js_bad).unwrap();

    let py_bad = "def broken(:\n    pass\nx = 1\n";
    let py_result = parse(
        py_generated(),
        py_bad,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(py_result.status.is_success(), "{:?}", py_result.status);
    py_result.tree.validate_lossless(py_bad).unwrap();
    assert!(!py_result.diagnostics.is_empty() || py_result.status == ParseStatus::Recovered);
}

#[test]
fn generated_js_projection_collapses_function_and_method_bodies_losslessly() {
    let source = "function alpha(a) { const hidden = a + 1; return hidden; }\nclass Beta {\n  method(x) { return x * 2; }\n}\nconst outer = 3;\n";
    let full = parse(
        js_generated(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    for plan in [ParsePlan::Surface, ParsePlan::Outline] {
        let selective = parse(js_generated(), source, plan, ParseLimits::default()).unwrap();
        assert_eq!(selective.status, ParseStatus::Complete, "{plan:?}");
        selective.tree.validate_lossless(source).unwrap();
        selective
            .tree
            .validate_schema(js_generated().spec())
            .unwrap();
        assert_eq!(
            lossless_yield(&selective.tree, source).as_deref(),
            Some(source)
        );
        assert!(selective.work.steps <= full.work.steps);
        let opaque = query(
            &selective.tree,
            &SyntaxQuery::single(Pattern::node(javascript::OPAQUE_REGION).with_capture("opaque")),
        );
        assert!(opaque.len() >= 2, "{plan:?} opaque={}", opaque.len());
    }
}

#[test]
fn generated_python_reaches_dataclasses_declarations_after_inline_suite() {
    let source = include_str!("fixtures/m6/corpus/python/containers-api/dataclasses.py");
    let result = parse(
        py_generated(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(result.status.is_success(), "{:?}", result.status);
    result.tree.validate_lossless(source).unwrap();
    result.tree.validate_schema(py_generated().spec()).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );

    let frozen_start = u32::try_from(source.find("class FrozenInstanceError").unwrap()).unwrap();
    let later_function_start = u32::try_from(source.find("def _tuple_str").unwrap()).unwrap();
    assert!(result.tree.walk().any(|item| matches!(
        item,
        WalkItem::Node { kind, span, .. }
            if kind == python::CLASS_DEFINITION && span.start == frozen_start
    )));
    assert!(result.tree.walk().any(|item| matches!(
        item,
        WalkItem::Node { kind, span, .. }
            if kind == python::FUNCTION_DEFINITION && span.start == later_function_start
    )));
}

#[test]
fn generated_python_projection_handles_expanded_suites_and_class_descend() {
    let source = "def alpha(a):\n    x = a + 1\n    return x\n\n@trace\nclass Beta:\n    value = 1\n    @mark\n    def method(self, x):\n        return x * 2\n\nclass Empty:\n    pass\n\n@first\n@second\ndef wrapped(x):\n    return lambda y: x + y\n\nouter = 3\n";
    let full = parse(
        py_generated(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    for plan in [ParsePlan::Surface, ParsePlan::Outline] {
        let selective = parse(py_generated(), source, plan, ParseLimits::default()).unwrap();
        assert_eq!(selective.status, ParseStatus::Complete, "{plan:?}");
        selective.tree.validate_lossless(source).unwrap();
        selective
            .tree
            .validate_schema(py_generated().spec())
            .unwrap();
        assert_eq!(
            lossless_yield(&selective.tree, source).as_deref(),
            Some(source)
        );
        assert!(selective.work.steps <= full.work.steps);
        let opaque = query(
            &selective.tree,
            &SyntaxQuery::single(Pattern::node(python::OPAQUE_REGION).with_capture("opaque")),
        );
        assert!(opaque.len() >= 2, "{plan:?} opaque={}", opaque.len());
        let functions = query(
            &selective.tree,
            &SyntaxQuery::single(Pattern::node(python::FUNCTION_DEFINITION).with_capture("fn")),
        );
        assert!(
            functions.len() >= 2,
            "{plan:?} functions={}",
            functions.len()
        );
    }
}

#[test]
#[ignore = "manual shared-host generated JavaScript vs procedural timing baseline"]
fn measure_generated_js_vs_procedural() {
    use std::hint::black_box;
    use std::time::Instant;
    const RUNS: usize = 32;
    let unit = JS_SOURCES.join("");
    let generated = js_generated();
    let procedural = find("javascript").expect("procedural javascript");
    for repeat in [1usize, 16] {
        let source = unit.repeat(repeat);
        for _ in 0..4 {
            black_box(parse(
                generated,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            ))
            .unwrap();
            black_box(parse(
                procedural,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            ))
            .unwrap();
        }
        let before_generated = alloc::snapshot();
        let started = Instant::now();
        for _ in 0..RUNS {
            black_box(parse(
                generated,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            ))
            .unwrap();
        }
        let generated_ns = started.elapsed().as_nanos() / RUNS as u128;
        let after_generated = alloc::snapshot();
        let before_procedural = alloc::snapshot();
        let started = Instant::now();
        for _ in 0..RUNS {
            black_box(parse(
                procedural,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            ))
            .unwrap();
        }
        let procedural_ns = started.elapsed().as_nanos() / RUNS as u128;
        let after_procedural = alloc::snapshot();
        eprintln!(
            "javascript_generated_perf source_bytes={} runs={RUNS} generated_ns={generated_ns} procedural_ns={procedural_ns} ratio={:.4} generated_allocated_bytes={} procedural_allocated_bytes={} generated_peak_extra_bytes={} procedural_peak_extra_bytes={}",
            source.len(),
            generated_ns as f64 / procedural_ns.max(1) as f64,
            after_generated
                .total_allocated_bytes
                .saturating_sub(before_generated.total_allocated_bytes)
                / RUNS as u64,
            after_procedural
                .total_allocated_bytes
                .saturating_sub(before_procedural.total_allocated_bytes)
                / RUNS as u64,
            after_generated
                .peak_bytes
                .saturating_sub(before_generated.live_bytes),
            after_procedural
                .peak_bytes
                .saturating_sub(before_procedural.live_bytes)
        );
    }
}

use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::engine::tree::{GreenChild, GreenNode};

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

fn assert_projection_corpus_contract(frontend: &dyn Frontend, sources: &[&str]) {
    let source = sources.join("");
    let full = parse(
        frontend,
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(full.status, ParseStatus::Complete);
    let token_count = frontend.tokenize(&source).tokens.len();
    for plan in [ParsePlan::Surface, ParsePlan::Outline] {
        let projected = parse(frontend, &source, plan, ParseLimits::default()).unwrap();
        assert_eq!(projected.status, ParseStatus::Complete, "{plan:?}");
        assert!(
            projected.diagnostics.is_empty(),
            "{plan:?} diagnostics={:?}",
            projected.diagnostics
        );
        projected.tree.validate_lossless(&source).unwrap();
        projected.tree.validate_schema(frontend.spec()).unwrap();
        assert_eq!(
            lossless_yield(&projected.tree, &source).as_deref(),
            Some(source.as_str()),
            "{plan:?}"
        );
        assert_eq!(
            projected.tree.root.token_count as usize, token_count,
            "{plan:?} projection tree must retain exact source token count"
        );
        assert!(
            projected.work.steps <= full.work.steps,
            "{plan:?} projected={} full={}",
            projected.work.steps,
            full.work.steps
        );
    }
}

#[test]
fn expanded_projection_corpora_preserve_complete_contract_and_token_inventory() {
    assert_projection_corpus_contract(js_generated(), JS_SOURCES);
    assert_projection_corpus_contract(py_generated(), PY_SOURCES);
    assert_projection_corpus_contract(
        py_generated(),
        &[
            "def checked(x):\n    if x == 0:\n        if x < 0:\n            raise ValueError\n        raise\n    return x\n",
            "with open() as handle, lock:\n    x = handle\n",
        ],
    );
}

#[test]
fn expanded_outline_sessions_match_fresh_projection_and_reuse_unchanged_items() {
    for (frontend, base, tail, body_find, body_replace, tail_find, tail_replace) in [
        (
            js_generated(),
            JS_SOURCES.join(""),
            "const tail = 1;\n",
            "return x;",
            "return x + 1;",
            "tail = 1;",
            "tail = 40 + 2;",
        ),
        (
            py_generated(),
            PY_SOURCES.join(""),
            "tail = 1\n",
            "raise ValueError",
            "raise ValueError(\"bad\")",
            "tail = 1",
            "tail = 40 + 2",
        ),
    ] {
        let source = format!("{base}{tail}");
        for (find, replacement) in [(body_find, body_replace), (tail_find, tail_replace)] {
            let mut session = IncrementalSession::open(
                frontend,
                ParsePlan::Outline,
                &source,
                ParseLimits::default(),
            )
            .unwrap();
            let fresh = parse(
                frontend,
                &source,
                ParsePlan::Outline,
                ParseLimits::default(),
            )
            .unwrap();
            assert_eq!(session.status(), ParseStatus::Complete);
            assert_eq!(session.status(), fresh.status);
            assert!(green_trees_equal(&session.tree().root, &fresh.tree.root));
            let start = source.find(find).expect("edit anchor") as u32;
            let end = start + find.len() as u32;
            let updated = session
                .apply_edit(Edit::new(start, end, replacement))
                .unwrap();
            let new_source = session.source();
            let fresh_new = parse(
                frontend,
                &new_source,
                ParsePlan::Outline,
                ParseLimits::default(),
            )
            .unwrap();
            assert_eq!(updated.status, ParseStatus::Complete);
            assert!(updated.diagnostics.is_empty(), "{:?}", updated.diagnostics);
            assert_eq!(updated.diagnostics, fresh_new.diagnostics);
            assert!(green_trees_equal(&updated.tree.root, &fresh_new.tree.root));
            updated.tree.validate_lossless(new_source.as_ref()).unwrap();
            assert_eq!(
                updated.tree.root.token_count,
                frontend.tokenize(new_source.as_ref()).tokens.len() as u32
            );
            assert_eq!(session.last_fallback_reason(), None);
            assert!(
                updated.work.reused_nodes > 0,
                "unchanged outline items should be reused"
            );
            session.reset_incremental_state();
        }
    }
}

#[test]
fn generated_frontends_cover_added_capability_families_and_incremental_parity() {
    let go_generated = || find("go-generated").expect("generated go");
    let js = "const arrow = (x) => x + 1;\nmodule.exports = async (a) => { return a; };\nclass Service extends Base {\n  static description = 'svc';\n  static declared;\n  #state = 0;\n  async run(args) { return args; }\n  static async load(x) { return x; }\n  get value() { return this.#state; }\n  set value(v) { this.#state = v; }\n  static get version() { return 1; }\n  static set version(v) { return v; }\n}\nconst keyed = { [key]: 1 };\ntry { run(); } catch { fallback(); }\ntry { run(); } catch (e) { throw e; } finally { done(); }\n";
    let py = "from pkg import (a, b,)\nclass C:\n    def __init__(self, x: int = 1, *, y: int = 2, **kw: str) -> None:\n        self.x = x\n        items: list[int] = [x, y,]\n        self.items = items\n        self.items[0] += 1\n        obj.attr = kw\ndef f(a, /, b=1, *args, c, **kwargs):\n    while (n := len(args)) > 0:\n        c = c - 1\n    return a if b else c\nvalues = {1, 2,}\ngen = consume(v for v in values)\n";
    let go = "package p\n\ntype Reader struct {\n    *io.LimitedReader\n    ch chan int\n    send chan<- string\n    fn func(int) int\n}\n\ntype Handler interface {\n    io.Reader\n    Handle(x int) error\n}\n\nfunc run(r *Reader) int { return r.fn(1) }\n";
    for (frontend, source) in [
        (js_generated(), js),
        (py_generated(), py),
        (go_generated(), go),
    ] {
        let full = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(full.status, ParseStatus::Complete, "{:?}", full.diagnostics);
        assert!(full.diagnostics.is_empty(), "{:?}", full.diagnostics);
        full.tree.validate_lossless(source).unwrap();
        full.tree.validate_schema(frontend.spec()).unwrap();
        assert_eq!(lossless_yield(&full.tree, source).as_deref(), Some(source));
        for item in full.tree.walk() {
            if let WalkItem::Node { span, .. } = item {
                let start = span.start as usize;
                let end = span.end as usize;
                assert!(start <= end && end <= source.len());
                assert!(source.is_char_boundary(start) && source.is_char_boundary(end));
            }
        }
        let outline = parse(frontend, source, ParsePlan::Outline, ParseLimits::default()).unwrap();
        assert_eq!(
            outline.status,
            ParseStatus::Complete,
            "{:?}",
            outline.diagnostics
        );
        assert!(outline.diagnostics.is_empty(), "{:?}", outline.diagnostics);
        outline.tree.validate_lossless(source).unwrap();
        outline.tree.validate_schema(frontend.spec()).unwrap();
        assert_eq!(
            lossless_yield(&outline.tree, source).as_deref(),
            Some(source)
        );
    }

    for (frontend, source, anchor, replacement) in [
        (
            js_generated(),
            js,
            "const arrow = (x) => x + 1;",
            "const arrow = (x) => x + 2;",
        ),
        (
            py_generated(),
            py,
            "return a if b else c",
            "return a if b else c + 1",
        ),
        (go_generated(), go, "return r.fn(1)", "return r.fn(2)"),
    ] {
        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            source,
            ParseLimits::default(),
        )
        .unwrap();
        let start = source.find(anchor).expect("edit anchor") as u32;
        let end = start + anchor.len() as u32;
        let updated = session
            .apply_edit(Edit::new(start, end, replacement))
            .unwrap();
        let new_source = session.source();
        let fresh = parse(
            frontend,
            &new_source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(updated.status, ParseStatus::Complete);
        assert!(updated.diagnostics.is_empty(), "{:?}", updated.diagnostics);
        assert_eq!(updated.diagnostics, fresh.diagnostics);
        assert!(green_trees_equal(&updated.tree.root, &fresh.tree.root));
        updated.tree.validate_lossless(&new_source).unwrap();
        updated.tree.validate_schema(frontend.spec()).unwrap();
        assert_eq!(session.last_fallback_reason(), None);
    }
}

#[test]
fn cpp_large_namespace_with_control_flow_parses_without_pending_branch_buildup() {
    let frontend = find("cpp-generated").expect("cpp generated frontend");
    let mut source = String::from("namespace N {\n");
    for index in 0..80 {
        source.push_str(&format!(
            "int f{index}(int x) {{\n    if (x > {index}) {{ return x; }}\n    while (x > 0) {{ x = x - 1; }}\n    return 0;\n}}\n"
        ));
    }
    source.push_str("}\n");
    let parsed = parse(
        frontend,
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("parse");
    assert_eq!(
        parsed.status,
        ParseStatus::Complete,
        "{:?}",
        parsed.diagnostics
    );
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    parsed.tree.validate_lossless(&source).unwrap();
    parsed.tree.validate_schema(frontend.spec()).unwrap();
    assert_eq!(
        lossless_yield(&parsed.tree, &source).as_deref(),
        Some(source.as_str())
    );
}

fn assert_localized_edit_matches_fresh(
    frontend: &dyn Frontend,
    source: &str,
    at: usize,
    replacement: &str,
) -> code_outline::engine::frontend::CoreParseResult {
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let edit = Edit::new(at as u32, at as u32, replacement.to_owned());
    let after = edit.apply(source).unwrap();
    let result = session.apply_edit(edit).unwrap();
    let fresh = parse(
        frontend,
        &after,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, fresh.status);
    assert_eq!(result.diagnostics, fresh.diagnostics);
    assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
    assert_eq!(session.last_fallback_reason(), None);
    result
}

#[test]
fn generated_validation_findings_localize_with_fresh_tree_shape() {
    for id in ["c-generated", "cpp-generated"] {
        let frontend = find(id).expect("generated frontend");
        let source = "int alpha(void) { return 1; }\nint beta(void) { return 2; }\n";
        let at = source.find("int beta").unwrap();
        let inserted = assert_localized_edit_matches_fresh(frontend, source, at, "\n@@@\n");
        assert_eq!(inserted.status, ParseStatus::Recovered);
        assert!(!inserted.diagnostics.is_empty());

        let edited = Edit::new(at as u32, at as u32, "\n@@@\n".to_owned())
            .apply(source)
            .unwrap();
        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            &edited,
            ParseLimits::default(),
        )
        .unwrap();
        let remove = Edit::new(at as u32, (at + 5) as u32, String::new());
        let repaired = remove.apply(&edited).unwrap();
        let result = session.apply_edit(remove).unwrap();
        let fresh = parse(
            frontend,
            &repaired,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(result.status, fresh.status);
        assert_eq!(result.diagnostics, fresh.diagnostics);
        assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
        assert_eq!(session.last_fallback_reason(), None);
        assert_eq!(result.status, ParseStatus::Complete);
    }

    let c = find("c-generated").expect("c generated frontend");
    let source = "int f(void) { return 1; }\n";
    let at = source.find("; }").unwrap();
    let result = assert_localized_edit_matches_fresh(c, source, at, "[");
    assert_eq!(result.status, ParseStatus::Recovered);
    assert!(!result.diagnostics.is_empty());
}
