#![cfg(feature = "grammar-dev")]

//! Recovery-focused regressions for truncated block items, preprocessor
//! validation and JavaScript/TypeScript incomplete declarations.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{CoreParseResult, Frontend, ParsePlan, parse};
use code_outline::engine::query_text::{CompiledQuery, QueryLimits};
use code_outline::engine::registry::find;

fn parse_recovered(frontend: &dyn Frontend, source: &str) -> CoreParseResult {
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("parse must finish");
    assert_eq!(
        result.status,
        ParseStatus::Recovered,
        "{:?}",
        result.diagnostics
    );
    assert!(!result.diagnostics.is_empty());
    result.tree.validate_lossless(source).expect("lossless");
    result
        .tree
        .validate_schema(frontend.spec())
        .expect("schema");
    result
}

fn capture_count(
    frontend: &dyn Frontend,
    source: &str,
    result: &CoreParseResult,
    pattern: &str,
) -> usize {
    let query = CompiledQuery::compile(frontend.spec(), pattern).expect("compile query");
    query
        .execute(&result.tree, source, None, QueryLimits::default())
        .expect("execute query")
        .len()
}

#[test]
fn cpp_truncated_namespace_salvages_complete_functions() {
    let frontend = find("cpp-generated").expect("cpp frontend");
    let source = concat!(
        "namespace demo {\n",
        "int first() { return 1; }\n",
        "int second() { return 2; }\n",
        "int broken() {\n",
        "    return (\n",
    );
    let result = parse_recovered(frontend, source);
    let captures = capture_count(frontend, source, &result, "(function_definition) @fn");
    assert!(captures >= 2, "captures={captures}");
}

#[test]
fn java_truncated_class_recovers_complete_methods_through_wrapper() {
    let frontend = find("java-generated").expect("java frontend");
    let source = concat!(
        "public class Sample {\n",
        "  int first() { return 1; }\n",
        "  int second() { return 2; }\n",
        "  int broken() {\n",
        "    return (\n",
    );
    let result = parse_recovered(frontend, source);
    let captures = capture_count(frontend, source, &result, "(method_declaration) @fn");
    assert!(captures >= 2, "captures={captures}");
}

#[test]
fn csharp_truncated_class_recovers_complete_methods_through_wrapper() {
    let frontend = find("csharp-generated").expect("csharp frontend");
    let source = concat!(
        "public class Sample {\n",
        "  int First() { return 1; }\n",
        "  int Second() { return 2; }\n",
        "  int Broken() {\n",
        "    return (\n",
    );
    let result = parse_recovered(frontend, source);
    let captures = capture_count(frontend, source, &result, "(method_declaration) @fn");
    assert!(captures >= 2, "captures={captures}");
}

#[test]
fn c_preprocessor_validation_flags_truncated_directives_and_unclosed_conditionals() {
    let frontend = find("c-generated").expect("c frontend");
    for source in [
        "#if defined(X)\nint value;\n",
        "#if defined(X)\n#endif /* unfinished",
        "#include \"unterminated\n",
        "#if X\n/* still open",
    ] {
        let _ = parse_recovered(frontend, source);
    }
    let clean = "int value;\n";
    let result = parse(
        frontend,
        clean,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, ParseStatus::Complete);
}

#[test]
fn js_truncated_arrow_and_incomplete_declaration_are_recovered() {
    let frontend = find("javascript").expect("javascript frontend");
    let source = "const f = async (options) => {\n  let x;\n  if (options && option";
    let _ = parse_recovered(frontend, source);
}

#[test]
fn ts_export_star_and_unfinished_constructs_report_recovery() {
    let frontend = find("typescript").expect("typescript frontend");
    for source in [
        "export * from \"./module\";",
        "export *",
        "export type X = A |",
        "export fu",
    ] {
        let result = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
        if source == "export * from \"./module\";" {
            assert_eq!(
                result.status,
                ParseStatus::Complete,
                "{:?}",
                result.diagnostics
            );
        } else {
            assert_eq!(
                result.status,
                ParseStatus::Recovered,
                "{:?}",
                result.diagnostics
            );
            assert!(!result.diagnostics.is_empty());
        }
    }
}

#[test]
fn rust_unclosed_pub_restriction_reports_recovery() {
    let frontend = find("rust-generated").expect("rust frontend");
    let source = "pub(crate";
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    result.tree.validate_lossless(source).unwrap();
    result.tree.validate_schema(frontend.spec()).unwrap();
    assert_eq!(result.status, ParseStatus::Recovered);
    assert!(!result.diagnostics.is_empty());
}

#[test]
fn go_truncated_function_recovers_outer_declaration() {
    let frontend = find("go-generated").expect("go frontend");
    let source = "package sample\nfunc compute() {\n\tvalues := 1";
    let result = parse_recovered(frontend, source);
    let captures = capture_count(frontend, source, &result, "(function_declaration) @fn");
    assert!(captures >= 1, "captures={captures}");
}

#[test]
fn js_generated_truncated_nested_function_recovers_declarations() {
    let frontend = find("javascript-generated").expect("generated javascript frontend");
    let source = concat!(
        "const api = () => {\n",
        "  function ok() { return 1; }\n",
        "  function broken() {\n",
        "    let value = 1;\n",
    );
    let result = parse_recovered(frontend, source);
    let captures = capture_count(frontend, source, &result, "(function_declaration) @fn");
    assert!(captures >= 2, "captures={captures}");
}

#[test]
fn go_truncated_function_header_with_incomplete_expression_keeps_declaration() {
    let frontend = find("go-generated").expect("go frontend");
    let source = "package sample\nfunc compute() {\n\tvalues := make([]int";
    let result = parse_recovered(frontend, source);
    let captures = capture_count(frontend, source, &result, "(function_declaration) @fn");
    assert!(captures >= 1, "captures={captures}");
}

#[test]
fn python_generated_truncated_class_recovers_outer_and_complete_methods() {
    let frontend = find("python-generated").expect("generated python frontend");
    let source = concat!(
        "class Sample:\n",
        "    def first(self):\n",
        "        return 1\n",
        "    def broken(self):\n",
        "        if True:\n",
    );
    let result = parse_recovered(frontend, source);
    let captures = capture_count(frontend, source, &result, "(function_definition) @fn");
    assert!(captures >= 2, "captures={captures}");
}

#[test]
fn legacy_js_and_ts_full_syntax_include_nested_function_declarations() {
    let source = "const api = () => {\n  function nested() { return 1; }\n  return nested();\n};\n";
    for id in ["javascript", "typescript"] {
        let frontend = find(id).expect("frontend");
        let result = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(
            result.status,
            ParseStatus::Complete,
            "{id}: {:?}",
            result.diagnostics
        );
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
        let captures = capture_count(frontend, source, &result, "(function_declaration) @fn");
        assert_eq!(captures, 1, "{id}: captures={captures}");
    }
}

#[test]
fn ts_type_only_export_lists_are_clean_full_syntax() {
    let frontend = find("typescript").expect("typescript frontend");
    let source = "export type { output as infer };\nexport type * from \"./types.js\";\n";
    let result = parse(
        frontend,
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
    assert!(result.diagnostics.is_empty());
    result.tree.validate_lossless(source).unwrap();
    result.tree.validate_schema(frontend.spec()).unwrap();
}
