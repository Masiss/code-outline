#![cfg(feature = "grammar-dev")]

//! Schema-driven Core-tree declaration lowering for generated Go and Rust
//! frontends: names come from schema `name` fields, nested members carry
//! parent facts, function bodies never leak local declarations.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::facts::{DeclarationFactKind, declaration_facts_from_tree};
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::registry::find;

fn facts_for(id: &str, source: &str) -> Vec<(DeclarationFactKind, String, Option<u32>, bool)> {
    let frontend = find(id).expect("generated frontend");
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
    assert!(
        result.diagnostics.is_empty(),
        "{id}: {:?}",
        result.diagnostics
    );
    let facts = declaration_facts_from_tree(frontend, source, &result.tree)
        .unwrap_or_else(|| panic!("{id} must lower declarations from a clean Core tree"));
    facts
        .into_iter()
        .map(|fact| {
            let name = source[fact.name.start as usize..fact.name.end as usize].to_owned();
            (fact.kind, name, fact.parent, fact.opens_scope)
        })
        .collect()
}

#[test]
fn go_generated_lowers_top_level_and_nested_declarations_from_schema_fields() {
    let source = r#"package demo

type Point struct {
	X int
	Y int
}

type Reader interface {
	Read(p []byte) (int, error)
}

type Alias = int

var Global = 1
const Limit = 10

func Add(a, b int) int {
	return a + b
}

func (p *Point) Move(dx int) {
	_ = dx
}
"#;
    let facts = facts_for("go-generated", source);
    let names: Vec<&str> = facts.iter().map(|(_, name, _, _)| name.as_str()).collect();
    for expected in [
        "Point", "X", "Y", "Reader", "Read", "Alias", "Global", "Limit", "Add", "Move",
    ] {
        assert!(names.contains(&expected), "missing {expected}: {facts:?}");
    }
    let point = facts
        .iter()
        .position(|(_, name, _, _)| name == "Point")
        .unwrap() as u32;
    assert!(
        facts
            .iter()
            .any(|(_, name, parent, _)| name == "X" && *parent == Some(point))
    );
    let reader = facts
        .iter()
        .position(|(_, name, _, _)| name == "Reader")
        .unwrap() as u32;
    assert!(
        facts
            .iter()
            .any(|(_, name, parent, _)| name == "Read" && *parent == Some(reader))
    );
    assert!(
        facts
            .iter()
            .any(|(kind, name, _, _)| name == "Reader" && *kind == DeclarationFactKind::Interface)
    );
    assert!(
        facts
            .iter()
            .any(|(kind, name, _, _)| name == "Add" && *kind == DeclarationFactKind::Function)
    );
    assert!(
        facts
            .iter()
            .any(|(kind, name, _, _)| name == "Move" && *kind == DeclarationFactKind::Function)
    );
}

#[test]
fn rust_generated_lowers_items_methods_and_nested_types_without_body_leaks() {
    let source = r#"mod outer {
    pub fn helper(x: i32) -> i32 { x + 1 }
    struct Inner { value: i32 }
}

trait Runner {
    fn run(&self);
}

enum Mode { Fast, Slow }

const LIMIT: usize = 4;
static COUNT: i32 = 0;

fn main() {
    let local = 1;
}
"#;
    let facts = facts_for("rust-generated", source);
    let names: Vec<&str> = facts.iter().map(|(_, name, _, _)| name.as_str()).collect();
    for expected in [
        "outer", "helper", "Inner", "Runner", "run", "Mode", "LIMIT", "COUNT", "main",
    ] {
        assert!(names.contains(&expected), "missing {expected}: {facts:?}");
    }
    assert!(!names.contains(&"local"), "function body leaked: {facts:?}");
    let outer = facts
        .iter()
        .position(|(_, name, _, _)| name == "outer")
        .unwrap() as u32;
    assert!(
        facts
            .iter()
            .any(|(_, name, parent, _)| name == "helper" && *parent == Some(outer))
    );
    let runner = facts
        .iter()
        .position(|(_, name, _, _)| name == "Runner")
        .unwrap() as u32;
    assert!(
        facts
            .iter()
            .any(|(_, name, parent, _)| name == "run" && *parent == Some(runner))
    );
}

#[test]
fn c_generated_lowers_aggregate_trailing_declarators_and_alternate_branches() {
    let source = r#"typedef enum { RED, GREEN } Color;
typedef struct { int x; } Point, *PointPtr;
struct Outer {
    enum { A, B } field;
    struct { int y; } nested;
};
#if defined(A)
int first_branch;
#else
int alternate_branch;
#endif
"#;
    let facts = facts_for("c-generated", source);
    let names: Vec<&str> = facts.iter().map(|(_, name, _, _)| name.as_str()).collect();
    for expected in [
        "Color",
        "RED",
        "GREEN",
        "Point",
        "x",
        "PointPtr",
        "Outer",
        "A",
        "B",
        "field",
        "y",
        "nested",
        "first_branch",
        "alternate_branch",
    ] {
        assert!(names.contains(&expected), "missing {expected}: {facts:?}");
    }
    let color = facts
        .iter()
        .position(|(kind, name, _, _)| *kind == DeclarationFactKind::Enum && *name == "Color")
        .unwrap() as u32;
    assert!(
        facts
            .iter()
            .any(|(_, name, parent, _)| name == "RED" && *parent == Some(color))
    );
    let point = facts
        .iter()
        .position(|(kind, name, _, _)| *kind == DeclarationFactKind::Class && *name == "Point")
        .unwrap() as u32;
    assert!(
        facts
            .iter()
            .any(|(_, name, parent, _)| name == "x" && *parent == Some(point))
    );
    assert!(facts.iter().any(|(kind, name, parent, _)| {
        *kind == DeclarationFactKind::Alias && name == "PointPtr" && parent.is_none()
    }));
    let outer = facts
        .iter()
        .position(|(kind, name, _, _)| *kind == DeclarationFactKind::Class && *name == "Outer")
        .unwrap() as u32;
    for field in ["A", "B", "field", "y", "nested"] {
        assert!(
            facts
                .iter()
                .any(|(_, name, parent, _)| name == field && *parent == Some(outer)),
            "missing nested field {field}: {facts:?}"
        );
    }
}

#[test]
fn cpp_generated_lowers_conditional_branch_headers_sharing_one_body() {
    let source = r#"#if defined(A)
int first(int x) {
#else
int second(int x) {
#endif
    return x;
}
"#;
    let facts = facts_for("cpp-generated", source);
    let names: Vec<&str> = facts.iter().map(|(_, name, _, _)| name.as_str()).collect();
    for expected in ["first", "second"] {
        assert!(names.contains(&expected), "missing {expected}: {facts:?}");
    }
    assert_eq!(
        names.iter().filter(|name| **name == "first").count(),
        1,
        "{facts:?}"
    );
    assert_eq!(
        names.iter().filter(|name| **name == "second").count(),
        1,
        "{facts:?}"
    );
}
