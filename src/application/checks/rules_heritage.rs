//! Conservative interface implementation and override compatibility checks
//! from explicit heritage names across bounded sources.

use std::collections::{BTreeMap, BTreeSet};

use crate::application::relationship::{
    CallableSignature, RelationshipSnapshot, SymbolSource, TypeKind, resolve_heritage_type,
};
use crate::application::types::{AppSymbolKind, ByteRange};
use crate::language::Language;

use super::{CheckEvidence, CheckFinding, CheckKind, CheckState};

#[derive(Clone)]
struct MemberInfo {
    name: String,
    path: String,
    name_range: ByteRange,
    signature: Option<CallableSignature>,
    parameter_types: Vec<TypeKind>,
    return_type: TypeKind,
    has_body: bool,
}

fn direct_members(
    snapshot: &RelationshipSnapshot,
    class_index: usize,
    path: &str,
) -> Vec<MemberInfo> {
    let mut members = Vec::new();
    for (index, declaration) in snapshot.declarations.iter().enumerate() {
        if declaration.kind != AppSymbolKind::Function {
            continue;
        }
        let nearest_type =
            crate::application::relationship::ancestor_indices_public(snapshot, index)
                .into_iter()
                .find(|ancestor| {
                    snapshot
                        .declarations
                        .get(*ancestor)
                        .is_some_and(|candidate| {
                            matches!(
                                candidate.kind,
                                AppSymbolKind::Class
                                    | AppSymbolKind::Interface
                                    | AppSymbolKind::Enum
                            )
                        })
                });
        if nearest_type != Some(class_index) && declaration.parent != Some(class_index as u32) {
            continue;
        }
        let contract = snapshot.contract_for_declaration(u32::try_from(index).unwrap_or(u32::MAX));
        members.push(MemberInfo {
            name: declaration.name.clone(),
            path: path.to_owned(),
            name_range: declaration.name_range,
            signature: declaration.signature,
            parameter_types: contract
                .map(|contract| contract.parameter_types.clone())
                .unwrap_or_default(),
            return_type: contract.map_or(TypeKind::Unknown, |contract| contract.return_type),
            has_body: contract.is_some_and(|contract| contract.has_body),
        });
    }
    members
}

fn source_for<'a>(
    path: &'a str,
    language: Language,
    snapshot: &'a RelationshipSnapshot,
    sources: &'a [SymbolSource<'a>],
) -> Option<(&'a str, Language, &'a RelationshipSnapshot)> {
    if let Some(source) = sources.iter().find(|source| source.path == path) {
        return Some((source.path, source.language, source.snapshot));
    }
    Some((path, language, snapshot))
}

#[allow(clippy::too_many_arguments)]
fn collect_members<'a>(
    path: &str,
    language: Language,
    snapshot: &'a RelationshipSnapshot,
    class_index: usize,
    sources: &'a [SymbolSource<'a>],
    visited: &mut Vec<(String, usize)>,
    out: &mut Vec<MemberInfo>,
    class_only: bool,
) {
    let key = (path.to_owned(), class_index);
    if visited.contains(&key) {
        return;
    }
    visited.push(key);
    out.extend(direct_members(snapshot, class_index, path));
    let Some(semantics) = snapshot.semantics.as_ref() else {
        return;
    };
    let bases: Vec<String> = semantics
        .heritage
        .iter()
        .filter(|fact| fact.declaration == u32::try_from(class_index).unwrap_or(u32::MAX))
        .map(|fact| fact.name.clone())
        .collect();
    for base_name in bases {
        let Some((base_path, base_index)) =
            resolve_heritage_type(path, language, snapshot, &base_name, sources)
        else {
            continue;
        };
        let Some((resolved_path, base_language, base_snapshot)) =
            source_for(&base_path, language, snapshot, sources)
        else {
            continue;
        };
        if class_only
            && base_snapshot
                .declarations
                .get(base_index)
                .is_some_and(|declaration| declaration.kind != AppSymbolKind::Class)
        {
            continue;
        }
        collect_members(
            resolved_path,
            base_language,
            base_snapshot,
            base_index,
            sources,
            visited,
            out,
            class_only,
        );
    }
}

fn declaration_kind<'a>(
    target_path: &str,
    target_index: usize,
    snapshot: &'a RelationshipSnapshot,
    sources: &'a [SymbolSource<'a>],
) -> Option<(String, Language, &'a RelationshipSnapshot, AppSymbolKind)> {
    if let Some(source) = sources.iter().find(|source| source.path == target_path) {
        return source
            .snapshot
            .declarations
            .get(target_index)
            .map(|declaration| {
                (
                    source.path.to_owned(),
                    source.language,
                    source.snapshot,
                    declaration.kind,
                )
            });
    }
    snapshot.declarations.get(target_index).map(|declaration| {
        (
            target_path.to_owned(),
            Language::TypeScript,
            snapshot,
            declaration.kind,
        )
    })
}

fn signature_accepts_superset(base: CallableSignature, sub: CallableSignature) -> bool {
    if sub.variadic {
        return sub.min_args <= base.min_args;
    }
    if base.variadic || base.max_args == u16::MAX {
        return sub.variadic && sub.min_args <= base.min_args;
    }
    sub.min_args <= base.min_args && sub.max_args >= base.max_args
}

