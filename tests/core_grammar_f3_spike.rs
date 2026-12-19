#![cfg(feature = "grammar-dev")]

use code_outline::engine::e1_tooling::map_tokens;
use code_outline::engine::grammar::lr::{ParseTable, TableAlgorithm, build_table};
use code_outline::engine::grammar::research::e1_models::{
    E1Language, malformed_corpus, model_grammar, valid_corpus,
};
use code_outline::engine::grammar::research::runtime::{
    LrLimits, LrStatus, RuntimeToken, StackStrategy, parse_lr, parse_lr_with_stack_strategy,
};
use code_outline::engine::grammar::semantics::{
    SemanticNodeKind, SemanticParseResult, SemanticSpec, parse_semantic,
};
use code_outline::engine::grammar::{Grammar, parse_grammar};
use code_outline::engine::source::EngineSpan as Span;

fn build(source: &str) -> (Grammar, ParseTable) {
    let grammar = parse_grammar(source).expect("grammar must build");
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table must build");
    (grammar, table)
}

fn token(grammar: &Grammar, name: &str, span: (u32, u32)) -> RuntimeToken {
    RuntimeToken {
        terminal: grammar.terminal_id(name).expect("terminal must exist"),
        span: Span::new(span.0, span.1),
    }
}

fn tokens_in(source: &str, grammar: &Grammar, names: &[(&str, &str)]) -> Vec<RuntimeToken> {
    let mut cursor = 0usize;
    let mut tokens = Vec::new();
    for (needle, terminal) in names {
        let offset = source[cursor..]
            .find(needle)
            .unwrap_or_else(|| panic!("missing {needle:?} after {cursor}"));
        let start = cursor + offset;
        let end = start + needle.len();
        tokens.push(token(grammar, terminal, (start as u32, end as u32)));
        cursor = end;
    }
    tokens
}

fn production_with_rhs(table: &ParseTable, rhs_len: u32) -> u32 {
    table
        .production_rhs_len
        .iter()
        .position(|&len| len == rhs_len)
        .expect("production rhs length") as u32
}

fn signature(
    tree: &code_outline::engine::grammar::semantics::SemanticTree,
    id: u32,
    out: &mut String,
) {
    let node = tree.node(id).expect("node exists");
    match node.kind {
        SemanticNodeKind::Root => {
            out.push_str("R(");
            for child in &node.children {
                signature(tree, *child, out);
                out.push(',');
            }
            out.push(')');
        }
        SemanticNodeKind::Production(production) => {
            out.push_str(&format!("P{production}("));
            for child in &node.children {
                signature(tree, *child, out);
                out.push(',');
            }
            out.push(')');
        }
        SemanticNodeKind::Terminal(terminal) => out.push_str(&format!("T{terminal}")),
        SemanticNodeKind::Error => out.push('E'),
    }
}

