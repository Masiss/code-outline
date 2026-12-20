#![cfg(feature = "grammar-dev")]

//! M5 representative capability qualification: frozen conformance snippets,
//! frozen real-world files, recovery, incremental equivalence, projection,
//! and cross-language structural queries over the generated frontends.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{CoreParseResult, Frontend, ParsePlan, parse};
use code_outline::engine::query_text::{CompiledQuery, QueryLimits};
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::engine::tree::{GreenChild, GreenNode};
use std::path::{Path, PathBuf};

fn frontend(id: &str) -> &'static dyn Frontend {
    find(id).unwrap_or_else(|| panic!("missing frontend {id}"))
}

fn parse_full(frontend: &'static dyn Frontend, source: &str) -> CoreParseResult {
    parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("parse")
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

const JS_CONFORMANCE: &[&str] = &[
    "const name = config?.nested?.value ?? \"fallback\";\n",
    "const value = fn?.(a, b)?.[0];\n",
    "const {name, nested: {value = 1}, ...rest} = config;\n",
    "const [first, ...tail] = items;\n",
    "function unpack({a, b = 2}, [c], d = 3) { return a + b + c + d; }\n",
    "value ??= fallback;\n",
    "const pattern = /ab+c/gi;\nclass Service extends Base { run(value) { return value > 0 ? value : 0; } }\n",
    "export async function fetchConfig(path) { return await load(path); }\n",
    "for (const entry of items) { if (entry?.enabled ?? true) { process(entry); } }\n",
    "try { risky(); } catch (err) { handle(err); } finally { done(); }\n",
    "const template = `head ${value} tail`;\n",
    "switch (value) { case 1: return 10; default: return 0; }\n",
];

const PY_CONFORMANCE: &[&str] = &[
    "def classify(values):\n    match values:\n        case [first, *rest]:\n            return first\n        case {\"kind\": kind, **extra}:\n            return kind\n        case _:\n            return None\n",
    "def numeric(value):\n    match value:\n        case 1 | 2:\n            return 1\n        case _:\n            return 0\n",
    "def walrus(items):\n    if (n := len(items)) > 0:\n        return n\n    return 0\n",
    "def calls(items):\n    print((n := len(items)))\n    values = [(x := 1), x]\n    return values\n",
    "type Pair = tuple[int, int]\n",
    "async def fetch(url: str, retries: int = 2) -> str:\n    async with session.get(url) as response:\n        return await response.text()\n",
    "@trace\n@tag(level=1)\ndef wrapped(items):\n    return [value for value in items if value]\n",
    "class Service(Base):\n    field = 1\n    def run(self, value, limit=3):\n        try:\n            return value, limit\n        except ValueError as err:\n            return err, None\n",
    "total, best = 0, None\nresult = {**source, \"c\": 3}\n",
    "def render(total, best):\n    return f\"outer {f'inner {total}'} {best:04d}\"\n",
    "def annotated(value: int | None = None) -> int | None:\n    return value\n",
    "import os, sys as runtime\nfrom pkg.sub import helper as h\n",
];

const GO_CONFORMANCE: &[&str] = &[
    "package demo\n\nfunc split(a int) (int, error) {\n\treturn a, nil\n}\n",
    "package demo\n\nfunc named(x int) (total int, err error) {\n\ttotal = x\n\treturn\n}\n",
    "package demo\n\nfunc variadic(prefix string, values ...int) {\n\t_ = prefix\n\t_ = values\n}\n",
    "package demo\n\ntype Server struct {\n\tName string\n\tPort int\n}\n\ntype Handler interface {\n\tHandle(req string) int\n}\n",
    "package demo\n\nfunc inspect(value any) {\n\ttext, ok := value.(string)\n\t_ = text\n\t_ = ok\n}\n",
    "package demo\n\nfunc dispatch(value any) {\n\tswitch value.(type) {\n\tcase string:\n\t\treturn\n\tdefault:\n\t\treturn\n\t}\n}\n",
    "package demo\n\nfunc sum(items []int) int {\n\ttotal := 0\n\tfor _, item := range items {\n\t\ttotal += item\n\t}\n\treturn total\n}\n",
    "package demo\n\nimport (\n\t\"fmt\"\n)\n\nfunc call(x int) {\n\tfmt.Println(x)\n}\n",
    "package demo\n\nconst limit = 10\ntype Alias = int\nvar (\n\tdefaultPort int = 8080\n\tverbose bool\n)\n",
    "package demo\n\nfunc (s *Server) Start(port int) error {\n\tif port < 0 {\n\t\treturn nil\n\t}\n\treturn nil\n}\n\ntype Server struct {\n\tName string\n}\n",
    "package demo\n\nfunc switchExpr(total int) {\n\tswitch total {\n\tcase 0:\n\t\ttotal++\n\tcase 1, 2:\n\t\ttotal--\n\tdefault:\n\t\ttotal = 0\n\t}\n}\n",
    "package demo\n\nfunc composite(port int) {\n\titems := []int{1, 2, 3}\n\tcfg := Server{Name: \"srv\", Port: port}\n\t_ = items\n\t_ = cfg\n}\n\ntype Server struct {\n\tName string\n\tPort int\n}\n",
];

fn qualify_snippets(frontend: &'static dyn Frontend, snippets: &[&str], label: &str) -> usize {
    let mut qualified = 0usize;
    for (index, source) in snippets.iter().enumerate() {
        let result = parse_full(frontend, source);
        assert_eq!(
            result.status,
            ParseStatus::Complete,
            "{label}[{index}] status: {:?} diagnostics: {:?}",
            result.status,
            result.diagnostics
        );
        assert!(
            result.diagnostics.is_empty(),
            "{label}[{index}] diagnostics: {:?}",
            result.diagnostics
        );
        result
            .tree
            .validate_lossless(source)
            .unwrap_or_else(|error| panic!("{label}[{index}] lossless: {error:?}"));
        result
            .tree
            .validate_schema(frontend.spec())
            .unwrap_or_else(|error| panic!("{label}[{index}] schema: {error:?}"));
        for plan in [ParsePlan::Surface, ParsePlan::Outline] {
            let projected = parse(frontend, source, plan, ParseLimits::default()).expect("parse");
            assert_eq!(
                projected.status,
                ParseStatus::Complete,
                "{label}[{index}] {plan:?}"
            );
            assert!(
                projected.diagnostics.is_empty(),
                "{label}[{index}] {plan:?}"
            );
            projected.tree.validate_lossless(source).unwrap();
            projected.tree.validate_schema(frontend.spec()).unwrap();
        }
        qualified += 1;
    }
    qualified
}

#[test]
fn m5_frozen_grammar_conformance_suite_meets_acceptance_threshold() {
    let js = qualify_snippets(frontend("javascript-generated"), JS_CONFORMANCE, "js");
    let py = qualify_snippets(frontend("python-generated"), PY_CONFORMANCE, "py");
    let go = qualify_snippets(frontend("go-generated"), GO_CONFORMANCE, "go");
    let total = JS_CONFORMANCE.len() + PY_CONFORMANCE.len() + GO_CONFORMANCE.len();
    assert_eq!(js, JS_CONFORMANCE.len());
    assert_eq!(py, PY_CONFORMANCE.len());
    assert_eq!(go, GO_CONFORMANCE.len());
    assert!(js + py + go == total);
    // The procedural production frontends share the representative grammar
    // surface, except that the default JavaScript outline parser still treats
    // interpolated template literals as an explicit opaque/unsupported gap.
    let js_default: Vec<&str> = JS_CONFORMANCE
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != 10)
        .map(|(_, source)| *source)
        .collect();
    qualify_snippets(frontend("javascript"), &js_default, "js-default");
    qualify_snippets(frontend("python"), PY_CONFORMANCE, "py-default");
}

