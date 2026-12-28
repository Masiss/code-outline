#![cfg(feature = "grammar-dev")]

use code_outline::engine::e1_tooling::map_tokens;
use code_outline::engine::frontends::{c, cpp, csharp, go, java, javascript, python, rust};
use code_outline::engine::grammar::codegen::{
    CompactTable, GeneratedModuleInput, emit_generated_module_with_packages, resolve_package,
};
use code_outline::engine::grammar::lr::{
    ConflictKind, ConflictResolution, TableAlgorithm, build_table, conflict_counts,
};
use code_outline::engine::grammar::research::e1_models::{
    C_GRAMMAR_SOURCE, C_PACKAGE_SOURCE, CPP_GRAMMAR_SOURCE, CPP_PACKAGE_SOURCE,
    CSHARP_GRAMMAR_SOURCE, CSHARP_PACKAGE_SOURCE, E1Language, GO_GRAMMAR_SOURCE, GO_PACKAGE_SOURCE,
    JAVA_GRAMMAR_SOURCE, JAVA_PACKAGE_SOURCE, JS_PACKAGE_SOURCE, PYTHON_PACKAGE_SOURCE,
    RUST_GRAMMAR_SOURCE, RUST_PACKAGE_SOURCE, build_all_grammars, coverage_corpus, grammar_sources,
    model_grammar, model_grammar_annotated, parse_annotated_grammar, valid_corpus,
};
use code_outline::engine::grammar::research::e1_procedural::parse_procedural;
use code_outline::engine::grammar::research::runtime::{LrLimits, LrStatus, parse_lr};
use code_outline::engine::grammar::{
    GrammarCoverage, collect_coverage, parse_grammar, validate_generated_table,
};
use std::collections::BTreeSet;

#[test]
fn model_and_pathological_grammars_build_as_designed() {
    let reports = build_all_grammars();
    for report in &reports {
        eprintln!(
            "grammar {}: grammar_ok={} canonical_ok={} lalr_ok={}",
            report.name,
            report.grammar.is_ok(),
            report.canonical.is_ok(),
            report.lalr.is_ok()
        );
        if let Err(error) = &report.grammar {
            eprintln!("  grammar errors: {:?}", error);
        }
        if let Err(error) = &report.canonical {
            eprintln!("  canonical errors: {:?}", error);
        }
        if let Err(error) = &report.lalr {
            eprintln!("  lalr errors: {:?}", error);
        }
    }
    let by_name = |name: &str| {
        reports
            .iter()
            .find(|report| report.name == name)
            .expect("report")
    };
    let lr1 = by_name("lr1_not_lalr1");
    assert!(lr1.grammar.is_ok());
    assert!(
        lr1.canonical.is_ok(),
        "LR(1) grammar must build canonically"
    );
    assert!(
        lr1.lalr.is_err(),
        "LALR merge must expose reduce/reduce conflict"
    );
    let conflict_diagnostics = lr1.lalr.as_ref().expect_err("known LALR conflict");
    let conflict_text = conflict_diagnostics
        .iter()
        .map(|diagnostic| diagnostic.message.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        conflict_text.contains("p4 x -> C (line 10)"),
        "{conflict_text}"
    );
    assert!(
        conflict_text.contains("p5 y -> C (line 11)"),
        "{conflict_text}"
    );
    assert!(conflict_text.contains("state 4"), "{conflict_text}");
    assert!(conflict_text.contains("Reduce"), "{conflict_text}");
    assert!(
        conflict_diagnostics
            .iter()
            .any(|diagnostic| diagnostic.line > 0),
        "source line must be retained: {conflict_diagnostics:?}"
    );
    let canonical = lr1.canonical.as_ref().expect("canonical table");
    assert_eq!(conflict_counts(canonical), (0, 0, 0));

    for name in ["glr_dangling_else", "glr_ambiguous_expr"] {
        let report = by_name(name);
        let table = report.lalr.as_ref().expect("GLR grammar builds");
        assert!(matches!(
            table.conflicts[0].resolution,
            ConflictResolution::Glr
        ));
        assert!(matches!(table.conflicts[0].kind, ConflictKind::ShiftReduce));
    }

    for name in ["js_subset", "python_subset", "nullable_delayed"] {
        let report = by_name(name);
        assert!(report.grammar.is_ok(), "{name} grammar must parse");
        assert!(
            report.canonical.is_ok(),
            "{name} canonical table must build"
        );
        assert!(report.lalr.is_ok(), "{name} lalr table must build");
    }
}

