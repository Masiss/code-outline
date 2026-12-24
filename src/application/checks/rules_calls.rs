//! Call-target and callable-signature checks.

use std::collections::HashSet;

use crate::language::Language;

use super::helpers::target_uncertain;
use super::{CheckEvidence, CheckFinding, CheckKind, CheckState, CheckTarget};
use crate::application::relationship::{
    CallableSignature, RelationshipEvidence, ResolvedCallTarget, SymbolSource, resolve_call_target,
};

fn describe_arity(signature: CallableSignature) -> String {
    if signature.variadic || signature.max_args == u16::MAX {
        if signature.min_args == 0 {
            "any number of args".to_owned()
        } else {
            format!("at least {} args", signature.min_args)
        }
    } else if signature.min_args == signature.max_args {
        format!("{} args", signature.min_args)
    } else {
        format!("{}..{} args", signature.min_args, signature.max_args)
    }
}

pub(super) fn check_call_rules(
    state: &mut CheckState<'_>,
    sources: &[SymbolSource<'_>],
    resolved_by_import: &[Vec<&CheckTarget<'_>>],
) {
    let path = state.path;
    let language = state.language;
    let snapshot = state.snapshot;
    let mut local_interesting: HashSet<&str> = HashSet::new();
    for binding in &snapshot.bindings {
        if binding.callable.is_some() {
            local_interesting.insert(binding.name.as_str());
        }
    }
    if let Some(semantics) = snapshot.semantics.as_ref() {
        for fact in &semantics.variables {
            if fact.binding.is_some() && fact.declared_type.is_concrete_value() {
                local_interesting.insert(fact.name.as_str());
            }
        }
    }
    for (index, usage) in snapshot.usages.iter().enumerate() {
        if !usage.form.is_call() {
            continue;
        }
        if usage.evidence == RelationshipEvidence::LocalBinding
            && !usage.form.is_qualified()
            && !local_interesting.contains(usage.name.as_str())
        {
            continue;
        }
        if usage.evidence == RelationshipEvidence::ImportedCandidate {
            let empty_import =
                snapshot
                    .imports
                    .iter()
                    .zip(resolved_by_import)
                    .any(|(import, resolved)| {
                        resolved.is_empty()
                            && (import.local_name.as_deref() == Some(usage.name.as_str())
                                || usage.qualifier.first().is_some_and(|first| {
                                    import.local_name.as_deref() == Some(first.as_str())
                                }))
                    });
            if empty_import {
                continue;
            }
        }
        let Some(args) = usage.argument_count else {
            continue;
        };
        let resolved = resolve_call_target(path, language, snapshot, index, sources);
        let mut non_callable: Option<(String, String)> = None;
        let (target_signature, target_path, target_range, target_uncertain, contract_source) =
            match &resolved {
                ResolvedCallTarget::LocalBinding {
                    signature,
                    range,
                    binding,
                    ..
                } => {
                    if signature.is_none()
                        && let Some(fact) = snapshot.variable_fact_for_binding(*binding)
                        && fact.declared_type.is_concrete_value()
                    {
                        non_callable = Some((
                            fact.name.clone(),
                            super::rules_types::type_label(fact.declared_type).to_owned(),
                        ));
                    }
                    (
                        *signature,
                        None,
                        Some(*range),
                        snapshot.coverage.truncated(),
                        None,
                    )
                }
                ResolvedCallTarget::Symbol(symbol) => {
                    if language == Language::Python
                        && usage.form.is_qualified()
                        && usage.qualifier.first().is_some_and(|first| {
                            !matches!(first.as_str(), "self" | "cls")
                                && snapshot.declarations.iter().any(|declaration| {
                                    declaration.name == *first
                                        && matches!(
                                            declaration.kind,
                                            crate::application::types::AppSymbolKind::Class
                                                | crate::application::types::AppSymbolKind::Interface
                                        )
                                })
                        })
                        && symbol.parent.is_some()
                    {
                        // Unbound `Class.method(self, ...)` may pass the receiver
                        // explicitly; arity is not distinguishable lexically.
                        continue;
                    }
                    let source = sources.iter().find(|source| source.path == symbol.path);
                    if symbol.kind == crate::application::types::AppSymbolKind::Value
                        && let Some(fact) = source.and_then(|source| {
                            source
                                .snapshot
                                .variable_fact_for_declaration(symbol.declaration)
                        })
                        && fact.declared_type.is_concrete_value()
                    {
                        non_callable = Some((
                            fact.name.clone(),
                            super::rules_types::type_label(fact.declared_type).to_owned(),
                        ));
                    }
                    let uncertain = symbol.coverage_uncertain
                        || source.is_some_and(|source| {
                            target_uncertain(&CheckTarget {
                                path: source.path,
                                language: source.language,
                                snapshot: source.snapshot,
                            })
                        });
                    (
                        symbol.signature,
                        Some(symbol.path.clone()),
                        Some(symbol.name_range),
                        uncertain,
                        source,
                    )
                }
                ResolvedCallTarget::Ambiguous | ResolvedCallTarget::Unresolved => continue,
            };
        if let Some((name, type_label)) = non_callable {
            state.push(CheckFinding {
                kind: CheckKind::CallNonCallable,
                name: name.clone(),
                range: usage.range,
                related_path: target_path.clone(),
                related_range: target_range,
                suggestion: Some(format!("`{name}` is {type_label}, not callable")),
                evidence: CheckEvidence::TypeFact,
                uncertain: target_uncertain,
            });
            continue;
        }
        if let Some(symbol_path) = target_path.as_deref()
            && let Some(source) = contract_source
            && let Some(symbol) = match &resolved {
                ResolvedCallTarget::Symbol(symbol) => Some(symbol),
                _ => None,
            }
            && let Some(contract) = source.snapshot.contract_for_declaration(symbol.declaration)
        {
            for (arg_index, expected) in contract.parameter_types.iter().enumerate() {
                if arg_index >= usize::from(args) {
                    break;
                }
                let actual = usage.argument_literals.get(arg_index);
                if expected.is_concrete_value()
                    && actual.is_concrete_value()
                    && !super::rules_types::types_compatible(language, *expected, actual)
                {
                    state.push(CheckFinding {
                        kind: CheckKind::WrongArgumentType,
                        name: usage.name.clone(),
                        range: usage.range,
                        related_path: Some(symbol_path.to_owned()),
                        related_range: Some(symbol.name_range),
                        suggestion: Some(format!(
                            "argument {} expects {}",
                            arg_index + 1,
                            super::rules_types::type_label(*expected)
                        )),
                        evidence: CheckEvidence::TypeFact,
                        uncertain: target_uncertain,
                    });
                    break;
                }
            }
        }
        let Some(signature) = target_signature else {
            continue;
        };
        if signature.accepts(args) {
            continue;
        }
        let uncertain = target_uncertain || snapshot.coverage.truncated();
        state.push(CheckFinding {
            kind: CheckKind::WrongArity,
            name: usage.name.clone(),
            range: usage.range,
            related_path: target_path,
            related_range: target_range,
            suggestion: Some(describe_arity(signature)),
            evidence: CheckEvidence::SignatureFact,
            uncertain,
        });
    }
}
