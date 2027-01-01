#![cfg(feature = "grammar-dev")]

//! Wave 1 common L1/L2 declaration-fact conformance across the 11 primary
//! Core frontends. Expected facts are explicit per-language inventories
//! (kind/name/parent) plus exact span/signature checks, not counts or legacy
//! outline parity.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::facts::{DeclarationFactKind, declaration_facts_from_tree};
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::registry::find;
use code_outline::engine::source::EngineSpan as Span;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum K {
    Function,
    Class,
    Interface,
    Enum,
    Module,
    Value,
    Alias,
}

impl From<DeclarationFactKind> for K {
    fn from(value: DeclarationFactKind) -> Self {
        match value {
            DeclarationFactKind::Function => Self::Function,
            DeclarationFactKind::Class => Self::Class,
            DeclarationFactKind::Interface => Self::Interface,
            DeclarationFactKind::Enum => Self::Enum,
            DeclarationFactKind::Module => Self::Module,
            DeclarationFactKind::Value => Self::Value,
            DeclarationFactKind::Alias => Self::Alias,
        }
    }
}

struct Parsed {
    source: String,
    facts: Vec<code_outline::engine::facts::DeclarationFact>,
}

fn parse_and_lower(id: &str, path: &str) -> Parsed {
    let frontend = find(id).unwrap_or_else(|| panic!("missing frontend {id}"));
    let source = std::fs::read_to_string(path).unwrap();
    let result = parse(
        frontend,
        &source,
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
    assert!(
        result.diagnostics.is_empty(),
        "{id}: {:?}",
        result.diagnostics
    );
    result.tree.validate_lossless(&source).unwrap();
    result.tree.validate_schema(frontend.spec()).unwrap();
    let facts = declaration_facts_from_tree(frontend, &source, &result.tree)
        .unwrap_or_else(|| panic!("{id}: declaration lowering returned None"));
    Parsed { source, facts }
}

fn slice(source: &str, span: Span) -> &str {
    &source[span.start as usize..span.end as usize]
}

fn assert_fact_inventory(id: &str, path: &str, expected: &[(K, &str, Option<u32>)]) -> Parsed {
    let parsed = parse_and_lower(id, path);
    let actual: Vec<(K, String, Option<u32>)> = parsed
        .facts
        .iter()
        .map(|fact| {
            (
                fact.kind.into(),
                slice(&parsed.source, fact.name).to_owned(),
                fact.parent,
            )
        })
        .collect();
    let expected_owned: Vec<(K, String, Option<u32>)> = expected
        .iter()
        .map(|(kind, name, parent)| (*kind, (*name).to_owned(), *parent))
        .collect();
    assert_eq!(actual, expected_owned, "{id} declaration facts");

    for (index, fact) in parsed.facts.iter().enumerate() {
        assert!(fact.name.start < fact.name.end, "{id}#{index} empty name");
        assert!(
            fact.range.start <= fact.signature.start
                && fact.signature.end <= fact.range.end
                && fact.signature.start < fact.signature.end,
            "{id}#{index} signature outside range"
        );
        assert!(
            fact.name.start >= fact.range.start && fact.name.end <= fact.range.end,
            "{id}#{index} name outside range"
        );
        assert!(
            parsed.source.is_char_boundary(fact.range.start as usize)
                && parsed.source.is_char_boundary(fact.range.end as usize)
                && parsed
                    .source
                    .is_char_boundary(fact.signature.start as usize)
                && parsed.source.is_char_boundary(fact.signature.end as usize),
            "{id}#{index} non-UTF-8 span"
        );
        let name = slice(&parsed.source, fact.name);
        let signature = slice(&parsed.source, fact.signature);
        assert!(!signature.is_empty(), "{id}#{index} empty signature");
        assert!(
            signature.contains(name),
            "{id}#{index} signature {signature:?} missing name {name:?}"
        );
        if let Some(parent) = fact.parent {
            assert!(
                (parent as usize) < index,
                "{id}#{index} parent {parent} not preceding"
            );
        }
    }
    parsed
}

fn assert_exact_span(
    parsed: &Parsed,
    index: usize,
    expected_range: &str,
    expected_signature: &str,
) {
    let fact = &parsed.facts[index];
    assert_eq!(
        slice(&parsed.source, fact.range),
        expected_range,
        "fact {index} range"
    );
    assert_eq!(
        slice(&parsed.source, fact.signature),
        expected_signature,
        "fact {index} signature"
    );
}

fn assert_exact_name_span(parsed: &Parsed, index: usize, expected: &str) {
    assert_eq!(
        slice(&parsed.source, parsed.facts[index].name),
        expected,
        "fact {index} name"
    );
}

#[test]
fn javascript_l2_declaration_facts_match_expected_inventory_and_spans() {
    let parsed = assert_fact_inventory(
        "javascript",
        "tests/fixtures/real_world/javascript_supported.js",
        &[
            (K::Value, "pattern", None),
            (K::Value, "total", None),
            (K::Function, "classify", None),
            (K::Class, "Service", None),
            (K::Function, "constructor", Some(3)),
            (K::Function, "run", Some(3)),
            (K::Function, "map", None),
            (K::Function, "apply", None),
            (K::Value, "check", None),
        ],
    );
    assert_exact_span(&parsed, 0, "const pattern = /ab+c/gi;", "const pattern");
    assert_exact_span(
        &parsed,
        2,
        "function classify(value, fallback) {\n    if (value == null) {\n        return fallback;\n    }\n    return value;\n}",
        "function classify(value, fallback)",
    );
    assert_exact_span(
        &parsed,
        5,
        "run(value) {\n        let result = this.limit;\n        try {\n            for (let i = 0; i < value; i += 1) {\n                if (i % 2 == 0) {\n                    result += i;\n                } else {\n                    continue;\n                }\n            }\n            switch (result) {\n                case 0:\n                    break;\n                default:\n                    total = total + 1;\n            }\n        } catch (err) {\n            result = err;\n        } finally {\n            total = total + 1;\n        }\n        return result > 0 ? result : fallback;\n    }",
        "run(value)",
    );
}

#[test]
fn typescript_l2_declaration_facts_match_expected_inventory_and_spans() {
    let parsed = assert_fact_inventory(
        "typescript",
        "tests/fixtures/m7/conformance/typescript/representative.ts",
        &[
            (K::Interface, "User", None),
            (K::Value, "id", Some(0)),
            (K::Value, "name", Some(0)),
            (K::Value, "roles", Some(0)),
            (K::Alias, "Result", None),
            (K::Value, "ok", Some(4)),
            (K::Value, "value", Some(4)),
            (K::Value, "ok", Some(4)),
            (K::Value, "error", Some(4)),
            (K::Enum, "State", None),
            (K::Value, "Idle", Some(9)),
            (K::Value, "Loading", Some(9)),
            (K::Value, "Ready", Some(9)),
            (K::Class, "Repository", None),
            (K::Value, "items", Some(13)),
            (K::Function, "constructor", Some(13)),
            (K::Function, "load", Some(13)),
            (K::Function, "[Symbol.iterator]", Some(13)),
            (K::Function, "run", None),
        ],
    );
    assert_exact_span(
        &parsed,
        0,
        "export interface User<T extends string = string> {\n  readonly id: T;\n  name: string;\n  roles?: string[];\n}",
        "export interface User<T extends string = string>",
    );
    assert_exact_span(
        &parsed,
        14,
        "protected readonly items = new Map<string, T>();",
        "protected readonly items",
    );
    assert_exact_span(
        &parsed,
        18,
        "export async function run<T extends { id: string }>(repo: Repository<T>, id: string): Promise<Result<T>> {\n  const item = await repo.load(id);\n  if (item === undefined) {\n    return { ok: false, error: new Error(`missing ${id}`) };\n  }\n  return { ok: true, value: item };\n}",
        "export async function run<T extends { id: string }>(repo: Repository<T>, id: string): Promise<Result<T>>",
    );
}

#[test]
fn python_l2_declaration_facts_match_expected_inventory_and_spans() {
    let parsed = assert_fact_inventory(
        "python",
        "tests/fixtures/real_world/python_supported.py",
        &[
            (K::Function, "classify", None),
            (K::Function, "wrapped", None),
            (K::Class, "Service", None),
            (K::Value, "field", Some(2)),
            (K::Function, "run", Some(2)),
        ],
    );
    assert_exact_span(
        &parsed,
        1,
        "@trace\n@tag(level=1)\ndef wrapped(items):\n    total = 0\n    for item in items:\n        if item not in items:\n            continue\n        total = total + item\n    return total, len(items)",
        "def wrapped(items):",
    );
    assert_exact_span(&parsed, 3, "field = 1", "field = 1");
    assert_exact_span(
        &parsed,
        4,
        "@cached\n    def run(self, value, limit=3):\n        try:\n            with open() as handle, lock:\n                result = handle.read(value)\n        except ValueError as err:\n            result = err\n        except:\n            result = None\n        else:\n            result = result\n        finally:\n            done = True\n        return result, limit",
        "def run(self, value, limit=3):",
    );
}

#[test]
fn go_l2_declaration_facts_match_expected_inventory_and_spans() {
    let parsed = assert_fact_inventory(
        "go-generated",
        "tests/fixtures/real_world/go_supported.go",
        &[
            (K::Value, "limit", None),
            (K::Class, "Server", None),
            (K::Value, "Name", Some(1)),
            (K::Value, "Port", Some(1)),
            (K::Interface, "Handler", None),
            (K::Function, "Handle", Some(4)),
            (K::Value, "defaultPort", None),
            (K::Value, "verbose", None),
            (K::Alias, "Alias", None),
            (K::Function, "add", None),
            (K::Function, "Start", Some(1)),
        ],
    );
    assert_exact_span(
        &parsed,
        1,
        "Server struct {\n\tName string\n\tPort int\n}",
        "Server struct",
    );
    assert_exact_span(
        &parsed,
        9,
        "func add(a int, b int) int {\n\treturn a + b\n}",
        "func add(a int, b int) int",
    );
    assert_exact_name_span(&parsed, 10, "Start");
    assert_eq!(
        slice(&parsed.source, parsed.facts[10].signature),
        "func (s *Server) Start(port int) error"
    );
}

#[test]
fn rust_l2_declaration_facts_match_expected_inventory_and_spans() {
    let parsed = assert_fact_inventory(
        "rust-generated",
        "tests/fixtures/m7/conformance/rust/representative.rs",
        &[
            (K::Class, "Store", None),
            (K::Value, "values", Some(0)),
            (K::Value, "limit", Some(0)),
            (K::Interface, "Lookup", None),
            (K::Function, "get", Some(3)),
            (K::Function, "get", Some(0)),
            (K::Enum, "LoadError", None),
            (K::Value, "Missing", Some(6)),
            (K::Value, "Invalid", Some(6)),
            (K::Value, "code", Some(8)),
            (K::Function, "load", None),
            (K::Module, "nested", None),
            (K::Value, "LIMIT", Some(11)),
            (K::Function, "visible", Some(11)),
        ],
    );
    assert_exact_span(
        &parsed,
        0,
        "pub struct Store<K, V> {\n    values: HashMap<K, V>,\n    limit: usize,\n}",
        "pub struct Store<K, V>",
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[1].range),
        "values: HashMap<K, V>"
    );
    assert_eq!(slice(&parsed.source, parsed.facts[2].range), "limit: usize");
    assert_eq!(
        slice(&parsed.source, parsed.facts[3].signature),
        "pub trait Lookup<K, V>"
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[8].range),
        "Invalid { code: T }"
    );
    assert_eq!(slice(&parsed.source, parsed.facts[9].range), "code: T");
    assert_eq!(
        slice(&parsed.source, parsed.facts[10].signature),
        "pub async fn load<'a, K, V>(store: &'a Store<K, V>, key: &K, limit: usize) -> Result<&'a V, LoadError<usize>>"
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[13].signature),
        "pub fn visible() -> bool"
    );
}