fn override_compatible(language: Language, base: &MemberInfo, sub: &MemberInfo) -> bool {
    if let (Some(base_signature), Some(sub_signature)) = (base.signature, sub.signature)
        && !signature_accepts_superset(base_signature, sub_signature)
    {
        return false;
    }
    for (index, base_type) in base.parameter_types.iter().enumerate() {
        let Some(sub_type) = sub.parameter_types.get(index) else {
            break;
        };
        if base_type.is_concrete_value()
            && sub_type.is_concrete_value()
            && !super::rules_types::types_compatible(language, *base_type, *sub_type)
        {
            return false;
        }
    }
    if base.return_type != TypeKind::Unknown && sub.return_type != TypeKind::Unknown {
        if base.return_type == TypeKind::Void && sub.return_type != TypeKind::Void {
            return false;
        }
        if base.return_type != TypeKind::Void && sub.return_type == TypeKind::Void {
            return false;
        }
        if base.return_type.is_concrete_value()
            && sub.return_type.is_concrete_value()
            && !super::rules_types::types_compatible(language, base.return_type, sub.return_type)
        {
            return false;
        }
    }
    true
}

pub(super) fn check_heritage_rules(state: &mut CheckState<'_>, sources: &[SymbolSource<'_>]) {
    let language = state.language;
    if !matches!(
        language,
        Language::Java
            | Language::CSharp
            | Language::TypeScript
            | Language::Vue
            | Language::Svelte
            | Language::Cpp
    ) {
        return;
    }
    let path = state.path;
    let snapshot = state.snapshot;
    let uncertain = snapshot.coverage.truncated() || snapshot.coverage.parse_uncertain;
    let Some(semantics) = snapshot.semantics.as_ref() else {
        return;
    };
    let heritage = &semantics.heritage;
    let mut processed_interface = BTreeSet::new();
    let mut processed_override = BTreeSet::new();
    for (class_index, class_declaration) in snapshot.declarations.iter().enumerate() {
        if class_declaration.kind != AppSymbolKind::Class {
            continue;
        }
        let class_id = u32::try_from(class_index).unwrap_or(u32::MAX);
        let bases: Vec<String> = heritage
            .iter()
            .filter(|fact| fact.declaration == class_id)
            .map(|fact| fact.name.clone())
            .collect();
        if bases.is_empty() {
            continue;
        }
        let mut visited = Vec::new();
        let mut class_members = Vec::new();
        collect_members(
            path,
            language,
            snapshot,
            class_index,
            sources,
            &mut visited,
            &mut class_members,
            true,
        );
        let class_names: BTreeSet<&str> = class_members
            .iter()
            .map(|member| member.name.as_str())
            .collect();
        for base_name in &bases {
            let Some((target_path, target_index)) =
                resolve_heritage_type(path, language, snapshot, base_name, sources)
            else {
                continue;
            };
            let Some((resolved_path, target_language, target_snapshot, kind)) =
                declaration_kind(&target_path, target_index, snapshot, sources)
            else {
                continue;
            };
            let target_uncertain =
                target_snapshot.coverage.truncated() || target_snapshot.coverage.parse_uncertain;
            if kind == AppSymbolKind::Interface {
                if !processed_interface.insert((target_path.clone(), target_index)) {
                    continue;
                }
                let mut base_visited = Vec::new();
                let mut required = Vec::new();
                collect_members(
                    &resolved_path,
                    target_language,
                    target_snapshot,
                    target_index,
                    sources,
                    &mut base_visited,
                    &mut required,
                    false,
                );
                let mut seen = BTreeSet::new();
                for member in required {
                    if member.has_body || !seen.insert(member.name.clone()) {
                        continue;
                    }
                    if !class_names.contains(member.name.as_str()) {
                        state.push(CheckFinding {
                            kind: CheckKind::MissingInterfaceMember,
                            name: member.name.clone(),
                            range: class_declaration.name_range,
                            related_path: Some(member.path.clone()),
                            related_range: Some(member.name_range),
                            suggestion: Some(format!("implement {}", member.name)),
                            fix: None,
                            evidence: CheckEvidence::HeritageFact,
                            uncertain: uncertain || target_uncertain,
                        });
                    }
                }
            } else if kind == AppSymbolKind::Class {
                let direct = direct_members(snapshot, class_index, path);
                let mut base_members = Vec::new();
                let mut base_visited = Vec::new();
                collect_members(
                    &resolved_path,
                    target_language,
                    target_snapshot,
                    target_index,
                    sources,
                    &mut base_visited,
                    &mut base_members,
                    true,
                );
                let mut base_by_name: BTreeMap<&str, Vec<&MemberInfo>> = BTreeMap::new();
                for member in &base_members {
                    base_by_name
                        .entry(member.name.as_str())
                        .or_default()
                        .push(member);
                }
                for sub in &direct {
                    if sub.name == class_declaration.name {
                        continue;
                    }
                    let Some(base_candidates) = base_by_name.get(sub.name.as_str()) else {
                        continue;
                    };
                    if base_candidates
                        .iter()
                        .any(|base| override_compatible(target_language, base, sub))
                    {
                        continue;
                    }
                    let key = (sub.name.clone(), sub.name_range.start);
                    if !processed_override.insert(key) {
                        continue;
                    }
                    let base = base_candidates[0];
                    state.push(CheckFinding {
                        kind: CheckKind::IncompatibleOverride,
                        name: sub.name.clone(),
                        range: sub.name_range,
                        related_path: Some(base.path.clone()),
                        related_range: Some(base.name_range),
                        suggestion: Some(format!("match base signature of {}", base.name)),
                        fix: None,
                        evidence: CheckEvidence::HeritageFact,
                        uncertain: uncertain || target_uncertain,
                    });
                }
            }
        }
    }
}
