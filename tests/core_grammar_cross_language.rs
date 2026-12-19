#![cfg(feature = "grammar-dev")]

use code_outline::engine::grammar::lr::{TableAlgorithm, build_table, conflict_counts};
use code_outline::engine::grammar::research::closure::{build_closure, parse_with_closure};
use code_outline::engine::grammar::research::runtime::{
    KernelConfig, KernelTables, LrLimits, LrStatus, RuntimeToken, parse_lr, parse_lr_kernel,
};
use code_outline::engine::grammar::{Grammar, parse_grammar};
use code_outline::engine::source::EngineSpan as Span;
use std::collections::HashMap;

const KERNEL_CONFIGS: [(&str, KernelConfig); 8] = [
    (
        "B_predecode",
        KernelConfig {
            predecode: true,
            constant_goto: false,
            cached_top: false,
        },
    ),
    (
        "C_constant_goto",
        KernelConfig {
            predecode: false,
            constant_goto: true,
            cached_top: false,
        },
    ),
    (
        "D_cached_top",
        KernelConfig {
            predecode: false,
            constant_goto: false,
            cached_top: true,
        },
    ),
    (
        "E_predecode_constant_goto",
        KernelConfig {
            predecode: true,
            constant_goto: true,
            cached_top: false,
        },
    ),
    (
        "F_predecode_cached_top",
        KernelConfig {
            predecode: true,
            constant_goto: false,
            cached_top: true,
        },
    ),
    (
        "G_constant_goto_cached_top",
        KernelConfig {
            predecode: false,
            constant_goto: true,
            cached_top: true,
        },
    ),
    (
        "H_all",
        KernelConfig {
            predecode: true,
            constant_goto: true,
            cached_top: true,
        },
    ),
    (
        "A_kernel_baseline",
        KernelConfig {
            predecode: false,
            constant_goto: false,
            cached_top: false,
        },
    ),
];

fn tokenize(grammar: &Grammar, names: &[&str]) -> Vec<RuntimeToken> {
    let mut lookup: HashMap<&str, u16> = HashMap::new();
    for (index, name) in grammar.terminals.iter().enumerate() {
        lookup.insert(name.as_str(), index as u16);
    }
    names
        .iter()
        .enumerate()
        .map(|(index, name)| RuntimeToken {
            terminal: *lookup
                .get(name)
                .unwrap_or_else(|| panic!("unknown terminal {name} in {}", grammar.name)),
            span: Span::new(index as u32, index as u32 + 1),
        })
        .collect()
}

#[test]
fn rust_c_cpp_csharp_stress_grammars_build_and_parse_with_closure() {
    let cases: [(&str, &str, &[&str], &[&str]); 4] = [
        (
            "rust_stress",
            include_str!("../grammars/stress/rust_stress.gr"),
            &["FN", "IDENT", "LPAREN", "RPAREN", "LBRACE", "RBRACE"],
            &[
                "FN", "IDENT", "LPAREN", "RPAREN", "LBRACE", "PLUS", "RBRACE",
            ],
        ),
        (
            "c_stress",
            include_str!("../grammars/stress/c_stress.gr"),
            &["INT", "IDENT", "SEMI"],
            &["INT", "ASSIGN", "SEMI"],
        ),
        (
            "cpp_stress",
            include_str!("../grammars/stress/cpp_stress.gr"),
            &["INT", "IDENT", "SEMI"],
            &["INT", "ASSIGN", "SEMI"],
        ),
        (
            "csharp_stress",
            include_str!("../grammars/stress/csharp_stress.gr"),
            &["CLASS", "IDENT", "LBRACE", "RBRACE"],
            &["CLASS", "IDENT", "LBRACE", "RETURN", "RBRACE"],
        ),
    ];
    let limits = LrLimits::default();
    for (name, source, valid_names, malformed_names) in cases {
        let grammar = parse_grammar(source).unwrap_or_else(|errors| panic!("{name}: {errors:?}"));
        let table = build_table(&grammar, TableAlgorithm::Lalr1)
            .unwrap_or_else(|errors| panic!("{name} table: {errors:?}"));
        let (precedence, glr, unresolved) = conflict_counts(&table);
        assert_eq!(
            unresolved, 0,
            "{name} unresolved conflicts: {precedence}/{glr}"
        );
        assert!(
            table.state_count > 250,
            "{name} states={}",
            table.state_count
        );
        let valid = tokenize(&grammar, valid_names);
        let malformed = tokenize(&grammar, malformed_names);
        let closure = build_closure(&table);
        assert!(closure.is_enabled(), "{name} closure disabled");
        let runtime_valid = parse_lr(&table, &valid, valid.len() as u32, limits);
        assert_eq!(
            runtime_valid.status,
            LrStatus::Complete,
            "{name} diagnostics={:?}",
            runtime_valid.diagnostics
        );
        let closure_valid =
            parse_with_closure(&table, &closure, &valid, valid.len() as u32, limits);
        assert_eq!(
            runtime_valid, closure_valid,
            "{name} valid closure mismatch"
        );
        let runtime_bad = parse_lr(&table, &malformed, malformed.len() as u32, limits);
        assert_ne!(
            runtime_bad.status,
            LrStatus::Complete,
            "{name} malformed complete"
        );
        let closure_bad =
            parse_with_closure(&table, &closure, &malformed, malformed.len() as u32, limits);
        assert_eq!(
            runtime_bad, closure_bad,
            "{name} malformed closure mismatch"
        );
        let low_limit = LrLimits {
            max_steps: 1,
            ..limits
        };
        assert_eq!(
            parse_lr(&table, &valid, valid.len() as u32, low_limit),
            parse_with_closure(&table, &closure, &valid, valid.len() as u32, low_limit),
            "{name} limit mismatch"
        );
        let kernel = KernelTables::build(&table);
        assert!(kernel.structure_valid(), "{name} kernel structure");
        assert!(kernel.predecode_supported(), "{name} kernel predecode");
        for (variant, config) in KERNEL_CONFIGS {
            assert_eq!(
                parse_lr_kernel(&table, &kernel, &valid, valid.len() as u32, limits, config),
                runtime_valid,
                "{name} kernel valid mismatch {variant}"
            );
            assert_eq!(
                parse_lr_kernel(
                    &table,
                    &kernel,
                    &malformed,
                    malformed.len() as u32,
                    limits,
                    config
                ),
                runtime_bad,
                "{name} kernel malformed mismatch {variant}"
            );
            assert_eq!(
                parse_lr_kernel(
                    &table,
                    &kernel,
                    &valid,
                    valid.len() as u32,
                    low_limit,
                    config
                ),
                parse_lr(&table, &valid, valid.len() as u32, low_limit),
                "{name} kernel limit mismatch {variant}"
            );
        }
    }
}

