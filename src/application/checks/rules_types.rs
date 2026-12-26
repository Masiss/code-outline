//! Return-contract and primitive-type compatibility checks over callable
//! contracts and return facts.

use std::collections::HashMap;

use crate::application::relationship::{
    RelationshipEvidence, RelationshipUsage, ResolvedCallTarget, ReturnExprFact, ReturnExprKind,
    ReturnFact, ReturnValue, SymbolSource, TypeKind, UsageForm, resolve_call_usage,
};
use crate::application::types::AppSymbolKind;

use super::{CheckEvidence, CheckFinding, CheckKind, CheckState};

pub(super) fn type_label(kind: TypeKind) -> &'static str {
    match kind {
        TypeKind::String => "string",
        TypeKind::Number => "number",
        TypeKind::Bool => "bool",
        TypeKind::Void => "void",
        TypeKind::StringArray => "string[]",
        TypeKind::NumberArray => "number[]",
        TypeKind::BoolArray => "bool[]",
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
    if let (Some(expected_element), Some(actual_element)) =
        (expected.array_element(), actual.array_element())
    {
        return types_compatible(language, expected_element, actual_element);
    }
    if expected.array_element().is_some() || actual.array_element().is_some() {
        return false;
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

pub(super) fn check_return_rules(state: &mut CheckState<'_>, sources: &[SymbolSource<'_>]) {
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
                fix: None,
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
                fix: None,
                evidence: CheckEvidence::FlowFact,
                uncertain,
            });
        }
        if contract.return_type == TypeKind::Unknown {
            continue;
        }
        for fact in returns {
            let actual = match fact.value {
                ReturnValue::Bare => continue,
                ReturnValue::Value(kind) if kind.is_concrete_value() => kind,
                ReturnValue::Value(_) => {
                    let key = (declaration_index, fact.range.start);
                    let Ok(expr_index) = semantics
                        .return_expressions
                        .binary_search_by_key(&key, |expr| (expr.declaration, expr.range.start))
                    else {
                        continue;
                    };
                    let expr = &semantics.return_expressions[expr_index];
                    let kind = return_expression_type(state, declaration_index, expr, sources);
                    if !kind.is_concrete_value() {
                        continue;
                    }
                    kind
                }
            };
            if contract.return_type == TypeKind::Void && actual.is_concrete_value() {
                state.push(CheckFinding {
                    kind: CheckKind::UnexpectedReturnValue,
                    name: declaration.name.clone(),
                    range: fact.range,
                    related_path: Some(path.to_owned()),
                    related_range: Some(declaration.name_range),
                    suggestion: Some("return without a value".to_owned()),
                    fix: None,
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
                    fix: None,
                    evidence: CheckEvidence::TypeFact,
                    uncertain,
                });
            }
        }
    }
}

fn binding_in_scope(
    snapshot: &crate::application::relationship::RelationshipSnapshot,
    name: &str,
    position: u32,
) -> Option<usize> {
    let mut best: Option<(usize, u32)> = None;
    for (index, binding) in snapshot.bindings.iter().enumerate() {
        if binding.name != name
            || binding.range.start > position
            || binding.scope_range.start > position
            || binding.scope_range.end < position
        {
            continue;
        }
        let span = binding
            .scope_range
            .end
            .saturating_sub(binding.scope_range.start);
        if best.is_none_or(|(_, best_span)| span <= best_span) {
            best = Some((index, span));
        }
    }
    best.map(|(index, _)| index)
}

fn initializer_usage(
    snapshot: &crate::application::relationship::RelationshipSnapshot,
    range: crate::application::types::ByteRange,
) -> Option<&RelationshipUsage> {
    snapshot
        .usages
        .iter()
        .filter(|usage| {
            usage.range.start >= range.start
                && usage.range.end <= range.end
                && matches!(
                    usage.form,
                    UsageForm::Identifier
                        | UsageForm::Call
                        | UsageForm::Qualified
                        | UsageForm::QualifiedCall
                )
        })
        .min_by_key(|usage| {
            let priority = match usage.form {
                UsageForm::Call | UsageForm::QualifiedCall => 0,
                UsageForm::Qualified => 1,
                _ => 2,
            };
            (priority, usage.range.start, usage.range.end)
        })
}