#[test]
fn semantic_tree_builds_bottom_up_with_fields_spans_trivia_and_reuse_evidence() {
    let (grammar, table) = build(
        "grammar f3_sem version 1 start expr\n\
         token IDENT\n\
         token PLUS\n\
         rule expr : IDENT | IDENT PLUS IDENT ;\n",
    );
    let source = "  a + b  ";
    let tokens = tokens_in(
        source,
        &grammar,
        &[("a", "IDENT"), ("+", "PLUS"), ("b", "IDENT")],
    );
    let limits = LrLimits::default();
    let baseline = parse_lr(&table, &tokens, source.len() as u32, limits);

    let mut spec = SemanticSpec::positional(&table);
    let rhs3 = production_with_rhs(&table, 3);
    for (index, rule) in spec.rules.iter_mut().enumerate() {
        if index as u32 == rhs3 {
            rule.fields = vec![Some(10), Some(11), Some(12)];
        }
    }
    let result = parse_semantic(&table, &tokens, &spec, source, limits);
    assert_eq!(result.status, LrStatus::Complete);
    assert_eq!(result.status, baseline.status);
    result
        .validate_ownership()
        .expect("ownership must be lossless");
    assert_eq!(result.trees.len(), 1);
    assert_eq!(result.work.steps, baseline.steps);
    assert_eq!(result.work.shifts, baseline.shifts);
    assert_eq!(result.work.reductions, baseline.reductions);
    assert_eq!(result.work.used_productions, baseline.used_productions);
    assert_eq!(result.work.peak_stack_entries, baseline.peak_stack_entries);
    assert_eq!(result.work.stack_bytes_peak, baseline.stack_bytes_peak);
    assert_eq!(result.diagnostics, baseline.diagnostics);

    let tree = &result.trees[0];
    assert_eq!(tree.branch_id, 0);
    let root = tree.node(tree.root).expect("root exists");
    assert_eq!(root.span, Span::new(0, source.len() as u32));
    assert_eq!(root.trailing_trivia, vec![Span::new(7, 9)]);
    let accepted = tree.accepted.expect("accepted node");
    assert_eq!(root.children[0], accepted);
    assert_eq!(root.fields[0].node, accepted);

    let prod_node = tree
        .nodes
        .iter()
        .find(|node| node.kind == SemanticNodeKind::Production(rhs3))
        .expect("ambiguous production node");
    assert_eq!(prod_node.span, Span::new(0, 7));
    assert_eq!(prod_node.token_range, (0, 3));
    assert!(prod_node.entry_state.is_some());
    assert!(prod_node.exit_state.is_some());
    assert_eq!(prod_node.fields.len(), 3);
    assert_eq!(
        prod_node
            .fields
            .iter()
            .map(|field| field.field)
            .collect::<Vec<_>>(),
        vec![10, 11, 12]
    );
    assert_eq!(
        prod_node
            .fields
            .iter()
            .map(|field| field.child_index)
            .collect::<Vec<_>>(),
        vec![0, 1, 2]
    );
    let plus_node = tree
        .node(prod_node.children[1])
        .expect("operator child exists");
    assert_eq!(
        plus_node.kind,
        SemanticNodeKind::Terminal(grammar.terminal_id("PLUS").unwrap())
    );
    assert_eq!(plus_node.content_span, Some(Span::new(4, 5)));
    assert_eq!(plus_node.leading_trivia, vec![Span::new(3, 4)]);
    assert_eq!(plus_node.span, Span::new(3, 5));
    let left = tree.node(prod_node.children[0]).expect("left child exists");
    assert_eq!(left.span, Span::new(0, 3));
    let right = tree
        .node(prod_node.children[2])
        .expect("right child exists");
    assert_eq!(right.span, Span::new(5, 7));

    let descriptor = tree.reuse_descriptor(prod_node.id).expect("descriptor");
    assert_eq!(descriptor.kind, SemanticNodeKind::Production(rhs3));
    assert_eq!(descriptor.span, prod_node.span);
    assert_eq!(descriptor.token_range, (0, 3));
    assert_eq!(descriptor.child_count, 3);
    assert_eq!(descriptor.field_count, 3);
    assert_eq!(descriptor.entry_state, prod_node.entry_state);
    assert_eq!(descriptor.exit_state, prod_node.exit_state);
    assert_eq!(descriptor.content_digest, prod_node.content_digest);

    let repeat = parse_semantic(&table, &tokens, &spec, source, limits);
    let repeat_tree = &repeat.trees[0];
    let repeat_node = repeat_tree
        .nodes
        .iter()
        .find(|node| node.kind == SemanticNodeKind::Production(rhs3))
        .expect("repeat production node");
    assert_eq!(
        repeat_tree.reuse_descriptor(repeat_node.id),
        Some(descriptor.clone())
    );

    let edited_source = "  a + c  ";
    let edited_tokens = tokens_in(
        edited_source,
        &grammar,
        &[("a", "IDENT"), ("+", "PLUS"), ("c", "IDENT")],
    );
    let edited = parse_semantic(&table, &edited_tokens, &spec, edited_source, limits);
    let edited_tree = &edited.trees[0];
    let edited_node = edited_tree
        .nodes
        .iter()
        .find(|node| node.kind == SemanticNodeKind::Production(rhs3))
        .expect("edited production node");
    let edited_descriptor = edited_tree
        .reuse_descriptor(edited_node.id)
        .expect("edited descriptor");
    assert_eq!(edited_descriptor.span, descriptor.span);
    assert_eq!(edited_descriptor.token_range, descriptor.token_range);
    assert_ne!(
        edited_descriptor.content_digest, descriptor.content_digest,
        "lexical digest must reject a changed leaf even when geometry matches"
    );
}