#[test]
fn valid_corpora_parse_completely_with_both_lr_tables_and_procedural_parser() {
    for (language, units) in [
        (E1Language::JsSubset, 3usize),
        (E1Language::PythonSubset, 2usize),
    ] {
        let grammar = model_grammar(language);
        let source = valid_corpus(language, units);
        let tokens = map_tokens(language, &grammar, &source);
        assert!(!tokens.is_empty(), "{} corpus tokens", language.name());
        let limits = LrLimits::default();
        for algorithm in [TableAlgorithm::CanonicalLr1, TableAlgorithm::Lalr1] {
            let table = build_table(&grammar, algorithm).expect("table");
            let outcome = parse_lr(&table, &tokens, source.len() as u32, limits);
            assert_eq!(
                outcome.status,
                LrStatus::Complete,
                "{} {:?} diagnostics={:?} skipped={} used={}",
                language.name(),
                algorithm,
                outcome.diagnostics,
                outcome.skipped_tokens,
                outcome.used_productions.len()
            );
            assert!(
                outcome.diagnostics.is_empty(),
                "{} {:?} diagnostics={:?} recovered={} skipped={}",
                language.name(),
                algorithm,
                outcome.diagnostics,
                outcome.recovery_attempts,
                outcome.skipped_tokens
            );
        }
        let procedural = parse_procedural(language, &grammar, &tokens, limits);
        assert_eq!(
            procedural.status,
            LrStatus::Complete,
            "{} procedural diagnostics={:?} pos-skips={}",
            language.name(),
            procedural.diagnostics,
            procedural.skipped_tokens
        );
    }
}

#[test]
fn malformed_corpora_are_rejected_or_recovered_never_silently_complete() {
    for language in [E1Language::JsSubset, E1Language::PythonSubset] {
        let grammar = model_grammar(language);
        let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
        for (name, source) in
            code_outline::engine::grammar::research::e1_models::malformed_corpus(language)
        {
            let tokens = map_tokens(language, &grammar, &source);
            let outcome = parse_lr(&table, &tokens, source.len() as u32, LrLimits::default());
            assert!(
                outcome.status != LrStatus::Complete,
                "{} {name} unexpectedly complete",
                language.name()
            );
            let procedural = parse_procedural(language, &grammar, &tokens, LrLimits::default());
            assert!(
                procedural.status != LrStatus::Complete,
                "{} {name} procedural unexpectedly complete",
                language.name()
            );
        }
    }
}

#[test]
fn glr_reports_explicit_ambiguity_and_branch_cap() {
    let grammar =
        parse_grammar(code_outline::engine::grammar::research::e1_models::GLR_DANGLING_ELSE_SOURCE)
            .expect("grammar");
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
    let tokens = code_outline::engine::e1_tooling::map_tokens_for_tests(
        code_outline::engine::grammar::research::e1_models::E1Language::JsSubset,
        &grammar,
        "if (x) if (y) a; else b;\n",
    );
    let outcome = parse_lr(&table, &tokens, 31, LrLimits::default());
    assert!(
        matches!(outcome.status, LrStatus::Ambiguous(count) if count >= 2),
        "expected explicit ambiguity, got {:?}",
        outcome.status
    );

    let grammar = parse_grammar(
        code_outline::engine::grammar::research::e1_models::GLR_AMBIGUOUS_EXPR_SOURCE,
    )
    .expect("grammar");
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
    let tokens = code_outline::engine::e1_tooling::map_tokens_for_tests(
        code_outline::engine::grammar::research::e1_models::E1Language::JsSubset,
        &grammar,
        "1 + 2 + 3 + 4 + 5 + 6 + 7 + 8 + 9 + 10;\n",
    );
    let outcome = parse_lr(
        &table,
        &tokens,
        100,
        LrLimits {
            max_glr_branches: 4,
            ..LrLimits::default()
        },
    );
    assert_eq!(
        outcome.status,
        LrStatus::ResourceExceeded("max_glr_branches")
    );
}

