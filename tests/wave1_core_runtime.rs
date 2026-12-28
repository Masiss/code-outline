#![cfg(all(feature = "application", feature = "grammar-dev"))]

//! Wave 1 Core runtime integration across all 11 languages: the runtime uses
//! the language's Core frontend, lowers identical declaration facts from the
//! retained clean Core tree, answers structural queries and updates after an
//! edit without falling back to the legacy outline backend.

use code_outline::Language;
use code_outline::application::{ApplicationRuntime, EvidenceLevel, SessionBackend};
use code_outline::engine::budget::ParseLimits;
use code_outline::engine::facts::declaration_facts_from_tree;
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::query::{Pattern, SyntaxQuery};
use code_outline::engine::registry::find;
use code_outline::engine::source::Edit;

const CASES: &[(Language, &str, &str)] = &[
    (
        Language::JavaScript,
        "javascript",
        "tests/fixtures/real_world/javascript_supported.js",
    ),
    (
        Language::TypeScript,
        "typescript",
        "tests/fixtures/m7/conformance/typescript/representative.ts",
    ),
    (
        Language::Python,
        "python",
        "tests/fixtures/real_world/python_supported.py",
    ),
    (
        Language::Go,
        "go-generated",
        "tests/fixtures/real_world/go_supported.go",
    ),
    (
        Language::Rust,
        "rust-generated",
        "tests/fixtures/m7/conformance/rust/representative.rs",
    ),
    (
        Language::C,
        "c-generated",
        "tests/fixtures/m9/conformance/c/representative.c",
    ),
    (
        Language::Cpp,
        "cpp-generated",
        "tests/fixtures/m9/conformance/cpp/representative.cpp",
    ),
    (
        Language::Java,
        "java-generated",
        "tests/fixtures/m9/conformance/java/Representative.java",
    ),
    (
        Language::CSharp,
        "csharp-generated",
        "tests/fixtures/m7/conformance/csharp/representative.cs",
    ),
    (
        Language::Vue,
        "vue",
        "tests/fixtures/m11/conformance/vue/Representative.vue",
    ),
    (
        Language::Svelte,
        "svelte",
        "tests/fixtures/m11/conformance/svelte/Representative.svelte",
    ),
];

#[test]
fn all_eleven_languages_use_core_runtime_with_matching_declaration_facts() {
    for (language, frontend_id, path) in CASES {
        let frontend = find(frontend_id).expect("core frontend");
        let source = std::fs::read_to_string(path).unwrap();
        let parsed = parse(
            frontend,
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        let facts = declaration_facts_from_tree(frontend, &source, &parsed.tree)
            .unwrap_or_else(|| panic!("{language:?} Core facts missing"));
        let fact_names: Vec<&str> = facts
            .iter()
            .map(|fact| &source[fact.name.start as usize..fact.name.end as usize])
            .collect();

        let mut runtime = ApplicationRuntime::with_defaults();
        let opened = runtime
            .open(*language, source.clone())
            .unwrap_or_else(|error| panic!("{language:?} open: {error}"));
        assert_eq!(
            opened.backend,
            SessionBackend::IncrementalCore,
            "{language:?}"
        );
        assert_eq!(opened.diagnostics.len(), 0, "{language:?}");

        let declarations = runtime
            .declarations(opened.document_id, opened.revision)
            .unwrap();
        let runtime_names: Vec<&str> = declarations
            .iter()
            .map(|declaration| declaration.name.as_str())
            .collect();
        assert_eq!(runtime_names, fact_names, "{language:?} declarations");
        for (view, fact) in declarations.iter().zip(&facts) {
            assert_eq!(view.range.start, fact.range.start, "{language:?}");
            assert_eq!(view.range.end, fact.range.end, "{language:?}");
            assert_eq!(
                view.signature_range.start, fact.signature.start,
                "{language:?}"
            );
            assert_eq!(view.signature_range.end, fact.signature.end, "{language:?}");
            assert_eq!(view.evidence, EvidenceLevel::Candidate, "{language:?}");
        }

        let captures = runtime
            .query(
                opened.document_id,
                opened.revision,
                &SyntaxQuery::single(Pattern::any_node().with_capture("n")),
            )
            .unwrap_or_else(|error| panic!("{language:?} query: {error}"));
        assert!(!captures.is_empty(), "{language:?} query");
        assert!(
            captures
                .iter()
                .all(|capture| capture.evidence == EvidenceLevel::ConfirmedSyntax),
            "{language:?} query evidence"
        );

        let len = source.len() as u32;
        let edited = runtime
            .apply_edit(
                opened.document_id,
                opened.revision,
                Edit::new(len, len, "\n"),
            )
            .unwrap_or_else(|error| panic!("{language:?} edit: {error}"));
        assert_eq!(
            edited.backend,
            SessionBackend::IncrementalCore,
            "{language:?}"
        );
        let edited_declarations = runtime
            .declarations(edited.document_id, edited.revision)
            .unwrap();
        assert_eq!(
            edited_declarations.len(),
            facts.len(),
            "{language:?} edit decls"
        );
        runtime.close(edited.document_id, edited.revision).unwrap();
    }
}
