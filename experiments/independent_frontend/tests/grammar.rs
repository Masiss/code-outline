use code_outline::engine::{
    budget::ParseLimits,
    diagnostics::ParseStatus,
    frontend::{Frontend, ParsePlan, parse},
    grammar::{
        GrammarCoverage,
        codegen::CompactTable,
        lr::{TableAlgorithm, build_table},
        parse_grammar,
        runtime::{LrLimits, LrStatus, RuntimeToken, parse_lr},
        terminal_map, validate_generated_table,
    },
};
use sprig_frontend::{SPRIG, spec::SPEC};

#[test]
fn both_lr_tables_cover_all_rules_and_agree_with_the_procedural_parser() {
    let grammar = parse_grammar(include_str!("../sprig.gr")).unwrap();
    let terminals = terminal_map(&grammar);
    assert_eq!(grammar.version, SPEC.grammar_schema_version);
    let fixtures = [
        ("", true),
        ("let 数 = 12; # top\nfn empty() {}", true),
        (
            "fn calc(x) { let z = x + 2 * (3 + x); if z { return z; } return 0; }",
            true,
        ),
        ("let x = ;", false),
        ("fn f() { return (2; }", false),
        ("fn missing(x) { if x { return 0; }", false),
        ("return 2;", false),
    ];
    for algorithm in [TableAlgorithm::CanonicalLr1, TableAlgorithm::Lalr1] {
        let table = build_table(&grammar, algorithm).unwrap();
        assert!(table.conflicts.is_empty());
        let restored = CompactTable::from_dense(&table).to_dense(&grammar);
        assert_eq!(restored.actions, table.actions);
        assert_eq!(restored.gotos, table.gotos);
        let mut coverage = GrammarCoverage::default();
        for (source, valid) in fixtures {
            let raw = SPRIG.tokenize(source);
            let input: Vec<_> = raw
                .tokens
                .iter()
                .filter(|t| !t.is_trivia())
                .map(|t| RuntimeToken {
                    terminal: terminals[SPEC.token_name(t.kind).unwrap()],
                    span: t.span,
                })
                .collect();
            let outcome = parse_lr(&table, &input, source.len() as u32, LrLimits::default());
            let parsed = parse(
                &SPRIG,
                source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .unwrap();
            assert_eq!(
                outcome.status == LrStatus::Complete,
                valid,
                "{source}: {:?}",
                outcome.status
            );
            assert!(matches!(
                outcome.status,
                LrStatus::Complete | LrStatus::Recovered | LrStatus::Rejected
            ));
            assert_eq!(
                parsed.status,
                if valid {
                    ParseStatus::Complete
                } else {
                    ParseStatus::Recovered
                },
                "{source}"
            );
            if valid {
                coverage
                    .exercised_productions
                    .extend(outcome.used_productions);
                coverage
                    .seen_terminals
                    .extend(input.iter().map(|t| t.terminal));
            }
        }
        let errors = validate_generated_table(&grammar, &table, &coverage);
        assert!(errors.is_empty(), "{errors:#?}");
    }
}
