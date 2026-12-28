//! Bounded lexical import-to-workspace-path and alias mapping. Resolution is
//! path-shaped only (no filesystem, module graph or compiler semantics).

use crate::language::Language;

use super::types::{
    RelationshipChange, RelationshipChangeKind, RelationshipExportKind, RelationshipImportKind,
    RelationshipSnapshot, UsageForm,
};

#[derive(Clone, Debug)]
pub(super) struct AliasMapping {
    pub usage_name: String,
    pub unqualified: bool,
    pub qualified: bool,
    pub change_kind: RelationshipChangeKind,
}

pub(super) fn normalize_segments(path: &str) -> Vec<String> {
    let mut segments: Vec<String> = Vec::new();
    for segment in path.replace('\\', "/").split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                segments.pop();
            }
            other => segments.push(other.to_owned()),
        }
    }
    segments
}

pub(crate) const KNOWN_EXTENSIONS: &[&str] = &[
    ".tsx", ".jsx", ".mjs", ".cjs", ".vue", ".svelte", ".py", ".ts", ".js", ".rs", ".go", ".java",
    ".cs", ".hpp", ".cpp", ".cc", ".cxx", ".h", ".c",
];

pub(super) fn strip_known_extension(path: &str) -> String {
    for &suffix in KNOWN_EXTENSIONS {
        if let Some(stripped) = path.strip_suffix(suffix) {
            return stripped.to_owned();
        }
    }
    path.to_owned()
}

pub(super) fn normalized(path: &str) -> String {
    normalize_segments(path).join("/")
}

pub(super) fn parent_dir(path: &str) -> String {
    let segments = normalize_segments(path);
    if segments.len() <= 1 {
        return String::new();
    }
    segments[..segments.len() - 1].join("/")
}

/// Whether a type declared in `provider_path` is visible from `consumer_path`
/// without an explicit import in the bounded lexical model. Java/C#/Go
/// types are visible across files in the same directory (same package/namespace).
pub(super) fn type_visible_from(
    consumer_path: &str,
    language: Language,
    provider_path: &str,
) -> bool {
    matches!(language, Language::Java | Language::CSharp | Language::Go)
        && parent_dir(consumer_path) == parent_dir(provider_path)
}

pub(super) fn resolved_relative(consumer_path: &str, specifier: &str) -> String {
    let base = parent_dir(consumer_path);
    if base.is_empty() {
        normalized(specifier)
    } else {
        normalized(&format!("{base}/{specifier}"))
    }
}

pub(super) fn matches_js_path(consumer_path: &str, specifier: &str, changed_path: &str) -> bool {
    let specifier = specifier
        .split('?')
        .next()
        .unwrap_or(specifier)
        .trim_end_matches('/');
    if specifier.is_empty() {
        return false;
    }
    let changed_norm = normalized(changed_path);
    let changed_stem = strip_known_extension(&changed_norm);
    if specifier.starts_with('.') || specifier.starts_with('/') {
        let resolved = if specifier.starts_with('/') {
            normalized(specifier.trim_start_matches('/'))
        } else {
            resolved_relative(consumer_path, specifier)
        };
        let resolved_stem = strip_known_extension(&resolved);
        if resolved == changed_norm || resolved_stem == changed_stem {
            return true;
        }
        if resolved == changed_stem
            || resolved_stem == changed_norm
            || format!("{resolved_stem}/index") == changed_stem
        {
            return true;
        }
        return false;
    }
    // Workspace-root-style or package-relative paths.
    let spec_norm = normalized(specifier);
    let spec_stem = strip_known_extension(&spec_norm);
    changed_stem.ends_with(&format!("/{spec_stem}")) || changed_stem == spec_stem
}

pub(super) fn matches_python_path(
    consumer_path: &str,
    specifier: &str,
    changed_path: &str,
) -> bool {
    let dots = specifier.chars().take_while(|ch| *ch == '.').count();
    let remainder = specifier[dots..].trim();
    let changed_stem = strip_known_extension(&normalized(changed_path));
    if dots > 0 {
        let mut base = normalize_segments(&parent_dir(consumer_path));
        for _ in 1..dots {
            base.pop();
        }
        let mut module_segments: Vec<String> = base;
        if !remainder.is_empty() {
            module_segments.extend(remainder.split('.').map(str::to_owned));
        }
        let module_path = module_segments.join("/");
        if module_path.is_empty() {
            return false;
        }
        return changed_stem == module_path || changed_stem == format!("{module_path}/__init__");
    }
    if remainder.is_empty() {
        return false;
    }
    let module_path = remainder.replace('.', "/");
    changed_stem == module_path
        || changed_stem.ends_with(&format!("/{module_path}"))
        || changed_stem == format!("{module_path}/__init__")
        || changed_stem.ends_with(&format!("/{module_path}/__init__"))
}

