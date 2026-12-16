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
fn java_classes_interfaces_records_fields_methods_and_docs() {
    let source = r#"
/** Client docs */
package demo;
import java.util.List;
/** Service docs */
public interface Service {
    /** call docs */
    String call(String input);
    int VERSION = 1;
}
public class Client<T> extends Base implements Service {
    /** field docs */
    private final List<T> items = List.of();
    private int count, other;
    public Client() { int localValue = 0; }
    @Override
    public String call(String input) {
        class Local {}
        return input;
    }
    static { int localStatic = 1; }
    public class Nested { void run() {} }
    public enum State { READY, DONE; public boolean ok() { return true; } }
    public record Point(int x, int y) { public int sum() { return x + y; } }
}
"#;
    let parsed = parse(source);
    invariants(source, &parsed);
    let names: Vec<_> = parsed
        .declarations
        .iter()
        .map(|d| (d.kind, d.name.text(source).unwrap()))
        .collect();
    for expected in [
        (SymbolKind::Interface, "Service"),
        (SymbolKind::Function, "call"),
        (SymbolKind::Value, "VERSION"),
        (SymbolKind::Class, "Client"),
        (SymbolKind::Value, "items"),
        (SymbolKind::Value, "count"),
        (SymbolKind::Value, "other"),
        (SymbolKind::Function, "Client"),
        (SymbolKind::Function, "call"),
        (SymbolKind::Class, "Nested"),
        (SymbolKind::Function, "run"),
        (SymbolKind::Enum, "State"),
        (SymbolKind::Value, "READY"),
        (SymbolKind::Value, "DONE"),
        (SymbolKind::Function, "ok"),
        (SymbolKind::Class, "Point"),
        (SymbolKind::Value, "x"),
        (SymbolKind::Value, "y"),
        (SymbolKind::Function, "sum"),
    ] {
        assert!(
            names.contains(&expected),
            "missing {expected:?} in {names:?}"
        );
    }
    assert!(
        !names
            .iter()
            .any(|(_, n)| { *n == "localValue" || *n == "localStatic" || *n == "Local" })
    );
    let service = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("Service"))
        .unwrap();
    assert!(
        service
            .documentation
            .unwrap()
            .text(source)
            .unwrap()
            .contains("Service docs")
    );
    let call = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("call") && d.documentation.is_some())
        .unwrap();
    assert!(
        call.documentation
            .unwrap()
            .text(source)
            .unwrap()
            .contains("call docs")
    );
    let items = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("items"))
        .unwrap();
    assert!(
        items
            .documentation
            .unwrap()
            .text(source)
            .unwrap()
            .contains("field docs")
    );
}

#[test]
fn java_malformed_and_literals() {
    let source = "class C { String s = \"class Fake {}\"; char c = '{'; void broken() {";
    let parsed = parse(source);
    invariants(source, &parsed);
    assert!(
        parsed
            .declarations
            .iter()
            .any(|d| d.name.text(source) == Some("broken"))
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
fn annotations_on_methods_and_fields_do_not_consume_types_or_leak_docs() {
    let source = r#"
interface Service {
    /** proceed docs */
    @Nullable Object proceed() throws Throwable;
    /** this docs */
    @Nullable Object getThis();
}
class C {
    @Deprecated
    public String call(int x) throws Exception {
        return "";
    }
    @Nullable
    private String value = "x";
}
"#;
    let parsed = parse(source);
    invariants(source, &parsed);
    let names: Vec<_> = parsed
        .declarations
        .iter()
        .map(|d| {
            (
                d.kind,
                d.name.text(source).unwrap(),
                d.signature.text(source).unwrap(),
            )
        })
        .collect();
    assert!(
        names
            .iter()
            .any(|(kind, name, sig)| *kind == SymbolKind::Function
                && *name == "proceed"
                && *sig == "Object proceed() throws Throwable")
    );
    assert!(
        names
            .iter()
            .any(|(kind, name, sig)| *kind == SymbolKind::Function
                && *name == "getThis"
                && *sig == "Object getThis()")
    );
    assert!(
        names
            .iter()
            .any(|(kind, name, sig)| *kind == SymbolKind::Function
                && *name == "call"
                && *sig == "public String call(int x) throws Exception")
    );
    let get_this = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("getThis"))
        .unwrap();
    assert_eq!(
        get_this.documentation.unwrap().text(source),
        Some("/** this docs */")
    );
    assert!(
        !parsed
            .declarations
            .iter()
            .any(|d| d.name.text(source) == Some("Throwable"))
    );
}

#[test]
fn field_named_var_and_anonymous_class_initializer_are_parsed_without_false_members() {
    let source = r#"
class C {
    private @Nullable String var;
    private static final Type TYPE = new Holder<List<String>>() { }.getType();
    void run() {}
}
"#;
    let parsed = parse(source);
    invariants(source, &parsed);
    let names: Vec<_> = parsed
        .declarations
        .iter()
        .map(|d| (d.kind, d.name.text(source).unwrap()))
        .collect();
    assert!(names.contains(&(SymbolKind::Value, "var")));
    assert!(names.contains(&(SymbolKind::Value, "TYPE")));
    assert!(names.contains(&(SymbolKind::Function, "run")));
    assert!(!names.iter().any(|(_, n)| *n == "String" || *n == "getType"));
}

#[test]
fn record_header_components_are_indexed_in_record_scope() {
    let source = r#"
public record Point<T>(@Anno int x, List<T> values, String... names) {
    public int sum() { return x; }
}
"#;
    let parsed = parse(source);
    invariants(source, &parsed);
    let names: Vec<_> = parsed
        .declarations
        .iter()
        .map(|d| {
            (
                d.kind,
                d.name.text(source).unwrap(),
                d.parent_scope.map(|s| {
                    parsed.declarations[s.index() as usize]
                        .name
                        .text(source)
                        .unwrap()
                }),
            )
        })
        .collect();
    for component in ["x", "values", "names"] {
        assert!(
            names.contains(&(SymbolKind::Value, component, Some("Point"))),
            "missing record component {component} in {names:?}"
        );
    }
    assert!(names.contains(&(SymbolKind::Function, "sum", Some("Point"))));
}
