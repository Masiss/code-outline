//! Bounded cross-file affected-usage calculation shared by full snapshot
//! replacement and certified incremental snapshot patching.

use std::collections::BTreeMap;

use super::super::resolve::{alias_change_kind, collect_alias_mappings};
use super::super::types::{
    CrossFileAffectedUsage, RelationshipChange, RelationshipChangeKind, RelationshipDelta,
    RelationshipEvidence, RelationshipLimits, RelationshipSnapshot,
};
use super::Cached;
use super::knowledge::WorkspaceKnowledge;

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
            if alias_kind.is_none() && !direct {
                continue;
            }
            if usage.form.is_qualified()
                && (alias_kind.is_none()
                    || usage.evidence != RelationshipEvidence::ImportedCandidate)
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
            let change_kind = alias_kind.unwrap_or_else(|| {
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
            cross_file_affected.push(CrossFileAffectedUsage {
                path: other_path.clone(),
                name: usage.name.clone(),
                range: usage.range,
                form: usage.form,
                evidence: usage.evidence,
                change_kind,
            });
        }
        if cross_file_truncated {
            break;
        }
    }
    (cross_file_affected, cross_file_truncated)
}
