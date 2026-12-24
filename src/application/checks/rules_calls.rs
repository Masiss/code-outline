//! Call-target and callable-signature checks.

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
    for (index, usage) in snapshot.usages.iter().enumerate() {
        if !usage.form.is_call() {
            continue;
        }
        if usage.evidence == RelationshipEvidence::LocalBinding {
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
        let ResolvedCallTarget::Symbol(symbol) =
            resolve_call_target(path, language, snapshot, index, sources)
        else {
            continue;
        };
        if language == Language::Python
            && usage.form.is_qualified()
            && usage
                .qualifier
                .first()
                .is_some_and(|first| !matches!(first.as_str(), "self" | "cls"))
            && symbol.parent.is_some()
        {
            // Unbound `Class.method(self, ...)` may pass the receiver
            // explicitly; arity is not distinguishable lexically.
            continue;
        }
        let Some(signature) = symbol.signature else {
            continue;
        };
        if signature.accepts(args) {
            continue;
        }
        let target_uncertain = symbol.coverage_uncertain
            || sources
                .iter()
                .find(|source| source.path == symbol.path)
                .is_some_and(|source| {
                    target_uncertain(&CheckTarget {
                        path: source.path,
                        language: source.language,
                        snapshot: source.snapshot,
                    })
                });
        let uncertain = target_uncertain || snapshot.coverage.truncated();
        state.push(CheckFinding {
            kind: CheckKind::WrongArity,
            name: usage.name.clone(),
            range: usage.range,
            related_path: Some(symbol.path.clone()),
            related_range: Some(symbol.name_range),
            suggestion: Some(describe_arity(signature)),
            evidence: CheckEvidence::SignatureFact,
            uncertain,
        });
    }
}
