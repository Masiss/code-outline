use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::query_text::{CompiledQuery, QueryError, QueryLimits};
use code_outline::engine::registry::find;
use code_outline::engine::source::EngineSpan as Span;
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
