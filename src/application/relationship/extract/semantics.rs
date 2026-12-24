//! Sparse semantic side-table construction for full snapshots.

use crate::application::types::AppSymbolKind;
use crate::language::Language;

use super::super::lexical::callable_type_info;
use super::super::types::{
    AssignmentFact, CallableContract, DeclarationTypeFact, FunctionFlowFact, HeritageFact,
    RelationshipDeclaration, RelationshipSemantics, ReturnExprFact, ReturnFact, TypeKind,
    UnreachableFact, VariableFact,
};

pub(super) fn build_semantics(
    source: &str,
    language: Language,
    declarations: &[RelationshipDeclaration],
    returns: Vec<ReturnFact>,
    declaration_types: Vec<DeclarationTypeFact>,
    variables: Vec<VariableFact>,
    flow: Vec<FunctionFlowFact>,
    unreachable: Vec<UnreachableFact>,
    assignments: Vec<AssignmentFact>,
    return_expressions: Vec<ReturnExprFact>,
    heritage: Vec<HeritageFact>,
) -> Option<Box<RelationshipSemantics>> {
    let mut contracts = Vec::new();
    for (index, declaration) in declarations.iter().enumerate() {
        if declaration.kind != AppSymbolKind::Function {
            continue;
        }
        let info = callable_type_info(
            source,
            language,
            declaration.kind,
            declaration.name_range,
            declaration.signature_range,
            declaration.member,
        );
        let declaration_id = u32::try_from(index).unwrap_or(u32::MAX);
        let mut return_type = info.return_type;
        if return_type == TypeKind::Unknown {
            let mut inferred: Option<TypeKind> = None;
            let mut complete = true;
            let mut count = 0usize;
            for fact in returns
                .iter()
                .filter(|fact| fact.declaration == declaration_id)
            {
                count += 1;
                match fact.value {
                    crate::application::relationship::types::ReturnValue::Value(kind)
                        if kind.is_concrete_value() =>
                    {
                        if inferred.is_some_and(|existing| existing != kind) {
                            complete = false;
                        }
                        inferred = Some(kind);
                    }
                    _ => complete = false,
                }
            }
            if complete && count > 0 {
                return_type = inferred.unwrap_or(TypeKind::Unknown);
            }
        }
        if return_type != TypeKind::Unknown
            || info
                .parameter_types
                .iter()
                .any(|kind| *kind != TypeKind::Unknown)
        {
            let body = source.get(declaration.range.start as usize..declaration.range.end as usize);
            let has_body = match language {
                Language::Python => body.is_some_and(|text| {
                    let trimmed = text.trim_end();
                    !trimmed.ends_with("...")
                        && !trimmed
                            .lines()
                            .last()
                            .is_some_and(|line| line.trim() == "pass")
                }),
                _ => source
                    .get(declaration.signature_range.end as usize..declaration.range.end as usize)
                    .is_some_and(|text| text.contains('{')),
            };
            contracts.push(CallableContract {
                declaration: u32::try_from(index).unwrap_or(u32::MAX),
                return_type,
                parameter_types: info.parameter_types,
                has_body,
            });
        }
    }
    if contracts.is_empty()
        && returns.is_empty()
        && declaration_types.is_empty()
        && variables.is_empty()
        && flow.is_empty()
        && unreachable.is_empty()
        && assignments.is_empty()
        && return_expressions.is_empty()
        && heritage.is_empty()
    {
        None
    } else {
        Some(Box::new(RelationshipSemantics {
            contracts,
            returns,
            declaration_types,
            variables,
            flow,
            unreachable,
            assignments,
            return_expressions,
            heritage,
        }))
    }
}
