use crate::{Language, SymbolKind, parse_outline};

fn assert_valid_spans(source: &str, result: &crate::ParseResult) {
    for (index, declaration) in result.declarations.iter().enumerate() {
        for range in [declaration.name, declaration.range, declaration.signature] {
            assert!(range.start() <= range.end());
            assert!(range.end() as usize <= source.len());
            assert!(source.is_char_boundary(range.start() as usize));
            assert!(source.is_char_boundary(range.end() as usize));
        }
        assert!(declaration.range.start() <= declaration.name.start());
        assert!(declaration.name.end() <= declaration.range.end());
        assert!(declaration.range.start() <= declaration.signature.start());
        assert!(declaration.signature.end() <= declaration.range.end());
        assert_eq!(
            declaration.own_scope.map(crate::ScopeId::index),
            declaration.own_scope.map(|_| index as u32)
        );
        assert!(declaration.parent_scope.is_none_or(|scope| {
            result
                .declarations
                .get(scope.index() as usize)
                .is_some_and(|parent| parent.own_scope == Some(scope))
        }));
    }
}

fn named(source: &str) -> Vec<(SymbolKind, &str)> {
    parse_outline(source, Language::CSharp)
        .unwrap()
        .declarations
        .iter()
        .map(|declaration| (declaration.kind, declaration.name.text(source).unwrap()))
        .collect()
}

#[test]
fn namespaces_types_members_and_scopes() {
    let source = r#"
namespace Outer.Inner
{
    [Serializable] // attribute trailing comment
    public partial class Client<T> : Base where T : class
    {
        public Client() { var fake = "void Fake() {}"; }
        public async Task<int> Get(T input) => 1;
        public string Name { get; set; }
        public int this[int index] { get => index; set { } }
        private int _count = ReadCount();
        public event EventHandler Changed;
        public class Nested { public void Run() {} }
    }
    public interface IService { void Call(); }
    public enum State { Ready, Done }
    public delegate void Complete(int code);
}
"#;
    let result = parse_outline(source, Language::CSharp).unwrap();
    assert_valid_spans(source, &result);
    let names: Vec<_> = result
        .declarations
        .iter()
        .map(|declaration| (declaration.kind, declaration.name.text(source).unwrap()))
        .collect();
    for expected in [
        (SymbolKind::Module, "Outer.Inner"),
        (SymbolKind::Class, "Client"),
        (SymbolKind::Function, "Client"),
        (SymbolKind::Function, "Get"),
        (SymbolKind::Value, "Name"),
        (SymbolKind::Value, "this"),
        (SymbolKind::Value, "_count"),
        (SymbolKind::Value, "Changed"),
        (SymbolKind::Class, "Nested"),
        (SymbolKind::Function, "Run"),
        (SymbolKind::Interface, "IService"),
        (SymbolKind::Enum, "State"),
        (SymbolKind::Class, "Complete"),
        (SymbolKind::Value, "Ready"),
        (SymbolKind::Value, "Done"),
    ] {
        assert!(
            names.contains(&expected),
            "missing {expected:?}; got {names:?}"
        );
    }
    assert!(!names.iter().any(|(_, name)| *name == "Fake"));
    assert!(result.declarations.iter().all(|declaration| {
        declaration
            .parent_scope
            .is_none_or(|scope| result.declarations.get(scope.index() as usize).is_some())
    }));
}

#[test]
fn file_scoped_namespace_aliases_and_docs() {
    let source = "/// API docs\nnamespace N;\nusing Alias = System.String;\npublic record Point(int X, int Y);\n";
    let result = parse_outline(source, Language::CSharp).unwrap();
    assert_valid_spans(source, &result);
    let namespace = &result.declarations[0];
    assert_eq!(namespace.kind, SymbolKind::Module);
    assert_eq!(namespace.name.text(source), Some("N"));
    assert_eq!(
        namespace.documentation.and_then(|range| range.text(source)),
        Some("/// API docs")
    );
    let names: Vec<_> = result
        .declarations
        .iter()
        .map(|declaration| declaration.name.text(source).unwrap())
        .collect();
    assert!(!names.contains(&"Alias"));
    assert!(names.contains(&"Point"));
    assert!(
        result.declarations[1..]
            .iter()
            .all(|declaration| declaration.parent_scope == namespace.own_scope)
    );
}