#[test]
fn c_preprocessor_alternatives_keep_both_top_level_declarations() {
    let source = "#if defined(ENABLE_A)\nint enabled(void) { return 1; }\n#else\nint disabled(void) { return 0; }\n#endif\n";
    let frontend = find("c-generated").expect("C frontend");
    let parsed = parse(
        frontend,
        source,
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
    let facts = declaration_facts_from_tree(frontend, source, &parsed.tree)
        .expect("C declaration lowering");
    let names: Vec<&str> = facts
        .iter()
        .filter(|fact| fact.kind == DeclarationFactKind::Function)
        .map(|fact| slice(source, fact.name))
        .collect();
    assert_eq!(names, ["enabled", "disabled"]);
}

#[test]
fn cpp_preprocessor_alternatives_keep_both_top_level_declarations() {
    let source = "#if defined(ENABLE_A)\nint first;\n#else\nint second;\n#endif\n";
    let frontend = find("cpp-generated").expect("C++ frontend");
    let parsed = parse(
        frontend,
        source,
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
    let facts = declaration_facts_from_tree(frontend, source, &parsed.tree)
        .expect("C++ declaration lowering");
    let names: Vec<&str> = facts
        .iter()
        .filter(|fact| fact.kind == DeclarationFactKind::Value)
        .map(|fact| slice(source, fact.name))
        .collect();
    assert_eq!(names, ["first", "second"]);
}

#[test]
fn c_l2_declaration_facts_match_expected_inventory_and_spans() {
    let parsed = assert_fact_inventory(
        "c-generated",
        "tests/fixtures/m9/conformance/c/representative.c",
        &[
            (K::Alias, "size_type", None),
            (K::Class, "Node", None),
            (K::Value, "value", Some(1)),
            (K::Value, "next", Some(1)),
            (K::Enum, "Status", None),
            (K::Value, "STATUS_OK", Some(4)),
            (K::Value, "STATUS_BUSY", Some(4)),
            (K::Class, "Number", None),
            (K::Value, "integral", Some(7)),
            (K::Value, "real", Some(7)),
            (K::Value, "names", None),
            (K::Function, "checksum", None),
            (K::Function, "node_push", None),
            (K::Function, "node_append", None),
        ],
    );
    assert_exact_span(
        &parsed,
        0,
        "typedef unsigned long size_type;",
        "typedef unsigned long size_type;",
    );
    assert_exact_span(
        &parsed,
        1,
        "typedef struct Node {\n    int value;\n    struct Node *next;\n} Node;",
        "typedef struct Node",
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[6].range),
        "STATUS_BUSY = 2"
    );
    assert_exact_span(&parsed, 9, "double real;", "double real;");
    assert_exact_span(
        &parsed,
        10,
        "static const char *names[] = { \"alpha\", \"beta\", \"gamma\" };",
        "static const char *names[] = { \"alpha\", \"beta\", \"gamma\" };",
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[12].signature),
        "Node *node_push(Node *head, int value)"
    );
}

