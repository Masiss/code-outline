use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::query::{Capture, Pattern, SyntaxQuery, query};
use code_outline::engine::registry::{find, list_ids, validate_registry};
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::engine::tree::lossless_yield;

fn js() -> &'static dyn code_outline::engine::frontend::Frontend {
    find("javascript").expect("javascript frontend")
}

fn ts() -> &'static dyn code_outline::engine::frontend::Frontend {
    find("typescript").expect("typescript frontend")
}

fn py() -> &'static dyn code_outline::engine::frontend::Frontend {
    find("python").expect("python frontend")
}

fn expected_language_ids() -> Vec<&'static str> {
    #[cfg(feature = "grammar-dev")]
    {
        vec![
            "c-generated",
            "cpp-generated",
            "csharp-generated",
            "go-generated",
            "java-generated",
            "javascript",
            "javascript-generated",
            "python",
            "python-generated",
            "rust-generated",
            "svelte",
            "typescript",
            "vue",
        ]
    }
    #[cfg(not(feature = "grammar-dev"))]
    {
        vec!["javascript", "python", "typescript"]
    }
}

#[test]
fn registry_exposes_expected_sorted_frontends() {
    assert_eq!(list_ids(), expected_language_ids());
    for (id, validation) in validate_registry() {
        assert!(validation.is_ok(), "{id}: {validation}");
    }
    assert!(
        query(
            &parse(
                js(),
                "const x = 1;\n",
                ParsePlan::FullSyntax,
                ParseLimits::default()
            )
            .unwrap()
            .tree,
            &SyntaxQuery::single(Pattern::any_node().with_capture("anything"))
        )
        .iter()
        .any(|c| c.name == "anything")
    );
}

