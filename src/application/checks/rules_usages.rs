use std::collections::{BTreeMap, BTreeSet};

use crate::application::relationship::{RelationshipEvidence, UsageForm};
use crate::application::types::{AppSymbolKind, ByteRange};
use crate::language::Language;

use super::helpers::{export_candidate, same_parent_directory, target_uncertain};
use super::typo::{is_builtin_name, nearest_unique};
use super::{CheckEvidence, CheckFinding, CheckKind, CheckState, CheckTarget};

pub(super) fn check_usage_rules(
    state: &mut CheckState<'_>,
    resolved_by_import: &[Vec<&CheckTarget<'_>>],
) {
    let path = state.path;
    let language = state.language;
    let js_like = matches!(
        language,
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
    );
    let snapshot = state.snapshot;
    let targets = state.targets;
    // Missing imports for unique exported workspace symbols (explicit-import
    // languages only; C/C++/Go/Java/C# have implicit package/link visibility).
    let explicit_imports = js_like || matches!(language, Language::Python | Language::Rust);
    if explicit_imports {
        let mut export_index: BTreeMap<String, Vec<(String, ByteRange)>> = BTreeMap::new();
        if state.workspace_exports.is_none() {
            for target in targets {
                if target.path == path || target_uncertain(target) {
                    continue;
                }
                for declaration in &target.snapshot.declarations {
                    if declaration.exported {
                        export_index
                            .entry(declaration.name.clone())
                            .or_default()
                            .push((target.path.to_owned(), declaration.name_range));
                    }
                }
                for export in &target.snapshot.exports {
                    if let Some((name, range)) = export_candidate(export) {
                        export_index
                            .entry(name)
                            .or_default()
                            .push((target.path.to_owned(), range));
                    }
                }
            }
        }
        let current_declarations: BTreeSet<&str> = snapshot
            .declarations
            .iter()
            .map(|declaration| declaration.name.as_str())
            .collect();
        let import_bound: BTreeSet<&str> = snapshot
            .imports
            .iter()
            .flat_map(|import| {
                [
                    import.imported_name.as_deref(),
                    import.local_name.as_deref(),
                ]
                .into_iter()
                .flatten()
            })
            .collect();
        for usage in &snapshot.usages {
            if usage.form.is_qualified()
                || usage.form != UsageForm::Call
                || usage.evidence != RelationshipEvidence::Unresolved
                || usage.name.len() < 2
                || current_declarations.contains(usage.name.as_str())
                || import_bound.contains(usage.name.as_str())
                || is_builtin_name(language, &usage.name)
            {
                continue;
            }
            let nearby: Vec<(String, ByteRange)> = if let Some(exports) = state.workspace_exports {
                exports.same_directory_entries(path, &usage.name)
            } else {
                let Some(locations) = export_index.get(&usage.name) else {
                    continue;
                };
                locations
                    .iter()
                    .filter(|(target_path, _)| same_parent_directory(path, target_path))
                    .cloned()
                    .collect()
            };
            let unique: BTreeSet<&str> = nearby
                .iter()
                .map(|(target_path, _)| target_path.as_str())
                .collect();
            if unique.len() != 1 || nearby.len() != 1 {
                continue;
            }
            let (target_path, range) = &nearby[0];
            state.push(CheckFinding {
                kind: CheckKind::MissingImport,
                name: usage.name.clone(),
                range: usage.range,
                related_path: Some(target_path.clone()),
                related_range: Some(*range),
                suggestion: None,
                fix: None,
                evidence: CheckEvidence::LexicalCandidate,
                uncertain: false,
            });
        }
    }

    // Typo candidates from current declarations/imports and resolved targets.
    let mut typo_candidates: Vec<(String, Option<String>, ByteRange)> = Vec::new();
    for declaration in &snapshot.declarations {
        if declaration.name.starts_with(['#', '@'])
            || !matches!(
                declaration.kind,
                AppSymbolKind::Function
                    | AppSymbolKind::Class
                    | AppSymbolKind::Interface
                    | AppSymbolKind::Enum
                    | AppSymbolKind::Module
            )
        {
            continue;
        }
        typo_candidates.push((declaration.name.clone(), None, declaration.name_range));
    }
    for import in &snapshot.imports {
        if let Some(name) = &import.local_name {
            typo_candidates.push((
                name.clone(),
                None,
                import.local_range.unwrap_or(import.range),
            ));
        }
        if let Some(name) = &import.imported_name
            && import.local_name.as_deref() != Some(name.as_str())
        {
            typo_candidates.push((
                name.clone(),
                None,
                import.name_range.unwrap_or(import.range),
            ));
        }
    }
    for target in resolved_by_import.iter().flatten().copied() {
        if target_uncertain(target) {
            continue;
        }
        for declaration in &target.snapshot.declarations {
            if declaration.exported
                && !declaration.name.starts_with(['#', '@'])
                && matches!(
                    declaration.kind,
                    AppSymbolKind::Function
                        | AppSymbolKind::Class
                        | AppSymbolKind::Interface
                        | AppSymbolKind::Enum
                        | AppSymbolKind::Module
                )
            {
                typo_candidates.push((
                    declaration.name.clone(),
                    Some(target.path.to_owned()),
                    declaration.name_range,
                ));
            }
        }
        for export in &target.snapshot.exports {
            if let Some((name, range)) = export_candidate(export) {
                typo_candidates.push((name, Some(target.path.to_owned()), range));
            }
        }
    }
    for (usage_index, usage) in snapshot.usages.iter().enumerate() {
        if usage_index & 255 == 0 && state.cancelled() {
            return;
        }
        if usage.form != UsageForm::Call || usage.evidence != RelationshipEvidence::Unresolved {
            continue;
        }
        if usage.name.len() < 4 || is_builtin_name(language, &usage.name) {
            continue;
        }
        if let Some(index) = nearest_unique(&typo_candidates, &usage.name) {
            let (candidate, related_path, related_range) = &typo_candidates[index];
            state.push(CheckFinding {
                kind: CheckKind::PossibleTypo,
                name: usage.name.clone(),
                range: usage.range,
                related_path: related_path.clone(),
                related_range: Some(*related_range),
                suggestion: Some(candidate.clone()),
                fix: Some(super::CheckFix {
                    range: usage.range,
                    replacement: candidate.clone(),
                }),
                evidence: CheckEvidence::LexicalCandidate,
                uncertain: false,
            });
        }
    }
}
