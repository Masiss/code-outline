use super::parse;
use crate::{ParseResult, ScopeId, SymbolKind};

fn invariants(source: &str, parsed: &ParseResult) {
    for (index, item) in parsed.declarations.iter().enumerate() {
        for range in [item.name, item.range, item.signature] {
            assert!(range.start() <= range.end());
            assert!(range.end() as usize <= source.len());
            assert!(source.is_char_boundary(range.start() as usize));
            assert!(source.is_char_boundary(range.end() as usize));
        }
        assert!(item.range.start() <= item.name.start());
        assert!(item.name.end() <= item.range.end());
        assert!(item.range.start() <= item.signature.start());
        assert!(item.signature.end() <= item.range.end());
        assert_eq!(
            item.own_scope.map(ScopeId::index),
            item.own_scope.map(|_| index as u32)
        );
        assert!(item.parent_scope.is_none_or(|scope| {
            parsed
                .declarations
                .get(scope.index() as usize)
                .is_some_and(|p| p.own_scope == Some(scope))
        }));
    }
}

#[test]
fn c_functions_structs_enums_and_typedefs() {
    let source = r#"
typedef unsigned long size_t;
typedef struct Node {
    int value;
    struct Node *next;
    void (*visit)(int value);
    unsigned flags : 3;
} Node, *NodePtr;
enum State { Ready, Busy = 3, Done };
static int compare(const void *left, const void *right);
int sum(int a, int b) {
    struct Local { int ignored; } local;
    return a + b;
}
struct Node *make_node(int value);
int (*callback)(void);
"#;
    let parsed = parse(source);
    invariants(source, &parsed);
    let names: Vec<_> = parsed
        .declarations
        .iter()
        .map(|d| (d.kind, d.name.text(source).unwrap()))
        .collect();
    for expected in [
        (SymbolKind::Alias, "size_t"),
        (SymbolKind::Class, "Node"),
        (SymbolKind::Value, "value"),
        (SymbolKind::Value, "next"),
        (SymbolKind::Value, "visit"),
        (SymbolKind::Value, "flags"),
        (SymbolKind::Alias, "NodePtr"),
        (SymbolKind::Enum, "State"),
        (SymbolKind::Value, "Ready"),
        (SymbolKind::Value, "Busy"),
        (SymbolKind::Value, "Done"),
        (SymbolKind::Function, "compare"),
        (SymbolKind::Function, "sum"),
        (SymbolKind::Function, "make_node"),
        (SymbolKind::Value, "callback"),
    ] {
        assert!(
            names.contains(&expected),
            "missing {expected:?} in {names:?}"
        );
    }
    assert!(
        !names
            .iter()
            .any(|(_, n)| *n == "Local" || *n == "ignored" || *n == "local")
    );
    let node = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("Node") && d.kind == SymbolKind::Class)
        .unwrap();
    let field = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("value"))
        .unwrap();
    assert_eq!(
        field.parent_scope.map(ScopeId::index),
        node.own_scope.map(ScopeId::index)
    );
    let sum = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("sum"))
        .unwrap();
    assert_eq!(sum.signature.text(source), Some("int sum(int a, int b)"));
    assert!(
        sum.range
            .text(source)
            .unwrap()
            .ends_with("return a + b;\n}")
    );
    assert!(parsed.diagnostics.is_empty());
}

#[test]
fn c_functions_pointers_anonymous_aggregates_and_macros() {
    let source = r#"
typedef void (*callback_t)(int code);
typedef enum { RED, GREEN = 2, BLUE } Color;
typedef struct { int x; int y; } Point;
struct outer { struct { int inner; } nested; union { long a; double b; } value; };
int (*select_handler(int kind))(int) { return 0; }
EXPORT_SYMBOL(sum);
#define FAKE struct NotReal { int field; };
int main(void) { return 0; }
"#;
    let parsed = parse(source);
    invariants(source, &parsed);
    let names: Vec<_> = parsed
        .declarations
        .iter()
        .map(|d| (d.kind, d.name.text(source).unwrap()))
        .collect();
    for expected in [
        (SymbolKind::Alias, "callback_t"),
        (SymbolKind::Enum, "Color"),
        (SymbolKind::Value, "RED"),
        (SymbolKind::Value, "GREEN"),
        (SymbolKind::Value, "BLUE"),
        (SymbolKind::Class, "Point"),
        (SymbolKind::Value, "x"),
        (SymbolKind::Value, "y"),
        (SymbolKind::Class, "outer"),
        (SymbolKind::Value, "nested"),
        (SymbolKind::Value, "value"),
        (SymbolKind::Function, "main"),
    ] {
        assert!(
            names.contains(&expected),
            "missing {expected:?} in {names:?}"
        );
    }
    assert!(
        !names
            .iter()
            .any(|(_, n)| n.starts_with("NotReal") || *n == "FAKE" || *n == "field")
    );
}

#[test]
fn c_malformed_input_reports_diagnostic_and_keeps_partial_declarations() {
    let source = "struct Broken { int field;";
    let parsed = parse(source);
    invariants(source, &parsed);
    assert!(
        parsed
            .declarations
            .iter()
            .any(|d| d.name.text(source) == Some("Broken"))
    );
    assert!(
        parsed
            .diagnostics
            .iter()
            .any(|d| d.kind == crate::DiagnosticKind::UnclosedDelimiter)
    );
}

#[test]
fn c_preceding_comments_are_attached_as_documentation() {
    let source = r#"
/* file header */
/** Documented function. */
int documented(int value) { return value; }

// line one
// line two
static int lines(void) { return 0; }

int trailing; /* not leading */
int next(void) { return 1; }
"#;
    let parsed = parse(source);
    invariants(source, &parsed);
    let documented = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("documented"))
        .unwrap();
    assert_eq!(
        documented.documentation.unwrap().text(source),
        Some("/* file header */\n/** Documented function. */")
    );
    let lines = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("lines"))
        .unwrap();
    assert_eq!(
        lines.documentation.unwrap().text(source),
        Some("// line one\n// line two")
    );
    let next = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("next"))
        .unwrap();
    assert_eq!(
        next.documentation.unwrap().text(source),
        Some("/* not leading */")
    );
}

#[test]
fn minified_declarations_keep_preceding_doc_detection() {
    let source = "int f(int x){return x;};int g(int y){return y;};\nint h(void){return 0;}\n";
    let parsed = parse(source);
    invariants(source, &parsed);
    let names: Vec<_> = parsed
        .declarations
        .iter()
        .map(|d| d.name.text(source).unwrap())
        .collect();
    assert_eq!(names, ["f", "g", "h"]);
    assert!(
        parsed
            .declarations
            .iter()
            .all(|d| d.documentation.is_none())
    );
    let documented = "/** doc */\nint f(void);\n";
    let parsed = parse(documented);
    invariants(documented, &parsed);
    assert!(parsed.declarations[0].documentation.is_some());
}
