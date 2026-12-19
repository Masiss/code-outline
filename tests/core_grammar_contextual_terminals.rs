#![cfg(feature = "grammar-dev")]

use code_outline::engine::grammar::lr::{TableAlgorithm, build_table};
use code_outline::engine::grammar::parse_grammar;
use code_outline::engine::grammar::research::runtime::compact_fused::FusedTables;
use code_outline::engine::grammar::research::runtime::compact_fused::parse_lr_fused;
use code_outline::engine::grammar::research::runtime::{
    LrLimits, LrStatus, RuntimeToken, parse_lr,
};
use code_outline::engine::source::EngineSpan as Span;

const CONTEXTUAL_PROBE: &str = "
grammar contextual_probe version 1 start program
token IDENT
token ASSIGN
token LBRACE
token LBRACE_OBJECT
token RBRACE
token SEMI
token EOF
contextual LBRACE LBRACE_OBJECT
rule program : statements ;
rule statements : statements statement | %empty ;
rule statement : LBRACE statements RBRACE SEMI | IDENT ASSIGN LBRACE_OBJECT RBRACE SEMI | IDENT SEMI ;
";

#[test]
fn contextual_terminal_declaration_is_validated_and_compiled_to_the_table() {
    let grammar = parse_grammar(CONTEXTUAL_PROBE).expect("contextual probe grammar");
    let lbrace = grammar.terminal_id("LBRACE").unwrap();
    let object = grammar.terminal_id("LBRACE_OBJECT").unwrap();
    assert_eq!(grammar.terminal_fallbacks[lbrace as usize], vec![object]);

    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("contextual table");
    assert!(table.has_contextual_terminals());
    assert_eq!(table.contextual_alternatives(lbrace), &[object]);
    assert!(table.contextual_alternatives(object).is_empty());

    let invalid = CONTEXTUAL_PROBE.replace(
        "contextual LBRACE LBRACE_OBJECT",
        "contextual LBRACE LBRACE_OBJECT MISSING",
    );
    let error = parse_grammar(&invalid).expect_err("undeclared fallback must fail");
    assert!(
        error
            .iter()
            .any(|diagnostic| diagnostic.message.contains("undeclared"))
    );
    let duplicate = CONTEXTUAL_PROBE.replace(
        "contextual LBRACE LBRACE_OBJECT",
        "contextual LBRACE LBRACE_OBJECT LBRACE",
    );
    let error = parse_grammar(&duplicate).expect_err("duplicate fallback must fail");
    assert!(
        error
            .iter()
            .any(|diagnostic| diagnostic.message.contains("duplicates"))
    );
}

#[test]
fn parser_state_selects_block_or_object_terminal_from_the_same_raw_brace() {
    let grammar = parse_grammar(CONTEXTUAL_PROBE).expect("grammar");
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
    let fused = FusedTables::build(&table);
    let ident = grammar.terminal_id("IDENT").unwrap();
    let assign = grammar.terminal_id("ASSIGN").unwrap();
    let lbrace = grammar.terminal_id("LBRACE").unwrap();
    let rbrace = grammar.terminal_id("RBRACE").unwrap();
    let semi = grammar.terminal_id("SEMI").unwrap();
    let make = |terminals: &[u16]| -> Vec<RuntimeToken> {
        terminals
            .iter()
            .enumerate()
            .map(|(index, &terminal)| RuntimeToken {
                terminal,
                span: Span::new(index as u32, index as u32 + 1),
            })
            .collect()
    };
    // Statement-start bare `{` resolves to block. RHS `{` resolves to object
    // because the state has no LBRACE shift/reduce action.
    let input = make(&[lbrace, rbrace, semi, ident, assign, lbrace, rbrace, semi]);
    for outcome in [
        parse_lr(&table, &input, input.len() as u32, LrLimits::default()),
        parse_lr_fused(
            &table,
            &fused,
            &input,
            input.len() as u32,
            LrLimits::default(),
        ),
    ] {
        assert_eq!(outcome.status, LrStatus::Complete, "{outcome:?}");
    }
}
