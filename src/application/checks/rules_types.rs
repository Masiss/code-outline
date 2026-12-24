//! Return-contract and primitive-type compatibility checks over callable
//! contracts and return facts.

use std::collections::HashMap;

use crate::application::relationship::{ReturnFact, ReturnValue, TypeKind};

use super::{CheckEvidence, CheckFinding, CheckKind, CheckState};

pub(super) fn type_label(kind: TypeKind) -> &'static str {
    match kind {
        TypeKind::String => "string",
        TypeKind::Number => "number",
        TypeKind::Bool => "bool",
        TypeKind::Void => "void",
        TypeKind::Unknown => "unknown",
    }
}

pub(super) fn types_compatible(
    language: crate::language::Language,
    expected: TypeKind,
    actual: TypeKind,
) -> bool {
    if expected == TypeKind::Unknown
        || actual == TypeKind::Unknown
        || expected == TypeKind::Void
        || actual == TypeKind::Void
        || expected == actual
    {
        return true;
    }
    let bool_number = matches!(expected, TypeKind::Bool | TypeKind::Number)
        && matches!(actual, TypeKind::Bool | TypeKind::Number);
    if bool_number
        && matches!(
            language,
            crate::language::Language::Python
                | crate::language::Language::C
                | crate::language::Language::Cpp
        )
    {
        return true;
    }
    false
}

pub(super) fn check_return_rules(state: &mut CheckState<'_>) {
    let path = state.path;
    let language = state.language;
    let snapshot = state.snapshot;
    let Some(semantics) = snapshot.semantics.as_ref() else {
        return;
    };
    let mut returns_by_declaration: HashMap<u32, Vec<&ReturnFact>> = HashMap::new();
    for fact in &semantics.returns {
        returns_by_declaration
            .entry(fact.declaration)
            .or_default()
            .push(fact);
    }
    for contract in &semantics.contracts {
        let declaration_index = contract.declaration;
        let Some(declaration) = snapshot.declarations.get(declaration_index as usize) else {
            continue;
        };
        if declaration.kind != crate::application::types::AppSymbolKind::Function {
            continue;
        }
        if !contract.has_body {
            continue;
        }
        let returns = returns_by_declaration
            .get(&declaration_index)
            .map_or(&[][..], Vec::as_slice);
        let has_value = returns
            .iter()
            .any(|fact| matches!(fact.value, ReturnValue::Value(_)));
        let uncertain = snapshot.coverage.truncated() || snapshot.coverage.parse_uncertain;
        let flow = semantics
            .flow
            .iter()
            .find(|fact| fact.declaration == declaration_index);
        if contract.return_type.is_concrete_value() && !has_value {
            state.push(CheckFinding {
                kind: CheckKind::MissingReturn,
                name: declaration.name.clone(),
                range: declaration.name_range,
                related_path: Some(path.to_owned()),
                related_range: None,
                suggestion: Some(format!("return {}", type_label(contract.return_type))),
                evidence: CheckEvidence::ReturnFact,
                uncertain,
            });
        } else if contract.return_type.is_concrete_value()
            && flow.is_some_and(|fact| fact.falls_through)
        {
            state.push(CheckFinding {
                kind: CheckKind::MissingReturn,
                name: declaration.name.clone(),
                range: declaration.name_range,
                related_path: Some(path.to_owned()),
                related_range: None,
                suggestion: Some(format!(
                    "return {} on all paths",
                    type_label(contract.return_type)
                )),
                evidence: CheckEvidence::FlowFact,
                uncertain,
            });
        }
        for fact in returns {
            let ReturnValue::Value(actual) = fact.value else {
                continue;
            };
            if contract.return_type == TypeKind::Void && actual.is_concrete_value() {
                state.push(CheckFinding {
                    kind: CheckKind::UnexpectedReturnValue,
                    name: declaration.name.clone(),
                    range: fact.range,
                    related_path: Some(path.to_owned()),
                    related_range: Some(declaration.name_range),
                    suggestion: Some("return without a value".to_owned()),
                    evidence: CheckEvidence::ReturnFact,
                    uncertain,
                });
            } else if contract.return_type.is_concrete_value()
                && actual.is_concrete_value()
                && !types_compatible(language, contract.return_type, actual)
            {
                state.push(CheckFinding {
                    kind: CheckKind::WrongReturnType,
                    name: declaration.name.clone(),
                    range: fact.range,
                    related_path: Some(path.to_owned()),
                    related_range: Some(declaration.name_range),
                    suggestion: Some(format!("return {}", type_label(contract.return_type))),
                    evidence: CheckEvidence::TypeFact,
                    uncertain,
                });
            }
        }
    }
}

pub(super) fn check_variable_rules(state: &mut CheckState<'_>) {
    let language = state.language;
    let snapshot = state.snapshot;
    let uncertain = snapshot.coverage.truncated() || snapshot.coverage.parse_uncertain;
    let Some(semantics) = snapshot.semantics.as_ref() else {
        return;
    };
    for fact in &semantics.variables {
        if !fact.declared_type.is_concrete_value()
            || !fact.initializer_kind.is_concrete_value()
            || types_compatible(language, fact.declared_type, fact.initializer_kind)
        {
            continue;
        }
        let Some(range) = fact.initializer_range else {
            continue;
        };
        state.push(CheckFinding {
            kind: CheckKind::WrongInitializerType,
            name: fact.name.clone(),
            range,
            related_path: None,
            related_range: None,
            suggestion: Some(format!("initialize as {}", type_label(fact.declared_type))),
            evidence: CheckEvidence::TypeFact,
            uncertain,
        });
    }
}

pub(super) fn check_flow_rules(state: &mut CheckState<'_>) {
    let language = state.language;
    let snapshot = state.snapshot;
    let uncertain = snapshot.coverage.truncated() || snapshot.coverage.parse_uncertain;
    let Some(semantics) = snapshot.semantics.as_ref() else {
        return;
    };
    for fact in &semantics.unreachable {
        state.push(CheckFinding {
            kind: CheckKind::UnreachableCode,
            name: fact.name.clone(),
            range: fact.range,
            related_path: None,
            related_range: None,
            suggestion: Some("remove unreachable code".to_owned()),
            evidence: CheckEvidence::FlowFact,
            uncertain,
        });
    }
    for assignment in &semantics.assignments {
        if !assignment.value_kind.is_concrete_value() {
            continue;
        }
        let variable = if let Some(binding) = assignment.binding {
            snapshot.variable_fact_for_binding(binding)
        } else if let Some(declaration) = assignment.declaration {
            snapshot.variable_fact_for_declaration(declaration)
        } else {
            None
        };
        let Some(variable) = variable else {
            continue;
        };
        if !variable.declared_type.is_concrete_value()
            || types_compatible(language, variable.declared_type, assignment.value_kind)
        {
            continue;
        }
        state.push(CheckFinding {
            kind: CheckKind::WrongAssignmentType,
            name: assignment.name.clone(),
            range: assignment.value_range,
            related_path: None,
            related_range: Some(assignment.target_range),
            suggestion: Some(format!("assign {}", type_label(variable.declared_type))),
            evidence: CheckEvidence::AssignmentFact,
            uncertain,
        });
    }
}