fn expression_usage_type(
    state: &CheckState<'_>,
    range: crate::application::types::ByteRange,
    sources: &[SymbolSource<'_>],
    depth: u8,
) -> TypeKind {
    if depth >= 4 {
        return TypeKind::Unknown;
    }
    let Some(usage) = initializer_usage(state.snapshot, range) else {
        return TypeKind::Unknown;
    };
    match usage.form {
        UsageForm::Identifier => identifier_expression_type(
            state,
            &usage.name,
            usage.range.start,
            sources,
            depth.saturating_add(1),
        ),
        UsageForm::Call | UsageForm::Qualified | UsageForm::QualifiedCall => {
            let resolved =
                resolve_call_usage(state.path, state.language, state.snapshot, usage, sources);
            let ResolvedCallTarget::Symbol(symbol) = resolved else {
                return TypeKind::Unknown;
            };
            let Some(source) = sources.iter().find(|source| source.path == symbol.path) else {
                return TypeKind::Unknown;
            };
            source
                .snapshot
                .contract_for_declaration(symbol.declaration)
                .map_or(TypeKind::Unknown, |contract| contract.return_type)
        }
    }
}

fn identifier_expression_type(
    state: &CheckState<'_>,
    name: &str,
    position: u32,
    sources: &[SymbolSource<'_>],
    depth: u8,
) -> TypeKind {
    if depth >= 4 {
        return TypeKind::Unknown;
    }
    let snapshot = state.snapshot;
    let assignments = snapshot
        .semantics
        .as_ref()
        .map_or(&[][..], |semantics| semantics.assignments.as_slice());
    if let Some(binding) = binding_in_scope(snapshot, name, position) {
        let binding_id = u32::try_from(binding).unwrap_or(u32::MAX);
        if let Some(latest) = assignments
            .iter()
            .filter(|fact| fact.binding == Some(binding_id) && fact.target_range.start < position)
            .max_by_key(|fact| fact.target_range.start)
        {
            let latest_type = if latest.value_kind.is_concrete_value() {
                latest.value_kind
            } else {
                expression_usage_type(state, latest.value_range, sources, depth.saturating_add(1))
            };
            let declared = snapshot
                .variable_fact_for_binding(binding_id)
                .map_or(TypeKind::Unknown, |fact| fact.declared_type);
            if latest_type.is_concrete_value()
                && (!declared.is_concrete_value()
                    || types_compatible(state.language, declared, latest_type))
            {
                return latest_type;
            }
        }
        if let Some(fact) = snapshot.variable_fact_for_binding(binding_id) {
            if fact.initializer_kind.is_concrete_value() {
                return fact.initializer_kind;
            }
            if let Some(range) = fact.initializer_range {
                let resolved =
                    expression_usage_type(state, range, sources, depth.saturating_add(1));
                if resolved.is_concrete_value() {
                    return resolved;
                }
            }
            if fact.declared_type.is_concrete_value() {
                return fact.declared_type;
            }
        }
        return TypeKind::Unknown;
    }
    let declaration = snapshot
        .declarations
        .iter()
        .enumerate()
        .filter(|(_, declaration)| {
            declaration.kind == AppSymbolKind::Value
                && declaration.name == name
                && declaration.name_range.start <= position
        })
        .max_by_key(|(_, declaration)| declaration.name_range.start);
    let Some((declaration_index, _)) = declaration else {
        return TypeKind::Unknown;
    };
    let declaration_id = u32::try_from(declaration_index).unwrap_or(u32::MAX);
    if let Some(latest) = assignments
        .iter()
        .filter(|fact| {
            fact.declaration == Some(declaration_id) && fact.target_range.start < position
        })
        .max_by_key(|fact| fact.target_range.start)
    {
        let latest_type = if latest.value_kind.is_concrete_value() {
            latest.value_kind
        } else {
            expression_usage_type(state, latest.value_range, sources, depth.saturating_add(1))
        };
        let declared = snapshot
            .variable_fact_for_declaration(declaration_id)
            .map_or(TypeKind::Unknown, |fact| fact.declared_type);
        if latest_type.is_concrete_value()
            && (!declared.is_concrete_value()
                || types_compatible(state.language, declared, latest_type))
        {
            return latest_type;
        }
    }
    let Some(fact) = snapshot.variable_fact_for_declaration(declaration_id) else {
        return TypeKind::Unknown;
    };
    if fact.initializer_kind.is_concrete_value() {
        fact.initializer_kind
    } else if let Some(range) = fact.initializer_range {
        let resolved = expression_usage_type(state, range, sources, depth.saturating_add(1));
        if resolved.is_concrete_value() {
            resolved
        } else if fact.declared_type.is_concrete_value() {
            fact.declared_type
        } else {
            TypeKind::Unknown
        }
    } else if fact.declared_type.is_concrete_value() {
        fact.declared_type
    } else {
        TypeKind::Unknown
    }
}

fn return_expression_type(
    state: &CheckState<'_>,
    declaration_index: u32,
    expr: &ReturnExprFact,
    sources: &[SymbolSource<'_>],
) -> TypeKind {
    match expr.kind {
        ReturnExprKind::Identifier => {
            identifier_expression_type(state, &expr.name, expr.expression_range.start, sources, 0)
        }
        ReturnExprKind::Call => {
            let usage = RelationshipUsage {
                name: expr.name.clone(),
                range: expr.expression_range,
                form: if expr.qualifier.is_empty() {
                    UsageForm::Call
                } else {
                    UsageForm::QualifiedCall
                },
                enclosing: Some(declaration_index),
                target: None,
                qualifier: expr.qualifier.clone(),
                evidence: RelationshipEvidence::Unresolved,
                argument_count: expr.argument_count,
                argument_literals: expr.argument_literals,
            };
            let resolved =
                resolve_call_usage(state.path, state.language, state.snapshot, &usage, sources);
            let ResolvedCallTarget::Symbol(symbol) = resolved else {
                return TypeKind::Unknown;
            };
            let Some(source) = sources.iter().find(|source| source.path == symbol.path) else {
                return TypeKind::Unknown;
            };
            source
                .snapshot
                .contract_for_declaration(symbol.declaration)
                .map_or(TypeKind::Unknown, |contract| contract.return_type)
        }
    }
}

pub(super) fn check_variable_rules(state: &mut CheckState<'_>, sources: &[SymbolSource<'_>]) {
    let language = state.language;
    let snapshot = state.snapshot;
    let uncertain = snapshot.coverage.truncated() || snapshot.coverage.parse_uncertain;
    let Some(semantics) = snapshot.semantics.as_ref() else {
        return;
    };
    for fact in &semantics.variables {
        if !fact.declared_type.is_concrete_value() {
            continue;
        }
        let actual = if fact.initializer_kind.is_concrete_value() {
            fact.initializer_kind
        } else if let Some(range) = fact.initializer_range {
            expression_usage_type(state, range, sources, 0)
        } else {
            continue;
        };
        if !actual.is_concrete_value() || types_compatible(language, fact.declared_type, actual) {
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
            fix: None,
            evidence: CheckEvidence::TypeFact,
            uncertain,
        });
    }
}

pub(super) fn check_flow_rules(state: &mut CheckState<'_>, sources: &[SymbolSource<'_>]) {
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
            fix: None,
            evidence: CheckEvidence::FlowFact,
            uncertain,
        });
    }
    for assignment in &semantics.assignments {
        let actual = if assignment.value_kind.is_concrete_value() {
            assignment.value_kind
        } else {
            expression_usage_type(state, assignment.value_range, sources, 0)
        };
        if !actual.is_concrete_value() {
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
            || types_compatible(language, variable.declared_type, actual)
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
            fix: None,
            evidence: CheckEvidence::AssignmentFact,
            uncertain,
        });
    }
}
