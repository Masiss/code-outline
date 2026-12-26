//! Regenerate the checked-in grammar tables and language-package metadata with
//! provenance digests.
//!
//! Run with: cargo run --features grammar-dev --example grammar_codegen

use code_outline::engine::frontends::{c, cpp, csharp, go, java, javascript, python, rust};
use code_outline::engine::grammar::codegen::{
    GeneratedModuleInput, emit_generated_module_with_packages, resolve_package,
};
use code_outline::engine::grammar::lr::{TableAlgorithm, build_table};
use code_outline::engine::grammar::research::e1_models::{
    C_GRAMMAR_SOURCE, C_PACKAGE_SOURCE, CPP_GRAMMAR_SOURCE, CPP_PACKAGE_SOURCE,
    CSHARP_GRAMMAR_SOURCE, CSHARP_PACKAGE_SOURCE, E1Language, GO_GRAMMAR_SOURCE, GO_PACKAGE_SOURCE,
    JAVA_GRAMMAR_SOURCE, JAVA_PACKAGE_SOURCE, JS_PACKAGE_SOURCE, PYTHON_PACKAGE_SOURCE,
    RUST_GRAMMAR_SOURCE, RUST_PACKAGE_SOURCE, model_grammar_annotated, parse_annotated_grammar,
};
use code_outline::engine::schema::LanguageSpec;
use std::fs;
use std::path::PathBuf;

fn main() {
    let specs: [(&str, &str, &str, &'static LanguageSpec, Option<E1Language>); 8] = [
        (
            "js_subset",
            "js_subset_lalr",
            JS_PACKAGE_SOURCE,
            javascript::frontend().spec(),
            Some(E1Language::JsSubset),
        ),
        (
            "python_subset",
            "python_subset_lalr",
            PYTHON_PACKAGE_SOURCE,
            python::frontend().spec(),
            Some(E1Language::PythonSubset),
        ),
        (
            "go_subset",
            "go_subset_lalr",
            GO_PACKAGE_SOURCE,
            go::spec(),
            None,
        ),
        (
            "rust_subset",
            "rust_subset_lalr",
            RUST_PACKAGE_SOURCE,
            rust::spec(),
            None,
        ),
        (
            "csharp_subset",
            "csharp_subset_lalr",
            CSHARP_PACKAGE_SOURCE,
            csharp::spec(),
            None,
        ),
        (
            "c_subset",
            "c_subset_lalr",
            C_PACKAGE_SOURCE,
            c::spec(),
            None,
        ),
        (
            "cpp_subset",
            "cpp_subset_lalr",
            CPP_PACKAGE_SOURCE,
            cpp::spec(),
            None,
        ),
        (
            "java_subset",
            "java_subset_lalr",
            JAVA_PACKAGE_SOURCE,
            java::spec(),
            None,
        ),
    ];
    let mut resolved = Vec::new();
    for (_name, module_name, package_source, base_spec, language) in specs {
        let (grammar, annotations) = match language {
            Some(language) => model_grammar_annotated(language),
            None if module_name.starts_with("go_") => parse_annotated_grammar(GO_GRAMMAR_SOURCE),
            None if module_name.starts_with("csharp_") => {
                parse_annotated_grammar(CSHARP_GRAMMAR_SOURCE)
            }
            None if module_name.starts_with("c_") => parse_annotated_grammar(C_GRAMMAR_SOURCE),
            None if module_name.starts_with("cpp_") => parse_annotated_grammar(CPP_GRAMMAR_SOURCE),
            None if module_name.starts_with("java_") => {
                parse_annotated_grammar(JAVA_GRAMMAR_SOURCE)
            }
            None => parse_annotated_grammar(RUST_GRAMMAR_SOURCE),
        };
        let algorithm = if module_name == "go_subset_lalr" {
            TableAlgorithm::CanonicalLr1
        } else {
            TableAlgorithm::Lalr1
        };
        let table = build_table(&grammar, algorithm)
            .unwrap_or_else(|errors| panic!("{module_name}: {errors:?}"));
        let package = resolve_package(package_source, &grammar, &annotations, base_spec)
            .unwrap_or_else(|errors| panic!("{module_name} package: {errors:?}"));
        eprintln!(
            "{module_name}: states={} terminals={} nonterminals={} productions={} dense_bytes={} conflicts={} digest={} package={}",
            table.state_count,
            table.terminal_count,
            table.nonterminal_count,
            grammar.productions.len(),
            table.dense_bytes(),
            table.conflicts.len(),
            table.table_digest,
            package.id
        );
        resolved.push((module_name.to_owned(), grammar, table, package));
    }
    let inputs: Vec<GeneratedModuleInput<'_>> = resolved
        .iter()
        .map(
            |(module_name, grammar, table, package)| GeneratedModuleInput {
                module_name: module_name.as_str(),
                table,
                grammar,
                package,
            },
        )
        .collect();
    let generated = emit_generated_module_with_packages(&inputs);
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let target = root.join("src/engine/grammar/generated_tables.rs");
    fs::write(&target, generated).expect("write generated tables");
}
