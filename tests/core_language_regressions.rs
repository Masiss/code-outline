use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::registry::find;
use code_outline::engine::tree::lossless_yield;

fn py() -> &'static dyn Frontend {
    find("python").expect("python frontend")
}

fn js() -> &'static dyn Frontend {
    find("javascript").expect("javascript frontend")
}

fn ts() -> &'static dyn Frontend {
    find("typescript").expect("typescript frontend")
}

fn assert_clean_full(
    frontend: &dyn Frontend,
    source: &str,
) -> code_outline::engine::frontend::CoreParseResult {
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("parse must succeed");
    assert_eq!(
        result.status,
        ParseStatus::Complete,
        "diagnostics={:?}",
        result.diagnostics
    );
    assert!(
        result.diagnostics.is_empty(),
        "diagnostics={:?}",
        result.diagnostics
    );
    result
        .tree
        .validate_lossless(source)
        .expect("lossless partition");
    result
        .tree
        .validate_schema(frontend.spec())
        .expect("schema");
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
    result
}

#[test]
fn python_modern_forms_and_multidim_slices_are_clean_full_syntax() {
    let source = r#"type Point[T] = tuple[T, T]
from typing import Annotated, TypeAlias

Raw: TypeAlias = dict[str, Any]
Items = (*a, *b, c)
Mapping = {**defaults, "key": value}
Slice = matrix[:, 0, ::2, :]
Lambda = lambda *args, **kwargs: (args, kwargs)
Flag = (n := len(items)) > 0 or fallback
Tern = first if cond or other else second

def f(items, matrix):
    if (n := len(items)) > 0 and items or matrix:
        return [x for x in items if x or n]
    return matrix[::-1, :1]
"#;
    assert_clean_full(py(), source);
}

#[test]
fn python_comprehensions_fstrings_and_modern_clauses_are_clean_full_syntax() {
    let source = r#"type Point[T] = tuple[T, T]
from dataclasses import dataclass

@dataclass(frozen=True)
class Location:
    filename: str
    lineno: int = Field(default=0, ge=0)

def render(items, expr, path):
    async_values = [x async for x in stream(items)]
    gen = any((v := item.strip()) for item in items if v or item)
    mapping = {k: v for k, v in expr.items() if k and v}
    braces = fr'catch\s*(?P<err>\(\s*{_NAME_RE}\s*\))?\{{'
    nested = f'{f' {items!r}\n' if items else ''}'
    formatted = f'{value:#x} {width:{pad}d}'
    match path:
        case {"kind": "file", "name": name}:
            return name
        case _:
            pass
    try:
        with (open(path) as left, open(expr) as right):
            return left.read() + right.read()
    except FileNotFoundError, PermissionError:
        return None
    except* ValueError as errors:
        raise errors
"#;
    assert_clean_full(py(), source);
}

#[test]
fn js_optional_chaining_and_async_object_methods_are_clean_full_syntax() {
    let source = r#"const value = response?.['error']?.['type'] ?? fallback;
const stream = new ReadableStream({
    async pull(controller) {
        const { value, done } = await iterator.next();
        if (done) return controller.close();
        controller.enqueue(value);
    },
    get size() { return 3; },
    set size(value) { this._size = value; },
    *values() { yield* [1, 2, 3]; },
});
"#;
    assert_clean_full(js(), source);
}

#[test]
fn js_tagged_template_is_supported_and_lossless_without_spurious_diagnostics() {
    let source = "const url = client.get((0, path.path) `/v1/${id}/items`, { query });\n";
    let result = parse(js(), source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    assert!(
        matches!(result.status, ParseStatus::Complete),
        "{:?}",
        result.status
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    result.tree.validate_lossless(source).unwrap();
    result.tree.validate_schema(js().spec()).unwrap();
    assert!(result.opaque_regions.is_empty());
}

#[test]
fn js_async_identifier_arrow_and_statement_boundary_after_arrow_are_clean_full_syntax() {
    let source = r#"module.exports = async npm => {
  return npm
}
const genMsg = (failure, i = 0) => {
  return [...new Set(['x'])].filter(Boolean).join('\n')
}
[...warnings, ...(force ? errors : [])].forEach((failure, i) => {
  return genMsg(failure, i)
})
"#;
    let result = assert_clean_full(js(), source);
    assert!(result.opaque_regions.is_empty());
}

#[test]
fn ts_generic_extends_and_bodyless_function_are_clean_full_syntax() {
    let source = r#"export declare class IntegerLiteral extends Literal<number> {
    type: string;
}
export declare class ObjectLiteral extends Literal<Map<Expression, Expression>> {
    type: string;
}
export function logger (varname: string): void

type IDefaultEnv = IEnv<IOptionalVariable, NodeJS.ProcessEnv>
"#;
    let result = assert_clean_full(ts(), source);
    assert!(result.opaque_regions.is_empty());
}

#[test]
fn js_full_syntax_opaque_possibility_depends_on_opaque_tokens() {
    use code_outline::engine::frontend::ParsePlan;
    use code_outline::engine::registry::frontend_for_language;
    let frontend = frontend_for_language(code_outline::Language::JavaScript).unwrap();
    let plain = frontend.tokenize("function f() { return '<div/>'; }\n");
    assert!(!frontend.may_produce_opaque_regions_with_tokens(ParsePlan::FullSyntax, &plain.tokens));
    let jsx = frontend.tokenize("const view = <div/>;\n");
    assert!(frontend.may_produce_opaque_regions_with_tokens(ParsePlan::FullSyntax, &jsx.tokens));
    assert!(frontend.may_produce_opaque_regions_with_tokens(ParsePlan::Surface, &plain.tokens));
    assert!(frontend.may_produce_opaque_regions(ParsePlan::FullSyntax));
}

#[test]
fn js_jsx_is_structured_without_opaque_regions() {
    use code_outline::engine::frontends::javascript::JSX_ELEMENT;
    use code_outline::engine::query::{Pattern, SyntaxQuery, query};
    let source = "const element = <Widget label=\"x\"><span>{label}</span></Widget>;\n";
    let result = parse(js(), source, ParsePlan::FullSyntax, ParseLimits::default())
        .expect("parse must succeed");
    result.tree.validate_lossless(source).unwrap();
    result.tree.validate_schema(js().spec()).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.diagnostics.is_empty());
    assert!(result.opaque_regions.is_empty());
    let captures = query(
        &result.tree,
        &SyntaxQuery::single(Pattern::node(JSX_ELEMENT).with_capture("jsx")),
    );
    assert!(captures.len() >= 3);
}