fn glr_result(source: &str, limits: LrLimits) -> SemanticParseResult {
    let (grammar, table) = build(
        "grammar f3_glr version 1 start expr\n\
         token NUMBER\n\
         token PLUS\n\
         token STAR\n\
         rule expr glr : expr PLUS expr | expr STAR expr | NUMBER ;\n",
    );
    let tokens = tokens_in(
        source,
        &grammar,
        &[
            ("1", "NUMBER"),
            ("+", "PLUS"),
            ("2", "NUMBER"),
            ("*", "STAR"),
            ("3", "NUMBER"),
        ],
    );
    let spec = SemanticSpec::positional(&table);
    parse_semantic(&table, &tokens, &spec, source, limits)
}

#[test]
fn semantic_glr_branches_own_distinct_bottom_up_arenas_and_respect_branch_caps() {
    let source = "1+2*3";
    let result = glr_result(source, LrLimits::default());
    assert!(matches!(result.status, LrStatus::Ambiguous(count) if count >= 2));
    assert_eq!(result.trees.len(), result.work.accepted_branches as usize);
    assert_eq!(result.trees.len(), result.work.accepted_branches as usize);
    assert!(result.work.branches_created >= 1);
    assert!(result.work.max_live_branches >= 2);
    result
        .validate_ownership()
        .expect("every branch owns bytes");

    let mut branch_ids = std::collections::BTreeSet::new();
    let mut signatures = std::collections::BTreeSet::new();
    for tree in &result.trees {
        assert!(branch_ids.insert(tree.branch_id));
        for node in &tree.nodes {
            assert_eq!(node.branch_id, tree.branch_id);
        }
        let mut signature_text = String::new();
        signature(tree, tree.root, &mut signature_text);
        signatures.insert(signature_text);
        tree.validate_ownership().expect("branch ownership");
    }
    assert!(
        signatures.len() >= 2,
        "ambiguous input must produce distinct semantic shapes"
    );

    let capped = glr_result(
        source,
        LrLimits {
            max_glr_branches: 1,
            ..LrLimits::default()
        },
    );
    assert_eq!(
        capped.status,
        LrStatus::ResourceExceeded("max_glr_branches")
    );
    assert!(capped.trees.is_empty());
    assert!(capped.work.branches_created >= 1);
}

