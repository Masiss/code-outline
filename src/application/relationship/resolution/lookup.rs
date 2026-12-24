//! Usage/scope lookup and same-file/imported symbol resolution helpers.

use crate::application::types::AppSymbolKind;
use crate::language::Language;

use super::super::types::{
    BindingKind, CallableSignature, RelationshipEvidence, RelationshipImportKind,
    RelationshipSnapshot, RelationshipUsage,
};
use super::export::{ExportLookup, find_exported_symbol};
use super::typed::resolve_typed_receiver;
use super::{
    Lookup, ResolvedCallTarget, ResolvedSymbol, SymbolSource, ancestor_indices,
    binding_named_in_scope, declarations_named, is_member_declaration, make_symbol,
    overloads_from_indices, resolved_sources,
};
use crate::application::types::ByteRange;

pub(super) fn resolve_binding(
    snapshot: &RelationshipSnapshot,
    usage: &RelationshipUsage,
) -> Option<(
    u32,
    String,
    BindingKind,
    Option<CallableSignature>,
    ByteRange,
)> {
    if usage.form.is_qualified() {
        return None;
    }
    binding_named_in_scope(snapshot, &usage.name, usage.range).map(|index| {
        let binding = &snapshot.bindings[index];
        (
            u32::try_from(index).unwrap_or(u32::MAX),
            binding.name.clone(),
            binding.kind,
            binding.callable,
            binding.range,
        )
    })
}

pub(super) fn same_file_unqualified(
    snapshot: &RelationshipSnapshot,
    language: Language,
    usage: &RelationshipUsage,
) -> Lookup {
    let mut indices = declarations_named(snapshot, &usage.name);
    let allows_unqualified_method =
        matches!(language, Language::Java | Language::CSharp | Language::Cpp);
    let mut filtered_member = false;
    if !allows_unqualified_method {
        indices.retain(|index| {
            let member = is_member_declaration(snapshot, *index);
            if member {
                filtered_member = true;
            }
            !member
        });
        if filtered_member && indices.len() == 1 {
            // The call may have been a receiver expression whose qualifier was
            // lost (for example `(expr).method()`); do not retarget it to an
            // unrelated free function with the same name.
            return Lookup::Many;
        }
    }
    if indices.len() > 1 && usage.form.is_call() {
        let callable: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|index| {
                matches!(
                    snapshot.declarations[*index].kind,
                    AppSymbolKind::Function | AppSymbolKind::Class
                )
            })
            .collect();
        if !callable.is_empty() {
            indices = callable;
        }
    }
    Lookup::from_indices(&indices)
}

fn same_file_qualified(snapshot: &RelationshipSnapshot, usage: &RelationshipUsage) -> Lookup {
    let Some(qualifier) = usage.qualifier.last() else {
        return Lookup::None;
    };
    let mut indices = Vec::new();
    if matches!(qualifier.as_str(), "self" | "this" | "Self") {
        let Some(enclosing) = usage.enclosing.map(|index| index as usize) else {
            return Lookup::None;
        };
        let ancestors = ancestor_indices(snapshot, enclosing);
        let class_index = std::iter::once(enclosing).chain(ancestors).find(|index| {
            snapshot
                .declarations
                .get(*index)
                .is_some_and(|declaration| {
                    matches!(
                        declaration.kind,
                        AppSymbolKind::Class | AppSymbolKind::Interface | AppSymbolKind::Enum
                    )
                })
        });
        let Some(class_index) = class_index else {
            return Lookup::None;
        };
        for (index, declaration) in snapshot.declarations.iter().enumerate() {
            if declaration.name == usage.name && declaration.parent == Some(class_index as u32) {
                indices.push(index);
            }
        }
    } else {
        for (index, declaration) in snapshot.declarations.iter().enumerate() {
            if declaration.name != usage.name {
                continue;
            }
            let ancestors = ancestor_indices(snapshot, index);
            if ancestors.iter().any(|ancestor| {
                snapshot
                    .declarations
                    .get(*ancestor)
                    .is_some_and(|parent| parent.name == *qualifier)
            }) {
                indices.push(index);
            }
        }
    }
    Lookup::from_indices(&indices)
}

fn same_file_qualified_member(
    snapshot: &RelationshipSnapshot,
    usage: &RelationshipUsage,
    index: usize,
) -> bool {
    let Some(qualifier) = usage.qualifier.last() else {
        return false;
    };
    if matches!(qualifier.as_str(), "self" | "this" | "Self") {
        return usage
            .enclosing
            .and_then(|enclosing| {
                ancestor_indices(snapshot, enclosing as usize)
                    .into_iter()
                    .chain(std::iter::once(enclosing as usize))
                    .find(|candidate| {
                        snapshot
                            .declarations
                            .get(*candidate)
                            .is_some_and(|declaration| {
                                matches!(
                                    declaration.kind,
                                    AppSymbolKind::Class
                                        | AppSymbolKind::Interface
                                        | AppSymbolKind::Enum
                                )
                            })
                    })
            })
            .is_some_and(|class_index| {
                snapshot.declarations[index].parent == Some(class_index as u32)
            });
    }
    ancestor_indices(snapshot, index).iter().any(|ancestor| {
        snapshot
            .declarations
            .get(*ancestor)
            .is_some_and(|parent| parent.name == *qualifier)
    })
}

