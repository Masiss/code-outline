use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::query_text::{CompiledQuery, QueryError, QueryLimits};
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::{Edit, EngineSpan as Span};
use code_outline::engine::tree::lossless_yield;

fn js() -> &'static dyn Frontend {
    find("javascript").expect("javascript frontend")
}

fn parse_js(source: &str) -> code_outline::engine::frontend::CoreParseResult {
    parse(js(), source, ParsePlan::FullSyntax, ParseLimits::default()).expect("parse")
}

#[test]
fn query_step_budget_is_request_wide() {
    let source = "let a=1;\nfunction f(x) { return x; }\n";
    let result = parse_js(source);
    let query = CompiledQuery::compile(js().spec(), "_ @x").expect("compile");
    let error = query
        .execute(
            &result.tree,
            source,
            None,
            QueryLimits {
                max_steps: 1,
                max_captures: 1000,
            },
        )
        .unwrap_err();
    assert!(matches!(error, QueryError::LimitExceeded("step budget")));
}

#[test]
fn query_range_walk_prunes_and_keeps_containment_semantics() {
    let source = "function add(a) { return a; }\nfunction sub(b) { return b; }\n";
    let result = parse_js(source);
    let first_line_end = source.find('\n').unwrap() as u32;
    let range = Span::new(0, first_line_end);
    for item in result.tree.walk_range(range) {
        let span = item.span();
        assert!(
            span.start >= range.start && span.end <= range.end,
            "{span:?} outside {range:?}"
        );
    }
    let query = CompiledQuery::compile(js().spec(), "(identifier) @id").expect("compile");
    let captures = query
        .execute(&result.tree, source, Some(range), QueryLimits::default())
        .expect("execute");
    let values: Vec<_> = captures
        .iter()
        .map(|capture| &source[capture.span.start as usize..capture.span.end as usize])
        .collect();
    assert!(values.contains(&"add"));
    assert!(values.contains(&"a"));
    assert!(!values.contains(&"sub"));
    assert!(!values.contains(&"b"));
}

#[test]
fn syntax_facts_use_name_fields_and_preserve_multi_declarators() {
    let source = "export default function(x) {return x;}\n";
    let result = parse_js(source);
    let facts =
        code_outline::engine::facts::extract_syntax_facts(js().spec(), source, &result.tree);
    assert!(
        facts
            .iter()
            .all(|fact| fact.role != "export" || fact.name.is_none())
    );
    assert!(
        facts
            .iter()
            .all(|fact| fact.role != "function" || fact.name.is_none())
    );

    let source = "const a=1, b=2;\n";
    let result = parse_js(source);
    let facts =
        code_outline::engine::facts::extract_syntax_facts(js().spec(), source, &result.tree);
    let names: Vec<_> = facts
        .iter()
        .filter(|fact| fact.role == "variable")
        .filter_map(|fact| fact.name.clone())
        .collect();
    assert_eq!(names, vec!["a", "b"]);
}

#[test]
fn repeated_leaf_shapes_share_parse_structure_without_changing_lossless_tree() {
    let mut source = String::new();
    for index in 0..48 {
        source.push_str(&format!(
            "export function fn{index}(a, b) {{ const x = a + b; return x * {index}; }}\n"
        ));
    }
    let result = parse_js(&source);
    assert_eq!(
        result.status,
        code_outline::engine::diagnostics::ParseStatus::Complete
    );
    assert_eq!(
        lossless_yield(&result.tree, &source).as_deref(),
        Some(source.as_str())
    );
    assert!(result.work.reused_leaves > 0);
    assert!(result.work.reused_leaves < result.work.nodes);
    let fresh = parse_js(&source);
    assert_eq!(
        lossless_yield(&fresh.tree, &source).as_deref(),
        Some(source.as_str())
    );
    let query = CompiledQuery::compile(js().spec(), "(identifier) @id").expect("compile");
    let first = query
        .execute(&result.tree, &source, None, QueryLimits::default())
        .expect("execute");
    let second = query
        .execute(&fresh.tree, &source, None, QueryLimits::default())
        .expect("execute");
    assert_eq!(first, second);
}

