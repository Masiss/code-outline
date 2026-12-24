//! Bounded extraction finalization helpers.

use crate::application::relationship::types::{
    AssignmentFact, DeclarationTypeFact, FunctionFlowFact, HeritageFact, NullableAccessFact,
    RelationshipBinding, RelationshipEvidence, RelationshipExport, RelationshipImport,
    RelationshipLimits, RelationshipUsage, ReturnExprFact, ReturnFact, UnreachableFact,
    VariableFact,
};

use super::super::lexical::RawBinding;

pub(super) fn finalize_bindings(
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
            if raw.name.len() > limits.max_name_bytes {
                truncated = true;
                continue;
            }
            bindings.push(RelationshipBinding {
                name: raw.name,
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

pub(super) fn apply_binding_evidence(
    bindings: &[RelationshipBinding],
    usages: &mut [RelationshipUsage],
) {
    for usage in usages.iter_mut() {
        if usage.form.is_qualified()
            || matches!(
                usage.evidence,
                RelationshipEvidence::LocalBinding | RelationshipEvidence::ImportedCandidate
            )
        {
            continue;
        }
        if bindings.iter().any(|binding| {
            binding.name == usage.name
                && binding.range.start <= usage.range.start
                && binding.scope_range.start <= usage.range.start
                && binding.scope_range.end >= usage.range.end
        }) {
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