pub(super) fn matches_rust_path(specifier: &str, changed_path: &str) -> bool {
    let segments: Vec<&str> = specifier
        .split("::")
        .map(str::trim)
        .filter(|segment| !segment.is_empty() && !matches!(*segment, "pub" | "use"))
        .collect();
    if segments.is_empty() {
        return false;
    }
    let changed_stem = strip_known_extension(&normalized(changed_path));
    let file_stem = changed_stem.rsplit('/').next().unwrap_or(&changed_stem);
    let is_root = matches!(file_stem, "lib" | "main" | "mod");
    let rooted = matches!(segments[0], "crate" | "self" | "super");
    if rooted && is_root {
        return true;
    }
    let skip_last = segments.len() > 1;
    let candidates = if skip_last {
        &segments[..segments.len() - 1]
    } else {
        &segments[..]
    };
    candidates.contains(&file_stem) || segments.contains(&file_stem)
}

pub(super) fn matches_go_path(specifier: &str, changed_path: &str) -> bool {
    let specifier = specifier.trim().trim_end_matches('/');
    let last = specifier.rsplit('/').next().unwrap_or(specifier);
    let changed_norm = normalized(changed_path);
    let parent = parent_dir(&changed_norm);
    let dir_name = parent.rsplit('/').next().unwrap_or(&parent);
    if !dir_name.is_empty() && dir_name == last {
        return true;
    }
    let stem = strip_known_extension(&changed_norm);
    let stem_name = stem.rsplit('/').next().unwrap_or(&stem);
    stem_name == last
}

pub(super) fn matches_dotted_path(specifier: &str, changed_path: &str) -> bool {
    let segments: Vec<&str> = specifier
        .split('.')
        .map(str::trim)
        .filter(|part| !part.is_empty() && *part != "*")
        .collect();
    if segments.is_empty() {
        return false;
    }
    let changed_norm = normalized(changed_path);
    let changed_stem = strip_known_extension(&changed_norm);
    let changed_parts: Vec<&str> = changed_stem
        .split('/')
        .filter(|part| !part.is_empty())
        .collect();
    if segments.len() == 1 {
        return changed_parts
            .last()
            .is_some_and(|part| *part == segments[0]);
    }
    changed_parts.ends_with(&segments)
}

pub(super) fn matches_include_path(
    consumer_path: &str,
    specifier: &str,
    changed_path: &str,
) -> bool {
    let specifier = specifier.trim().trim_start_matches("./");
    if specifier.is_empty() {
        return false;
    }
    let changed_norm = normalized(changed_path);
    let relative = resolved_relative(consumer_path, specifier);
    if changed_norm == relative || changed_norm.ends_with(&format!("/{specifier}")) {
        return true;
    }
    if !specifier.contains('/') {
        let changed_name = changed_norm.rsplit('/').next().unwrap_or(&changed_norm);
        return changed_name == specifier;
    }
    false
}

pub fn import_resolves_to(
    consumer_path: &str,
    specifier: &str,
    language: Language,
    changed_path: &str,
) -> bool {
    match language {
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte => {
            matches_js_path(consumer_path, specifier, changed_path)
        }
        Language::Python => matches_python_path(consumer_path, specifier, changed_path),
        Language::Rust => matches_rust_path(specifier, changed_path),
        Language::Go => matches_go_path(specifier, changed_path),
        Language::Java | Language::CSharp => matches_dotted_path(specifier, changed_path),
        Language::C | Language::Cpp => {
            if specifier.starts_with('<') || specifier.starts_with('"') {
                matches_include_path(
                    consumer_path,
                    specifier.trim_matches(|ch| ch == '<' || ch == '>'),
                    changed_path,
                )
            } else {
                matches_include_path(consumer_path, specifier, changed_path)
            }
        }
    }
}

fn explicit_export_aliases(snapshot: Option<&RelationshipSnapshot>, name: &str) -> Vec<String> {
    let mut aliases = Vec::new();
    if let Some(snapshot) = snapshot {
        for export in &snapshot.exports {
            if export.name.as_deref() == Some(name) {
                aliases.push(export.exported_name.clone());
            }
        }
    }
    aliases
}

fn declaration_exported(snapshot: Option<&RelationshipSnapshot>, name: &str) -> bool {
    snapshot.is_some_and(|snapshot| {
        snapshot
            .declarations
            .iter()
            .any(|declaration| declaration.name == name && declaration.exported)
    })
}

fn default_exported(snapshot: Option<&RelationshipSnapshot>, names: &[String]) -> bool {
    snapshot.is_some_and(|snapshot| {
        snapshot.exports.iter().any(|export| {
            export.kind == RelationshipExportKind::Default
                && export
                    .name
                    .as_ref()
                    .is_some_and(|name| names.iter().any(|candidate| candidate == name))
        })
    })
}

