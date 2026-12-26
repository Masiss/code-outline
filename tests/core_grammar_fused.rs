#![cfg(feature = "grammar-dev")]

use code_outline::engine::e1_tooling::standard_exactness_cases;
use code_outline::engine::grammar::research::runtime::compact_fused::{
    FusedTables, parse_lr_fused,
};
use code_outline::engine::grammar::research::runtime::contract::{
    outcome_mismatch, reference_outcome,
};

#[test]
fn fused_matches_reference_exactly_for_standard_cases() {
    for case in &standard_exactness_cases() {
        let reference = reference_outcome(case);
        let fused = FusedTables::build(&case.table);
        assert!(
            fused.structure_valid() && fused.supported(),
            "{}: fused table must support standard case",
            case.name
        );
        assert!(fused.cell_bytes() > 0);
        let actual = parse_lr_fused(&case.table, &fused, &case.tokens, case.eof_pos, case.limits);
        if let Some(mismatch) = outcome_mismatch(&reference, &actual) {
            panic!("{}: {mismatch}", case.name);
        }
    }
}

fn long_chain_grammar(rules: usize) -> String {
    let mut source = String::from("grammar long_chain version 1 start n0\n");
    for terminal in 0..16 {
        source.push_str(&format!("token T{terminal}\n"));
    }
    for index in 0..rules {
        let terminal = index % 16;
        if index + 1 < rules {
            source.push_str(&format!("rule n{index} : T{terminal} n{} ;\n", index + 1));
        } else {
            source.push_str(&format!("rule n{index} : T{terminal} ;\n"));
        }
    }
    source
}

#[test]
fn fused_preserves_exactness_on_deep_and_large_production_chains() {
    use code_outline::engine::grammar::lr::{TableAlgorithm, build_table};
    use code_outline::engine::grammar::parse_grammar;
    use code_outline::engine::grammar::research::runtime::{LrLimits, RuntimeToken, parse_lr};
    use code_outline::engine::source::EngineSpan as Span;

    for rules in [160usize, 300usize] {
        let source = long_chain_grammar(rules);
        let grammar = parse_grammar(&source).expect("chain grammar");
        let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("chain table");
        let mut tokens = Vec::with_capacity(rules);
        for index in 0..rules {
            let name = format!("T{}", index % 16);
            tokens.push(RuntimeToken {
                terminal: grammar.terminal_id(&name).expect("terminal"),
                span: Span::new((index * 2) as u32, (index * 2 + 1) as u32),
            });
        }
        let source_len = (rules * 2) as u32;
        let reference = parse_lr(&table, &tokens, source_len, LrLimits::default());
        let fused = FusedTables::build(&table);
        assert!(fused.structure_valid() && fused.supported());
        if rules > 255 {
            assert_eq!(fused.fused_cell_count(), 0, "wide tables use direct cells");
        }
        let actual = parse_lr_fused(&table, &fused, &tokens, source_len, LrLimits::default());
        if let Some(mismatch) = outcome_mismatch(&reference, &actual) {
            panic!("rules={rules}: {mismatch}");
        }
    }
}

