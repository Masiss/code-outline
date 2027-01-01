use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::facts::{DeclarationFactKind, declaration_facts_from_tree};
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::query::{Pattern, SyntaxQuery, query};
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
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
fn typescript_inline_object_types_parse_structural_members() {
    let source = "type Shape = { title: string; render(value: number): string; nested: { enabled: boolean; }; };\nconst config: { ready: boolean; } = { ready: true };\nfunction process(input: { label: string; }): { done: boolean; } { return { done: true }; }\ninterface Options { port: number; }\n";
    let result = assert_clean_full(ts(), source);
    let node_kind = |name: &str| {
        ts().spec()
            .node_kinds
            .iter()
            .find(|kind| kind.name == name)
            .unwrap_or_else(|| panic!("missing node kind {name}"))
            .id
    };
    let field_query =
        SyntaxQuery::single(Pattern::node(node_kind("field_definition")).with_capture("field"));
    let method_query =
        SyntaxQuery::single(Pattern::node(node_kind("method_definition")).with_capture("method"));
    let type_literal_query =
        SyntaxQuery::single(Pattern::node(node_kind("type_literal")).with_capture("type"));
    assert_eq!(query(&result.tree, &field_query).len(), 7);
    assert_eq!(query(&result.tree, &method_query).len(), 1);
    assert_eq!(query(&result.tree, &type_literal_query).len(), 5);
    let facts = declaration_facts_from_tree(ts(), source, &result.tree)
        .expect("clean TypeScript type-literal declarations");
    let fact_index = |name: &str| {
        facts
            .iter()
            .position(|fact| {
                source.get(fact.name.start as usize..fact.name.end as usize) == Some(name)
            })
            .unwrap_or_else(|| panic!("missing declaration fact for {name}: {facts:?}"))
    };
    let named_fact = |name: &str| &facts[fact_index(name)];
    assert_eq!(named_fact("Shape").kind, DeclarationFactKind::Alias);
    assert_eq!(named_fact("title").kind, DeclarationFactKind::Value);
    assert_eq!(named_fact("render").kind, DeclarationFactKind::Function);
    assert_eq!(named_fact("nested").kind, DeclarationFactKind::Value);
    assert_eq!(named_fact("enabled").kind, DeclarationFactKind::Value);
    assert_eq!(named_fact("ready").kind, DeclarationFactKind::Value);
    assert_eq!(named_fact("label").kind, DeclarationFactKind::Value);
    assert_eq!(named_fact("done").kind, DeclarationFactKind::Value);
    assert_eq!(named_fact("port").kind, DeclarationFactKind::Value);
    for (member, owner) in [
        ("title", "Shape"),
        ("render", "Shape"),
        ("nested", "Shape"),
        ("enabled", "nested"),
        ("ready", "config"),
        ("label", "process"),
        ("done", "process"),
        ("port", "Options"),
    ] {
        assert_eq!(
            named_fact(member).parent,
            Some(u32::try_from(fact_index(owner)).unwrap()),
            "parent of {member}"
        );
    }
}

#[test]
fn javascript_object_literal_methods_lower_as_declaration_facts() {
    let source = "const options = { methods: { refresh() {}, async save() {}, get status() { return \"ready\"; } } };\n";
    let result = assert_clean_full(js(), source);
    let method_kind = js()
        .spec()
        .node_kinds
        .iter()
        .find(|kind| kind.name == "method_definition")
        .expect("method_definition node kind")
        .id;
    assert_eq!(
        query(
            &result.tree,
            &SyntaxQuery::single(Pattern::node(method_kind).with_capture("method"))
        )
        .len(),
        3
    );

    let facts = declaration_facts_from_tree(js(), source, &result.tree)
        .expect("object-literal method declarations");
    let owner = facts
        .iter()
        .position(|fact| {
            fact.kind == DeclarationFactKind::Value
                && source.get(fact.name.start as usize..fact.name.end as usize) == Some("options")
        })
        .expect("options declaration");
    let methods: Vec<_> = facts
        .iter()
        .filter(|fact| fact.kind == DeclarationFactKind::Function)
        .map(|fact| {
            (
                source
                    .get(fact.name.start as usize..fact.name.end as usize)
                    .expect("method source span"),
                source
                    .get(fact.range.start as usize..fact.range.end as usize)
                    .expect("method range"),
                source
                    .get(fact.signature.start as usize..fact.signature.end as usize)
                    .expect("method signature"),
                fact.parent,
            )
        })
        .collect();
    assert_eq!(
        methods,
        [
            ("refresh", "refresh() {}", "refresh()", Some(owner as u32)),
            (
                "save",
                "async save() {}",
                "async save()",
                Some(owner as u32)
            ),
            (
                "status",
                "get status() { return \"ready\"; }",
                "get status()",
                Some(owner as u32)
            )
        ]
    );
}