fn push_mapping(
    mappings: &mut Vec<AliasMapping>,
    usage_name: &str,
    unqualified: bool,
    qualified: bool,
    change_kind: RelationshipChangeKind,
) {
    if usage_name.is_empty() {
        return;
    }
    if let Some(existing) = mappings.iter_mut().find(|mapping| {
        mapping.usage_name == usage_name
            && mapping.unqualified == unqualified
            && mapping.qualified == qualified
    }) {
        if existing.change_kind == RelationshipChangeKind::Added
            && change_kind != RelationshipChangeKind::Added
        {
            existing.change_kind = change_kind;
        }
        return;
    }
    mappings.push(AliasMapping {
        usage_name: usage_name.to_owned(),
        unqualified,
        qualified,
        change_kind,
    });
}

pub(super) fn collect_alias_mappings(
    consumer_path: &str,
    consumer_language: Language,
    consumer: &RelationshipSnapshot,
    changed_path: &str,
    changed_snapshot: Option<&RelationshipSnapshot>,
    changes: &[RelationshipChange],
) -> Vec<AliasMapping> {
    let mut mappings = Vec::new();
    for change in changes {
        if matches!(
            change.kind,
            RelationshipChangeKind::ImportChanged | RelationshipChangeKind::Ambiguous
        ) {
            continue;
        }
        let mut names = vec![change.name.clone()];
        if let Some(new_name) = &change.new_name {
            names.push(new_name.clone());
        }
        let mut export_aliases = Vec::new();
        for name in &names {
            for alias in explicit_export_aliases(changed_snapshot, name) {
                if !names.contains(&alias) && !export_aliases.contains(&alias) {
                    export_aliases.push(alias);
                }
            }
        }
        names.extend(export_aliases);
        let exported = declaration_exported(changed_snapshot, &change.name)
            || !explicit_export_aliases(changed_snapshot, &change.name).is_empty()
            || matches!(
                change.kind,
                RelationshipChangeKind::Removed | RelationshipChangeKind::Renamed
            );
        let default_target = default_exported(changed_snapshot, &names);
        let changed_stem = strip_known_extension(&normalized(changed_path));
        let changed_stem = changed_stem
            .rsplit('/')
            .next()
            .unwrap_or(&changed_stem)
            .to_owned();
        for import in &consumer.imports {
            if !import_resolves_to(
                consumer_path,
                &import.specifier,
                consumer_language,
                changed_path,
            ) {
                continue;
            }
            let imported_matches = import
                .imported_name
                .as_ref()
                .is_some_and(|name| names.iter().any(|candidate| candidate == name));
            let local_matches = import
                .local_name
                .as_ref()
                .is_some_and(|name| names.iter().any(|candidate| candidate == name));
            let module_alias = import.local_name.as_deref() == Some(changed_stem.as_str())
                || import.imported_name.as_deref() == Some(changed_stem.as_str());
            match import.kind {
                RelationshipImportKind::Named => {
                    if module_alias {
                        for name in &names {
                            push_mapping(&mut mappings, name, false, true, change.kind);
                        }
                    }
                    if imported_matches || local_matches {
                        if let Some(local) = &import.local_name {
                            push_mapping(&mut mappings, local, true, false, change.kind);
                        }
                        if let Some(imported) = &import.imported_name {
                            push_mapping(&mut mappings, imported, true, false, change.kind);
                        }
                    }
                }
                RelationshipImportKind::Default => {
                    if (import.imported_name.as_deref() == Some("default") && default_target)
                        || imported_matches
                        || local_matches
                    {
                        if let Some(local) = &import.local_name {
                            push_mapping(&mut mappings, local, true, false, change.kind);
                        }
                        if let Some(imported) = &import.imported_name
                            && imported != "default"
                        {
                            push_mapping(&mut mappings, imported, true, false, change.kind);
                        }
                    }
                }
                RelationshipImportKind::Namespace | RelationshipImportKind::WholeModule => {
                    if imported_matches || local_matches || exported {
                        for name in &names {
                            push_mapping(&mut mappings, name, false, true, change.kind);
                        }
                    }
                }
                RelationshipImportKind::Wildcard => {
                    if exported || imported_matches || local_matches {
                        for name in &names {
                            push_mapping(&mut mappings, name, true, false, change.kind);
                        }
                    }
                }
                RelationshipImportKind::SideEffect | RelationshipImportKind::Include => {}
            }
        }
    }
    mappings
}

pub(super) fn alias_change_kind(
    mappings: &[AliasMapping],
    usage_name: &str,
    form: UsageForm,
) -> Option<RelationshipChangeKind> {
    let qualified = form.is_qualified();
    mappings
        .iter()
        .find(|mapping| {
            mapping.usage_name == usage_name
                && if qualified {
                    mapping.qualified
                } else {
                    mapping.unqualified
                }
        })
        .map(|mapping| mapping.change_kind)
}
