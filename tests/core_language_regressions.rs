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

fn assert_clean_full(frontend: &dyn Frontend, source: &str) {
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
fn js_tagged_template_is_opaque_but_lossless_without_spurious_diagnostics() {
    let source = "const url = client.get((0, path.path) `/v1/${id}/items`, { query });\n";
    let result = parse(js(), source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    assert!(
        matches!(
            result.status,
            ParseStatus::Partial("opaque_unsupported_syntax")
        ),
        "{:?}",
        result.status
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    result.tree.validate_lossless(source).unwrap();
    result.tree.validate_schema(js().spec()).unwrap();
    assert!(result.opaque_regions.iter().any(|region| {
        source[region.span.start as usize..region.span.end as usize].starts_with("`/v1/")
    }));
}