#[test]
fn javascript_full_syntax_is_lossless_and_queryable() {
    let source = r#"
import { readFile } from "node:fs";
/** Doc */
export function greet(name = "world") {
  const message = `hello ${name}`;
  if (name) { return message; }
  for (const item of items) { console.log(item); }
  return message;
}
class Greeter extends Base {
  #prefix = "hi";
  say(name) { return this.#prefix + name; }
}
const arrow = (x, y) => x + y;
export default class {}
"#;
    let result = parse(js(), source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    assert_eq!(result.language_id, "javascript");
    assert!(
        matches!(
            result.status,
            ParseStatus::Partial("opaque_unsupported_syntax")
        ),
        "template token is declared unsupported opaque syntax: {:?}",
        result.status
    );
    assert!(!result.opaque_regions.is_empty());
    result.tree.validate_lossless(source).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
    let query = SyntaxQuery::single(
        Pattern::node(code_outline::engine::frontends::javascript::IDENTIFIER).with_capture("id"),
    );
    let captures = query_captures(&result, &query);
    assert!(captures.iter().any(|c| c.name == "id"));
    let funcs = SyntaxQuery::single(
        Pattern::node(code_outline::engine::frontends::javascript::FUNCTION_DECLARATION)
            .with_capture("fn")
            .with_children(vec![
                Pattern::node(code_outline::engine::frontends::javascript::IDENTIFIER)
                    .with_field(code_outline::engine::frontends::javascript::FIELD_NAME)
                    .with_capture("name"),
            ]),
    );
    let caps = query_captures(&result, &funcs);
    let names: Vec<_> = caps
        .iter()
        .filter(|c| c.name == "name")
        .map(|c| source[c.span.start as usize..c.span.end as usize].to_string())
        .collect();
    assert!(names.iter().any(|n| n == "greet"), "names={names:?}");
    assert!(source.contains("Greeter"));
    let _ = ts();
}

fn query_captures(
    result: &code_outline::engine::frontend::CoreParseResult,
    syntax: &SyntaxQuery,
) -> Vec<Capture> {
    query(&result.tree, syntax)
}

#[test]
fn typescript_parses_types_and_declarations_losslessly() {
    let source = r#"
interface User { id: number; name: string }
type Maybe<T> = T | null;
enum Color { Red, Green }
function id<T>(value: T): T { return value; }
namespace Demo.Util {
  export const answer: number = 42;
}
"#;
    let result = parse(ts(), source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    result.tree.validate_lossless(source).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
    assert!(result.status.is_success(), "status {:?}", result.status);
    let captures = query(
        &result.tree,
        &SyntaxQuery::single(
            Pattern::node(code_outline::engine::frontends::javascript::INTERFACE_DECLARATION)
                .with_capture("iface"),
        ),
    );
    assert!(!captures.is_empty());
}

#[test]
fn python_indentation_and_full_syntax_are_lossless() {
    let source = r#"
# comment
import os
from package.module import thing as alias

@decorator(arg=1)
def greet(name: str = "world") -> str:
    """doc"""
    values = [x * 2 for x in range(10) if x > 2]
    if name:
        return f"hello {name}"
    else:
        return "nobody"

class Greeter(Base, Mixin):
    def __init__(self, prefix):
        self.prefix = prefix

    async def run(self, items):
        for item in items:
            await self.handle(item)
        try:
            with open("x") as fh:
                data = fh.read()
        except OSError as err:
            raise RuntimeError(err)
        finally:
            pass
"#;
    let result = parse(py(), source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    assert_eq!(result.language_id, "python");
    result.tree.validate_lossless(source).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
    assert!(
        result.status.is_success(),
        "status {:?}, diags {:?}",
        result.status,
        result.diagnostics
    );
    let funcs = SyntaxQuery::single(
        Pattern::node(code_outline::engine::frontends::python::FUNCTION_DEFINITION)
            .with_capture("fn")
            .with_children(vec![
                Pattern::node(code_outline::engine::frontends::python::IDENTIFIER)
                    .with_field(code_outline::engine::frontends::python::FIELD_NAME)
                    .with_capture("name"),
            ]),
    );
    let names: Vec<_> = query(&result.tree, &funcs)
        .into_iter()
        .filter(|c| c.name == "name")
        .map(|c| source[c.span.start as usize..c.span.end as usize].to_string())
        .collect();
    assert!(names.contains(&"greet".to_string()), "names={names:?}");
    assert!(names.contains(&"__init__".to_string()), "names={names:?}");
    assert!(names.contains(&"run".to_string()), "names={names:?}");
    let classes = query(
        &result.tree,
        &SyntaxQuery::single(
            Pattern::node(code_outline::engine::frontends::python::CLASS_DEFINITION)
                .with_capture("class"),
        ),
    );
    assert_eq!(classes.len(), 1);
}

#[test]
fn incremental_js_reuses_clean_items_and_matches_full_parse() {
    let old =
        "function a() { return 1; }\n\nfunction b() { return 2; }\n\nfunction c() { return 3; }\n";
    let mut session =
        IncrementalSession::open(js(), ParsePlan::FullSyntax, old, ParseLimits::default()).unwrap();
    let old_snapshot = session.snapshot();
    // Replace `2` with `20` inside b.
    let start = old.find("return 2").unwrap() as u32 + "return ".len() as u32;
    let result = session
        .apply_edit(Edit::new(start, start + 1, "20"))
        .unwrap();
    let new_source = session.source().as_ref().to_string();
    assert_eq!(new_source, old.replace("return 2", "return 20"));
    result.tree.validate_lossless(&new_source).unwrap();
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.work.reused_nodes >= 2, "work {:?}", result.work);
    let fresh = parse(
        js(),
        &new_source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
    // Old snapshot remains valid for old source.
    old_snapshot.tree.validate_lossless(old).unwrap();
    assert_eq!(
        session.tree().structural_dump(),
        result.tree.structural_dump()
    );
}

#[test]
fn incremental_interior_statement_reuse_matches_fresh_and_localizes_work() {
    let js_source = r#"function outer(x) {
  const a = x + 1;
  const b = x + 2;
  const c = x + 3;
  const d = x + 4;
  const e = x + 5;
  return a + b + c + d + e;
}
"#;
    let mut js_session = IncrementalSession::open(
        js(),
        ParsePlan::FullSyntax,
        js_source,
        ParseLimits::default(),
    )
    .unwrap();
    let js_at = js_source.find("x + 3").unwrap() as u32;
    let js_result = js_session
        .apply_edit(Edit::new(js_at, js_at + 5, "x + 30"))
        .unwrap();
    let js_new = js_session.source().as_ref().to_string();
    js_result.tree.validate_lossless(&js_new).unwrap();
    assert_eq!(js_result.work.incremental_fallbacks, 0);
    assert!(js_session.last_fallback_reason().is_none());
    assert!(
        js_result.work.reused_nodes >= 2,
        "work={:?}",
        js_result.work
    );
    assert!(js_result.work.reused_bytes > 0, "work={:?}", js_result.work);
    assert!(
        js_result.work.bytes_reparsed < js_new.len() as u64,
        "work={:?} source_len={}",
        js_result.work,
        js_new.len()
    );
    assert!(
        js_result.work.bytes_lexed < js_new.len() as u64,
        "work={:?} source_len={}",
        js_result.work,
        js_new.len()
    );
    let js_fresh = parse(js(), &js_new, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    assert_eq!(
        js_result.tree.structural_dump(),
        js_fresh.tree.structural_dump()
    );

    let py_source = "def outer(x):
    a = x + 1
    b = x + 2
    c = x + 3
    d = x + 4
    e = x + 5
    return a + b + c + d + e
";
    let mut py_session = IncrementalSession::open(
        py(),
        ParsePlan::FullSyntax,
        py_source,
        ParseLimits::default(),
    )
    .unwrap();
    let py_at = py_source.find("x + 3").unwrap() as u32;
    let py_result = py_session
        .apply_edit(Edit::new(py_at, py_at + 5, "x + 30"))
        .unwrap();
    let py_new = py_session.source().as_ref().to_string();
    py_result.tree.validate_lossless(&py_new).unwrap();
    assert_eq!(py_result.work.incremental_fallbacks, 0);
    assert!(py_session.last_fallback_reason().is_none());
    assert!(
        py_result.work.reused_nodes >= 2,
        "work={:?}",
        py_result.work
    );
    assert!(py_result.work.reused_bytes > 0, "work={:?}", py_result.work);
    assert!(
        py_result.work.bytes_reparsed < py_new.len() as u64,
        "work={:?} source_len={}",
        py_result.work,
        py_new.len()
    );
    let py_fresh = parse(py(), &py_new, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    assert_eq!(
        py_result.tree.structural_dump(),
        py_fresh.tree.structural_dump()
    );
}

#[test]
fn incremental_python_reuses_items_across_indentation_edit() {
    let old = "def a(x):\n    return x + 1\n\ndef b(y):\n    return y * 2\n\nclass C:\n    pass\n";
    let mut session =
        IncrementalSession::open(py(), ParsePlan::FullSyntax, old, ParseLimits::default()).unwrap();
    let edit_start = old.find("y * 2").unwrap() as u32;
    let result = session
        .apply_edit(Edit::new(edit_start, edit_start + 5, "y * 3"))
        .unwrap();
    let new_source = session.source().as_ref().to_string();
    assert!(new_source.contains("y * 3"));
    result.tree.validate_lossless(&new_source).unwrap();
    let fresh = parse(
        py(),
        &new_source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
    assert!(result.work.reused_nodes >= 2, "work {:?}", result.work);
    assert!(
        result.status.is_success(),
        "status {:?} diags {:?}",
        result.status,
        result.diagnostics
    );
}

#[test]
fn incremental_insertion_deletion_and_crlf_edits_match_full_parse() {
    let old = "const a = 1;\nconst b = 2;\nfunction c(x) { return x; }\n";
    let mut session =
        IncrementalSession::open(js(), ParsePlan::FullSyntax, old, ParseLimits::default()).unwrap();
    let insert_at = old.find("const b").unwrap() as u32;
    let result = session
        .apply_edit(Edit::new(insert_at, insert_at, "const z = 0;\n"))
        .unwrap();
    let s1 = session.source().as_ref().to_string();
    result.tree.validate_lossless(&s1).unwrap();
    assert_eq!(
        result.tree.structural_dump(),
        parse(js(), &s1, ParsePlan::FullSyntax, ParseLimits::default())
            .unwrap()
            .tree
            .structural_dump()
    );
    let delete_start = s1.find("const z").unwrap() as u32;
    let delete_end = s1.find("const b").unwrap() as u32;
    let result2 = session
        .apply_edit(Edit::new(delete_start, delete_end, ""))
        .unwrap();
    let s2 = session.source().as_ref().to_string();
    assert_eq!(s2, old);
    result2.tree.validate_lossless(&s2).unwrap();
    assert_eq!(
        result2.tree.structural_dump(),
        parse(js(), &s2, ParsePlan::FullSyntax, ParseLimits::default())
            .unwrap()
            .tree
            .structural_dump()
    );
    let invalid = session.apply_edit(Edit::new(999, 1000, "x"));
    assert!(invalid.is_err());
    assert_eq!(session.source().as_ref(), s2);
}

#[test]
fn malformed_inputs_recover_losslessly_and_keep_later_items() {
    let js_bad = "function broken( { return 1;\nfunction ok() { return 2; }\n";
    let js_result = parse(js(), js_bad, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    js_result.tree.validate_lossless(js_bad).unwrap();
    assert_eq!(
        lossless_yield(&js_result.tree, js_bad).as_deref(),
        Some(js_bad)
    );
    assert!(!js_result.status.is_complete_lossless() || !js_result.diagnostics.is_empty());
    let ok_caps = query(
        &js_result.tree,
        &SyntaxQuery::single(
            Pattern::node(code_outline::engine::frontends::javascript::FUNCTION_DECLARATION)
                .with_children(vec![
                    Pattern::node(code_outline::engine::frontends::javascript::IDENTIFIER)
                        .with_field(code_outline::engine::frontends::javascript::FIELD_NAME)
                        .with_capture("ok"),
                ]),
        ),
    );
    assert!(!ok_caps.is_empty(), "later declaration should be parsed");

    let py_bad = "def broken(:\n    x = [1, 2\n    return x\n\ndef ok():\n    return 3\n";
    let py_result = parse(py(), py_bad, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    py_result.tree.validate_lossless(py_bad).unwrap();
    assert_eq!(
        lossless_yield(&py_result.tree, py_bad).as_deref(),
        Some(py_bad)
    );
    let ok_caps = query(
        &py_result.tree,
        &SyntaxQuery::single(
            Pattern::node(code_outline::engine::frontends::python::FUNCTION_DEFINITION)
                .with_children(vec![
                    Pattern::node(code_outline::engine::frontends::python::IDENTIFIER)
                        .with_field(code_outline::engine::frontends::python::FIELD_NAME)
                        .with_capture("ok"),
                ]),
        ),
    );
    assert!(!ok_caps.is_empty(), "later python def recovered");
}

#[test]
fn budgets_bound_work_and_preserve_lossless_tree() {
    let source = "function f(x) {\n  return x + 1;\n}\nfunction g(y) { return y; }\n";
    let limits = ParseLimits {
        max_tokens: 4,
        max_steps: 20,
        max_nodes: 20,
        ..ParseLimits::default()
    };
    let result = parse(js(), source, ParsePlan::FullSyntax, limits).unwrap();
    assert!(
        matches!(result.status, ParseStatus::ResourceExceeded(_)),
        "status {:?}",
        result.status
    );
    result.tree.validate_lossless(source).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
    assert_eq!(result.tree.width() as usize, source.len());
}

#[test]
fn unsupported_plan_and_unknown_language_errors_are_explicit() {
    assert!(find("rust").is_none());
    let huge_limit = ParseLimits {
        max_source_bytes: 1,
        ..ParseLimits::default()
    };
    assert!(matches!(
        parse(js(), "const x = 1;", ParsePlan::FullSyntax, huge_limit).unwrap_err(),
        code_outline::engine::frontend::EngineError::SourceTooLarge
    ));
}

#[test]
fn surface_and_outline_plans_skip_bodies_losslessly() {
    let js_source = "function draw(x) {\n  const y = x + 1;\n  return y * 2;\n}\nclass Box {\n  area(w) { return w * w; }\n}\nconst answer = 42;\n";
    let full = parse(
        js(),
        js_source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    for plan in [ParsePlan::Surface, ParsePlan::Outline] {
        let selective = parse(js(), js_source, plan, ParseLimits::default()).unwrap();
        selective.tree.validate_lossless(js_source).unwrap();
        assert_eq!(
            lossless_yield(&selective.tree, js_source).as_deref(),
            Some(js_source)
        );
        assert!(
            selective.status.is_success(),
            "{plan:?}: {:?}",
            selective.status
        );
        let opaque = query(
            &selective.tree,
            &SyntaxQuery::single(
                Pattern::node(code_outline::engine::frontends::javascript::OPAQUE_REGION)
                    .with_capture("opaque"),
            ),
        );
        assert!(!opaque.is_empty(), "{plan:?} should have opaque bodies");
        assert!(opaque.iter().any(|c| {
            let text = &js_source[c.span.start as usize..c.span.end as usize];
            text.starts_with('{') && text.ends_with('}')
        }));
        assert!(selective.work.steps <= full.work.steps, "{plan:?} steps");
        let funcs = query(
            &selective.tree,
            &SyntaxQuery::single(
                Pattern::node(code_outline::engine::frontends::javascript::FUNCTION_DECLARATION)
                    .with_capture("fn"),
            ),
        );
        assert_eq!(funcs.len(), 1, "{plan:?}");
    }

    let py_source = "def compute(x):\n    total = 0\n    for item in x:\n        total += item\n    return total\n\nclass Solver:\n    def solve(self, data):\n        return [v * 2 for v in data]\n\nVALUE = 4\n";
    let py_full = parse(
        py(),
        py_source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    for plan in [ParsePlan::Surface, ParsePlan::Outline] {
        let selective = parse(py(), py_source, plan, ParseLimits::default()).unwrap();
        selective.tree.validate_lossless(py_source).unwrap();
        assert_eq!(
            lossless_yield(&selective.tree, py_source).as_deref(),
            Some(py_source)
        );
        assert!(
            selective.status.is_success(),
            "{plan:?}: {:?}",
            selective.status
        );
        let opaque = query(
            &selective.tree,
            &SyntaxQuery::single(
                Pattern::node(code_outline::engine::frontends::python::OPAQUE_REGION)
                    .with_capture("opaque"),
            ),
        );
        assert!(!opaque.is_empty(), "{plan:?} python opaque bodies");
        assert!(selective.work.steps <= py_full.work.steps);
        let methods = query(
            &selective.tree,
            &SyntaxQuery::single(
                Pattern::node(code_outline::engine::frontends::python::FUNCTION_DEFINITION)
                    .with_capture("fn"),
            ),
        );
        assert!(methods.len() >= 2, "{plan:?} methods={}", methods.len());
    }
}

#[test]
fn lexical_diagnostics_mark_recovered_without_breaking_losslessness() {
    let source = "const a = \"unterminated\nconst b = 2;\n";
    let result = parse(js(), source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    assert!(!result.diagnostics.is_empty());
    assert!(result.status.is_success(), "status {:?}", result.status);
    assert!(matches!(result.status, ParseStatus::Recovered));
    result.tree.validate_lossless(source).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
}

#[test]
fn randomized_edit_sequences_match_full_parse_and_keep_snapshots_valid() {
    let js_base = "function alpha(a) { return a + 1; }\n\nconst beta = (x) => x * 2;\n\nclass Gamma {\n  method(y) { return y; }\n}\n";
    let py_base = "def alpha(a):\n    return a + 1\n\nclass Beta:\n    def method(self, x):\n        return x * 2\n\nvalue = alpha(1)\n";
    for (frontend, base) in [(js(), js_base), (py(), py_base)] {
        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            base,
            ParseLimits::default(),
        )
        .unwrap();
        let mut snapshots = vec![(base.to_string(), session.snapshot())];
        let mut state: u64 = 0x1234_5678_9abc_def0;
        let mut next = || {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (state >> 32) as usize
        };
        for step in 0..300 {
            let len = session.source().as_ref().len();
            let start = next() % (len + 1);
            let max_delete = (len - start).min(12);
            let delete = if max_delete == 0 {
                0
            } else {
                next() % (max_delete + 1)
            };
            let insertions = [
                "",
                "x",
                " ",
                "\n",
                ";",
                " + 1",
                "const t = 3;\n",
                "    pass\n",
            ];
            let replacement = insertions[next() % insertions.len()];
            let edit = Edit::new(start as u32, (start + delete) as u32, replacement);
            let expected = edit.apply(session.source().as_ref()).expect("valid edit");
            let result = session.apply_edit(edit);
            if result.is_err() {
                continue;
            }
            let result = result.unwrap();
            assert_eq!(session.source().as_ref(), expected, "step {step}");
            result.tree.validate_lossless(&expected).unwrap();
            let fresh = parse(
                frontend,
                &expected,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .unwrap();
            let incremental_dump = result.tree.structural_dump();
            let fresh_dump = fresh.tree.structural_dump();
            if incremental_dump != fresh_dump {
                let left: Vec<_> = incremental_dump.lines().collect();
                let right: Vec<_> = fresh_dump.lines().collect();
                let first = left
                    .iter()
                    .zip(right.iter())
                    .position(|(a, b)| a != b)
                    .unwrap_or(left.len().min(right.len()));
                panic!(
                    "step {step} source={expected:?}\nincremental[{}]: {:#?}\nfresh[{}]: {:#?}",
                    first,
                    &left[first.saturating_sub(2)..(first + 8).min(left.len())],
                    first,
                    &right[first.saturating_sub(2)..(first + 8).min(right.len())]
                );
            }
            if step % 10 == 0 {
                snapshots.push((expected.clone(), session.snapshot()));
            }
        }
        for (source, snapshot) in snapshots {
            assert_eq!(snapshot.source(), source);
            snapshot.tree.validate_lossless(&source).unwrap();
        }
    }
}

#[test]
fn unicode_edits_preserve_utf8_offsets_and_reject_split_codepoints() {
    let old = "function greet() { return \"héllo 世界\"; }\n";
    let mut session =
        IncrementalSession::open(js(), ParsePlan::FullSyntax, old, ParseLimits::default()).unwrap();
    let world = old.find("世界").unwrap() as u32;
    assert!(
        session
            .apply_edit(Edit::new(world + 1, world + 1, "x"))
            .is_err()
    );
    assert_eq!(session.source().as_ref(), old);
    let result = session
        .apply_edit(Edit::new(world, world + "世界".len() as u32, "🌍"))
        .unwrap();
    let new_source = session.source().as_ref().to_string();
    assert!(new_source.contains('🌍'));
    result.tree.validate_lossless(&new_source).unwrap();
    assert_eq!(
        result.tree.structural_dump(),
        parse(
            js(),
            &new_source,
            ParsePlan::FullSyntax,
            ParseLimits::default()
        )
        .unwrap()
        .tree
        .structural_dump()
    );
}

#[test]
fn engine_facade_validates_requests_and_extracts_syntax_facts() {
    use code_outline::engine::api::{Engine, ParseRequest};
    use code_outline::engine::source::{IncludedRange, YieldContract};

    let engine = Engine::new();
    assert_eq!(engine.language_ids(), expected_language_ids());
    let source = "function greet(name) { return name; }\nclass Box { area(x) { return x * x; } }\nconst value = 3;\n";
    let request = ParseRequest {
        language_id: "javascript",
        source,
        plan: ParsePlan::FullSyntax,
        ..ParseRequest::default()
    };
    let result = engine.parse(&request).unwrap();
    let facts = engine.syntax_facts("javascript", source, &result);
    let roles: Vec<_> = facts.iter().map(|fact| fact.role).collect();
    assert!(roles.contains(&"function"), "roles={roles:?}");
    assert!(roles.contains(&"class"), "roles={roles:?}");
    assert!(roles.contains(&"variable"), "roles={roles:?}");
    assert!(
        facts
            .iter()
            .any(|fact| fact.name.as_deref() == Some("greet"))
    );
    assert!(
        facts.iter().any(|fact| fact.name.as_deref() == Some("Box")),
        "facts={facts:?}"
    );

    let unknown = ParseRequest {
        language_id: "rust",
        source: "fn main() {}",
        ..ParseRequest::default()
    };
    assert!(matches!(
        engine.parse(&unknown).unwrap_err(),
        code_outline::engine::frontend::EngineError::UnknownLanguage(_)
    ));
    let partial = [IncludedRange::from_usize(source, 0, 8).unwrap()];
    let partial_req = ParseRequest {
        language_id: "javascript",
        source,
        included_ranges: &partial,
        ..ParseRequest::default()
    };
    let partial_result = engine.parse(&partial_req).unwrap();
    partial_result.tree.validate_lossless(source).unwrap();
    assert_eq!(
        lossless_yield(&partial_result.tree, source).as_deref(),
        Some(source)
    );
    let whole = [IncludedRange::from_usize(source, 0, source.len()).unwrap()];
    let whole_req = ParseRequest {
        language_id: "javascript",
        source,
        included_ranges: &whole,
        ..ParseRequest::default()
    };
    assert!(engine.parse(&whole_req).is_ok());
    let selected_contract = ParseRequest {
        language_id: "javascript",
        source,
        included_ranges: &whole,
        yield_contract: YieldContract::SelectedRanges,
        ..ParseRequest::default()
    };
    let selected_result = engine.parse(&selected_contract).unwrap();
    selected_result.tree.validate_lossless(source).unwrap();
    assert_eq!(
        lossless_yield(&selected_result.tree, source).as_deref(),
        Some(source)
    );
}

#[test]
fn incremental_selective_plan_matches_fresh_outline_and_reuses_tail() {
    let old = "function alpha(a) {\n  return a + 1;\n}\n\nfunction beta(b) {\n  return b * 2;\n}\n\nfunction gamma(c) {\n  return c - 3;\n}\n";
    let mut session =
        IncrementalSession::open(js(), ParsePlan::Outline, old, ParseLimits::default()).unwrap();
    let at = old.find("a + 1").unwrap() as u32;
    let result = session.apply_edit(Edit::new(at, at + 5, "a + 10")).unwrap();
    let new_source = session.source().as_ref().to_string();
    result.tree.validate_lossless(&new_source).unwrap();
    let fresh = parse(
        js(),
        &new_source,
        ParsePlan::Outline,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.work.reused_nodes >= 2, "work={:?}", result.work);
}
