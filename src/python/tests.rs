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
fn python_indentation_decorators_nesting_annotations_and_docstrings() {
    let source = r#"
# module comment
"""Module docstring."""

@decorator(arg=1)
class Service(Base):
    """Service docs."""

    value: int = 10

    def __init__(self, name: str) -> None:
        """Init docs."""
        self.name = name

    @property
    def title(self) -> str:
        def inner(x: int) -> int:
            return x + 1
        return self.name

    class Nested:
        pass

async def run(item: Service, *args, **kwargs) -> list[int]:
    """Run docs."""
    if item:
        def conditional() -> None:
            pass
    return []

def plain():
    x = """not a doc""" + "x"
    def local():
        pass
"#;
    let parsed = parse(source);
    invariants(source, &parsed);
    let names: Vec<_> = parsed
        .declarations
        .iter()
        .map(|d| (d.kind, d.name.text(source).unwrap()))
        .collect();
    for expected in [
        (SymbolKind::Class, "Service"),
        (SymbolKind::Function, "__init__"),
        (SymbolKind::Function, "title"),
        (SymbolKind::Function, "inner"),
        (SymbolKind::Class, "Nested"),
        (SymbolKind::Function, "run"),
        (SymbolKind::Function, "conditional"),
        (SymbolKind::Function, "plain"),
        (SymbolKind::Function, "local"),
    ] {
        assert!(
            names.contains(&expected),
            "missing {expected:?} in {names:?}"
        );
    }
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
    let init = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("__init__"))
        .unwrap();
    assert_eq!(init.parent_scope, service.own_scope);
    assert!(
        init.documentation
            .unwrap()
            .text(source)
            .unwrap()
            .contains("Init docs")
    );
    let title = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("title"))
        .unwrap();
    let inner = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("inner"))
        .unwrap();
    assert_eq!(inner.parent_scope, title.own_scope);
    let run = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("run"))
        .unwrap();
    assert!(
        !run.signature
            .text(source)
            .unwrap()
            .starts_with("@decorator(arg=1)\nclass Service")
    );
    assert!(
        run.signature
            .text(source)
            .unwrap()
            .starts_with("async def run(item: Service, *args, **kwargs) -> list[int]")
    );
    let plain = parsed
        .declarations
        .iter()
        .find(|d| d.name.text(source) == Some("plain"))
        .unwrap();
    assert!(plain.documentation.is_none());
}

#[test]
fn python_malformed_and_string_contents() {
    let source = "def broken():\n    text = '''def Fake():\\n'''\n    pass\n";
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
}

#[test]
fn python_signatures_exclude_decorators_and_include_colon() {
    let source = "class Service:\n    @property\n    def value(self) -> int:\n        \"\"\"value docs\"\"\"\n        return 1\n";
    let parsed = parse(source);
    invariants(source, &parsed);
    let value = parsed
        .declarations
        .iter()
        .find(|item| item.name.text(source) == Some("value"))
        .unwrap();
    assert_eq!(
        value.signature.text(source),
        Some("def value(self) -> int:")
    );
    assert_eq!(
        value.range.text(source).unwrap(),
        "@property\n    def value(self) -> int:\n        \"\"\"value docs\"\"\"\n        return 1"
    );
}