#[test]
fn fused_production_id_capacity_boundary_is_explicit() {
    use code_outline::engine::grammar::lr::{NO_GOTO, ParseTable, TableAlgorithm};
    use code_outline::engine::grammar::research::runtime::{LrLimits, RuntimeToken, parse_lr};
    use code_outline::engine::source::EngineSpan as Span;

    for production_count in [255usize, 256, 4095, 4096, 4097] {
        let count = production_count as u32;
        let mut action_codes = vec![0; 3 * 2];
        action_codes[0] = 2; // state 0 + terminal 0 -> shift to state 1
        action_codes[3] = -(count as i32); // state 1 + EOF -> reduce highest production ID
        action_codes[5] = i32::MIN; // state 2 + EOF -> accept
        let table = ParseTable {
            grammar_name: "production_id_boundary".to_owned(),
            grammar_version: 1,
            grammar_digest: 0,
            algorithm: TableAlgorithm::Lalr1,
            terminal_count: 2,
            nonterminal_count: 1,
            state_count: 3,
            production_count: count,
            production_rhs_len: vec![1; production_count],
            production_lhs: vec![0; production_count],
            action_codes,
            contextual_primary_mask: Vec::new(),
            contextual_offsets: Vec::new(),
            contextual_terminals: Vec::new(),
            conflict_cells: Vec::new(),
            conflict_offsets: Vec::new(),
            conflict_actions: Vec::new(),
            gotos: vec![2, NO_GOTO, NO_GOTO],
            conflicts: Vec::new(),
            table_digest: 0,
        };
        let tokens = [RuntimeToken {
            terminal: 0,
            span: Span::new(0, 1),
        }];
        let fused = FusedTables::build(&table);
        let expected_supported = production_count <= 4096;
        assert_eq!(
            fused.supported(),
            expected_supported,
            "production_count={production_count}"
        );
        assert!(fused.structure_valid());

        let reference = parse_lr(&table, &tokens, 1, LrLimits::default());
        let actual = parse_lr_fused(&table, &fused, &tokens, 1, LrLimits::default());
        if let Some(mismatch) = outcome_mismatch(&reference, &actual) {
            panic!("production_count={production_count}: {mismatch}");
        }
        assert_eq!(
            reference.used_productions,
            std::collections::BTreeSet::from([count - 1])
        );
    }
}

#[test]
fn fused_matches_reference_on_canonical_lr1_model_table() {
    use code_outline::engine::e1_tooling::map_tokens;
    use code_outline::engine::grammar::lr::{TableAlgorithm, build_table};
    use code_outline::engine::grammar::research::e1_models::{
        E1Language, model_grammar, valid_corpus,
    };
    use code_outline::engine::grammar::research::runtime::LrLimits;

    let grammar = model_grammar(E1Language::JsSubset);
    for algorithm in [TableAlgorithm::Lalr1, TableAlgorithm::CanonicalLr1] {
        let table = build_table(&grammar, algorithm).expect("model table");
        let source = valid_corpus(E1Language::JsSubset, 1);
        let tokens = map_tokens(E1Language::JsSubset, &grammar, &source);
        let reference = code_outline::engine::grammar::research::runtime::parse_lr(
            &table,
            &tokens,
            source.len() as u32,
            LrLimits::default(),
        );
        let fused = FusedTables::build(&table);
        assert!(fused.structure_valid());
        // Compact/fused cells encode state ids in 12 bits. The canonical
        // LR(1) model table for the expanded JS grammar exceeds that capacity;
        // it must fall back to the reference executor instead of claiming
        // fused support, while smaller LALR tables remain fused.
        if table.state_count < 4096 {
            assert!(
                fused.supported(),
                "algorithm={algorithm:?} state_count={}",
                table.state_count
            );
        } else {
            assert!(
                !fused.supported(),
                "algorithm={algorithm:?} state_count={}",
                table.state_count
            );
        }
        let actual = parse_lr_fused(
            &table,
            &fused,
            &tokens,
            source.len() as u32,
            LrLimits::default(),
        );
        if let Some(mismatch) = outcome_mismatch(&reference, &actual) {
            panic!("{algorithm:?}: {mismatch}");
        }
    }
}

