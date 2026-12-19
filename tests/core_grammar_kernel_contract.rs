#![cfg(feature = "grammar-dev")]

use code_outline::engine::e1_tooling::map_tokens;
use code_outline::engine::e1_tooling::{standard_exactness_cases, verify_standard_state_contract};
use code_outline::engine::grammar::lr::{TableAlgorithm, build_table};
use code_outline::engine::grammar::research::e1_models::{E1Language, model_grammar, valid_corpus};
use code_outline::engine::grammar::research::runtime::contract::{
    ExactnessCase, ReferenceExecutor, StatefulReferenceExecutor, assert_executor_exact,
    reference_outcome,
};
use code_outline::engine::grammar::research::runtime::{
    LogicalParseResult, LogicalParseState, LogicalStateViolation, StackStrategy, parse_lr,
    parse_stateful_reference, resume_stateful_reference,
};

#[test]
fn stateful_reference_and_handoff_match_reference_on_standard_suite() {
    verify_standard_state_contract().expect("state contract mismatch");
}

#[test]
fn reference_stack_strategies_and_stateful_executor_are_exact() {
    let cases = standard_exactness_cases();
    for strategy in [
        StackStrategy::VecReserved32,
        StackStrategy::VecReserved256,
        StackStrategy::Inline64,
    ] {
        let executor = ReferenceExecutor::new(strategy);
        assert_executor_exact(&executor, &cases).expect("stack strategy mismatch");
    }
    assert_executor_exact(&StatefulReferenceExecutor, &cases).expect("stateful reference mismatch");
}

#[test]
fn handoff_from_paused_state_preserves_all_logical_fields() {
    let grammar = model_grammar(E1Language::JsSubset);
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
    let source = valid_corpus(E1Language::JsSubset, 1);
    let tokens = map_tokens(E1Language::JsSubset, &grammar, &source);
    let eof_pos = source.len() as u32;
    let limits = Default::default();
    let case = ExactnessCase::new("handoff_u1", table.clone(), tokens.clone(), eof_pos, limits);
    let reference = reference_outcome(&case);
    assert_eq!(reference, parse_lr(&table, &tokens, eof_pos, limits));

    let step = 5u64.max(reference.steps / 5);
    let LogicalParseResult::Paused(state) =
        parse_stateful_reference(&table, &tokens, eof_pos, limits, Some(step))
    else {
        panic!("prefix must pause at step {step}");
    };
    state
        .validate(&table, tokens.len(), eof_pos)
        .expect("paused state valid");
    assert!(state.steps >= step);
    assert!(state.steps < reference.steps);

    let LogicalParseResult::Finished(outcome) =
        resume_stateful_reference(&table, &tokens, eof_pos, limits, state, None)
    else {
        panic!("handoff must finish");
    };
    assert_eq!(outcome, reference);
}

#[test]
fn logical_state_validation_rejects_invalid_snapshots() {
    let grammar = model_grammar(E1Language::JsSubset);
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
    let source = valid_corpus(E1Language::JsSubset, 1);
    let tokens = map_tokens(E1Language::JsSubset, &grammar, &source);
    let eof_pos = source.len() as u32;
    let base = LogicalParseState::new(table.production_rhs_len.len());
    base.validate(&table, tokens.len(), eof_pos)
        .expect("initial state valid");

    let mut empty = base.clone();
    empty.stack.clear();
    assert_eq!(
        empty.validate(&table, tokens.len(), eof_pos),
        Err(LogicalStateViolation::EmptyStack)
    );

    let mut bad_state = base.clone();
    bad_state.stack.push(table.state_count);
    assert!(matches!(
        bad_state.validate(&table, tokens.len(), eof_pos),
        Err(LogicalStateViolation::StateOutOfRange { .. })
    ));

    let mut bad_peak = base.clone();
    bad_peak.peak_stack_entries = 0;
    assert_eq!(
        bad_peak.validate(&table, tokens.len(), eof_pos),
        Err(LogicalStateViolation::PeakStackTooSmall { peak: 0, len: 1 })
    );

    let mut bad_used = base.clone();
    bad_used.used_productions.push(false);
    assert!(matches!(
        bad_used.validate(&table, tokens.len(), eof_pos),
        Err(LogicalStateViolation::UsedProductionLength { .. })
    ));

    let mut bad_index = base;
    bad_index.token_index = tokens.len() + 1;
    assert!(matches!(
        bad_index.validate(&table, tokens.len(), eof_pos),
        Err(LogicalStateViolation::TokenIndexOutOfRange { .. })
    ));
}

#[test]
fn handoff_at_many_action_boundaries_matches_reference() {
    let grammar = model_grammar(E1Language::PythonSubset);
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
    let source = valid_corpus(E1Language::PythonSubset, 1);
    let tokens = map_tokens(E1Language::PythonSubset, &grammar, &source);
    let eof_pos = source.len() as u32;
    let limits = Default::default();
    let case = ExactnessCase::new("many_handoffs", table, tokens, eof_pos, limits);
    let reference = reference_outcome(&case);
    let step = 7u64;
    let mut threshold = step;
    while threshold < reference.steps {
        let LogicalParseResult::Paused(state) = parse_stateful_reference(
            &case.table,
            &case.tokens,
            case.eof_pos,
            case.limits,
            Some(threshold),
        ) else {
            break;
        };
        state
            .validate(&case.table, case.tokens.len(), case.eof_pos)
            .expect("state valid");
        let LogicalParseResult::Finished(outcome) = resume_stateful_reference(
            &case.table,
            &case.tokens,
            case.eof_pos,
            case.limits,
            state,
            None,
        ) else {
            panic!("resume paused");
        };
        assert_eq!(outcome, reference, "mismatch at threshold {threshold}");
        threshold += step;
    }
}
