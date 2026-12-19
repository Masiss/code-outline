#![cfg(feature = "grammar-dev")]

use code_outline::engine::e1_tooling::map_tokens_for_tests;
use code_outline::engine::grammar::lr::{
    ActionCellView, CONFLICT_ACTION_CODE, ParseTable, TableAlgorithm, build_table,
};
use code_outline::engine::grammar::research::e1_models::{
    E1Language, GLR_AMBIGUOUS_EXPR_SOURCE, GLR_DANGLING_ELSE_SOURCE,
};
use code_outline::engine::grammar::research::runtime::{
    LrLimits, LrStatus, RuntimeToken, parse_lr,
};
use code_outline::engine::grammar::semantics::{SemanticSpec, parse_semantic};
use code_outline::engine::grammar::{Grammar, parse_grammar};
use code_outline::engine::source::EngineSpan as Span;

fn build(source: &str) -> (Grammar, ParseTable) {
    let grammar = parse_grammar(source).expect("grammar must build");
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table must build");
    (grammar, table)
}

#[test]
fn canonical_table_conflict_side_table_is_sparse_and_roundtrips_views() {
    for source in [GLR_DANGLING_ELSE_SOURCE, GLR_AMBIGUOUS_EXPR_SOURCE] {
        let (_, table) = build(source);
        assert!(!table.conflict_cells.is_empty());
        assert_eq!(table.conflict_offsets.len(), table.conflict_cells.len() + 1);
        assert_eq!(table.conflict_offsets[0], 0);
        assert_eq!(
            *table.conflict_offsets.last().unwrap() as usize,
            table.conflict_actions.len()
        );
        let mut previous = None;
        for (position, &cell) in table.conflict_cells.iter().enumerate() {
            assert!(previous.is_none_or(|value| value < cell));
            previous = Some(cell);
            assert_eq!(table.action_codes[cell as usize], CONFLICT_ACTION_CODE);
            let start = table.conflict_offsets[position] as usize;
            let end = table.conflict_offsets[position + 1] as usize;
            let actions = table.conflict_actions_for_cell(cell as usize);
            assert!(actions.len() >= 2);
            assert_eq!(actions, &table.conflict_actions[start..end]);
            match table.action_cell_at_index(cell as usize) {
                ActionCellView::Conflict(view) => assert_eq!(view, actions),
                other => panic!("expected conflict view, got {other:?}"),
            }
        }
        assert!(table.conflict_actions_for_cell(usize::MAX).is_empty());
    }
}

#[test]
fn deterministic_fast_path_does_not_enter_glr_when_conflict_cell_is_unused() {
    let (grammar, table) = build(GLR_DANGLING_ELSE_SOURCE);
    assert!(
        !table.conflict_cells.is_empty(),
        "dangling-else grammar must still carry conflict cells"
    );
    let source = "if (x) a;";
    let tokens = map_tokens_for_tests(E1Language::JsSubset, &grammar, source);
    let outcome = parse_lr(&table, &tokens, source.len() as u32, LrLimits::default());
    assert_eq!(outcome.status, LrStatus::Complete);
    assert_eq!(outcome.branches_created, 0);
    assert_eq!(outcome.max_live_branches, 1);
    assert_eq!(outcome.accepted_branches, 1);
    assert!(outcome.diagnostics.is_empty());

    let ambiguous = "if (x) if (y) a; else b;\n";
    let ambiguous_tokens = map_tokens_for_tests(E1Language::JsSubset, &grammar, ambiguous);
    let ambiguous_outcome = parse_lr(
        &table,
        &ambiguous_tokens,
        ambiguous.len() as u32,
        LrLimits::default(),
    );
    assert!(ambiguous_outcome.branches_created >= 1);
    assert!(matches!(ambiguous_outcome.status, LrStatus::Ambiguous(_)));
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
fn large_chain_table_and_deep_stack_preserve_counters_in_all_stack_layouts() {
    let rules = 160usize;
    let source = long_chain_grammar(rules);
    let grammar = parse_grammar(&source).expect("chain grammar must build");
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("chain table must build");
    assert!(table.conflict_cells.is_empty());
    let mut tokens = Vec::with_capacity(rules);
    for index in 0..rules {
        let name = format!("T{}", index % 16);
        tokens.push(RuntimeToken {
            terminal: grammar.terminal_id(&name).expect("terminal exists"),
            span: Span::new((index * 2) as u32, (index * 2 + 1) as u32),
        });
    }
    let source_len = (rules * 2) as u32;
    let baseline = parse_lr(&table, &tokens, source_len, LrLimits::default());
    assert_eq!(baseline.status, LrStatus::Complete);
    assert_eq!(baseline.used_productions.len(), rules);
    assert_eq!(baseline.shifts as usize, rules);
    assert_eq!(baseline.reductions as usize, rules);
    assert!(
        baseline.peak_stack_entries > 64,
        "deep stack must exercise overflow beyond inline64"
    );
    for strategy in [
        code_outline::engine::grammar::research::runtime::StackStrategy::VecReserved32,
        code_outline::engine::grammar::research::runtime::StackStrategy::VecReserved256,
        code_outline::engine::grammar::research::runtime::StackStrategy::Inline64,
    ] {
        let outcome =
            code_outline::engine::grammar::research::runtime::parse_lr_with_stack_strategy(
                &table,
                &tokens,
                source_len,
                LrLimits::default(),
                strategy,
            );
        assert_eq!(outcome, baseline, "stack strategy {}", strategy.name());
    }
}

#[test]
fn third_language_model_uses_only_public_grammar_and_semantic_spike_contracts() {
    let source = "grammar model_lang version 1 start item\n\
                  token FN\n\
                  token IDENT\n\
                  token LT\n\
                  token GT\n\
                  token LBRACE\n\
                  token RBRACE\n\
                  rule item : FN IDENT LBRACE RBRACE | FN IDENT LT IDENT GT LBRACE RBRACE ;\n";
    let (grammar, table) = build(source);
    let text = "fn id<T>{}";
    let pieces = [
        ("FN", "fn"),
        ("IDENT", "id"),
        ("LT", "<"),
        ("IDENT", "T"),
        ("GT", ">"),
        ("LBRACE", "{"),
        ("RBRACE", "}"),
    ];
    let mut cursor = 0usize;
    let mut tokens = Vec::new();
    for (name, text_piece) in pieces {
        let start = cursor + text[cursor..].find(text_piece).expect("token text");
        tokens.push(RuntimeToken {
            terminal: grammar.terminal_id(name).unwrap(),
            span: Span::new(start as u32, (start + text_piece.len()) as u32),
        });
        cursor = start + text_piece.len();
    }
    let outcome = parse_lr(&table, &tokens, text.len() as u32, LrLimits::default());
    assert_eq!(outcome.status, LrStatus::Complete);
    let result = parse_semantic(
        &table,
        &tokens,
        &SemanticSpec::positional(&table),
        text,
        LrLimits::default(),
    );
    assert_eq!(result.status, LrStatus::Complete);
    result
        .validate_ownership()
        .expect("model language owns bytes");
}
