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
