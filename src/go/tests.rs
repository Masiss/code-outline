use super::parse;
use crate::DiagnosticKind;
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
fn go_types_methods_fields_and_docs() {
    let source = r#"// Package demo
package demo

// Server docs
type Server struct {
    // address docs
    addr string
    mu   sync.Mutex
    *Base
}

type Handler interface {
    Serve(req Request) Response
}

type Alias = map[string]int
type MyInt int

// Run starts it
func (s *Server) Run(ctx context.Context) error {
    local := func() { }
    return nil
}

func Parse[T any](input []T) ([]T, error) {
    return input, nil
}

const (
    // Max docs
    Max = 10
    Min = 1
)

var global, other int = 1, 2
"#;
    let parsed = parse(source);
    invariants(source, &parsed);
    let names: Vec<_> = parsed
        .declarations
        .iter()
        .map(|d| (d.kind, d.name.text(source).unwrap()))
        .collect();
    for expected in [
        (SymbolKind::Class, "Server"),
        (SymbolKind::Value, "addr"),
        (SymbolKind::Value, "mu"),
        (SymbolKind::Value, "Base"),
        (SymbolKind::Interface, "Handler"),
        (SymbolKind::Function, "Serve"),
        (SymbolKind::Alias, "Alias"),
        (SymbolKind::Alias, "MyInt"),
        (SymbolKind::Function, "Run"),
        (SymbolKind::Function, "Parse"),
        (SymbolKind::Value, "Max"),
        (SymbolKind::Value, "Min"),
        (SymbolKind::Value, "global"),
        (SymbolKind::Value, "other"),
    ] {
        assert!(
            names.contains(&expected),
            "missing {expected:?} in {names:?}"
        );
    }
    assert!(
        !names
            .iter()
            .any(|(_, n)| *n == "local" || *n == "package" || *n == "demo")
    );
    let server = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("Server"))
        .unwrap();
    let addr = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("addr"))
        .unwrap();
    assert_eq!(addr.parent_scope, server.own_scope);
    assert!(
        addr.documentation
            .unwrap()
            .text(source)
            .unwrap()
            .contains("address docs")
    );
    let run = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("Run"))
        .unwrap();
    assert_eq!(run.parent_scope, server.own_scope);
    assert!(
        run.documentation
            .unwrap()
            .text(source)
            .unwrap()
            .contains("Run starts it")
    );
    let parse_fn = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("Parse"))
        .unwrap();
    assert!(
        parse_fn
            .signature
            .text(source)
            .unwrap()
            .starts_with("func Parse[T any](input []T) ([]T, error)")
    );
}

#[test]
fn go_malformed_and_literals() {
    let source = "package p\nvar s = `func Fake() {`\nfunc Broken() {";
    let parsed = parse(source);
    invariants(source, &parsed);
    assert!(
        parsed
            .declarations
            .iter()
            .any(|d| d.name.text(source) == Some("Broken"))
    );
    assert!(
        !parsed
            .declarations
            .iter()
            .any(|d| d.name.text(source) == Some("Fake"))
    );
    assert!(
        parsed
            .diagnostics
            .iter()
            .any(|d| d.kind == crate::DiagnosticKind::UnclosedDelimiter)
    );
}

#[test]
fn go_file_comments_package_and_import_do_not_leak_into_function_docs() {
    let source = "// Copyright header\npackage main\n\n// import comment\nimport \"fmt\"\n\n// Run docs\nfunc Run() { fmt.Println(\"x\") }\n";
    let parsed = parse(source);
    invariants(source, &parsed);
    let run = parsed
        .declarations
        .iter()
        .find(|item| item.name.text(source) == Some("Run"))
        .unwrap();
    assert_eq!(run.documentation.unwrap().text(source), Some("// Run docs"));
}

#[test]
fn iso_embedded_interface_entries_do_not_swallow_following_methods() {
    let source = "package p\ntype Querier interface {\n\tLabelQuerier\n\tSelect(x int) string\n\tStringMatcher\n\tMatch(s string) bool\n}\n";
    let parsed = parse(source);
    invariants(source, &parsed);
    let functions = parsed
        .declarations
        .iter()
        .filter(|item| item.kind == SymbolKind::Function)
        .map(|item| item.name.text(source).unwrap_or(""))
        .collect::<Vec<_>>();
    assert_eq!(functions, ["Select", "Match"]);
}

#[test]
fn malformed_grouped_type_does_not_stall_or_emit_spurious_members() {
    let source = "package p\ntype (x int) int { return x }\ntype T struct { A int }\n";
    let parsed = parse(source);
    invariants(source, &parsed);
    assert!(!parsed.declarations.is_empty());
}

#[test]
fn malformed_grouped_var_and_const_do_not_stall() {
    for source in [
        "package p\nvar (}\nvar x = 1\n",
        "package p\nconst (}\nconst y = 2\n",
    ] {
        let parsed = parse(source);
        invariants(source, &parsed);
        assert!(
            parsed
                .diagnostics
                .iter()
                .any(|d| matches!(d.kind, DiagnosticKind::UnclosedDelimiter))
        );
    }
}