#[test]
fn cpp_l2_declaration_facts_match_expected_inventory_and_spans() {
    let parsed = assert_fact_inventory(
        "cpp-generated",
        "tests/fixtures/m9/conformance/cpp/representative.cpp",
        &[
            (K::Module, "demo::inventory", None),
            (K::Class, "Box", Some(0)),
            (K::Function, "Box", Some(1)),
            (K::Function, "get", Some(1)),
            (K::Function, "set", Some(1)),
            (K::Value, "value_", Some(1)),
            (K::Enum, "Kind", Some(0)),
            (K::Value, "Ready", Some(6)),
            (K::Value, "Busy", Some(6)),
            (K::Class, "Store", Some(0)),
            (K::Function, "Store", Some(9)),
            (K::Function, "count", Some(9)),
            (K::Function, "add", Some(9)),
            (K::Value, "items_", Some(9)),
            (K::Function, "count", Some(0)),
            (K::Alias, "StorePtr", Some(0)),
            (K::Function, "identity", Some(0)),
        ],
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[0].signature),
        "namespace demo::inventory"
    );
    assert!(
        slice(&parsed.source, parsed.facts[1].range)
            .starts_with("template <typename T>\nstruct Box"),
        "template range must include wrapper"
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[1].signature),
        "template <typename T>\nstruct Box"
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[2].signature),
        "explicit Box(T value) : value_(value)"
    );
    assert_eq!(slice(&parsed.source, parsed.facts[8].range), "Busy = 4");
    assert_eq!(
        slice(&parsed.source, parsed.facts[12].signature),
        "template <typename T>\n    void add(Box<T> item)"
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[14].signature),
        "int Store::count() const"
    );
}

