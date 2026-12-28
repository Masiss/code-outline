//! Typed-receiver member resolution: local/parameter type annotations and
//! constructor inference resolve member calls against same-file or imported
//! class/interface declarations, including conservative heritage lookup.

use crate::application::types::AppSymbolKind;
use crate::language::Language;

use super::super::types::{RelationshipEvidence, RelationshipSnapshot};
use super::export::{ExportLookup, find_exported_symbol};
use super::heritage::type_member_locations;
use super::{
    ResolvedCallTarget, SymbolSource, binding_named_in_scope, make_symbol, overloads_from_indices,
    resolved_sources,
};

fn resolve_locations<'a>(
    path: &str,
    language: Language,
    snapshot: &'a RelationshipSnapshot,
    mut locations: Vec<(String, usize)>,
    sources: &'a [SymbolSource<'a>],
) -> ResolvedCallTarget {
    match locations.len() {
        0 => ResolvedCallTarget::Unresolved,
        1 => {
            let (target_path, index) = locations.remove(0);
            let evidence = if target_path == path {
                RelationshipEvidence::QualifiedCandidate
            } else {
                RelationshipEvidence::ImportedCandidate
            };
            if target_path == path {
                make_symbol(
                    &SymbolSource {
                        path,
                        language,
                        snapshot,
                    },
                    index,
                    evidence,
                )
                .map_or(ResolvedCallTarget::Unresolved, ResolvedCallTarget::Symbol)
            } else {
                let Some(source) = sources.iter().find(|source| source.path == target_path) else {
                    return ResolvedCallTarget::Unresolved;
                };
                make_symbol(source, index, evidence)
                    .map_or(ResolvedCallTarget::Unresolved, ResolvedCallTarget::Symbol)
            }
        }
        _ => {
            let target_path = locations[0].0.clone();
            if locations.iter().any(|(path, _)| path != &target_path) {
                return ResolvedCallTarget::Ambiguous;
            }
            let indices: Vec<usize> = locations.iter().map(|(_, index)| *index).collect();
            let evidence = if target_path == path {
                RelationshipEvidence::QualifiedCandidate
            } else {
                RelationshipEvidence::ImportedCandidate
            };
            if target_path == path {
                overloads_from_indices(
                    &SymbolSource {
                        path,
                        language,
                        snapshot,
                    },
                    &indices,
                    evidence,
                )
                .unwrap_or(ResolvedCallTarget::Ambiguous)
            } else {
                let Some(source) = sources.iter().find(|source| source.path == target_path) else {
                    return ResolvedCallTarget::Unresolved;
                };
                overloads_from_indices(source, &indices, evidence)
                    .unwrap_or(ResolvedCallTarget::Ambiguous)
            }
        }
    }
}

pub(super) fn resolve_typed_receiver<'a>(
    path: &str,
    language: Language,
    snapshot: &'a RelationshipSnapshot,
    usage: &super::super::types::RelationshipUsage,
    sources: &'a [SymbolSource<'a>],
) -> ResolvedCallTarget {
    if usage.qualifier.len() != 1 {
        return ResolvedCallTarget::Unresolved;
    }
    let Some(qualifier) = usage.qualifier.first() else {
        return ResolvedCallTarget::Unresolved;
    };
    let type_name =
        if let Some(binding_index) = binding_named_in_scope(snapshot, qualifier, usage.range) {
            let Some(type_name) = snapshot.bindings[binding_index].type_name.as_deref() else {
                return ResolvedCallTarget::Unresolved;
            };
            type_name
        } else {
            let Some((declaration_index, declaration)) = snapshot
                .declarations
                .iter()
                .enumerate()
                .find(|(_, declaration)| {
                    declaration.name == *qualifier && declaration.kind == AppSymbolKind::Value
                })
            else {
                return ResolvedCallTarget::Unresolved;
            };
            let Some(type_name) = snapshot
                .declaration_type_name(u32::try_from(declaration_index).unwrap_or(u32::MAX))
            else {
                return ResolvedCallTarget::Unresolved;
            };
            let _ = declaration;
            type_name
        };
    let local = type_member_locations(
        path,
        language,
        snapshot,
        type_name,
        None,
        &usage.name,
        sources,
    );
    if !local.is_empty() {
        return resolve_locations(path, language, snapshot, local, sources);
    }
    let mut matches: Vec<(String, usize)> = Vec::new();
    if let Some(import) = snapshot.imports.iter().find(|import| {
        import.local_name.as_deref() == Some(type_name)
            || (import.local_name.is_none() && import.imported_name.as_deref() == Some(type_name))
    }) {
        let symbol_name = import.imported_name.as_deref().unwrap_or(type_name);
        for target in resolved_sources(path, language, &import.specifier, sources) {
            let mut visited = Vec::new();
            match find_exported_symbol(target, symbol_name, 6, &mut visited, sources) {
                ExportLookup::One(target_path, class_index) => {
                    let Some(source) = sources.iter().find(|source| source.path == target_path)
                    else {
                        continue;
                    };
                    let Some(class_declaration) = source.snapshot.declarations.get(class_index)
                    else {
                        continue;
                    };
                    if !matches!(
                        class_declaration.kind,
                        AppSymbolKind::Class | AppSymbolKind::Interface | AppSymbolKind::Enum
                    ) {
                        continue;
                    }
                    for location in type_member_locations(
                        &target_path,
                        source.language,
                        source.snapshot,
                        type_name,
                        Some(class_index),
                        &usage.name,
                        sources,
                    ) {
                        if !matches.contains(&location) {
                            matches.push(location);
                        }
                    }
                }
                ExportLookup::Many => return ResolvedCallTarget::Ambiguous,
                ExportLookup::None => {}
            }
        }
    }
    if matches.is_empty() {
        let base_type = super::base_type_name(type_name);
        let visible = super::heritage::visible_type_in_sources(path, language, base_type, sources)
            .or_else(|| {
                super::heritage::included_type_in_sources(
                    path, language, snapshot, base_type, sources,
                )
            });
        if let Some((target_path, class_index)) = visible {
            let Some(source) = sources.iter().find(|source| source.path == target_path) else {
                return ResolvedCallTarget::Unresolved;
            };
            for location in type_member_locations(
                &target_path,
                source.language,
                source.snapshot,
                base_type,
                Some(class_index),
                &usage.name,
                sources,
            ) {
                if !matches.contains(&location) {
                    matches.push(location);
                }
            }
        }
    }
    resolve_locations(path, language, snapshot, matches, sources)
}
