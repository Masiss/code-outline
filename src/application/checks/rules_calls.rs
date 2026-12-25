//! Call-target and callable-signature checks.

use std::collections::HashSet;

use crate::language::Language;

use super::helpers::target_uncertain;
use super::{CheckEvidence, CheckFinding, CheckKind, CheckState, CheckTarget};
use crate::application::relationship::{
    CallableSignature, RelationshipEvidence, ResolvedCallTarget, ResolvedSymbol, SymbolSource,
    ancestor_indices_public, resolve_call_target, resolve_heritage_type,
    type_member_locations_public,
};
use crate::application::types::AppSymbolKind;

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
        if index & 255 == 0 && state.cancelled() {
            return;
        }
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
        if let ResolvedCallTarget::Overloads(symbols) = &resolved {
            check_overload_set(state, usage, args, symbols, sources, language);
            continue;
        }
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
                ResolvedCallTarget::Unresolved => {
                    check_missing_self_member(state, usage, sources, language, path, snapshot);
                    continue;
                }
                ResolvedCallTarget::Overloads(_) | ResolvedCallTarget::Ambiguous => continue,
            };
        if let Some((name, type_label)) = non_callable {
            state.push(CheckFinding {
                kind: CheckKind::CallNonCallable,
                name: name.clone(),
                range: usage.range,
                related_path: target_path.clone(),
                related_range: target_range,
                suggestion: Some(format!("`{name}` is {type_label}, not callable")),
                fix: None,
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
                        fix: None,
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
            fix: None,
            evidence: CheckEvidence::SignatureFact,
            uncertain,
        });
    }
}

