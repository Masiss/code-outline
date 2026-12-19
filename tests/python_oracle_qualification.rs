use code_outline::engine::api::Engine;
use code_outline::engine::frontend::ParsePlan;
use std::io::Write;
use std::process::{Command, Stdio};

const PY_ORACLE: &str = r#"
import ast, sys
source = sys.stdin.read()
lines = source.splitlines(keepends=True)
def byte_offset(lineno, col):
    return sum(len(line.encode('utf-8')) for line in lines[:lineno-1]) + col
tree = ast.parse(source)
def visit(node):
    for child in ast.iter_child_nodes(node):
        if isinstance(child, (ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef)):
            kind = 'class' if isinstance(child, ast.ClassDef) else 'function'
            name = child.name
            start = byte_offset(child.lineno, child.col_offset)
            print(f"{kind}\t{name}\t{start}")
        visit(child)
visit(tree)
"#;

#[test]
#[ignore = "requires python3 reference ast oracle"]
fn python_reference_ast_declaration_oracle() {
    let source = r#"import os, sys as system
from pkg.mod import thing as alias

CONST: int = 1

@decorator(arg=1)
async def fetch(url: str, timeout: float = 1.0, *args, **kwargs) -> dict:
    if url:
        return {"url": url}
    elif timeout:
        return {}
    else:
        return None

class Service(Base, metaclass=Meta):
    attr: int = 0
    @property
    def value(self):
        return self.attr
    async def run(self, items):
        total = 0
        for item in items:
            try:
                with open(item) as fh:
                    total += len(fh.read())
            except (OSError, ValueError) as exc:
                print(exc)
            finally:
                pass
        while total > 0:
            total -= 1
        result = [x * 2 for x in items if x]
        match total:
            case 0:
                return result
            case _:
                return None
"#;
    let mut child = Command::new("python3")
        .arg("-c")
        .arg(PY_ORACLE)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("python3 reference oracle");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(source.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success(), "python3 oracle failed");
    let expected: Vec<(String, String, usize)> = String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| {
            let mut parts = line.split('\t');
            (
                parts.next().unwrap().to_owned(),
                parts.next().unwrap().to_owned(),
                parts.next().unwrap().parse().unwrap(),
            )
        })
        .collect();

    let engine = Engine::new();
    let result = engine
        .parse(&code_outline::engine::api::ParseRequest {
            language_id: "python",
            source,
            plan: ParsePlan::FullSyntax,
            ..code_outline::engine::api::ParseRequest::default()
        })
        .unwrap();
    assert!(result.status.is_success(), "{:?}", result.status);
    result.tree.validate_lossless(source).unwrap();
    let facts = engine.syntax_facts("python", source, &result);
    let actual: Vec<(String, String, usize)> = facts
        .iter()
        .filter(|fact| matches!(fact.role, "function" | "class"))
        .map(|fact| {
            (
                fact.role.to_owned(),
                fact.name.clone().unwrap_or_default(),
                fact.span.start as usize,
            )
        })
        .collect();
    assert_eq!(
        actual, expected,
        "engine declarations differ from Python ast oracle"
    );
    for fact in &facts {
        let Some(name) = fact.name.as_deref() else {
            continue;
        };
        let span = fact.name_span.expect("declaration name span");
        assert_eq!(
            &source[span.start as usize..span.end as usize],
            name,
            "fact name span must select the exact identifier for {fact:?}"
        );
    }
}

const PY_CORPUS_ORACLE: &str = r#"
import ast, os, sys
root = sys.argv[1]
files = []
for base, dirs, names in os.walk(root):
    dirs.sort()
    for name in sorted(names):
        if name.endswith('.py'):
            files.append(os.path.join(base, name))
files.sort()
for path in files:
    try:
        if os.path.getsize(path) > 500000:
            continue
        with open(path, encoding='utf-8', newline='') as fh:
            source = fh.read()
        tree = ast.parse(source)
    except (SyntaxError, UnicodeDecodeError, OSError):
        continue
    line_starts = [0]
    for line in source.splitlines(keepends=True):
        line_starts.append(line_starts[-1] + len(line.encode('utf-8')))
    def visit(node):
        for child in ast.iter_child_nodes(node):
            if isinstance(child, (ast.ClassDef, ast.FunctionDef, ast.AsyncFunctionDef)):
                kind = 'class' if isinstance(child, ast.ClassDef) else 'function'
                start = line_starts[child.lineno - 1] + child.col_offset
                print(f"{path}\t{kind}\t{child.name}\t{start}")
            visit(child)
    visit(tree)
"#;

#[test]
#[ignore = "requires python3 reference ast oracle and stdlib corpus"]
fn python_stdlib_declaration_oracle() {
    use code_outline::engine::budget::ParseLimits;
    use code_outline::engine::frontend::parse;
    use code_outline::engine::registry::find;
    use std::collections::BTreeMap;

    let out = Command::new("python3")
        .args([
            "-c",
            "import sysconfig; print(sysconfig.get_path('stdlib'))",
        ])
        .output()
        .expect("python3 sysconfig");
    assert!(out.status.success());
    let root = String::from_utf8(out.stdout).unwrap().trim().to_owned();
    let out = Command::new("python3")
        .arg("-c")
        .arg(PY_CORPUS_ORACLE)
        .arg(&root)
        .output()
        .expect("python3 corpus oracle");
    assert!(
        out.status.success(),
        "oracle stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mut expected: BTreeMap<String, Vec<(String, String, usize)>> = BTreeMap::new();
    for line in String::from_utf8(out.stdout).unwrap().lines() {
        let mut parts = line.split('\t');
        let path = parts.next().unwrap().to_owned();
        let kind = parts.next().unwrap().to_owned();
        let name = parts.next().unwrap().to_owned();
        let start: usize = parts.next().unwrap().parse().unwrap();
        expected.entry(path).or_default().push((kind, name, start));
    }
    let limit: usize = std::env::var("PY_ORACLE_LIMIT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(usize::MAX);
    let frontend = find("python").unwrap();
    let mut checked = 0usize;
    let mut declarations = 0usize;
    for (path, oracle) in expected.iter().take(limit) {
        let Ok(source) = std::fs::read_to_string(path) else {
            continue;
        };
        let result = parse(
            frontend,
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("parse stdlib file");
        assert!(
            matches!(
                result.status,
                code_outline::engine::diagnostics::ParseStatus::Complete
            ) && result.diagnostics.is_empty(),
            "non-clean parse for {path}: {:?} {:?}",
            result.status,
            result.diagnostics.first()
        );
        result.tree.validate_lossless(&source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
        let facts = code_outline::engine::facts::extract_syntax_facts(
            frontend.spec(),
            &source,
            &result.tree,
        );
        let actual: Vec<(String, String, usize)> = facts
            .iter()
            .filter(|fact| matches!(fact.role, "function" | "class"))
            .map(|fact| {
                (
                    fact.role.to_owned(),
                    fact.name.clone().expect("declaration name"),
                    fact.span.start as usize,
                )
            })
            .collect();
        assert_eq!(&actual, oracle, "declaration mismatch for {path}");
        for fact in &facts {
            if let Some(name) = &fact.name {
                let span = fact.name_span.expect("name span");
                assert_eq!(&source[span.start as usize..span.end as usize], name);
            }
        }
        checked += 1;
        declarations += oracle.len();
    }
    assert!(checked > 0, "no stdlib files checked");
    eprintln!("python oracle checked {checked} files / {declarations} declarations");
}