#[test]
fn semantic_recovery_owns_skipped_bytes_and_matches_runtime_accounting() {
    let (grammar, table) = build(
        "grammar f3_rec version 1 start stmt\n\
         token IDENT\n\
         token BANG\n\
         token SEMI\n\
         token PLUS\n\
         rule stmt : IDENT SEMI | IDENT PLUS IDENT SEMI ;\n",
    );
    let source = "a BANG ;";
    let tokens = tokens_in(
        source,
        &grammar,
        &[("a", "IDENT"), ("BANG", "BANG"), (";", "SEMI")],
    );
    let limits = LrLimits::default();
    let baseline = parse_lr(&table, &tokens, source.len() as u32, limits);
    let result = parse_semantic(
        &table,
        &tokens,
        &SemanticSpec::positional(&table),
        source,
        limits,
    );
    assert_eq!(baseline.status, LrStatus::Recovered);
    assert_eq!(result.status, LrStatus::Recovered);
    result
        .validate_ownership()
        .expect("recovery remains lossless");
    assert_eq!(result.work.steps, baseline.steps);
    assert_eq!(result.work.shifts, baseline.shifts);
    assert_eq!(result.work.reductions, baseline.reductions);
    assert_eq!(result.work.used_productions, baseline.used_productions);
    assert_eq!(result.work.peak_stack_entries, baseline.peak_stack_entries);
    assert_eq!(result.work.stack_bytes_peak, baseline.stack_bytes_peak);
    assert_eq!(result.work.skipped_tokens, baseline.skipped_tokens);
    assert_eq!(result.work.skipped_bytes, baseline.skipped_bytes);
    assert_eq!(result.work.recovery_attempts, baseline.recovery_attempts);
    assert_eq!(result.diagnostics, baseline.diagnostics);
    assert_eq!(result.trees.len(), 1);
    let tree = &result.trees[0];
    let root = tree.node(tree.root).unwrap();
    assert!(root.children.len() >= 2);
    let error = tree
        .nodes
        .iter()
        .find(|node| node.kind == SemanticNodeKind::Error)
        .expect("skipped token becomes an error node");
    assert_eq!(error.content_span, Some(Span::new(2, 6)));
    assert_eq!(error.leading_trivia, vec![Span::new(1, 2)]);
    assert_eq!(error.span, Span::new(1, 6));

    let no_recovery = parse_semantic(
        &table,
        &tokens,
        &SemanticSpec::positional(&table),
        source,
        LrLimits {
            max_recovery_attempts: 0,
            ..LrLimits::default()
        },
    );
    assert_eq!(
        no_recovery.status,
        LrStatus::ResourceExceeded("max_recovery_attempts")
    );
    assert!(no_recovery.trees.is_empty());

    let source = "a ;";
    let simple_tokens = tokens_in(source, &grammar, &[("a", "IDENT"), (";", "SEMI")]);
    let step_limit = LrLimits {
        max_steps: 1,
        ..LrLimits::default()
    };
    let runtime_limited = parse_lr(&table, &simple_tokens, source.len() as u32, step_limit);
    let semantic_limited = parse_semantic(
        &table,
        &simple_tokens,
        &SemanticSpec::positional(&table),
        source,
        step_limit,
    );
    assert_eq!(
        runtime_limited.status,
        LrStatus::ResourceExceeded("max_steps")
    );
    assert_eq!(semantic_limited.status, runtime_limited.status);
    assert!(semantic_limited.trees.is_empty());
}

#[test]
fn stack_strategies_preserve_outcome_counters_and_failure_behavior() {
    let limits = [
        LrLimits::default(),
        LrLimits {
            max_stack_entries: 3,
            ..LrLimits::default()
        },
        LrLimits {
            max_steps: 10,
            ..LrLimits::default()
        },
    ];
    for language in [E1Language::JsSubset, E1Language::PythonSubset] {
        let grammar = model_grammar(language);
        let tables = [
            build_table(&grammar, TableAlgorithm::Lalr1).expect("lalr table"),
            build_table(&grammar, TableAlgorithm::CanonicalLr1).expect("lr1 table"),
        ];
        let mut inputs = vec![valid_corpus(language, 8)];
        inputs.extend(
            malformed_corpus(language)
                .into_iter()
                .map(|(_, source)| source),
        );
        for table in &tables {
            for source in &inputs {
                let tokens = map_tokens(language, &grammar, source);
                for limit in limits {
                    let baseline = parse_lr(table, &tokens, source.len() as u32, limit);
                    for strategy in [
                        StackStrategy::VecReserved32,
                        StackStrategy::VecReserved256,
                        StackStrategy::Inline64,
                    ] {
                        let outcome = parse_lr_with_stack_strategy(
                            table,
                            &tokens,
                            source.len() as u32,
                            limit,
                            strategy,
                        );
                        assert_eq!(
                            outcome,
                            baseline,
                            "strategy {} changed outcome for {:?} {:?}",
                            strategy.name(),
                            language,
                            table.algorithm.name()
                        );
                    }
                }
            }
        }
    }
}