#[test]
fn typescript_object_literal_accessors_keep_method_name_and_signature_facts() {
    let source = "const obj = { get x(): string { return \"\"; }, set x(value: string) {} };\n";
    let result = assert_clean_full(ts(), source);
    let method_kind = ts()
        .spec()
        .node_kinds
        .iter()
        .find(|kind| kind.name == "method_definition")
        .expect("method_definition node kind")
        .id;
    assert_eq!(
        query(
            &result.tree,
            &SyntaxQuery::single(Pattern::node(method_kind).with_capture("method"))
        )
        .len(),
        2
    );

    let facts = declaration_facts_from_tree(ts(), source, &result.tree)
        .expect("TypeScript accessor declaration facts");
    let owner = facts
        .iter()
        .position(|fact| {
            fact.kind == DeclarationFactKind::Value
                && source.get(fact.name.start as usize..fact.name.end as usize) == Some("obj")
        })
        .expect("object declaration");
    let methods: Vec<_> = facts
        .iter()
        .filter(|fact| fact.kind == DeclarationFactKind::Function)
        .map(|fact| {
            (
                source
                    .get(fact.name.start as usize..fact.name.end as usize)
                    .expect("accessor name span"),
                source
                    .get(fact.range.start as usize..fact.range.end as usize)
                    .expect("accessor range"),
                source
                    .get(fact.signature.start as usize..fact.signature.end as usize)
                    .expect("accessor signature"),
                fact.parent,
            )
        })
        .collect();
    assert_eq!(
        methods,
        [
            (
                "x",
                "get x(): string { return \"\"; }",
                "get x(): string",
                Some(owner as u32)
            ),
            (
                "x",
                "set x(value: string) {}",
                "set x(value: string)",
                Some(owner as u32)
            )
        ]
    );
}

#[test]
fn typescript_top_level_control_blocks_lower_local_variable_facts() {
    let source = "const flag = true;\nif (flag) { let local = 1; var nested = 2; }\nfor (let index = 0; index < 2; index++) {}\n";
    let result = assert_clean_full(ts(), source);
    let facts = declaration_facts_from_tree(ts(), source, &result.tree)
        .expect("TypeScript control-block declaration facts");
    let variables: Vec<_> = facts
        .iter()
        .filter(|fact| fact.kind == DeclarationFactKind::Value)
        .map(|fact| {
            (
                source
                    .get(fact.name.start as usize..fact.name.end as usize)
                    .expect("variable name span"),
                source
                    .get(fact.range.start as usize..fact.range.end as usize)
                    .expect("variable range"),
                fact.parent,
            )
        })
        .collect();
    assert_eq!(
        variables,
        [
            ("flag", "const flag = true;", None),
            ("local", "let local = 1;", None),
            ("nested", "var nested = 2;", None),
            ("index", "let index = 0;", None),
        ]
    );
}

#[test]
fn typescript_for_header_declaration_edit_matches_fresh_facts_and_tree() {
    let source = "for (let index = 0; index < 2; index++) {}\n";
    let mut session =
        IncrementalSession::open(ts(), ParsePlan::FullSyntax, source, ParseLimits::default())
            .expect("open session");
    let start = source.find("index").expect("header variable") as u32;
    let updated = session
        .apply_edit(Edit::new(start, start + "index".len() as u32, "item"))
        .expect("rename for header variable");
    let fresh = parse(
        ts(),
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh parse");
    assert_eq!(updated.status, fresh.status);
    assert_eq!(updated.tree.structural_dump(), fresh.tree.structural_dump());
    assert_eq!(updated.diagnostics, fresh.diagnostics);
    assert_eq!(
        declaration_facts_from_tree(ts(), session.source().as_ref(), &updated.tree),
        declaration_facts_from_tree(ts(), session.source().as_ref(), &fresh.tree)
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
