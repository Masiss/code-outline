use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::query_text::{CompiledQuery, QueryError, QueryLimits};
use code_outline::engine::registry::find;
use code_outline::engine::source::EngineSpan as Span;

fn js() -> &'static dyn Frontend {
    find("javascript").expect("javascript frontend")
}

fn parse_js(source: &str) -> code_outline::engine::frontend::CoreParseResult {
    parse(js(), source, ParsePlan::FullSyntax, ParseLimits::default()).expect("parse")
}

#[test]
fn compiled_query_matches_named_nodes_fields_and_captures() {
    let source = "function add(a) { return a; }\nconst x = 1;\n";
    let result = parse_js(source);
    let query = CompiledQuery::compile(
        js().spec(),
        "(function_declaration name: (identifier) @name) @function",
    )
    .expect("compile");
    let captures = query
        .execute(&result.tree, source, None, QueryLimits::default())
        .expect("execute");
    let names: Vec<_> = captures
        .iter()
        .filter(|capture| capture.name == "name")
        .map(|capture| &source[capture.span.start as usize..capture.span.end as usize])
        .collect();
    assert_eq!(names, vec!["add"]);
    assert!(captures.iter().any(|capture| capture.name == "function"));
}

#[test]
fn compiled_query_supports_alternation_literals_and_quantifiers() {
    let source = "function one() { x = 1; y = 2; }\nclass Two {}\n";
    let result = parse_js(source);
    let query = CompiledQuery::compile(
        js().spec(),
        "[ (function_declaration) (class_declaration) ] @decl",
    )
    .expect("compile");
    let captures = query
        .execute(&result.tree, source, None, QueryLimits::default())
        .expect("execute");
    assert_eq!(captures.len(), 2);
    let query = CompiledQuery::compile(
        js().spec(),
        "(statement_block (expression_statement)+ @stmt \"}\")",
    )
    .expect("compile");
    let captures = query
        .execute(&result.tree, source, None, QueryLimits::default())
        .expect("execute");
    assert_eq!(
        captures
            .iter()
            .filter(|capture| capture.name == "stmt")
            .count(),
        2
    );
    let query = CompiledQuery::compile(js().spec(), "\"return\" @kw").expect("compile");
    let source = "function f() { return 1; }";
    let result = parse_js(source);
    let captures = query
        .execute(&result.tree, source, None, QueryLimits::default())
        .expect("execute");
    assert_eq!(captures.len(), 1);
}

#[test]
fn compiled_query_predicates_and_ranges_filter_matches() {
    let source = "function add(a) { return a; }\nfunction sub(b) { return b; }\n";
    let result = parse_js(source);
    let query = CompiledQuery::compile(
        js().spec(),
        "(function_declaration (#contains? @fn \"add\")) @fn",
    )
    .expect("compile");
    let captures = query
        .execute(&result.tree, source, None, QueryLimits::default())
        .expect("execute");
    assert_eq!(captures.len(), 1);
    let text = &source[captures[0].span.start as usize..captures[0].span.end as usize];
    assert!(text.starts_with("function add"));

    let query = CompiledQuery::compile(js().spec(), "(identifier) @id").expect("compile");
    let first_line_end = source.find('\n').unwrap() as u32;
    let captures = query
        .execute(
            &result.tree,
            source,
            Some(Span::new(0, first_line_end)),
            QueryLimits::default(),
        )
        .expect("execute");
    let values: Vec<_> = captures
        .iter()
        .map(|capture| &source[capture.span.start as usize..capture.span.end as usize])
        .collect();
    assert!(values.contains(&"add"));
    assert!(values.contains(&"a"));
    assert!(!values.contains(&"sub"));
}

#[test]
fn compiled_query_reports_diagnostics_and_enforces_budgets() {
    let spec = js().spec();
    let error = CompiledQuery::compile(spec, "(missing_kind)").unwrap_err();
    assert!(error.to_string().contains("missing_kind"));
    let error = CompiledQuery::compile(spec, "(identifier").unwrap_err();
    assert!(error.to_string().contains("unclosed"));
    let error = CompiledQuery::compile(spec, "(identifier) @id *").unwrap_err();
    assert!(error.to_string().contains("top-level"));
    let error = CompiledQuery::compile(spec, "(identifier (#made-up? @id \"x\")) @id").unwrap_err();
    assert!(error.to_string().contains("unsupported predicate"));

    let source = "function f(a, b) { return a + b; }\n";
    let result = parse_js(source);
    let query = CompiledQuery::compile(spec, "(identifier) @id").expect("compile");
    let error = query
        .execute(
            &result.tree,
            source,
            None,
            QueryLimits {
                max_steps: 1,
                max_captures: 1,
            },
        )
        .unwrap_err();
    assert!(matches!(error, QueryError::LimitExceeded(_)));
}
