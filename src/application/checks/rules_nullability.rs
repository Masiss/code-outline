//! Conservative nullable member-access checks over annotated bindings.

use super::{CheckEvidence, CheckFinding, CheckKind, CheckState};

pub(super) fn check_nullability_rules(state: &mut CheckState<'_>) {
    let snapshot = state.snapshot;
    let Some(semantics) = snapshot.semantics.as_ref() else {
        return;
    };
    let uncertain = snapshot.coverage.truncated() || snapshot.coverage.parse_uncertain;
    for access in &semantics.nullable_accesses {
        let Some(binding) = access.binding else {
            continue;
        };
        if let Some(fact) = snapshot.variable_fact_for_binding(binding)
            && fact.initializer_kind.is_concrete_value()
        {
            continue;
        }
        if semantics.assignments.iter().any(|assignment| {
            assignment.binding == Some(binding)
                && assignment.target_range.start < access.range.start
        }) {
            continue;
        }
        state.push(CheckFinding {
            kind: CheckKind::PossibleNullAccess,
            name: access.name.clone(),
            range: access.range,
            related_path: None,
            related_range: None,
            suggestion: Some(format!(
                "check {} for null before .{}",
                access.name, access.member
            )),
            fix: None,
            evidence: CheckEvidence::TypeFact,
            uncertain,
        });
    }
}