pub(super) fn resolve_import_symbol(
    path: &str,
    language: Language,
    snapshot: &RelationshipSnapshot,
    usage: &RelationshipUsage,
    sources: &[SymbolSource<'_>],
) -> ResolvedCallTarget {
    let import = snapshot.imports.iter().find(|import| {
        import.local_name.as_deref() == Some(usage.name.as_str())
            || (import.local_name.is_none()
                && import.imported_name.as_deref() == Some(usage.name.as_str()))
    });
    let Some(import) = import else {
        return ResolvedCallTarget::Unresolved;
    };
    let symbol_name = import
        .imported_name
        .as_deref()
        .unwrap_or(usage.name.as_str());
    let mut found: Vec<ResolvedSymbol> = Vec::new();
    for target in resolved_sources(path, language, &import.specifier, sources) {
        let mut visited = Vec::new();
        match find_exported_symbol(target, symbol_name, 6, &mut visited, sources) {
            ExportLookup::One(path, index) => {
                if let Some(source) = sources.iter().find(|source| source.path == path)
                    && let Some(symbol) =
                        make_symbol(source, index, RelationshipEvidence::ImportedCandidate)
                {
                    found.push(symbol);
                }
            }
            ExportLookup::Many => return ResolvedCallTarget::Ambiguous,
            ExportLookup::None => {}
        }
    }
    found.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then_with(|| left.declaration.cmp(&right.declaration))
    });
    found.dedup_by(|left, right| left.path == right.path && left.declaration == right.declaration);
    match found.len() {
        0 => ResolvedCallTarget::Unresolved,
        1 => ResolvedCallTarget::Symbol(found.remove(0)),
        _ => ResolvedCallTarget::Ambiguous,
    }
}

pub(super) fn resolve_qualified_symbol(
    path: &str,
    language: Language,
    snapshot: &RelationshipSnapshot,
    usage: &RelationshipUsage,
    sources: &[SymbolSource<'_>],
) -> ResolvedCallTarget {
    let Some(first) = usage.qualifier.first() else {
        return ResolvedCallTarget::Unresolved;
    };
    if let Some(import) = snapshot.imports.iter().find(|import| {
        import.local_name.as_deref() == Some(first.as_str())
            && matches!(
                import.kind,
                RelationshipImportKind::Namespace
                    | RelationshipImportKind::WholeModule
                    | RelationshipImportKind::Named
            )
    }) {
        let mut found = Vec::new();
        for target in resolved_sources(path, language, &import.specifier, sources) {
            let mut visited = Vec::new();
            match find_exported_symbol(target, &usage.name, 6, &mut visited, sources) {
                ExportLookup::One(path, index) => {
                    if let Some(source) = sources.iter().find(|source| source.path == path)
                        && let Some(symbol) =
                            make_symbol(source, index, RelationshipEvidence::ImportedCandidate)
                    {
                        found.push(symbol);
                    }
                }
                ExportLookup::Many => return ResolvedCallTarget::Ambiguous,
                ExportLookup::None => {}
            }
        }
        if found.len() == 1 {
            return ResolvedCallTarget::Symbol(found.remove(0));
        }
        if found.len() > 1 {
            return ResolvedCallTarget::Ambiguous;
        }
    }
    match resolve_typed_receiver(path, language, snapshot, usage, sources) {
        ResolvedCallTarget::Unresolved => {}
        resolved => return resolved,
    }
    match same_file_qualified(snapshot, usage) {
        Lookup::One(index) => make_symbol(
            &SymbolSource {
                path,
                language,
                snapshot,
            },
            index,
            RelationshipEvidence::QualifiedCandidate,
        )
        .map_or(ResolvedCallTarget::Unresolved, ResolvedCallTarget::Symbol),
        Lookup::Many => overloads_from_indices(
            &SymbolSource {
                path,
                language,
                snapshot,
            },
            &declarations_named(snapshot, &usage.name)
                .into_iter()
                .filter(|index| {
                    snapshot.declarations[*index].kind == AppSymbolKind::Function
                        && same_file_qualified_member(snapshot, usage, *index)
                })
                .collect::<Vec<_>>(),
            RelationshipEvidence::QualifiedCandidate,
        )
        .unwrap_or(ResolvedCallTarget::Ambiguous),
        Lookup::None => ResolvedCallTarget::Unresolved,
    }
}
