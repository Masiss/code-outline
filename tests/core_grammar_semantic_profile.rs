#![cfg(feature = "grammar-dev")]

use code_outline::engine::e1_tooling::map_tokens;
use code_outline::engine::grammar::lr::{TableAlgorithm, build_table};
use code_outline::engine::grammar::parse_grammar;
use code_outline::engine::grammar::research::e1_models::{E1Language, model_grammar, valid_corpus};
use code_outline::engine::grammar::research::runtime::{LrLimits, RuntimeToken};
use code_outline::engine::grammar::semantics::{SemanticSpec, parse_semantic_profiled};
use code_outline::engine::source::EngineSpan as Span;

#[test]
fn profile_counts_digest_child_scans_and_validation_directly() {
    let grammar = model_grammar(E1Language::JsSubset);
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
    let source = valid_corpus(E1Language::JsSubset, 2);
    let tokens = map_tokens(E1Language::JsSubset, &grammar, &source);
    let spec = SemanticSpec::positional(&table);
    let (result, profile) =
        parse_semantic_profiled(&table, &tokens, &spec, &source, LrLimits::default());
    assert!(result.trees.len() == 1);
    let tree = &result.trees[0];
    assert!(profile.content_digest_calls as usize >= tree.nodes.len() - 1);
    assert!(profile.content_digest_bytes_hashed >= source.len() as u64);
    assert!(profile.child_scan_visits > 0);
    assert!(profile.field_lookup_calls > 0);
    assert!(profile.node_index_accesses > 0);
    assert!(profile.used_production_inserts > 0);
    assert_eq!(profile.error_nodes_created, 0);
    assert_eq!(profile.branch_clone_count, 0);

    let expected_child_entries: u64 = tree
        .nodes
        .iter()
        .map(|node| node.children.len() as u64)
        .sum();
    let expected_field_entries: u64 = tree.nodes.iter().map(|node| node.fields.len() as u64).sum();
    let production_child_entries: u64 = tree
        .nodes
        .iter()
        .filter(|node| {
            matches!(
                node.kind,
                code_outline::engine::grammar::semantics::SemanticNodeKind::Production(_)
            )
        })
        .map(|node| node.children.len() as u64)
        .sum();
    assert_eq!(profile.field_lookup_calls, production_child_entries);
    assert_eq!(
        profile.child_scan_visits,
        production_child_entries * 5,
        "current spike performs fields + 2 span + 2 token-range child scans"
    );
    let (validation, validation_profile) = tree.validate_ownership_profiled();
    validation.expect("ownership");
    assert_eq!(
        validation_profile.ownership_validation_owner_entries,
        tree.nodes.len() as u64
    );
    assert_eq!(
        validation_profile.ownership_validation_field_checks,
        expected_field_entries
    );
    assert_eq!(expected_field_entries, expected_child_entries);
    assert!(validation_profile.ownership_validation_child_visits > 0);
    assert!(validation_profile.ownership_validation_trivia_clones > 0);
}

#[test]
fn profile_counts_glr_branch_clone_prefix_work() {
    let grammar = parse_grammar(
        "grammar profile_glr version 1 start expr\n\
         token NUMBER\n\
         token PLUS\n\
         token STAR\n\
         rule expr glr : expr PLUS expr | expr STAR expr | NUMBER ;\n",
    )
    .expect("grammar");
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
    let source = "1+2*3";
    let tokens = vec![
        RuntimeToken {
            terminal: grammar.terminal_id("NUMBER").expect("NUMBER"),
            span: Span::new(0, 1),
        },
        RuntimeToken {
            terminal: grammar.terminal_id("PLUS").expect("PLUS"),
            span: Span::new(1, 2),
        },
        RuntimeToken {
            terminal: grammar.terminal_id("NUMBER").expect("NUMBER"),
            span: Span::new(2, 3),
        },
        RuntimeToken {
            terminal: grammar.terminal_id("STAR").expect("STAR"),
            span: Span::new(3, 4),
        },
        RuntimeToken {
            terminal: grammar.terminal_id("NUMBER").expect("NUMBER"),
            span: Span::new(4, 5),
        },
    ];
    let spec = SemanticSpec::positional(&table);
    let (result, profile) =
        parse_semantic_profiled(&table, &tokens, &spec, source, LrLimits::default());
    assert!(result.work.branches_created >= 1);
    assert!(profile.branch_clone_count >= 1);
    assert!(profile.branch_clone_nodes > 0);
    assert_eq!(
        profile.branch_id_rewrite_nodes, profile.branch_clone_nodes,
        "every cloned prefix node is rewritten for the forked branch id"
    );
    assert!(profile.branch_clone_field_entries > 0);
}
