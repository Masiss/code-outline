use crate::application::relationship::{
    RelationshipDeclaration, RelationshipExport, RelationshipExportKind, RelationshipImport,
    RelationshipImportKind, import_resolves_to,
};
use crate::application::types::{AppSymbolKind, ByteRange};
use crate::language::Language;

use super::CheckTarget;

pub(super) fn target_has_export(target: &CheckTarget<'_>, name: &str) -> bool {
    if name == "default"
        && target.snapshot.exports.iter().any(|export| {
            export.kind == RelationshipExportKind::Default || export.exported_name == "default"
        })
    {
        return true;
    }
    if target.snapshot.exports.iter().any(|export| {
        export.exported_name == name
            || (export.name.as_deref() == Some(name) && export.specifier.is_none())
    }) {
        return true;
    }
    target
        .snapshot
        .declarations
        .iter()
        .any(|declaration| declaration.name == name && declaration.exported)
}

pub(super) fn target_private_declaration<'a>(
    target: &'a CheckTarget<'_>,
    name: &str,
) -> Option<&'a RelationshipDeclaration> {
    target
        .snapshot
        .declarations
        .iter()
        .find(|declaration| declaration.name == name && !declaration.exported)
}

pub(super) fn target_has_namespace(target: &CheckTarget<'_>, name: &str) -> bool {
    target
        .snapshot
        .declarations
        .iter()
        .any(|declaration| declaration.name == name && declaration.kind == AppSymbolKind::Module)
}

pub(super) fn compatible_languages(left: Language, right: Language) -> bool {
    if left == right {
        return true;
    }
    let left_js = matches!(
        left,
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
    );
    let right_js = matches!(
        right,
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
    );
    left_js && right_js
        || matches!(
            (left, right),
            (Language::C, Language::Cpp) | (Language::Cpp, Language::C)
        )
}

pub(super) fn resolved_targets<'a>(
    consumer_path: &str,
    language: Language,
    specifier: &str,
    targets: &'a [CheckTarget<'a>],
) -> Vec<&'a CheckTarget<'a>> {
    targets
        .iter()
        .filter(|target| {
            target.path != consumer_path
                && compatible_languages(language, target.language)
                && import_resolves_to(consumer_path, specifier, language, target.path)
        })
        .collect()
}

pub(super) fn parent_directory(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

pub(super) fn same_parent_directory(left: &str, right: &str) -> bool {
    parent_directory(left) == parent_directory(right)
}

pub(super) fn target_uncertain(target: &CheckTarget<'_>) -> bool {
    target.snapshot.coverage.truncated() || target.snapshot.coverage.parse_uncertain
}

pub(super) fn import_symbol(import: &RelationshipImport) -> Option<&str> {
    match import.kind {
        RelationshipImportKind::Named | RelationshipImportKind::Default => {
            import.imported_name.as_deref()
        }
        _ => None,
    }
}

pub(super) fn export_candidate(export: &RelationshipExport) -> Option<(String, ByteRange)> {
    if export.exported_name == "*"
        || export.exported_name == "default"
        || export.exported_name.starts_with(['#', '@'])
    {
        return None;
    }
    Some((
        export.exported_name.clone(),
        export.name_range.unwrap_or(export.range),
    ))
}

pub(super) fn import_specifier_name(import: &RelationshipImport) -> &str {
    import
        .imported_name
        .as_deref()
        .or(import.local_name.as_deref())
        .unwrap_or(&import.specifier)
}