#[test]
fn corpus_coverage_reaches_all_reachable_productions_and_scanner_terminals() {
    for (language, units) in [
        (E1Language::JsSubset, 3usize),
        (E1Language::PythonSubset, 2usize),
    ] {
        let grammar = model_grammar(language);
        let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
        let source = coverage_corpus(language, units);
        let tokens = map_tokens(language, &grammar, &source);
        let outcome = parse_lr(&table, &tokens, source.len() as u32, LrLimits::default());
        let fail_line = outcome.diagnostics.first().map(|diag| {
            source[..(diag.span.start as usize).min(source.len())]
                .matches('\n')
                .count()
                + 1
        });
        assert_eq!(
            outcome.status,
            LrStatus::Complete,
            "{:?} diagnostics={:?} skipped={} fail_line={:?}",
            language,
            outcome.diagnostics,
            outcome.skipped_tokens,
            fail_line
        );
        let mut coverage = collect_coverage(&grammar, outcome.used_productions.iter().copied());
        coverage.seen_terminals =
            code_outline::engine::grammar::research::e1_models::terminal_coverage(&tokens);
        let diagnostics = validate_generated_table(&grammar, &table, &coverage);
        assert!(
            diagnostics.is_empty(),
            "{} coverage diagnostics: {:?}",
            language.name(),
            diagnostics
        );
    }
}

#[test]
fn grammar_sources_are_deterministic_and_emit_stable_tables() {
    let sources = grammar_sources();
    assert_eq!(sources.len(), 6);
    let grammar = model_grammar(E1Language::JsSubset);
    let table_a = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
    let table_b = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
    assert_eq!(table_a.table_digest, table_b.table_digest);
    let compact_a = CompactTable::from_dense(&table_a);
    let compact_b = CompactTable::from_dense(&table_b);
    assert_eq!(compact_a.cell_actions, compact_b.cell_actions);
    let _ = (
        emit_generated_module_with_packages,
        BTreeSet::<u32>::new,
        GrammarCoverage::default(),
        parse_grammar,
        grammar_sources,
    );
    let _ = (ConflictResolution::Precedence, ConflictKind::ReduceReduce);
}

