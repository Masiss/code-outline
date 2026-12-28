//! Conservative class/interface heritage member lookup across bounded sources.

use crate::application::types::AppSymbolKind;
use crate::language::Language;

use super::super::resolve::import_resolves_to;
use super::super::types::{RelationshipImportKind, RelationshipSnapshot};
use super::export::{ExportLookup, find_exported_symbol};
use super::{SymbolSource, ancestor_indices, is_member_declaration, resolved_sources};

fn is_type_declaration(snapshot: &RelationshipSnapshot, index: usize) -> bool {
    snapshot.declarations.get(index).is_some_and(|declaration| {
        matches!(
            declaration.kind,
            AppSymbolKind::Class | AppSymbolKind::Interface | AppSymbolKind::Enum
        )
    })
}

fn has_members(snapshot: &RelationshipSnapshot, class_index: usize) -> bool {
    snapshot.declarations.iter().enumerate().any(|(index, _)| {
        is_member_declaration(snapshot, index)
            && ancestor_indices(snapshot, index)
                .into_iter()
                .find(|ancestor| is_type_declaration(snapshot, *ancestor))
                == Some(class_index)
    })
}

fn find_local_type(snapshot: &RelationshipSnapshot, name: &str) -> Option<usize> {
    let candidates: Vec<usize> = snapshot
        .declarations
        .iter()
        .enumerate()
        .filter(|(index, declaration)| {
            declaration.name == name && is_type_declaration(snapshot, *index)
        })
        .map(|(index, _)| index)
        .collect();
    match candidates.as_slice() {
        [] => None,
        [one] => Some(*one),
        _ => {
            let with_members: Vec<usize> = candidates
                .iter()
                .copied()
                .filter(|index| has_members(snapshot, *index))
                .collect();
            match with_members.as_slice() {
                [one] => Some(*one),
                _ => None,
            }
        }
    }
}

fn direct_members(
    snapshot: &RelationshipSnapshot,
    class_index: usize,
    member_name: &str,
) -> Vec<usize> {
    let mut indices = Vec::new();
    for (index, declaration) in snapshot.declarations.iter().enumerate() {
        if declaration.name != member_name || !is_member_declaration(snapshot, index) {
            continue;
        }
        let nearest_type = ancestor_indices(snapshot, index)
            .into_iter()
            .find(|ancestor| is_type_declaration(snapshot, *ancestor));
        if nearest_type == Some(class_index) || declaration.parent == Some(class_index as u32) {
            indices.push(index);
        }
    }
    indices
}

fn visible_source_type<'a>(
    path: &str,
    language: Language,
    name: &str,
    sources: &'a [SymbolSource<'a>],
) -> Option<(String, &'a RelationshipSnapshot, usize)> {
    let mut found = None;
    for source in sources {
        if source.path == path
            || !super::super::resolve::type_visible_from(path, language, source.path)
        {
            continue;
        }
        let Some(index) = find_local_type(source.snapshot, name) else {
            continue;
        };
        if found.is_some() {
            return None;
        }
        found = Some((source.path.to_owned(), source.snapshot, index));
    }
    found
}

fn resolve_base<'a>(
    path: &str,
    language: Language,
    snapshot: &'a RelationshipSnapshot,
    name: &str,
    sources: &'a [SymbolSource<'a>],
) -> Option<(String, &'a RelationshipSnapshot, usize)> {
    if let Some(index) = find_local_type(snapshot, name) {
        return Some((path.to_owned(), snapshot, index));
    }
    if let Some(import) = snapshot.imports.iter().find(|import| {
        import.local_name.as_deref() == Some(name)
            || (import.local_name.is_none() && import.imported_name.as_deref() == Some(name))
    }) {
        let symbol_name = import.imported_name.as_deref().unwrap_or(name);
        for target in resolved_sources(path, language, &import.specifier, sources) {
            let mut visited = Vec::new();
            if let ExportLookup::One(target_path, index) =
                find_exported_symbol(target, symbol_name, 6, &mut visited, sources)
                && is_type_declaration(target.snapshot, index)
            {
                return Some((target_path, target.snapshot, index));
            }
        }
    }
    visible_source_type(path, language, name, sources).or_else(|| {
        included_type_in_sources(path, language, snapshot, name, sources).map(
            |(target_path, index)| {
                let target_snapshot = sources
                    .iter()
                    .find(|source| source.path == target_path)
                    .map(|source| source.snapshot)
                    .unwrap_or(snapshot);
                (target_path, target_snapshot, index)
            },
        )
    })
}