#[test]
fn java_l2_declaration_facts_match_expected_inventory_and_spans() {
    let parsed = assert_fact_inventory(
        "java-generated",
        "tests/fixtures/m9/conformance/java/Representative.java",
        &[
            (K::Interface, "Repository", None),
            (K::Function, "find", Some(0)),
            (K::Function, "listAll", Some(0)),
            (K::Class, "MemoryRepository", None),
            (K::Value, "items", Some(3)),
            (K::Value, "limit", Some(3)),
            (K::Function, "MemoryRepository", Some(3)),
            (K::Function, "find", Some(3)),
            (K::Function, "listAll", Some(3)),
            (K::Class, "Entry", Some(3)),
            (K::Value, "value", Some(9)),
            (K::Function, "Entry", Some(9)),
            (K::Function, "value", Some(9)),
            (K::Enum, "Mode", None),
            (K::Value, "READY", Some(13)),
            (K::Value, "BUSY", Some(13)),
            (K::Value, "FAILED", Some(13)),
            (K::Class, "Point", None),
            (K::Value, "x", Some(17)),
            (K::Value, "y", Some(17)),
            (K::Function, "sum", Some(17)),
        ],
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[0].signature),
        "public sealed interface Repository<T> permits MemoryRepository"
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[3].signature),
        "public final class MemoryRepository<T> implements Repository<T>"
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[4].range),
        "private final List<T> items = new ArrayList<>();"
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[6].signature),
        "public MemoryRepository(int limit)"
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[17].signature),
        "record Point(int x, int y)"
    );
    assert_eq!(slice(&parsed.source, parsed.facts[15].range), "BUSY");
    assert_eq!(slice(&parsed.source, parsed.facts[18].range), "int x");
}