fn check_overload_set(
    state: &mut CheckState<'_>,
    usage: &crate::application::relationship::RelationshipUsage,
    args: u16,
    symbols: &[ResolvedSymbol],
    sources: &[SymbolSource<'_>],
    language: Language,
) {
    if symbols.is_empty() {
        return;
    }
    let mut any_unknown = false;
    let mut arity_match: Option<(
        &ResolvedSymbol,
        usize,
        crate::application::relationship::TypeKind,
        crate::application::relationship::TypeKind,
    )> = None;
    let mut first_symbol = &symbols[0];
    let mut first_signature = None;
    let mut uncertain = false;
    for symbol in symbols {
        let source = sources.iter().find(|source| source.path == symbol.path);
        let contract =
            source.and_then(|source| source.snapshot.contract_for_declaration(symbol.declaration));
        let signature = symbol.signature;
        let target_uncertain = symbol.coverage_uncertain
            || source.is_some_and(|source| {
                target_uncertain(&CheckTarget {
                    path: source.path,
                    language: source.language,
                    snapshot: source.snapshot,
                })
            });
        uncertain |= target_uncertain;
        if signature.is_none() && contract.is_none() {
            any_unknown = true;
            continue;
        }
        if signature.is_some_and(|signature| !signature.accepts(args)) {
            continue;
        }
        if first_signature.is_none() {
            first_signature = signature;
            first_symbol = symbol;
        }
        let mut mismatch = None;
        if let Some(contract) = contract {
            for (arg_index, expected) in contract.parameter_types.iter().enumerate() {
                if arg_index >= usize::from(args) {
                    break;
                }
                let actual = usage.argument_literals.get(arg_index);
                if expected.is_concrete_value()
                    && actual.is_concrete_value()
                    && !super::rules_types::types_compatible(language, *expected, actual)
                {
                    mismatch = Some((arg_index, *expected, actual));
                    break;
                }
            }
        }
        if let Some((arg_index, expected, actual)) = mismatch {
            if arity_match.is_none() {
                arity_match = Some((symbol, arg_index, expected, actual));
            }
            continue;
        }
        return;
    }
    if any_unknown {
        return;
    }
    let target_uncertain = uncertain;
    if let Some((symbol, arg_index, expected, _actual)) = arity_match {
        state.push(CheckFinding {
            kind: CheckKind::WrongArgumentType,
            name: usage.name.clone(),
            range: usage.range,
            related_path: Some(symbol.path.clone()),
            related_range: Some(symbol.name_range),
            suggestion: Some(format!(
                "argument {} expects {}",
                arg_index + 1,
                super::rules_types::type_label(expected)
            )),
            fix: None,
            evidence: CheckEvidence::TypeFact,
            uncertain: target_uncertain,
        });
        return;
    }
    let suggestion = first_signature
        .map(describe_arity)
        .unwrap_or_else(|| "match an overload signature".to_owned());
    state.push(CheckFinding {
        kind: CheckKind::WrongArity,
        name: usage.name.clone(),
        range: usage.range,
        related_path: Some(first_symbol.path.clone()),
        related_range: Some(first_symbol.name_range),
        suggestion: Some(suggestion),
        fix: None,
        evidence: CheckEvidence::SignatureFact,
        uncertain: target_uncertain,
    });
}

fn check_missing_self_member(
    state: &mut CheckState<'_>,
    usage: &crate::application::relationship::RelationshipUsage,
    sources: &[SymbolSource<'_>],
    language: Language,
    path: &str,
    snapshot: &crate::application::relationship::RelationshipSnapshot,
) {
    if !matches!(
        language,
        Language::Java | Language::CSharp | Language::TypeScript | Language::Vue | Language::Svelte
    ) || !usage.form.is_qualified()
    {
        return;
    }
    let Some(qualifier) = usage.qualifier.last() else {
        return;
    };
    if !matches!(qualifier.as_str(), "this" | "self") {
        return;
    }
    if usage.name.starts_with("__")
        || matches!(
            usage.name.as_str(),
            "toString"
                | "valueOf"
                | "hasOwnProperty"
                | "isPrototypeOf"
                | "propertyIsEnumerable"
                | "toLocaleString"
                | "constructor"
                | "equals"
                | "hashCode"
                | "getClass"
                | "clone"
                | "finalize"
                | "notify"
                | "notifyAll"
                | "wait"
                | "ToString"
                | "Equals"
                | "GetHashCode"
                | "GetType"
                | "MemberwiseClone"
                | "ReferenceEquals"
                | "Finalize"
        )
    {
        return;
    }
    let Some(enclosing) = usage.enclosing.map(|index| index as usize) else {
        return;
    };
    let class_index = std::iter::once(enclosing)
        .chain(ancestor_indices_public(snapshot, enclosing))
        .find(|index| {
            snapshot
                .declarations
                .get(*index)
                .is_some_and(|declaration| declaration.kind == AppSymbolKind::Class)
        });
    let Some(class_index) = class_index else {
        return;
    };
    let class_declaration = &snapshot.declarations[class_index];
    // Unresolved base types could provide the member; stay conservative.
    if let Some(semantics) = snapshot.semantics.as_ref() {
        for base in semantics
            .heritage
            .iter()
            .filter(|fact| fact.declaration == u32::try_from(class_index).unwrap_or(u32::MAX))
        {
            if resolve_heritage_type(path, language, snapshot, &base.name, sources).is_none() {
                return;
            }
        }
    }
    if !type_member_locations_public(
        path,
        language,
        snapshot,
        &class_declaration.name,
        Some(class_index),
        &usage.name,
        sources,
    )
    .is_empty()
    {
        return;
    }
    let uncertain = snapshot.coverage.truncated() || snapshot.coverage.parse_uncertain;
    state.push(CheckFinding {
        kind: CheckKind::MissingMember,
        name: usage.name.clone(),
        range: usage.range,
        related_path: None,
        related_range: Some(class_declaration.name_range),
        suggestion: Some(format!(
            "declare member {} on {}",
            usage.name, class_declaration.name
        )),
        fix: None,
        evidence: CheckEvidence::HeritageFact,
        uncertain,
    });
}