#[test]
fn fused_runtime_storage_accounting_includes_semantic_proof_metadata() {
    use code_outline::engine::grammar::lr::{TableAlgorithm, build_table};
    use code_outline::engine::grammar::research::e1_models::{E1Language, model_grammar};
    use code_outline::engine::grammar::research::runtime::compact_fused::FusedSemanticTables;

    let grammar = model_grammar(E1Language::JsSubset);
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("model table");
    let fused = FusedTables::build(&table);
    let semantic = FusedSemanticTables::build(&table);

    assert_eq!(fused.storage_bytes(), fused.cell_bytes());
    assert!(semantic.storage_bytes() >= fused.storage_bytes());
    assert!(fused.supported() && semantic.supported());
    assert!(
        fused.storage_bytes() < table.dense_bytes(),
        "direct-base grid + fused recipe pool should stay below dense bytes"
    );
}
#[test]
#[ignore = "manual large-grammar recognition throughput and fusion-coverage measurement"]
fn measure_large_chain_recognition_throughput() {
    use code_outline::engine::grammar::codegen::CompactTable;
    use code_outline::engine::grammar::lr::{TableAlgorithm, build_table};
    use code_outline::engine::grammar::parse_grammar;
    use code_outline::engine::grammar::research::runtime::{LrLimits, RuntimeToken, parse_lr};
    use code_outline::engine::source::EngineSpan as Span;
    use std::hint::black_box;
    use std::time::Instant;

    const RUNS: usize = 64;
    for rules in [160usize, 300usize] {
        let grammar_source = long_chain_grammar(rules);
        let grammar = parse_grammar(&grammar_source).expect("chain grammar");
        let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("chain table");
        let tokens: Vec<_> = (0..rules)
            .map(|index| RuntimeToken {
                terminal: grammar
                    .terminal_id(&format!("T{}", index % 16))
                    .expect("terminal"),
                span: Span::new((index * 2) as u32, (index * 2 + 1) as u32),
            })
            .collect();
        let source_len = (rules * 2) as u32;
        let fused = FusedTables::build(&table);
        let compact = CompactTable::from_dense(&table);
        for _ in 0..4 {
            black_box(parse_lr(&table, &tokens, source_len, LrLimits::default()));
            black_box(parse_lr_fused(
                &table,
                &fused,
                &tokens,
                source_len,
                LrLimits::default(),
            ));
        }
        let start = Instant::now();
        let mut reference = None;
        for _ in 0..RUNS {
            reference = Some(parse_lr(&table, &tokens, source_len, LrLimits::default()));
        }
        let reference_ns = start.elapsed().as_nanos() / RUNS as u128;
        let start = Instant::now();
        let mut actual = None;
        for _ in 0..RUNS {
            actual = Some(parse_lr_fused(
                &table,
                &fused,
                &tokens,
                source_len,
                LrLimits::default(),
            ));
        }
        let fused_ns = start.elapsed().as_nanos() / RUNS as u128;
        let reference = reference.expect("reference outcome");
        let actual = actual.expect("fused outcome");
        assert_eq!(reference, actual, "rules={rules}");
        eprintln!(
            "large_grammar_recognition rules={rules} runs={RUNS} reference_ns_per_parse={reference_ns} fused_ns_per_parse={fused_ns} fused_cells={} fused_storage_bytes={} compact_bytes={} states={} productions={} steps={}",
            fused.fused_cell_count(),
            fused.storage_bytes(),
            compact.compact_bytes,
            table.state_count,
            table.production_count,
            actual.steps,
        );
    }
}

#[test]
fn fused_table_from_another_grammar_falls_back_to_reference() {
    use code_outline::engine::grammar::lr::{TableAlgorithm, build_table};
    use code_outline::engine::grammar::parse_grammar;

    let case = standard_exactness_cases()
        .into_iter()
        .find(|case| case.name == "lf_literal")
        .or_else(|| standard_exactness_cases().into_iter().next())
        .expect("standard case");
    let reference = reference_outcome(&case);
    let other_grammar =
        parse_grammar("grammar other version 1 start root\ntoken A\ntoken B\nrule root : A B ;\n")
            .expect("other grammar");
    let other_table = build_table(&other_grammar, TableAlgorithm::Lalr1).expect("other table");
    let mismatched = FusedTables::build(&other_table);
    assert_ne!(other_table.table_digest, case.table.table_digest);
    let actual = parse_lr_fused(
        &case.table,
        &mismatched,
        &case.tokens,
        case.eof_pos,
        case.limits,
    );
    assert!(
        outcome_mismatch(&reference, &actual).is_none(),
        "mismatched fused table must fall back to the canonical reference"
    );
}