#[test]
fn csharp_l2_declaration_facts_match_expected_inventory_and_spans() {
    let parsed = assert_fact_inventory(
        "csharp-generated",
        "tests/fixtures/m7/conformance/csharp/representative.cs",
        &[
            (K::Module, "Demo.Inventory", None),
            (K::Class, "AuditedAttribute", Some(0)),
            (K::Value, "Name", Some(1)),
            (K::Function, "AuditedAttribute", Some(1)),
            (K::Class, "Store", Some(0)),
            (K::Value, "_items", Some(4)),
            (K::Value, "Count", Some(4)),
            (K::Value, "this", Some(4)),
            (K::Function, "TryGet", Some(4)),
            (K::Function, "CountAsync", Some(4)),
            (K::Enum, "Status", Some(0)),
            (K::Value, "Ready", Some(10)),
            (K::Value, "Busy", Some(10)),
            (K::Class, "Item", Some(0)),
            (K::Value, "Name", Some(13)),
            (K::Value, "Size", Some(13)),
            (K::Interface, "IRepository", Some(0)),
            (K::Function, "Find", Some(16)),
        ],
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[0].range),
        "namespace Demo.Inventory;"
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[4].signature),
        "public sealed class Store<TKey, TValue> where TKey : notnull"
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[7].range),
        "public TValue this[TKey key]\n    {\n        get => _items[key];\n        set => _items[key] = value;\n    }"
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[8].signature),
        "public bool TryGet(TKey key, out TValue? value)"
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[9].signature),
        "public async System.Threading.Tasks.Task<int> CountAsync()"
    );
    assert_eq!(
        slice(&parsed.source, parsed.facts[17].signature),
        "T? Find(string id)"
    );
    assert_eq!(slice(&parsed.source, parsed.facts[12].range), "Busy = 2");
    assert_eq!(slice(&parsed.source, parsed.facts[14].range), "string Name");
}

fn expected_component_facts() -> Vec<(K, String, Option<u32>)> {
    vec![
        (K::Interface, "User".into(), None),
        (K::Value, "id".into(), Some(0)),
        (K::Value, "name".into(), Some(0)),
        (K::Value, "roles".into(), Some(0)),
        (K::Alias, "Result".into(), None),
        (K::Value, "ok".into(), Some(4)),
        (K::Value, "value".into(), Some(4)),
        (K::Value, "ok".into(), Some(4)),
        (K::Value, "error".into(), Some(4)),
        (K::Enum, "State".into(), None),
        (K::Value, "Idle".into(), Some(9)),
        (K::Value, "Loading".into(), Some(9)),
        (K::Value, "Ready".into(), Some(9)),
        (K::Class, "Repository".into(), None),
        (K::Value, "items".into(), Some(13)),
        (K::Function, "constructor".into(), Some(13)),
        (K::Function, "load".into(), Some(13)),
        (K::Function, "[Symbol.iterator]".into(), Some(13)),
        (K::Function, "run".into(), None),
    ]
}

#[test]
fn vue_and_svelte_l2_declaration_facts_delegate_to_script_region_with_offsets() {
    for (id, path) in [
        (
            "vue",
            "tests/fixtures/m11/conformance/vue/Representative.vue",
        ),
        (
            "svelte",
            "tests/fixtures/m11/conformance/svelte/Representative.svelte",
        ),
    ] {
        let parsed = parse_and_lower(id, path);
        let actual: Vec<(K, String, Option<u32>)> = parsed
            .facts
            .iter()
            .map(|fact| {
                (
                    fact.kind.into(),
                    slice(&parsed.source, fact.name).to_owned(),
                    fact.parent,
                )
            })
            .collect();
        assert_eq!(actual, expected_component_facts(), "{id}");
        let script_open = parsed.source.find("<script lang=\"ts\">").unwrap();
        let content_start = script_open + "<script lang=\"ts\">".len();
        let user_at = parsed.source[content_start..]
            .find("interface User")
            .unwrap()
            + content_start;
        assert_eq!(
            parsed.facts[0].name.start as usize,
            user_at + "interface ".len()
        );
        let run_at = parsed.source[content_start..]
            .find("export async function run")
            .unwrap()
            + content_start;
        assert_eq!(parsed.facts[18].range.start as usize, run_at);
        assert_eq!(
            slice(&parsed.source, parsed.facts[18].signature),
            "export async function run<T extends { id: string }>(repo: Repository<T>, id: string): Promise<Result<T>>"
        );
    }
}
