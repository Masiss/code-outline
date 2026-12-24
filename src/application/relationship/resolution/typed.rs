//! Typed-receiver member resolution: local/parameter type annotations and
//! constructor inference resolve member calls against same-file or imported
//! class/interface declarations.

use crate::application::types::AppSymbolKind;
use crate::language::Language;

use super::super::types::{RelationshipEvidence, RelationshipSnapshot};
use super::export::{ExportLookup, find_exported_symbol};
use super::{
    Lookup, ResolvedCallTarget, SymbolSource, ancestor_indices, binding_named_in_scope,
    is_member_declaration, make_symbol, resolved_sources,
};

fn type_member_indices(
    snapshot: &RelationshipSnapshot,
    type_name: &str,
    class_index: Option<usize>,
    member_name: &str,
) -> Vec<usize> {
    let mut indices = Vec::new();
    for (index, declaration) in snapshot.declarations.iter().enumerate() {
        if declaration.name != member_name || !is_member_declaration(snapshot, index) {
            continue;
        }
        let ancestors = ancestor_indices(snapshot, index);
        let direct_parent_matches = declaration.parent.is_some_and(|parent| {
            snapshot
                .declarations
                .get(parent as usize)
                .is_some_and(|parent_decl| {
                    matches!(
                        parent_decl.kind,
                        AppSymbolKind::Class | AppSymbolKind::Interface | AppSymbolKind::Enum
                    ) && (class_index == Some(parent as usize) || parent_decl.name == type_name)
                })
        });
        let matches_class = direct_parent_matches
            || class_index.is_some_and(|target| ancestors.contains(&target))
            || ancestors.iter().any(|ancestor| {
                snapshot
                    .declarations
                    .get(*ancestor)
                    .is_some_and(|declaration| {
                        matches!(
                            declaration.kind,
                            AppSymbolKind::Class | AppSymbolKind::Interface | AppSymbolKind::Enum
                        ) && declaration.name == type_name
                    })
            });
        if matches_class {
            indices.push(index);
        }
    }
    indices
}

pub(super) fn resolve_typed_receiver(
    path: &str,
    language: Language,
    snapshot: &RelationshipSnapshot,
    usage: &super::super::types::RelationshipUsage,
    sources: &[SymbolSource<'_>],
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
    let local = type_member_indices(snapshot, type_name, None, &usage.name);
    match Lookup::from_indices(&local) {
        Lookup::One(index) => {
            return make_symbol(
                &SymbolSource {
                    path,
                    language,
                    snapshot,
                },
                index,
                RelationshipEvidence::QualifiedCandidate,
            )
            .map_or(ResolvedCallTarget::Unresolved, ResolvedCallTarget::Symbol);
        }
        Lookup::Many => return ResolvedCallTarget::Ambiguous,
        Lookup::None => {}
    }
    let Some(import) = snapshot.imports.iter().find(|import| {
        import.local_name.as_deref() == Some(type_name)
            || (import.local_name.is_none() && import.imported_name.as_deref() == Some(type_name))
    }) else {
        return ResolvedCallTarget::Unresolved;
    };
    let symbol_name = import.imported_name.as_deref().unwrap_or(type_name);
    let mut matches: Vec<(String, usize)> = Vec::new();
    for target in resolved_sources(path, language, &import.specifier, sources) {
        let mut visited = Vec::new();
        match find_exported_symbol(target, symbol_name, 6, &mut visited, sources) {
            ExportLookup::One(target_path, class_index) => {
                let Some(source) = sources.iter().find(|source| source.path == target_path) else {
                    continue;
                };
                let Some(class_declaration) = source.snapshot.declarations.get(class_index) else {
                    continue;
                };
                if !matches!(
                    class_declaration.kind,
                    AppSymbolKind::Class | AppSymbolKind::Interface | AppSymbolKind::Enum
                ) {
                    continue;
                }
                let indices =
                    type_member_indices(source.snapshot, type_name, Some(class_index), &usage.name);
                for index in indices {
                    if !matches.contains(&(target_path.clone(), index)) {
                        matches.push((target_path.clone(), index));
                    }
                }
            }
            ExportLookup::Many => return ResolvedCallTarget::Ambiguous,
            ExportLookup::None => {}
        }
    }
    match matches.len() {
        0 => ResolvedCallTarget::Unresolved,
        1 => {
            let (target_path, index) = matches.remove(0);
            let Some(source) = sources.iter().find(|source| source.path == target_path) else {
                return ResolvedCallTarget::Unresolved;
            };
            make_symbol(source, index, RelationshipEvidence::ImportedCandidate)
                .map_or(ResolvedCallTarget::Unresolved, ResolvedCallTarget::Symbol)
        }
        _ => ResolvedCallTarget::Ambiguous,
    }
}
