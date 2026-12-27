//! Bounded extraction finalization helpers.

use crate::application::relationship::types::{
    AssignmentFact, DeclarationTypeFact, FunctionFlowFact, HeritageFact, NullableAccessFact,
    RelationshipBinding, RelationshipEvidence, RelationshipExport, RelationshipImport,
    RelationshipLimits, RelationshipUsage, ReturnExprFact, ReturnFact, UnreachableFact,
    VariableFact,
};

use std::collections::HashMap;

use super::super::lexical::RawBinding;

pub(super) fn finalize_bindings(
    source: &str,
    raw_bindings: Vec<RawBinding>,
    mut truncated: bool,
    remote_only: bool,
    names_only: bool,
    limits: RelationshipLimits,
) -> (Vec<RelationshipBinding>, bool) {
    let mut bindings = Vec::new();
    if remote_only || names_only {
        truncated = false;
    } else {
        for raw in raw_bindings {
            if bindings.len() >= limits.max_bindings_per_file {
                truncated = true;
                break;
            }
            let Some(name) = source.get(raw.range.start as usize..raw.range.end as usize) else {
                truncated = true;
                continue;
            };
            if name.len() > limits.max_name_bytes {
                truncated = true;
                continue;
            }
            bindings.push(RelationshipBinding {
                name: name.to_owned(),
                kind: raw.kind,
                range: raw.range,
                scope_range: raw.scope_range,
                type_name: raw.type_name,
                callable: raw.callable,
            });
        }
    }
    (bindings, truncated)
}

/// Index bindings by name with prefix-maximum scope end. The original
/// predicate requires binding.range.start <= usage.start, scope_range.start <=
/// usage.start and scope_range.end >= usage.end; both start constraints collapse
/// to max(start) <= usage.start, and the prefix maximum of scope ends answers
/// the containment query in O(log n) per usage instead of scanning every
/// binding.
pub(super) fn binding_scope_index<'a>(
    source: &'a str,
    bindings: &[RelationshipBinding],
) -> HashMap<&'a str, Vec<(u32, u32)>> {
    let mut by_name: HashMap<&'a str, Vec<(u32, u32)>> = HashMap::new();
    for binding in bindings {
        let Some(name) = source.get(binding.range.start as usize..binding.range.end as usize)
        else {
            continue;
        };
        let start = binding.range.start.max(binding.scope_range.start);
        by_name
            .entry(name)
            .or_default()
            .push((start, binding.scope_range.end));
    }
    for entries in by_name.values_mut() {
        entries.sort_unstable_by_key(|entry| entry.0);
        let mut max_end = 0u32;
        for entry in entries.iter_mut() {
            max_end = max_end.max(entry.1);
            entry.1 = max_end;
        }
    }
    by_name
}

pub(super) fn binding_scope_contains(entries: &[(u32, u32)], start: u32, end: u32) -> bool {
    let count = entries.partition_point(|entry| entry.0 <= start);
    count > 0 && entries[count - 1].1 >= end
}

pub(super) fn apply_binding_evidence(
    source: &str,
    bindings: &[RelationshipBinding],
    usages: &mut [RelationshipUsage],
) {
    let by_name = binding_scope_index(source, bindings);
    for usage in usages.iter_mut() {
        if usage.form.is_qualified()
            || matches!(
                usage.evidence,
                RelationshipEvidence::LocalBinding | RelationshipEvidence::ImportedCandidate
            )
        {
            continue;
        }
        let Some(entries) = by_name.get(usage.name.as_str()) else {
            continue;
        };
        if binding_scope_contains(entries, usage.range.start, usage.range.end) {
            usage.evidence = RelationshipEvidence::LocalBinding;
            usage.target = None;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn clear_name_only(
    imports: &mut Vec<RelationshipImport>,
    exports: &mut Vec<RelationshipExport>,
    bindings: &mut Vec<RelationshipBinding>,
    bindings_truncated: &mut bool,
    returns: &mut Vec<ReturnFact>,
    return_expressions: &mut Vec<ReturnExprFact>,
    declaration_types: &mut Vec<DeclarationTypeFact>,
    variables: &mut Vec<VariableFact>,
    flow: &mut Vec<FunctionFlowFact>,
    unreachable: &mut Vec<UnreachableFact>,
    assignments: &mut Vec<AssignmentFact>,
    heritage: &mut Vec<HeritageFact>,
    nullable_accesses: &mut Vec<NullableAccessFact>,
) {
    imports.clear();
    exports.clear();
    bindings.clear();
    *bindings_truncated = false;
    returns.clear();
    return_expressions.clear();
    declaration_types.clear();
    variables.clear();
    flow.clear();
    unreachable.clear();
    assignments.clear();
    heritage.clear();
    nullable_accesses.clear();
}
