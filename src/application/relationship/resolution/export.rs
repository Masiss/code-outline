//! Export and re-export lookup across bounded relationship sources.

use super::{Lookup, SymbolSource, resolved_sources, unique_declaration};
use crate::application::relationship::types::{RelationshipExportKind, RelationshipImportKind};

pub(super) enum ExportLookup {
    One(String, usize),
    Many,
    None,
}

pub(super) fn find_exported_symbol(
    source: &SymbolSource<'_>,
    symbol_name: &str,
    depth: usize,
    visited: &mut Vec<String>,
    sources: &[SymbolSource<'_>],
) -> ExportLookup {
    if depth == 0 || visited.iter().any(|path| path == source.path) {
        return ExportLookup::None;
    }
    visited.push(source.path.to_owned());
    let result = find_exported_symbol_inner(source, symbol_name, depth, visited, sources);
    visited.pop();
    result
}

fn find_exported_symbol_inner(
    source: &SymbolSource<'_>,
    symbol_name: &str,
    depth: usize,
    visited: &mut Vec<String>,
    sources: &[SymbolSource<'_>],
) -> ExportLookup {
    let mut found: Vec<(String, usize)> = Vec::new();
    for export in &source.snapshot.exports {
        let matches = export.exported_name == symbol_name
            || (symbol_name == "default" && matches!(export.kind, RelationshipExportKind::Default));
        if matches {
            if let Some(specifier) = export.specifier.as_deref() {
                let nested_name = export.name.as_deref().unwrap_or(symbol_name);
                for target in resolved_sources(source.path, source.language, specifier, sources) {
                    match find_exported_symbol(target, nested_name, depth - 1, visited, sources) {
                        ExportLookup::One(path, index) => found.push((path, index)),
                        ExportLookup::Many => return ExportLookup::Many,
                        ExportLookup::None => {}
                    }
                }
                continue;
            }
            let Some(local_name) = export.name.as_deref() else {
                continue;
            };
            match unique_declaration(source.snapshot, local_name) {
                Lookup::One(index) => found.push((source.path.to_owned(), index)),
                Lookup::Many => return ExportLookup::Many,
                Lookup::None => {
                    if let Some((target, index)) =
                        resolve_local_import_symbol(source, local_name, depth - 1, visited, sources)
                    {
                        found.push((target, index));
                    }
                }
            }
        }
    }
    if found.is_empty() {
        for export in &source.snapshot.exports {
            if export.kind != RelationshipExportKind::Wildcard {
                continue;
            }
            let Some(specifier) = export.specifier.as_deref() else {
                continue;
            };
            for target in resolved_sources(source.path, source.language, specifier, sources) {
                match find_exported_symbol(target, symbol_name, depth - 1, visited, sources) {
                    ExportLookup::One(path, index) => found.push((path, index)),
                    ExportLookup::Many => return ExportLookup::Many,
                    ExportLookup::None => {}
                }
            }
        }
    }
    if found.is_empty() {
        let exported: Vec<usize> = source
            .snapshot
            .declarations
            .iter()
            .enumerate()
            .filter(|(_, declaration)| declaration.name == symbol_name && declaration.exported)
            .map(|(index, _)| index)
            .collect();
        match Lookup::from_indices(&exported) {
            Lookup::One(index) => {
                return ExportLookup::One(source.path.to_owned(), index);
            }
            Lookup::Many => return ExportLookup::Many,
            Lookup::None => return ExportLookup::None,
        }
    }
    found.sort_unstable();
    found.dedup();
    match found.as_slice() {
        [] => ExportLookup::None,
        [(path, index)] => ExportLookup::One(path.clone(), *index),
        _ => ExportLookup::Many,
    }
}

fn resolve_local_import_symbol(
    source: &SymbolSource<'_>,
    local_name: &str,
    depth: usize,
    visited: &mut Vec<String>,
    sources: &[SymbolSource<'_>],
) -> Option<(String, usize)> {
    if depth == 0 {
        return None;
    }
    let import = source.snapshot.imports.iter().find(|import| {
        import.local_name.as_deref() == Some(local_name)
            && matches!(
                import.kind,
                RelationshipImportKind::Named
                    | RelationshipImportKind::Default
                    | RelationshipImportKind::WholeModule
                    | RelationshipImportKind::Namespace
            )
    })?;
    let symbol_name = import.imported_name.as_deref().unwrap_or(local_name);
    for target in resolved_sources(source.path, source.language, &import.specifier, sources) {
        match find_exported_symbol(target, symbol_name, depth - 1, visited, sources) {
            ExportLookup::One(path, index) => return Some((path, index)),
            ExportLookup::Many => return None,
            ExportLookup::None => {}
        }
    }
    None
}
