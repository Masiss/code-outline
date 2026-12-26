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
