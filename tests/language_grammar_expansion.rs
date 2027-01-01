#![cfg(feature = "grammar-dev")]

//! Regression coverage for the cross-language grammar expansion batch:
//! frozen corpus completeness for generated C++/Go/Python, Go conversion
//! ambiguity resolution, Python match/guard/async/decorator forms, and C++
//! symbolic operator definitions.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::frontends::go;

use code_outline::engine::registry::find;
use code_outline::engine::tree::lossless_yield;

fn frontend(id: &str) -> &'static dyn Frontend {
    find(id).unwrap_or_else(|| panic!("missing frontend {id}"))
}

fn assert_complete(id: &str, source: &str, context: &str) {
    let fe = frontend(id);
    let result = parse(fe, source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    assert_eq!(
        result.status,
        ParseStatus::Complete,
        "{id} ({context}): {:?}",
        result.diagnostics
    );
    assert!(
        result.diagnostics.is_empty(),
        "{id} ({context}): {:?}",
        result.diagnostics
    );
    result.tree.validate_lossless(source).unwrap();
    result.tree.validate_schema(fe.spec()).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source),
        "{id} ({context})"
    );
}

fn collect_files(dir: &str, out: &mut Vec<std::path::PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect_files(path.to_str().unwrap(), out);
        } else {
            out.push(path);
        }
    }
}

fn assert_corpus_complete(id: &str, dir: &str, expected_files: usize) {
    let mut paths = Vec::new();
    collect_files(dir, &mut paths);
    paths.sort();
    assert_eq!(paths.len(), expected_files, "{id} corpus size");
    for path in paths {
        let source = std::fs::read_to_string(&path).unwrap();
        assert_complete(id, &source, path.to_str().unwrap());
    }
}

#[test]
fn frozen_generated_corpora_parse_completely_losslessly() {
    assert_corpus_complete("go-generated", "tests/fixtures/m6/corpus/go", 20);
    assert_corpus_complete("python-generated", "tests/fixtures/m6/corpus/python", 20);
    assert_corpus_complete("cpp-generated", "tests/fixtures/m9/corpus/cpp", 12);
    assert_corpus_complete("c-generated", "tests/fixtures/m9/corpus/c", 12);
    assert_corpus_complete("java-generated", "tests/fixtures/m9/corpus/java", 12);
}

#[test]
fn go_labeled_for_with_empty_post_and_pointer_conversion_are_clean() {
    let source = r#"package p
func f(xs []int) {
formatLoop:
for i := 0; i < len(xs); {
	if xs[i] == 0 {
		break formatLoop
	}
	i++
}
}
func g(p *int) int {
	return (*int)(p)
}
func h() {
	_ = (*int)(nil)
}
func i() {
	_ = new(func(string, string))
	_ = new(*map[string]int)
}
"#;
    assert_complete("go-generated", source, "labeled for and pointer conversion");
}

#[test]
fn python_match_guards_dotted_patterns_async_decorators_and_tuple_iterables_are_clean() {
    let source = r#"class Service:
    @abstractmethod
    async def handle(self, value):
        return value

def scan(items):
    for default_port in True, False:
        if default_port:
            pass
    match value:
        case Kind.VALUE | Kind.OTHER:
            return 1
        case iterable if not hasattr(iterable, '__next__'):
            yield from iterable
        case str(slot):
            return slot
        case _:
            raise TypeError("unsupported")
"#;
    assert_complete(
        "python-generated",
        source,
        "match guards and async declarations",
    );
}

#[test]
fn cpp_symbolic_operator_definitions_keep_parameter_parens_out_of_names() {
    let source = r#"class Box {
public:
    Box& operator*() { return *this; }
    Box* operator->() { return this; }
    Box& operator++() { return *this; }
    Box operator+(Box other) { return other; }
};
"#;
    assert_complete("cpp-generated", source, "symbolic operator definition");
}

#[test]
fn go_pointer_conversion_parses_deterministically_without_ambiguity() {
    let fe = go::frontend();
    let source = "package p\nvar x = (*T)(nil)\n";
    let first = parse(fe, source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    let second = parse(fe, source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    assert_eq!(first.status, ParseStatus::Complete);
    assert!(first.diagnostics.is_empty());
    assert_eq!(first.tree.structural_dump(), second.tree.structural_dump());
    assert!(first.ambiguity_forests.is_empty());
    assert!(first.tree.structural_dump().contains("N 37 "));
}