#[test]
fn attributes_and_initializer_calls_do_not_become_methods() {
    let source = r#"
class C
{
    [Obsolete("not a method")]
    public int Value = Compute(1, 2);
    private int Left = Read(), Right = Read();
    private readonly Dictionary<string, double> Cache = new Dictionary<string, double>();
    public int Count => Compute(3);
    public string[] Values { get; set; } = { "one", "two" };
    public static implicit operator bool(C value) => true;
    public static C operator +(C left, C right) => left;
    public void Real() { var s = $"{Call(1)} fake class Ghost {}"; }
}
"#;
    let names = named(source);
    assert!(names.contains(&(SymbolKind::Value, "Value")));
    assert!(names.contains(&(SymbolKind::Value, "Left")));
    assert!(names.contains(&(SymbolKind::Value, "Right")));
    assert!(names.contains(&(SymbolKind::Value, "Cache")));
    assert!(names.contains(&(SymbolKind::Value, "Count")));
    assert!(names.contains(&(SymbolKind::Value, "Values")));
    assert!(names.contains(&(SymbolKind::Function, "operator bool")));
    assert!(names.contains(&(SymbolKind::Function, "operator +")));
    assert!(names.contains(&(SymbolKind::Function, "Real")));
    assert!(!names.iter().any(|(_, name)| *name == "Compute"
        || *name == "Read"
        || *name == "Ghost"
        || *name == "double"));
}

#[test]
fn malformed_type_body_reports_unclosed_delimiter() {
    let parsed = parse_outline("class Broken { void M() {", Language::CSharp).unwrap();
    assert!(
        parsed
            .declarations
            .iter()
            .any(
                |declaration| declaration.name.text("class Broken { void M() {") == Some("Broken")
            )
    );
    assert!(!parsed.diagnostics.is_empty());
}

#[test]
fn bom_ranges_and_unicode_names_remain_valid() {
    let source = "\u{feff}namespace N; class Étage { public void 開く() {} }";
    let parsed = parse_outline(source, Language::CSharp).unwrap();
    for declaration in parsed.declarations {
        for range in [declaration.name, declaration.range, declaration.signature] {
            assert!(range.start() <= range.end());
            assert!(range.end() as usize <= source.len());
            assert!(source.is_char_boundary(range.start() as usize));
            assert!(source.is_char_boundary(range.end() as usize));
        }
    }
}

#[test]
fn local_functions_nested_scopes_docs_and_preprocessor_directives() {
    let source = r#"
namespace Acme;
class C
{
    /// A docs
#if DEBUG
    public void A() {}
#else
    public void B() {}
#endif
#if false
    public void Never() {}
#endif
    public void M()
    {
        /// local docs
        int Helper(int value) { return value + 1; }
        _ = Helper(1);
        void Nested()
        {
            int Inner() => 1;
        }
    }
}
"#;
    let result = parse_outline(source, Language::CSharp).unwrap();
    assert_valid_spans(source, &result);
    let decl = |name: &str| {
        result
            .declarations
            .iter()
            .find(|declaration| declaration.name.text(source) == Some(name))
            .unwrap_or_else(|| panic!("missing {name}"))
    };
    let method = decl("M");
    let helper = decl("Helper");
    let nested = decl("Nested");
    let inner = decl("Inner");
    assert_eq!(helper.parent_scope, method.own_scope);
    assert_eq!(nested.parent_scope, method.own_scope);
    assert_eq!(inner.parent_scope, nested.own_scope);
    assert_eq!(helper.signature.text(source), Some("int Helper(int value)"));
    assert_eq!(
        helper.range.text(source),
        Some("int Helper(int value) { return value + 1; }")
    );
    assert_eq!(
        helper.documentation.and_then(|range| range.text(source)),
        Some("/// local docs")
    );
    assert_eq!(inner.signature.text(source), Some("int Inner()"));
    assert_eq!(inner.range.text(source), Some("int Inner() => 1;"));
    for name in ["A", "B", "Never"] {
        assert_eq!(decl(name).parent_scope, decl("C").own_scope);
    }
    assert!(!result.declarations.iter().any(|declaration| {
        declaration
            .name
            .text(source)
            .is_some_and(|name| name == "DEBUG" || name == "endif" || name == "else")
    }));
}