pub(super) fn visible_type_in_sources(
    path: &str,
    language: Language,
    name: &str,
    sources: &[SymbolSource<'_>],
) -> Option<(String, usize)> {
    visible_source_type(path, language, name, sources).map(|(path, _, index)| (path, index))
}

pub(super) fn included_type_in_sources(
    path: &str,
    language: Language,
    snapshot: &RelationshipSnapshot,
    name: &str,
    sources: &[SymbolSource<'_>],
) -> Option<(String, usize)> {
    if !matches!(language, Language::C | Language::Cpp | Language::Go) {
        return None;
    }
    if language == Language::Go && !name.chars().next().is_some_and(char::is_uppercase) {
        return None;
    }
    let mut found = None;
    for import in &snapshot.imports {
        if matches!(language, Language::C | Language::Cpp)
            && import.kind != RelationshipImportKind::Include
        {
            continue;
        }
        for source in sources {
            if source.path == path
                || !super::compatible_languages(language, source.language)
                || !import_resolves_to(path, &import.specifier, language, source.path)
            {
                continue;
            }
            let Some(index) = find_local_type(source.snapshot, name) else {
                continue;
            };
            if found.is_some() {
                return None;
            }
            found = Some((source.path.to_owned(), index));
        }
    }
    found
}

pub(super) fn resolve_type_reference(
    path: &str,
    language: Language,
    snapshot: &RelationshipSnapshot,
    name: &str,
    sources: &[SymbolSource<'_>],
) -> Option<(String, usize)> {
    if let Some(index) = find_local_type(snapshot, name) {
        return Some((path.to_owned(), index));
    }
    if let Some(import) = snapshot.imports.iter().find(|import| {
        import.local_name.as_deref() == Some(name)
            || (import.local_name.is_none() && import.imported_name.as_deref() == Some(name))
    }) {
        let symbol_name = import.imported_name.as_deref().unwrap_or(name);
        for target in resolved_sources(path, language, &import.specifier, sources) {
            let mut visited = Vec::new();
            if let ExportLookup::One(target_path, index) =
                find_exported_symbol(target, symbol_name, 6, &mut visited, sources)
                && is_type_declaration(target.snapshot, index)
            {
                return Some((target_path, index));
            }
        }
    }
    visible_source_type(path, language, name, sources)
        .map(|(path, _, index)| (path, index))
        .or_else(|| included_type_in_sources(path, language, snapshot, name, sources))
}

#[allow(clippy::too_many_arguments)]
fn collect_from_class<'a>(
    path: &str,
    language: Language,
    snapshot: &'a RelationshipSnapshot,
    class_index: usize,
    member_name: &str,
    sources: &'a [SymbolSource<'a>],
    visited: &mut Vec<(String, usize)>,
    out: &mut Vec<(String, usize)>,
    depth: usize,
) {
    if depth == 0 {
        return;
    }
    let key = (path.to_owned(), class_index);
    if visited.contains(&key) {
        return;
    }
    visited.push(key);
    let direct = direct_members(snapshot, class_index, member_name);
    if !direct.is_empty() {
        for index in direct {
            let location = (path.to_owned(), index);
            if !out.contains(&location) {
                out.push(location);
            }
        }
        return;
    }
    let Some(semantics) = snapshot.semantics.as_ref() else {
        return;
    };
    let bases: Vec<&str> = semantics
        .heritage
        .iter()
        .filter(|fact| fact.declaration == u32::try_from(class_index).unwrap_or(u32::MAX))
        .map(|fact| fact.name.as_str())
        .collect();
    for base_name in bases {
        if let Some((base_path, base_snapshot, base_index)) =
            resolve_base(path, language, snapshot, base_name, sources)
        {
            let base_language = sources
                .iter()
                .find(|candidate| candidate.path == base_path)
                .map_or(language, |candidate| candidate.language);
            collect_from_class(
                &base_path,
                base_language,
                base_snapshot,
                base_index,
                member_name,
                sources,
                visited,
                out,
                depth - 1,
            );
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn type_member_locations<'a>(
    path: &str,
    language: Language,
    snapshot: &'a RelationshipSnapshot,
    type_name: &str,
    class_index: Option<usize>,
    member_name: &str,
    sources: &'a [SymbolSource<'a>],
) -> Vec<(String, usize)> {
    let resolved_index = class_index.or_else(|| find_local_type(snapshot, type_name));
    let Some(resolved_index) = resolved_index else {
        return Vec::new();
    };
    let mut visited = Vec::new();
    let mut out = Vec::new();
    collect_from_class(
        path,
        language,
        snapshot,
        resolved_index,
        member_name,
        sources,
        &mut visited,
        &mut out,
        8,
    );
    out
}