#[test]
fn checked_in_generated_tables_are_fresh_and_roundtrip() {
    use code_outline::engine::grammar::generated_tables;
    let specs: [(
        Option<E1Language>,
        &str,
        &str,
        &'static code_outline::engine::schema::LanguageSpec,
    ); 8] = [
        (
            Some(E1Language::JsSubset),
            "js_subset_lalr",
            JS_PACKAGE_SOURCE,
            javascript::frontend().spec(),
        ),
        (
            Some(E1Language::PythonSubset),
            "python_subset_lalr",
            PYTHON_PACKAGE_SOURCE,
            python::frontend().spec(),
        ),
        (None, "go_subset_lalr", GO_PACKAGE_SOURCE, go::spec()),
        (None, "rust_subset_lalr", RUST_PACKAGE_SOURCE, rust::spec()),
        (
            None,
            "csharp_subset_lalr",
            CSHARP_PACKAGE_SOURCE,
            csharp::spec(),
        ),
        (None, "c_subset_lalr", C_PACKAGE_SOURCE, c::spec()),
        (None, "cpp_subset_lalr", CPP_PACKAGE_SOURCE, cpp::spec()),
        (None, "java_subset_lalr", JAVA_PACKAGE_SOURCE, java::spec()),
    ];
    let mut resolved = Vec::new();
    for (language, module_name, package_source, base_spec) in specs {
        let (grammar, annotations) = match language {
            Some(language) => model_grammar_annotated(language),
            None if module_name.starts_with("go_") => parse_annotated_grammar(GO_GRAMMAR_SOURCE),
            None if module_name.starts_with("rust_") => {
                parse_annotated_grammar(RUST_GRAMMAR_SOURCE)
            }
            None if module_name.starts_with("csharp_") => {
                parse_annotated_grammar(CSHARP_GRAMMAR_SOURCE)
            }
            None if module_name.starts_with("cpp_") => parse_annotated_grammar(CPP_GRAMMAR_SOURCE),
            None if module_name.starts_with("c_") => parse_annotated_grammar(C_GRAMMAR_SOURCE),
            None => parse_annotated_grammar(JAVA_GRAMMAR_SOURCE),
        };
        let algorithm = if module_name.starts_with("go_") {
            TableAlgorithm::CanonicalLr1
        } else {
            TableAlgorithm::Lalr1
        };
        let table = build_table(&grammar, algorithm).expect("table");
        let package =
            resolve_package(package_source, &grammar, &annotations, base_spec).expect("package");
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
    let expected = emit_generated_module_with_packages(&inputs);
    let refs: Vec<(
        &str,
        &code_outline::engine::grammar::lr::ParseTable,
        &code_outline::engine::grammar::Grammar,
    )> = resolved
        .iter()
        .map(|(name, grammar, table, _)| (name.as_str(), table, grammar))
        .collect();
    let checked_in = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/engine/grammar/generated_tables.rs"
    ))
    .expect("checked-in generated tables readable");
    assert_eq!(
        checked_in, expected,
        "generated tables are stale; run cargo run --features grammar-dev --example grammar_codegen"
    );

    let lookup = |name: &str| {
        refs.iter()
            .find(|(module, _, _)| *module == name)
            .expect("resolved module")
    };
    let js_ref = lookup("js_subset_lalr");
    let js_generated = generated_tables::js_subset_lalr::DENSE.to_parse_table();
    assert_eq!(js_generated.action_codes, js_ref.1.action_codes);
    assert_eq!(js_generated.contextual_offsets, js_ref.1.contextual_offsets);
    assert_eq!(
        js_generated.contextual_terminals,
        js_ref.1.contextual_terminals
    );
    assert_eq!(js_generated.conflict_cells, js_ref.1.conflict_cells);
    assert_eq!(js_generated.conflict_actions, js_ref.1.conflict_actions);
    assert_eq!(js_generated.gotos, js_ref.1.gotos);
    assert_eq!(
        generated_tables::js_subset_lalr::TABLE_DIGEST,
        js_ref.1.table_digest
    );
    let py_ref = lookup("python_subset_lalr");
    let py_generated = generated_tables::python_subset_lalr::DENSE.to_parse_table();
    assert_eq!(py_generated.action_codes, py_ref.1.action_codes);
    assert_eq!(py_generated.contextual_offsets, py_ref.1.contextual_offsets);
    assert_eq!(py_generated.conflict_actions, py_ref.1.conflict_actions);
    assert_eq!(py_generated.gotos, py_ref.1.gotos);
    assert_eq!(
        generated_tables::python_subset_lalr::GRAMMAR_DIGEST,
        py_ref.2.grammar_digest
    );
    let go_ref = lookup("go_subset_lalr");
    let go_generated = generated_tables::go_subset_lalr::DENSE.to_parse_table();
    assert_eq!(go_generated.action_codes, go_ref.1.action_codes);
    assert_eq!(go_generated.conflict_actions, go_ref.1.conflict_actions);
    assert_eq!(go_generated.gotos, go_ref.1.gotos);
    assert_eq!(
        generated_tables::go_subset_lalr::GRAMMAR_DIGEST,
        go_ref.2.grammar_digest
    );
}