fn incremental_matches_fresh(
    frontend: &'static dyn Frontend,
    old: &str,
    edit: code_outline::engine::source::Edit,
) {
    let after = edit.apply(old).expect("apply edit");
    let fresh = parse(
        frontend,
        &after,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh parse");
    let mut session = code_outline::engine::session::IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        old,
        ParseLimits::default(),
    )
    .expect("open session");
    let result = session.apply_edit(edit).expect("incremental edit");
    assert_eq!(result.status, fresh.status);
    assert_eq!(result.diagnostics, fresh.diagnostics);
    assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
    result
        .tree
        .validate_lossless(&after)
        .expect("lossless tree");
}

#[test]
fn incremental_python_deletion_after_statement_boundary_matches_fresh() {
    let frontend = code_outline::engine::frontends::python::frontend();
    let source = "# h\ndef foo(a, b):\n    x = a + b\n    if x > 0:\n        return x\n    return 0\n\ndef bar():\n    return foo(1, 2)\n";
    for edit in [
        code_outline::engine::source::Edit::new(37, 40, ","),
        code_outline::engine::source::Edit::new(37, 47, ","),
    ] {
        incremental_matches_fresh(frontend, source, edit);
    }
}

#[test]
fn js_regex_fallback_lookahead_invalidates_incremental_prefix_and_parse() {
    let frontend = js();
    let old = "/) foo(a, b) {    t, > 0) { return x; }\n  return 0;\n}\nexport function bar(){ return foo(1, }\n";
    let edit = code_outline::engine::source::Edit::new(15, 21, "// c\n");
    let after = edit.apply(old).expect("apply");
    let old_document = frontend.tokenize_document(old);
    let fresh_document = frontend.tokenize_document(&after);
    let incremental = frontend
        .lex_incremental(old, &old_document, &edit, &after)
        .expect("incremental lex");
    assert_eq!(
        incremental.document.lexed.tokens,
        fresh_document.lexed.tokens
    );
    assert_eq!(
        incremental.document.lexed.diagnostics,
        fresh_document.lexed.diagnostics
    );
    incremental_matches_fresh(frontend, old, edit);
}

