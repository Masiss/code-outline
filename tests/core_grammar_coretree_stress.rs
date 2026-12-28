#![cfg(feature = "grammar-dev")]

#[allow(dead_code)]
#[path = "support/coretree_real_js_frontend.rs"]
mod real_js_frontend;
#[path = "support/coretree_stress_frontend.rs"]
mod stress_frontend;

use code_outline::engine::budget::{ParseBudget, ParseLimits};
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::grammar::semantics::CoreTreeConstructionProfile;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::engine::tree::{CoreTree, GreenChild, WalkItem};
use real_js_frontend::GeneratedJsSubsetFrontend;
use std::sync::Arc;
use stress_frontend::{STRESS_CASES, StressFrontend, canonical_line};

#[test]
fn coretree_binding_events_recovery_and_incremental_reuse_are_language_neutral() {
    for (name, grammar_source, valid_names, malformed_names) in STRESS_CASES {
        let frontend = Box::leak(Box::new(StressFrontend::build(grammar_source)));
        let valid_line = canonical_line(valid_names);
        let source = format!("{valid_line}\n{valid_line}\n{valid_line}\n");
        let result = parse(
            frontend,
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap_or_else(|error| panic!("{name} CoreTree parse: {error}"));
        assert_eq!(result.status, ParseStatus::Complete, "{name}");
        result.tree.validate_lossless(&source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();

        let malformed_line = canonical_line(malformed_names);
        let malformed = format!("{malformed_line}\n{valid_line}\n");
        let recovered = parse(
            frontend,
            &malformed,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap_or_else(|error| panic!("{name} recovery parse: {error}"));
        assert_eq!(recovered.status, ParseStatus::Recovered, "{name}");
        if name.starts_with("javascript-") {
            assert!(recovered.diagnostics.iter().any(|diagnostic| {
                diagnostic.kind == code_outline::engine::diagnostics::DiagnosticKind::MissingToken
            }));
            assert!(recovered.tree.walk().any(|item| matches!(
                item,
                WalkItem::Token { flags, .. }
                    if flags.contains(code_outline::engine::schema::TokenFlags::MISSING)
            )));
        }
        recovered.tree.validate_lossless(&malformed).unwrap();
        recovered.tree.validate_schema(frontend.spec()).unwrap();

        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            &source,
            ParseLimits::default(),
        )
        .unwrap_or_else(|error| panic!("{name} incremental open: {error}"));
        let old = session.snapshot();
        let prefix = match &old.tree.root.children[0] {
            GreenChild::Node { node, .. } => Arc::clone(node),
            _ => panic!("{name}: expected first item node"),
        };
        let second_line = source.find('\n').unwrap() as u32 + 1;
        let edit_at = second_line + valid_names[0].len() as u32 + 1;
        let edited = session
            .apply_edit(Edit::new(edit_at, edit_at, " "))
            .unwrap_or_else(|error| panic!("{name} incremental edit: {error}"));
        let fresh = parse(
            frontend,
            session.source().as_ref(),
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(
            edited.tree.structural_dump(),
            fresh.tree.structural_dump(),
            "{name}"
        );
        assert!(matches!(
            &edited.tree.root.children[0],
            GreenChild::Node { node, .. } if Arc::ptr_eq(&prefix, node)
        ));
    }
}

#[test]
fn javascript_context_stress_exercises_templates_asi_patterns_regex_arrows_and_glr() {
    let frontend = Box::leak(Box::new(StressFrontend::build(include_str!(
        "../grammars/stress/javascript_context.gr"
    ))));
    let cases: [&[&str]; 4] = [
        &[
            "LET", "LBRACKET", "IDENT", "COMMA", "IDENT", "RBRACKET", "ASSIGN", "LBRACKET",
            "IDENT", "COMMA", "IDENT", "RBRACKET", "SEMI",
        ],
        &[
            "LET",
            "IDENT",
            "ASSIGN",
            "ASYNC",
            "LPAREN",
            "IDENT",
            "RPAREN",
            "ARROW",
            "TEMPLATE_OPEN",
            "TEMPLATE_TEXT",
            "TEMPLATE_EXPR_OPEN",
            "IDENT",
            "SLASH",
            "IDENT",
            "TEMPLATE_EXPR_CLOSE",
            "TEMPLATE_OPEN",
            "TEMPLATE_TEXT",
            "TEMPLATE_EXPR_OPEN",
            "NUMBER",
            "TEMPLATE_EXPR_CLOSE",
            "TEMPLATE_CLOSE",
            "TEMPLATE_CLOSE",
            "SEMI",
        ],
        &["RETURN", "NUMBER", "LINE_TERMINATOR"],
        &["LET", "IDENT", "ASSIGN", "REGEX_LITERAL", "SEMI"],
    ];
    let source = cases
        .iter()
        .map(|case| canonical_line(case))
        .collect::<Vec<_>>()
        .join("\n");
    let result = parse(
        frontend,
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("contextual JS stress parse");
    assert_eq!(result.status, ParseStatus::Complete);
    result.tree.validate_lossless(&source).unwrap();
    result.tree.validate_schema(frontend.spec()).unwrap();

    let ambiguous = format!(
        "{}\n",
        canonical_line(&["IDENT", "SLASH", "IDENT", "SLASH", "IDENT", "SEMI",])
    );
    let result = parse(
        frontend,
        &ambiguous,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("ambiguous slash/division parse");
    assert_eq!(
        result.status,
        ParseStatus::Partial("ambiguous_generated_parse")
    );
    assert_eq!(result.ambiguity_forests.len(), 1);
    assert!(result.ambiguity_forests[0].alternatives.len() >= 2);
    result.tree.validate_lossless(&ambiguous).unwrap();

    let malformed = format!("{}\n", canonical_line(&["LET", "IDENT", "ASSIGN", "SEMI"]));
    let limited = parse(
        frontend,
        &malformed,
        ParsePlan::FullSyntax,
        ParseLimits {
            max_recovery_attempts: 0,
            ..ParseLimits::default()
        },
    )
    .expect("recovery budget exhaustion is represented");
    assert_eq!(
        limited.status,
        ParseStatus::ResourceExceeded("max_recovery_attempts")
    );
    limited.tree.validate_lossless(&malformed).unwrap();
}

#[test]
fn generated_coretree_uses_real_js_source_lexer_and_incremental_lexer() {
    let frontend = Box::leak(Box::new(GeneratedJsSubsetFrontend::new()));
    let source = "let answer /* base */ = 40 + 2;\nfunction inc(x) { return x + 1; }\nconst label = \"ready\";\nconst result = inc(answer);\n";
    let generated = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("generated CoreTree parse from real source");
    let procedural = parse(
        code_outline::engine::frontends::javascript::frontend(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("production procedural parse for parity");
    assert_eq!(generated.status, ParseStatus::Complete);
    assert_eq!(procedural.status, ParseStatus::Complete);
    generated.tree.validate_lossless(source).unwrap();
    generated.tree.validate_schema(frontend.spec()).unwrap();
    procedural.tree.validate_lossless(source).unwrap();
    let top_item_spans = |tree: &CoreTree| {
        tree.walk()
            .filter_map(|item| match item {
                WalkItem::Node { flags, span, .. }
                    if flags.contains(code_outline::engine::schema::NodeFlags::TOP_ITEM) =>
                {
                    Some((span.start, span.end))
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        top_item_spans(&generated.tree),
        top_item_spans(&procedural.tree)
    );
}

#[test]
fn generated_coretree_real_js_recovery_matches_production_status_and_continues() {
    let frontend = Box::leak(Box::new(GeneratedJsSubsetFrontend::new()));
    let source = "let broken = ;\nconst healthy = 1;\n";
    let generated = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("generated JS recovery result");
    let procedural = parse(
        code_outline::engine::frontends::javascript::frontend(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("procedural JS recovery result");
    assert_eq!(generated.status, ParseStatus::Recovered);
    assert_eq!(generated.status, procedural.status);
    assert_eq!(generated.diagnostics, procedural.diagnostics);
    generated.tree.validate_lossless(source).unwrap();
    generated.tree.validate_schema(frontend.spec()).unwrap();
    procedural.tree.validate_lossless(source).unwrap();
    assert!(generated.tree.stats().missing_tokens > 0);
    let top_items = generated
        .tree
        .walk()
        .filter(|item| matches!(item, WalkItem::Node { flags, .. } if flags.contains(code_outline::engine::schema::NodeFlags::TOP_ITEM)))
        .count();
    assert_eq!(
        top_items, 2,
        "recovery must reach the following declaration"
    );
}

#[test]
fn real_js_incremental_edit_reparses_changed_item_and_reuses_others() {
    let frontend = Box::leak(Box::new(GeneratedJsSubsetFrontend::new()));
    let source =
        "let answer = 40 + 2;\nfunction inc(x) { return x + 1; }\nconst result = inc(answer);\n";
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .expect("open generated real-source session");
    let old_total_tokens = session.work().tokens;
    let edit_at = session.source().as_ref().find("40").unwrap() as u32;
    let edited = session
        .apply_edit(Edit::new(edit_at, edit_at + 2, "100"))
        .expect("incremental source edit");
    assert_eq!(edited.status, ParseStatus::Complete);
    assert!(session.last_lex_converged());
    assert_eq!(session.last_fallback_reason(), None);
    assert!(edited.work.reparsed_tokens > 0);
    assert!(edited.work.reparsed_tokens < old_total_tokens);
    assert!(edited.work.reused_nodes >= 2);
    let fresh = parse(
        frontend,
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh parse after edit");
    assert_eq!(edited.tree.structural_dump(), fresh.tree.structural_dump());
}

#[test]
fn real_js_generated_ambiguity_forest_keeps_valid_distinct_alternatives() {
    let grammar = r#"
        grammar js_ambiguous_expression version 1 start program
        token IDENT
        token SLASH
        token SEMI
        rule program : expression SEMI ;
        rule expression glr : expression SLASH expression | IDENT ;
    "#;
    let frontend = Box::leak(Box::new(GeneratedJsSubsetFrontend::from_grammar(grammar)));
    let source = "a / b / c;";
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("ambiguous generated parse from production JS lexer");
    assert_eq!(
        result.status,
        ParseStatus::Partial("ambiguous_generated_parse")
    );
    assert_eq!(result.ambiguity_forests.len(), 1);
    let forest = &result.ambiguity_forests[0];
    assert!(forest.alternatives.len() >= 2);
    let dumps = forest
        .alternatives
        .iter()
        .map(|node| {
            let tree = code_outline::engine::tree::CoreTree::new(std::sync::Arc::clone(node));
            assert_eq!(tree.width() as usize, source.len());
            tree.validate_lossless(source).unwrap();
            tree.validate_schema(frontend.spec()).unwrap();
            tree.structural_dump()
        })
        .collect::<std::collections::BTreeSet<_>>();
    assert!(
        dumps.len() >= 2,
        "forest alternatives must be structurally distinct"
    );
}

#[test]
fn coretree_profile_attributes_event_capacity_routing_stack_and_reuse() {
    let frontend = Box::leak(Box::new(GeneratedJsSubsetFrontend::new()));
    let source = "let answer /* note */ = 40 + 2;\nfunction inc(x) { return x + 1; }\nconst result = inc(answer);\n";
    let lexed = frontend.tokenize(source);
    let input = frontend.map_tokens(source, &lexed.tokens).unwrap();
    let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
    let mut profile = CoreTreeConstructionProfile::default();
    let parsed = frontend
        .parse_tokens_profiled(source, &input, &mut budget, &mut profile)
        .expect("profiled real-source CoreTree parse");
    assert_eq!(parsed.status, ParseStatus::Complete);
    let tree = CoreTree::new(std::sync::Arc::clone(&parsed.node));
    tree.validate_lossless(source).unwrap();
    tree.validate_schema(frontend.spec()).unwrap();
    assert!(profile.reductions > 0);
    assert_eq!(
        profile.materialized_nodes,
        profile.inline_child_nodes + profile.boxed_child_nodes
    );
    assert!(
        profile.inline_child_nodes > 0,
        "single-child nodes should use inline child storage"
    );
    assert!(profile.boxed_child_nodes > 0);
    assert!(profile.child_entries >= profile.materialized_nodes);
    assert!(profile.routed_node_children > 0);
    assert!(profile.routed_token_children > 0);
    assert!(profile.routed_field_entries > 0);
    assert!(profile.routed_leading_trivia > 0);
    assert!(profile.state_stack_entries_peak >= profile.value_stack_entries_peak);
    eprintln!(
        "coretree_profile_source bytes={} tokens={} reductions={} nodes={} inline_nodes={} boxed_nodes={} child_entries={} routed_nodes={} routed_tokens={} fields={} leading_trivia={} trailing_trivia={} state_stack_peak={} value_stack_peak={}",
        source.len(),
        input.len(),
        profile.reductions,
        profile.materialized_nodes,
        profile.inline_child_nodes,
        profile.boxed_child_nodes,
        profile.child_entries,
        profile.routed_node_children,
        profile.routed_token_children,
        profile.routed_field_entries,
        profile.routed_leading_trivia,
        profile.routed_trailing_trivia,
        profile.state_stack_entries_peak,
        profile.value_stack_entries_peak,
    );
}

#[test]
fn coretree_profile_counts_real_ambiguity_branch_clone_amplification() {
    let grammar = r#"
        grammar js_ambiguous_expression version 1 start program
        token IDENT
        token SLASH
        token SEMI
        rule program : expression SEMI ;
        rule expression glr : expression SLASH expression | IDENT ;
    "#;
    let frontend = Box::leak(Box::new(GeneratedJsSubsetFrontend::from_grammar(grammar)));
    let source = "a / b / c;";
    let lexed = frontend.tokenize(source);
    let input = frontend.map_tokens(source, &lexed.tokens).unwrap();
    let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
    let mut profile = CoreTreeConstructionProfile::default();
    let parsed = frontend
        .parse_tokens_profiled(source, &input, &mut budget, &mut profile)
        .expect("profiled ambiguous generated parse");
    assert_eq!(
        parsed.status,
        ParseStatus::Partial("ambiguous_generated_parse")
    );
    assert!(parsed.ambiguity.is_some());
    assert!(profile.branch_forks > 0);
    assert!(profile.branch_state_slots_cloned > 0);
    assert!(profile.branch_value_slots_cloned > 0);
    eprintln!(
        "coretree_glr_profile bytes={} tokens={} reductions={} nodes={} inline_nodes={} boxed_nodes={} forks={} state_slots_cloned={} value_slots_cloned={} leading_trivia_cloned={} value_stack_peak={} state_stack_peak={}",
        source.len(),
        input.len(),
        profile.reductions,
        profile.materialized_nodes,
        profile.inline_child_nodes,
        profile.boxed_child_nodes,
        profile.branch_forks,
        profile.branch_state_slots_cloned,
        profile.branch_value_slots_cloned,
        profile.branch_leading_trivia_cloned,
        profile.value_stack_entries_peak,
        profile.state_stack_entries_peak,
    );
}