#[test]
fn synthetic_large_table_builds_and_closure_matches_reference() {
    let alternative_count = 24usize;
    let mut source = String::from("grammar synthetic_stress version 1 start program\n");
    for index in 0..alternative_count {
        source.push_str(&format!("token T{index}\n"));
    }
    source.push_str("token SEP\n");
    source.push_str("rule program : items ;\nrule items : items item | %empty ;\nrule item : ");
    for index in 0..alternative_count {
        if index > 0 {
            source.push_str(" | ");
        }
        source.push_str(&format!("alt{index} SEP"));
    }
    source.push_str(" ;\n");
    for index in 0..alternative_count {
        source.push_str(&format!(
            "rule alt{index} : u{index} ;\nrule u{index} : v{index} ;\nrule v{index} : T{index} T{index} | T{index} ;\n"
        ));
    }
    let grammar = parse_grammar(&source).expect("synthetic grammar");
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("synthetic LALR table");
    assert_eq!(
        conflict_counts(&table).2,
        0,
        "synthetic unresolved conflicts"
    );
    assert!(
        table.state_count > 100,
        "synthetic table states={}",
        table.state_count
    );
    assert!(
        table.action_codes.len() > 3_000,
        "synthetic action table too small"
    );
    let mut names: Vec<String> = Vec::new();
    for index in 0..alternative_count {
        names.push(format!("T{index}"));
        names.push(format!("T{index}"));
        names.push("SEP".to_owned());
    }
    let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let valid = tokenize(&grammar, &name_refs);
    let malformed = tokenize(&grammar, &["T0", "T0", "T0", "SEP"]);
    let closure = build_closure(&table);
    assert!(closure.is_enabled());
    assert!(closure.valid_entries > 0);
    let limits = LrLimits::default();
    let runtime = parse_lr(&table, &valid, valid.len() as u32, limits);
    assert_eq!(
        runtime.status,
        LrStatus::Complete,
        "synthetic diagnostics={:?}",
        runtime.diagnostics
    );
    assert_eq!(
        runtime,
        parse_with_closure(&table, &closure, &valid, valid.len() as u32, limits)
    );
    let bad = parse_lr(&table, &malformed, malformed.len() as u32, limits);
    assert_ne!(bad.status, LrStatus::Complete);
    assert_eq!(
        bad,
        parse_with_closure(&table, &closure, &malformed, malformed.len() as u32, limits)
    );
    let kernel = KernelTables::build(&table);
    assert!(kernel.structure_valid());
    assert!(kernel.predecode_supported());
    for (variant, config) in KERNEL_CONFIGS {
        assert_eq!(
            parse_lr_kernel(&table, &kernel, &valid, valid.len() as u32, limits, config),
            runtime,
            "synthetic kernel valid mismatch {variant}"
        );
        assert_eq!(
            parse_lr_kernel(
                &table,
                &kernel,
                &malformed,
                malformed.len() as u32,
                limits,
                config
            ),
            bad,
            "synthetic kernel malformed mismatch {variant}"
        );
    }
}
