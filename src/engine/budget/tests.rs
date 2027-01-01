use super::*;

#[test]
fn budgets_stop_deterministically_and_report_reason() {
    let limits = ParseLimits {
        max_steps: 2,
        ..ParseLimits::default()
    };
    let mut budget = ParseBudget::new(limits, 10);
    assert!(budget.step());
    assert!(budget.step());
    assert!(!budget.step());
    assert_eq!(budget.halt_reason(), Some("max_steps"));
    assert_eq!(budget.status(), ParseStatus::ResourceExceeded("max_steps"));
    assert!(budget.is_halted());
}

#[test]
fn diagnostics_cap_reports_suppressed_count() {
    let limits = ParseLimits {
        max_diagnostics: 1,
        ..ParseLimits::default()
    };
    let mut budget = ParseBudget::new(limits, 0);
    assert!(budget.diagnostic_slot());
    assert!(!budget.diagnostic_slot());
    assert_eq!(budget.counters().diagnostics_stored, 1);
    assert_eq!(budget.counters().diagnostics_suppressed, 1);
}

#[test]
fn recursive_depth_has_a_native_stack_safe_ceiling() {
    let mut budget = ParseBudget::new(ParseLimits::default(), 0);
    for _ in 0..NATIVE_RECURSION_DEPTH_CEILING {
        assert!(budget.enter_depth());
    }
    assert!(!budget.enter_depth());
    assert_eq!(budget.counters().max_depth, NATIVE_RECURSION_DEPTH_CEILING);
    assert_eq!(budget.halt_reason(), Some("max_depth"));
}

#[test]
fn depth_and_nodes_and_tokens_are_bounded() {
    let limits = ParseLimits {
        max_depth: 2,
        max_nodes: 3,
        max_tokens: 1,
        ..ParseLimits::default()
    };
    let mut budget = ParseBudget::new(limits, 0);
    assert!(budget.enter_depth());
    assert!(budget.enter_depth());
    assert!(!budget.enter_depth());
    budget.leave_depth();
    assert!(budget.is_halted());
    let mut token_budget = ParseBudget::new(limits, 0);
    assert!(token_budget.token(1));
    assert!(!token_budget.token(1));
}

#[test]
fn nested_parse_work_merges_into_the_callers_budget() {
    let limits = ParseLimits {
        max_steps: 4,
        max_tokens: 8,
        ..ParseLimits::default()
    };
    let mut budget = ParseBudget::new(limits, 10);
    let nested = WorkCounters {
        input_bytes: 6,
        steps: 3,
        tokens: 5,
        nodes: 2,
        inspected_bytes: 9,
        recovery_attempts: 1,
        diagnostics_stored: 1,
        max_depth: 2,
        ..WorkCounters::default()
    };
    assert!(budget.merge_work(&nested));
    let counters = budget.counters();
    assert_eq!(counters.input_bytes, 16);
    assert_eq!(counters.steps, 3);
    assert_eq!(counters.tokens, 5);
    assert_eq!(counters.nodes, 2);
    assert_eq!(counters.inspected_bytes, 9);

    assert!(!budget.merge_work(&WorkCounters {
        steps: 2,
        ..WorkCounters::default()
    }));
    assert_eq!(budget.counters().steps, 5);
    assert_eq!(budget.status(), ParseStatus::ResourceExceeded("max_steps"));
}
