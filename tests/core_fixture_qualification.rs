use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::registry::find;
use code_outline::engine::schema::NodeFlags;
use code_outline::engine::tree::{WalkItem, lossless_yield};

fn dump(frontend: &dyn Frontend, source: &str, plan: ParsePlan) -> String {
    let result = parse(frontend, source, plan, ParseLimits::default()).expect("parse");
    result.tree.validate_lossless(source).expect("lossless");
    result
        .tree
        .validate_schema(frontend.spec())
        .expect("schema");
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
    let mut out = String::new();
    for item in result.tree.walk() {
        match item {
            WalkItem::Node {
                depth,
                kind,
                span,
                flags,
                ..
            } => {
                out.push_str(&format!(
                    "{}n {depth} {kind} {} {} {}\n",
                    "  ".repeat(depth),
                    span.start,
                    span.end,
                    flags.0
                ));
                let _ = flags;
            }
            WalkItem::Token {
                depth,
                kind,
                span,
                flags,
                ..
            } => out.push_str(&format!(
                "{}t {depth} {kind} {} {} {}\n",
                "  ".repeat(depth),
                span.start,
                span.end,
                flags.0
            )),
        }
    }
    out
}

#[test]
fn repository_typescript_fixtures_are_lossless_schema_valid_and_deterministic() {
    let ts = find("typescript").expect("typescript frontend");
    let mut files = 0usize;
    for entry in std::fs::read_dir("tests/fixtures").expect("fixtures dir") {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|e| e.to_str()) != Some("ts") {
            continue;
        }
        files += 1;
        let source = std::fs::read_to_string(&path).expect("fixture source");
        for plan in [
            ParsePlan::FullSyntax,
            ParsePlan::Surface,
            ParsePlan::Outline,
        ] {
            let first = dump(ts, &source, plan);
            let second = dump(ts, &source, plan);
            assert_eq!(
                first, second,
                "non-deterministic dump for {path:?} {plan:?}"
            );
        }
    }
    assert!(files > 0, "expected TypeScript fixtures");
}

#[test]
fn python_reference_fixture_is_complete_and_selective_plans_are_lossless() {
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
    let py = find("python").expect("python frontend");
    for plan in [
        ParsePlan::FullSyntax,
        ParsePlan::Surface,
        ParsePlan::Outline,
    ] {
        let result = parse(py, source, plan, ParseLimits::default()).expect("parse");
        assert!(
            result.status.is_success(),
            "{} {:?} {:?}",
            "python",
            plan,
            result.diagnostics
        );
        if plan == ParsePlan::FullSyntax {
            assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        }
        assert!(!result.tree.root.flags.contains(NodeFlags::ERROR));
        assert_eq!(dump(py, source, plan), dump(py, source, plan));
    }
}