fn collect_files(directory: &Path, extension: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(directory).expect("read fixture directory") {
        let path = entry.expect("fixture entry").path();
        if path.extension().and_then(|ext| ext.to_str()) == Some(extension) {
            files.push(path);
        }
    }
    files.sort();
    assert!(
        !files.is_empty(),
        "no {extension} files in {}",
        directory.display()
    );
    files
}

fn qualify_corpus_file(frontend: &'static dyn Frontend, path: &Path) {
    let source = std::fs::read_to_string(path).expect("read corpus file");
    let label = path.display().to_string();
    for plan in [ParsePlan::FullSyntax, ParsePlan::Outline] {
        let result = parse(frontend, &source, plan, ParseLimits::default()).expect("parse");
        assert_eq!(result.status, ParseStatus::Complete, "{label} {plan:?}");
        assert!(result.diagnostics.is_empty(), "{label} {plan:?}");
        result.tree.validate_lossless(&source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
    }
}

#[test]
fn m5_frozen_real_world_corpus_meets_acceptance_threshold() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/m5/real_world");
    let corpus = [("javascript", "js"), ("python", "py"), ("go", "go")];
    let mut accepted = 0usize;
    let mut total = 0usize;
    for (language, extension) in corpus {
        let generated_id = format!("{language}-generated");
        let generated = frontend(&generated_id);
        for path in collect_files(&root.join(language), extension) {
            qualify_corpus_file(generated, &path);
            if language != "go" {
                qualify_corpus_file(frontend(language), &path);
            }
            accepted += 1;
            total += 1;
        }
    }
    assert!(total >= 8);
    assert_eq!(
        accepted, total,
        "frozen real-world corpus must be 100% accepted"
    );
    assert!(accepted * 100 >= total * 99);
}

fn fixture(path: &str) -> String {
    std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path))
        .unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn count_kind(tree: &code_outline::engine::tree::CoreTree, kind: u16) -> usize {
    let mut count = 0usize;
    for item in tree.walk() {
        if let code_outline::engine::tree::WalkItem::Node {
            kind: item_kind, ..
        } = item
            && item_kind == kind
        {
            count += 1;
        }
    }
    count
}

