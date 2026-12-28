//! Bounded cross-file affected-usage calculation shared by full snapshot
//! replacement and certified incremental snapshot patching.

use std::collections::BTreeMap;

use super::super::resolution::{
    base_type_name, declaration_owner_type_name, typed_receiver_type_name,
};
use super::super::resolve::{
    alias_change_kind, collect_alias_mappings, import_resolves_to, type_visible_from,
};
use super::super::types::{
    CrossFileAffectedUsage, RelationshipChange, RelationshipChangeKind, RelationshipDelta,
    RelationshipEvidence, RelationshipImportKind, RelationshipLimits, RelationshipSnapshot,
    SymbolVisibility,
};
use super::Cached;
use super::knowledge::WorkspaceKnowledge;
use crate::application::types::AppSymbolKind;
use crate::language::Language;

#[allow(clippy::too_many_arguments)]
fn typed_member_change_kind(
    consumer_path: &str,
    language: Language,
    consumer: &RelationshipSnapshot,
    changed_path: &str,
    after: &RelationshipSnapshot,
    changes: &[RelationshipChange],
    usage_name: &str,
    receiver_type: &str,
) -> Option<RelationshipChangeKind> {
    let receiver_type = base_type_name(receiver_type);
    let imported = consumer.imports.iter().any(|import| {
        let name_matches = import.local_name.as_deref() == Some(receiver_type)
            || import.imported_name.as_deref() == Some(receiver_type);
        let include_matches = matches!(language, Language::C | Language::Cpp)
            && import.kind == RelationshipImportKind::Include;
        let go_package = language == Language::Go
            && receiver_type.chars().next().is_some_and(char::is_uppercase);
        (name_matches || include_matches || go_package)
            && import_resolves_to(consumer_path, &import.specifier, language, changed_path)
    });
    if !imported && !type_visible_from(consumer_path, language, changed_path) {
        return None;
    }
    for change in changes {
        if change.name != usage_name
            || matches!(
                change.kind,
                RelationshipChangeKind::ImportChanged
                    | RelationshipChangeKind::ExportChanged
                    | RelationshipChangeKind::Ambiguous
            )
        {
            continue;
        }
        let mut names = vec![change.name.as_str()];
        if let Some(new_name) = change.new_name.as_deref() {
            names.push(new_name);
        }
        let owner_match = after
            .declarations
            .iter()
            .enumerate()
            .any(|(index, declaration)| {
                names.contains(&declaration.name.as_str())
                    && declaration.visibility != SymbolVisibility::Private
                    && declaration_owner_type_name(after, index)
                        .is_some_and(|owner| base_type_name(owner) == receiver_type)
            });
        if owner_match {
            return Some(change.kind);
        }
        if change.kind == RelationshipChangeKind::Removed {
            let type_count = after
                .declarations
                .iter()
                .filter(|declaration| {
                    declaration.name == receiver_type
                        && matches!(
                            declaration.kind,
                            AppSymbolKind::Class | AppSymbolKind::Interface | AppSymbolKind::Enum
                        )
                })
                .count();
            if type_count == 1 {
                return Some(change.kind);
            }
        }
    }
    None
}

pub(super) fn cross_file_affected(
    knowledge: &WorkspaceKnowledge,
    snapshots: &BTreeMap<String, Cached>,
    path: &str,
    after: &RelationshipSnapshot,
    delta: &RelationshipDelta,
    added_names: &[(&str, bool)],
    limits: RelationshipLimits,
) -> (Vec<CrossFileAffectedUsage>, bool) {
    if delta.is_empty() && added_names.is_empty() {
        return (Vec::new(), false);
    }
    let names: Vec<(&str, bool)> = if delta.is_empty() {
        added_names.to_vec()
    } else {
        delta
            .changes
            .iter()
            .map(|change| {
                (
                    change.name.as_str(),
                    change.kind == RelationshipChangeKind::Added,
                )
            })
            .collect()
    };
    let synthetic_changes: Vec<RelationshipChange> = if delta.is_empty() {
        added_names
            .iter()
            .map(|(name, _)| RelationshipChange {
                kind: RelationshipChangeKind::Added,
                name: (*name).to_owned(),
                new_name: None,
                before: None,
                after: None,
                evidence: RelationshipEvidence::SyntaxFact,
            })
            .collect()
    } else {
        Vec::new()
    };
    let alias_changes = if delta.is_empty() {
        synthetic_changes.as_slice()
    } else {
        delta.changes.as_slice()
    };
    let candidates = knowledge.cross_file_candidates(path, &names);
    let mut cross_file_affected = Vec::new();
    let mut cross_file_truncated = false;
    for other_path in &candidates {
        let Some(cached) = snapshots.get(other_path) else {
            continue;
        };
        let aliases = collect_alias_mappings(
            other_path,
            cached.language,
            &cached.snapshot,
            path,
            Some(after),
            alias_changes,
        );
        for usage in &cached.snapshot.usages {
            // A same-document candidate target is local evidence, not a
            // cross-file candidate for another file's change. Qualified
            // member usages require an explicit import/namespace mapping
            // to this changed file; bare names remain name-only
            // candidates for files without import facts.
            if usage.target.is_some() {
                continue;
            }
            let alias_kind = alias_change_kind(&aliases, &usage.name, usage.form);
            let direct = !usage.form.is_qualified()
                && names.iter().any(|(name, _)| *name == usage.name.as_str());
            let typed_kind = if usage.form.is_qualified()
                && usage.target.is_none()
                && usage.evidence == RelationshipEvidence::Unresolved
            {
                typed_receiver_type_name(&cached.snapshot, usage).and_then(|receiver_type| {
                    typed_member_change_kind(
                        other_path,
                        cached.language,
                        &cached.snapshot,
                        path,
                        after,
                        &delta.changes,
                        &usage.name,
                        receiver_type,
                    )
                })
            } else {
                None
            };
            if alias_kind.is_none() && !direct && typed_kind.is_none() {
                continue;
            }
            if usage.form.is_qualified()
                && (alias_kind.is_none()
                    || usage.evidence != RelationshipEvidence::ImportedCandidate)
                && typed_kind.is_none()
            {
                continue;
            }
            if matches!(
                usage.evidence,
                RelationshipEvidence::SyntaxFact
                    | RelationshipEvidence::QualifiedCandidate
                    | RelationshipEvidence::LocalBinding
            ) {
                continue;
            }
            if cross_file_affected.len() >= limits.max_affected_usages {
                cross_file_truncated = true;
                break;
            }
            let change_kind = typed_kind.or(alias_kind).unwrap_or_else(|| {
                delta
                    .changes
                    .iter()
                    .find(|change| change.name == usage.name)
                    .map(|change| change.kind)
                    .unwrap_or(if delta.is_empty() {
                        RelationshipChangeKind::Added
                    } else {
                        RelationshipChangeKind::Removed
                    })
            });
            let evidence =
                if typed_kind.is_some() && usage.evidence == RelationshipEvidence::Unresolved {
                    RelationshipEvidence::ImportedCandidate
                } else {
                    usage.evidence
                };
            cross_file_affected.push(CrossFileAffectedUsage {
                path: other_path.clone(),
                name: usage.name.clone(),
                range: usage.range,
                form: usage.form,
                evidence,
                change_kind,
            });
        }
        if cross_file_truncated {
            break;
        }
    }
    (cross_file_affected, cross_file_truncated)
}
