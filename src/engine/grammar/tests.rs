use super::*;

#[test]
fn parser_rejects_undefined_symbols_and_empty_loops() {
    let source = "grammar bad version 1 start s\ntoken A\nrule s : missing ;\n";
    let errors = parse_grammar(source).expect_err("must fail");
    assert!(
        errors
            .iter()
            .any(|error| error.message.contains("undefined symbol"))
    );

    let nullable_cycle = "grammar bad version 1 start s\ntoken A\nrule s : a ;\nrule a : b ;\nrule b : a | %empty ;\n";
    let errors = parse_grammar(nullable_cycle).expect_err("must fail");
    assert!(
        errors
            .iter()
            .any(|error| error.message.contains("nullable cycle"))
    );
}

#[test]
fn parser_detects_unreachable_rules() {
    let source = "grammar g version 1 start s\ntoken A\nrule s : A ;\nrule unused : A ;\n";
    let errors = parse_grammar(source).expect_err("must fail");
    assert!(
        errors
            .iter()
            .any(|error| error.message.contains("unreachable nonterminal"))
    );
}

#[test]
fn parse_and_digest_are_deterministic() {
    let source = "grammar g version 1 start s\ntoken A\nrule s : A ;\n";
    let a = parse_grammar(source).expect("valid");
    let b = parse_grammar(source).expect("valid");
    assert_eq!(a.grammar_digest, b.grammar_digest);
    assert_eq!(a.canonical_text(), b.canonical_text());
    assert_eq!(a.terminal_id("A"), Some(0));
    assert_eq!(a.nonterminal_id("s"), Some(0));
}