#[test]
fn incremental_recovered_edits_preserve_fresh_diagnostics_and_structure() {
    let frontend = js();
    let old = "// h\nfunction foo(a) { return 1; }\nconst x = a + b;\n  if (x > 0) { return x; }\n// c\nturn 0;\n}\nexport function bar(){ return fo,\n";
    let fresh_old = parse(frontend, old, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    assert!(matches!(
        fresh_old.status,
        code_outline::engine::diagnostics::ParseStatus::Recovered
    ));
    incremental_matches_fresh(
        frontend,
        old,
        code_outline::engine::source::Edit::new(85, 91, "("),
    );
}

#[test]
fn js_jsx_fallback_lookahead_invalidates_incremental_prefix() {
    let frontend = js();
    let old = "/\\n\nfunction foo(a, b) {\n  const x = a// c\n;\n  if (x > 0) { return \"s\"; }\n  return /re/g.test(x);\n}\nconst el = <div>{x}</d\nv>;\n";
    let edit = code_outline::engine::source::Edit::new(114, 124, "/");
    let after = edit.apply(old).expect("apply");
    let old_document = frontend.tokenize_document(old);
    let fresh_document = frontend.tokenize_document(&after);
    let incremental = frontend
        .lex_incremental(old, &old_document, &edit, &after)
        .expect("incremental lex");
    assert_eq!(
        incremental.document.lexed.tokens,
        fresh_document.lexed.tokens
    );
    assert_eq!(
        incremental.document.lexed.diagnostics,
        fresh_document.lexed.diagnostics
    );
    incremental_matches_fresh(frontend, old, edit);
}

#[test]
fn session_memory_stats_report_retained_logical_structures() {
    let source = (0..96)
        .map(|index| format!("function fn_{index}(a, b) {{ return a + b + {index}; }}\n"))
        .collect::<String>();
    let session = code_outline::engine::session::IncrementalSession::open(
        js(),
        ParsePlan::FullSyntax,
        &source,
        ParseLimits::default(),
    )
    .expect("open session");
    let stats = session.memory_stats();
    assert_eq!(stats.source_bytes, source.len());
    assert!(stats.tree_nodes > 0);
    assert!(stats.tree_tokens > 0);
    assert!(stats.tree_retained_bytes > 0);
    assert!(stats.lex_tokens > 0);
    assert!(
        stats.lex_token_capacity_bytes
            >= stats.lex_tokens * std::mem::size_of::<code_outline::engine::lex::LosslessToken>()
    );
    assert!(stats.lex_checkpoint_bytes > 0);
    assert!(stats.lex_state_bytes > 0);
    assert!(stats.estimated_retained_bytes > stats.source_bytes);
    assert!(
        stats.estimated_retained_bytes
            >= stats.source_bytes
                + stats.tree_retained_bytes
                + stats.lex_token_capacity_bytes
                + stats.lex_checkpoint_bytes
                + stats.lex_state_bytes
    );
}

#[test]
fn physical_range_dispatch_respects_request_wide_additive_budget() {
    use code_outline::engine::api::{Engine, ParseRequest};
    use code_outline::engine::diagnostics::ParseStatus;
    use code_outline::engine::source::{IncludedRange, YieldContract};

    let engine = Engine::new();
    let segment = "let a = 1;";
    let single = engine
        .parse(&ParseRequest {
            language_id: "javascript",
            source: segment,
            plan: ParsePlan::FullSyntax,
            limits: ParseLimits::default(),
            ..ParseRequest::default()
        })
        .unwrap();
    let max_tokens = single.work.tokens;
    let limits = ParseLimits {
        max_tokens,
        ..ParseLimits::default()
    };
    let source = "let a = 1;\nlet b = 2;";
    let ranges = [
        IncludedRange::from_usize(source, 0, 10).unwrap(),
        IncludedRange::from_usize(source, 11, 21).unwrap(),
    ];
    let request = ParseRequest {
        language_id: "javascript",
        source,
        plan: ParsePlan::FullSyntax,
        limits,
        included_ranges: &ranges,
        yield_contract: YieldContract::PhysicalSource,
    };
    let result = engine.parse(&request).unwrap();
    assert!(
        matches!(result.status, ParseStatus::ResourceExceeded("max_tokens")),
        "two-range dispatch must share the request token budget: {:?}",
        result.status
    );
    assert!(
        result.work.tokens <= max_tokens,
        "aggregate work must not overshoot the request bound: {} > {}",
        result.work.tokens,
        max_tokens
    );
    result.tree.validate_lossless(source).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
}

#[test]
fn recovered_js_edit_localizes_across_dirty_boundary_lookahead_diagnostic() {
    let frontend = js();
    let source = "expobnt fu/* c */n// note\nction aha(a, b) let extra = 1;\n({\n  const sum = a + b;\n  return suml extra =/* c */1;\n\n\n}\nexport const value// note\n = alpha(1, 2);\n\n// note\n";
    let fresh_before = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(fresh_before.status, ParseStatus::Recovered);
    assert!(fresh_before.diagnostics.len() >= 2);
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let at = source.find("alpha").unwrap() as u32;
    let edit = Edit::new(at, at + 5, "omega");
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
    assert_eq!(result.work.incremental_fallbacks, 0);
    assert!(result.work.reused_bytes > 0, "work={:?}", result.work);
    assert!(
        result.work.bytes_reparsed < after.len() as u64,
        "work={:?} len={}",
        result.work,
        after.len()
    );
}

fn assert_recovered_edit_localizes(
    frontend: &'static dyn Frontend,
    source: &str,
    old: &str,
    new: &str,
) {
    let before = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(
        matches!(before.status, ParseStatus::Recovered) && !before.diagnostics.is_empty(),
        "fixture must start recovered: {:?} {:?}",
        before.status,
        before.diagnostics
    );
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let at = source.find(old).unwrap() as u32;
    let edit = Edit::new(at, at + old.len() as u32, new);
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
    assert_eq!(result.work.incremental_fallbacks, 0);
    assert!(result.work.reused_bytes > 0, "work={:?}", result.work);
    assert!(
        result.work.bytes_reparsed < after.len() as u64,
        "work={:?} len={}",
        result.work,
        after.len()
    );
}

#[test]
fn recovered_incremental_edits_localize_for_procedural_frontends() {
    let js_source = "export function broken() { return (1 +; }\nexport function healthy() { return 2; }\nexport const value = healthy();\n";
    assert_recovered_edit_localizes(js(), js_source, "2", "3");
    let ts = find("typescript").expect("typescript frontend");
    let ts_source = "export function broken(): number { return (1 +; }\nexport function healthy(): number { return 2; }\nexport const value: number = healthy();\n";
    assert_recovered_edit_localizes(ts, ts_source, "2", "3");
    let py = code_outline::engine::frontends::python::frontend();
    let py_source =
        "def broken():\n    return )\n\ndef healthy():\n    return 2\n\nvalue = healthy()\n";
    assert_recovered_edit_localizes(py, py_source, "2", "3");
}

#[test]
fn randomized_recovered_incremental_edits_match_fresh() {
    for (frontend, base) in [
        (
            js(),
            "export function alpha(a, b) { return a + b; }\nconst value = alpha(1, 2);\n",
        ),
        (
            find("typescript").expect("typescript frontend"),
            "export function alpha(a: number, b: number): number { return a + b; }\nconst value: number = alpha(1, 2);\n",
        ),
        (
            code_outline::engine::frontends::python::frontend(),
            "def alpha(a, b):\n    return a + b\n\nvalue = alpha(1, 2)\n",
        ),
    ] {
        for seed in [0x1234_5678_9abc_def0u64, 0x0ddc_0ffe_e123_4567u64] {
            let mut state = seed;
            let mut next = || {
                state = state
                    .wrapping_mul(6364136223846793005)
                    .wrapping_add(1442695040888963407);
                state
            };
            let snippets = ["// note\n", " ", "\n", "}", "(", ")", "x", "\n@@@\n"];
            let mut session = IncrementalSession::open(
                frontend,
                ParsePlan::FullSyntax,
                base,
                ParseLimits::default(),
            )
            .unwrap();
            let mut source = base.to_owned();
            for step in 0..120 {
                let len = source.len();
                if len == 0 {
                    break;
                }
                let choice = next() as usize;
                let start = if choice.is_multiple_of(7) {
                    len
                } else {
                    (next() as usize) % (len + 1)
                };
                let mut start = start.min(len);
                while !source.is_char_boundary(start) {
                    start -= 1;
                }
                let action = (choice / 5) % 3;
                let edit = if action == 0 {
                    let snippet = snippets[(next() as usize) % snippets.len()];
                    Edit::new(start as u32, start as u32, snippet)
                } else if action == 1 {
                    let end = (start + ((next() as usize) % 4) + 1).min(len);
                    let mut end = end;
                    while !source.is_char_boundary(end) {
                        end -= 1;
                    }
                    Edit::new(start as u32, end as u32, "")
                } else {
                    let end = (start + 1).min(len);
                    let mut end = end;
                    while !source.is_char_boundary(end) {
                        end -= 1;
                    }
                    if end <= start {
                        continue;
                    }
                    Edit::new(
                        start as u32,
                        end as u32,
                        snippets[(next() as usize) % snippets.len()],
                    )
                };
                if edit.validate(&source).is_err() {
                    continue;
                }
                source = edit.apply(&source).unwrap();
                let result = session.apply_edit(edit).unwrap();
                let fresh = parse(
                    frontend,
                    &source,
                    ParsePlan::FullSyntax,
                    ParseLimits::default(),
                )
                .unwrap();
                assert_eq!(
                    result.status, fresh.status,
                    "seed={seed:#x} step={step} source={source:?}"
                );
                assert_eq!(
                    result.diagnostics, fresh.diagnostics,
                    "seed={seed:#x} step={step} source={source:?}"
                );
                assert_eq!(
                    result.tree.structural_dump(),
                    fresh.tree.structural_dump(),
                    "seed={seed:#x} step={step} source={source:?}"
                );
            }
        }
    }
}

#[test]
fn recovered_python_error_removal_absorbs_item_crossing_region_end() {
    let frontend = code_outline::engine::frontends::python::frontend();
    let source = "def f():\n    a = 1\n    b = 2\n    return a + b\n\ndef g():\n    return 3\n";
    let at = source.find("    b = 2").unwrap();
    let insert = Edit::new(at as u32, at as u32, "\n@@@\n".to_owned());
    let inserted = insert.apply(source).unwrap();
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let broken = session.apply_edit(insert).unwrap();
    assert_eq!(broken.status, ParseStatus::Recovered);
    assert!(!broken.diagnostics.is_empty());
    let error_at = inserted.find("\n@@@\n").unwrap();
    let remove = Edit::new(error_at as u32, (error_at + 5) as u32, String::new());
    let repaired_source = remove.apply(&inserted).unwrap();
    assert_eq!(repaired_source, source);
    let repaired = session.apply_edit(remove).unwrap();
    let fresh = parse(
        frontend,
        &repaired_source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(repaired.status, fresh.status);
    assert_eq!(repaired.diagnostics, fresh.diagnostics);
    assert_eq!(
        repaired.tree.structural_dump(),
        fresh.tree.structural_dump()
    );
    repaired.tree.validate_lossless(&repaired_source).unwrap();
    assert_eq!(session.last_fallback_reason(), None);
    assert_eq!(repaired.work.incremental_fallbacks, 0);
    assert!(repaired.work.reused_bytes > 0, "{:?}", repaired.work);
    assert!(
        repaired.work.bytes_reparsed < repaired_source.len() as u64,
        "{:?} len={}",
        repaired.work,
        repaired_source.len()
    );
}

#[test]
fn recovered_tsx_edit_localizes_with_subdivided_tree_tokens() {
    let frontend = code_outline::engine::registry::find("typescript").unwrap();
    let source = "const view = <div className=\"x\">hello {name}</div>;\nexport function broken( { return 1; }\nexport function healthy() { return 2; }\n";
    let before = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(before.status, ParseStatus::Recovered);
    assert!(!before.diagnostics.is_empty());
    let raw_tokens = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap()
    .lexed_tokens()
    .len();
    assert!(
        before.tree.root.token_count as usize > raw_tokens,
        "TSX tree must subdivide raw tokens"
    );
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let at = source.find("healthy").unwrap() as u32;
    let edit = Edit::new(at, at + 7, "renam");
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
    result.tree.validate_lossless(&after).unwrap();
    assert_eq!(session.last_fallback_reason(), None);
    assert_eq!(result.work.incremental_fallbacks, 0);
    assert!(result.work.reused_bytes > 0, "{:?}", result.work);
}

#[test]
fn js_validation_findings_localize_with_region_diagnostics() {
    let frontend = js();
    let source = "export function healthy() { return 1; }\nconst value = 2;\n";
    let at = source.find("const").unwrap();
    let insert = Edit::new(at as u32, at as u32, "\n@@@\n".to_owned());
    let inserted = insert.apply(source).unwrap();
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let broken = session.apply_edit(insert).unwrap();
    let fresh_broken = parse(
        frontend,
        &inserted,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(broken.status, fresh_broken.status);
    assert_eq!(broken.diagnostics, fresh_broken.diagnostics);
    assert_eq!(
        broken.tree.structural_dump(),
        fresh_broken.tree.structural_dump()
    );
    assert!(!broken.diagnostics.is_empty());
    assert_eq!(session.last_fallback_reason(), None);

    let error_at = inserted.find("\n@@@\n").unwrap();
    let remove = Edit::new(error_at as u32, (error_at + 5) as u32, String::new());
    let repaired_source = remove.apply(&inserted).unwrap();
    assert_eq!(repaired_source, source);
    let repaired = session.apply_edit(remove).unwrap();
    let fresh_repaired = parse(
        frontend,
        &repaired_source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(repaired.status, ParseStatus::Complete);
    assert_eq!(repaired.status, fresh_repaired.status);
    assert_eq!(repaired.diagnostics, fresh_repaired.diagnostics);
    assert_eq!(
        repaired.tree.structural_dump(),
        fresh_repaired.tree.structural_dump()
    );
    repaired.tree.validate_lossless(&repaired_source).unwrap();
    assert_eq!(session.last_fallback_reason(), None);
    assert_eq!(repaired.work.incremental_fallbacks, 0);
    assert!(repaired.work.reused_bytes > 0, "{:?}", repaired.work);
}

#[test]
fn recovered_python_zero_width_synthetic_tree_maps_raw_tokens() {
    let frontend = code_outline::engine::frontends::python::frontend();
    let source =
        "class A:\n    def m(self):\n        return 1\n\n    def n(self):\n        return 2\n";
    let at = source.find("        return 2").unwrap();
    let insert = Edit::new(at as u32, at as u32, "\n@@@\n".to_owned());
    let inserted = insert.apply(source).unwrap();
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let broken = session.apply_edit(insert).unwrap();
    assert_eq!(broken.status, ParseStatus::Recovered);
    let raw_tokens = session.lexed_tokens().len();
    assert!(
        session.tree().root.token_count as usize > raw_tokens,
        "recovered Python tree must add synthetic zero-width tokens"
    );
    let error_at = inserted.find("\n@@@\n").unwrap();
    let remove = Edit::new(error_at as u32, (error_at + 5) as u32, String::new());
    let repaired_source = remove.apply(&inserted).unwrap();
    assert_eq!(repaired_source, source);
    let repaired = session.apply_edit(remove).unwrap();
    let fresh = parse(
        frontend,
        &repaired_source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(repaired.status, ParseStatus::Complete);
    assert_eq!(repaired.status, fresh.status);
    assert_eq!(repaired.diagnostics, fresh.diagnostics);
    assert_eq!(
        repaired.tree.structural_dump(),
        fresh.tree.structural_dump()
    );
    repaired.tree.validate_lossless(&repaired_source).unwrap();
    assert_eq!(session.last_fallback_reason(), None);
    assert_eq!(repaired.work.incremental_fallbacks, 0);
}

#[test]
fn recovered_typescript_boundary_shrink_localizes_error_fix_edits() {
    let frontend = find("typescript").unwrap();
    let source = "// @target: es2015\ninterface IOption<A> {\n    get(): A;\n\n    flatten<B>(): IOption<B>;\n}\n\nclass None<T> implements IOption<T>{\n    get(): T {\n        throw null;\n    }\n\n    flatten<U>() : IOption<U> {\n        return new None<U>();\n    }\n}\n";
    let edits = [
        (216usize, 219usize, "zzz"),
        (216, 219, "new"),
        (19, 28, "qqqqqqqqq"),
        (127, 127, "\n@@@\n"),
        (127, 132, ""),
    ];
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let mut current = source.to_owned();
    for (start, end, replacement) in edits {
        let edit = Edit::new(start as u32, end as u32, replacement.to_owned());
        let expected = edit.apply(&current).unwrap();
        let result = session.apply_edit(edit).unwrap();
        let fresh = parse(
            frontend,
            &expected,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(result.status, fresh.status);
        assert_eq!(result.diagnostics, fresh.diagnostics);
        assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
        result.tree.validate_lossless(&expected).unwrap();
        assert_eq!(session.last_fallback_reason(), None);
        assert_eq!(result.work.incremental_fallbacks, 0);
        current = expected;
    }
}

#[test]
fn recovered_suffix_lex_diagnostic_is_carried_outside_region() {
    let frontend = find("typescript").unwrap();
    let source = "export const alpha = 1;\nexport const beta = 2;\n/* unterminated";
    let before = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(before.status, ParseStatus::Recovered);
    assert!(!before.diagnostics.is_empty());
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let at = source.find("alpha").unwrap() as u32;
    let edit = Edit::new(at, at + 5, "gamma");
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
    result.tree.validate_lossless(&after).unwrap();
    assert_eq!(session.last_fallback_reason(), None);
    assert_eq!(result.work.incremental_fallbacks, 0);
    assert!(result.work.reused_bytes > 0, "{:?}", result.work);
}