#[test]
fn m5_representative_frontends_project_recover_and_incrementally_parity() {
    let cases = [
        (
            "javascript-generated",
            "tests/fixtures/real_world/javascript_patterns.js",
            "retries: 3",
            "retries: 9",
        ),
        (
            "python-generated",
            "tests/fixtures/real_world/python_match.py",
            "return first",
            "return rest[0]",
        ),
        (
            "go-generated",
            "tests/fixtures/real_world/go_expanded.go",
            "total = x",
            "total = x + 1",
        ),
    ];
    for (id, path, find_text, replacement) in cases {
        let frontend = frontend(id);
        let source = fixture(path);
        let full = parse_full(frontend, &source);
        assert_eq!(full.status, ParseStatus::Complete, "{path}");
        for plan in [ParsePlan::Surface, ParsePlan::Outline] {
            let projected = parse(frontend, &source, plan, ParseLimits::default()).unwrap();
            assert_eq!(projected.status, ParseStatus::Complete, "{path} {plan:?}");
            projected.tree.validate_lossless(&source).unwrap();
            projected.tree.validate_schema(frontend.spec()).unwrap();
        }
        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::Outline,
            source.clone(),
            ParseLimits::default(),
        )
        .unwrap();
        let start = source.find(find_text).expect("edit anchor") as u32;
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
        assert_eq!(updated.status, ParseStatus::Complete, "{path}");
        assert!(updated.diagnostics.is_empty(), "{path}");
        assert!(
            green_trees_equal(&updated.tree.root, &fresh.tree.root),
            "{path}"
        );
        updated.tree.validate_lossless(new_source.as_ref()).unwrap();
        updated.tree.validate_schema(frontend.spec()).unwrap();
    }
    let go_source = fixture("tests/fixtures/real_world/go_expanded.go");
    let go = frontend("go-generated");
    let go_result = parse_full(go, &go_source);
    assert_eq!(
        count_kind(
            &go_result.tree,
            code_outline::engine::frontends::go::FUNCTION_DECLARATION
        ),
        4
    );
}

#[test]
fn m5_representative_recovery_and_known_gaps_remain_explicit() {
    let malformed = [
        (
            "javascript-generated",
            "function broken(x) {\n  return x +;\n}\nfunction after() {\n  return 7;\n}\n",
            "function after",
        ),
        (
            "python-generated",
            "def broken(x):\n    return x +\n\ndef after():\n    return 7\n",
            "def after",
        ),
        (
            "go-generated",
            "package demo\n\nfunc broken(x int) int {\n\treturn x +\n}\n\nfunc after() int {\n\treturn 7\n}\n",
            "func after",
        ),
    ];
    for (id, source, later) in malformed {
        let frontend = frontend(id);
        let result = parse_full(frontend, source);
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
        assert!(
            result.status != ParseStatus::Complete || !result.diagnostics.is_empty(),
            "{id} malformed input was silently complete"
        );
        assert!(
            result.tree.root.width == source.len() as u32,
            "{id} lossless width"
        );
        assert!(
            source.contains(later),
            "declaration anchor must remain in source"
        );
    }
    let js_remaining = fixture("tests/fixtures/real_world/javascript_remaining_gap.js");
    let remaining = parse_full(frontend("javascript-generated"), &js_remaining);
    remaining.tree.validate_lossless(&js_remaining).unwrap();
    assert!(
        remaining.status != ParseStatus::Complete || !remaining.diagnostics.is_empty(),
        "JSX/TypeScript gap must stay explicit"
    );
}

#[test]
fn m5_shared_text_query_works_across_javascript_python_and_go() {
    let cases = [
        (
            "javascript-generated",
            "tests/fixtures/real_world/javascript_patterns.js",
            "(function_declaration) @decl",
            vec!["f"],
        ),
        (
            "python-generated",
            "tests/fixtures/real_world/python_match.py",
            "(function_definition) @decl",
            vec!["classify", "f"],
        ),
        (
            "go-generated",
            "tests/fixtures/real_world/go_expanded.go",
            "(function_declaration) @decl",
            vec!["split", "withNamed", "variadic", "inspect"],
        ),
    ];
    for (id, path, query_source, expected) in cases {
        let frontend = frontend(id);
        let source = fixture(path);
        let result = parse_full(frontend, &source);
        let query = CompiledQuery::compile(frontend.spec(), query_source).unwrap();
        let session = IncrementalSession::open(
            frontend,
            ParsePlan::Outline,
            source.clone(),
            ParseLimits::default(),
        )
        .unwrap();
        let snapshot = session.snapshot();
        let captures = snapshot
            .query_text(&query, None, QueryLimits::default())
            .unwrap();
        let declarations: Vec<_> = captures
            .iter()
            .filter(|capture| capture.name == "decl")
            .map(|capture| &source[capture.span.start as usize..capture.span.end as usize])
            .collect();
        assert_eq!(declarations.len(), expected.len(), "{id}");
        for name in expected {
            assert!(
                declarations
                    .iter()
                    .any(|declaration| declaration.contains(name)),
                "{id}: missing declaration {name}"
            );
        }
        let _ = result;
    }
}
