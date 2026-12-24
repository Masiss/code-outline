//! Conservative change-impact derivation from immutable relationship snapshots.

use std::collections::{BTreeMap, BTreeSet};

use super::super::types::AppSymbolKind;
use super::types::{
    AffectedUsage, RelationshipChange, RelationshipChangeKind, RelationshipDelta,
    RelationshipEvidence, RelationshipExport, RelationshipExportKind, RelationshipImport,
    RelationshipImportKind, RelationshipLimits, RelationshipSnapshot,
};

#[derive(Clone, Debug, Eq, PartialEq)]
struct ChangeInternal {
    change: RelationshipChange,
    before_index: Option<usize>,
    affected_name: String,
}

fn declaration_chain(
    snapshot: &RelationshipSnapshot,
    index: usize,
) -> Vec<(AppSymbolKind, String)> {
    let mut chain = Vec::new();
    let mut parent = snapshot
        .declarations
        .get(index)
        .and_then(|declaration| declaration.parent);
    while let Some(parent_index) = parent {
        let Some(declaration) = snapshot.declarations.get(parent_index as usize) else {
            break;
        };
        chain.push((declaration.kind, declaration.name.clone()));
        parent = declaration.parent;
    }
    chain.reverse();
    chain
}

type DeclarationKey = (AppSymbolKind, String, Vec<(AppSymbolKind, String)>);

fn keys(snapshot: &RelationshipSnapshot) -> BTreeMap<DeclarationKey, Vec<usize>> {
    let mut map = BTreeMap::new();
    for index in 0..snapshot.declarations.len() {
        let declaration = &snapshot.declarations[index];
        map.entry((
            declaration.kind,
            declaration.name.clone(),
            declaration_chain(snapshot, index),
        ))
        .or_insert_with(Vec::new)
        .push(index);
    }
    map
}

fn declarations_identical(before: &RelationshipSnapshot, after: &RelationshipSnapshot) -> bool {
    before.declarations.len() == after.declarations.len()
        && before
            .declarations
            .iter()
            .zip(&after.declarations)
            .all(|(old, new)| {
                old.kind == new.kind
                    && old.name == new.name
                    && old.name_range == new.name_range
                    && old.range == new.range
                    && old.signature_range == new.signature_range
                    && old.signature_fingerprint == new.signature_fingerprint
                    && old.signature_len == new.signature_len
                    && old.parent == new.parent
                    && old.exported == new.exported
                    && old.evidence == new.evidence
            })
        && before.imports == after.imports
        && before.exports == after.exports
}

type ImportKey = (
    String,
    Option<String>,
    Option<String>,
    RelationshipImportKind,
);

type ExportKey = (
    Option<String>,
    String,
    Option<String>,
    RelationshipExportKind,
);

fn import_key(import: &RelationshipImport) -> ImportKey {
    (
        import.specifier.clone(),
        import.imported_name.clone(),
        import.local_name.clone(),
        import.kind,
    )
}

fn export_key(export: &RelationshipExport) -> ExportKey {
    (
        export.name.clone(),
        export.exported_name.clone(),
        export.specifier.clone(),
        export.kind,
    )
}

fn import_display_name(import: &RelationshipImport) -> String {
    import
        .local_name
        .clone()
        .or_else(|| import.imported_name.clone())
        .unwrap_or_else(|| import.specifier.clone())
}

fn collect_import_changes(
    before: &RelationshipSnapshot,
    after: &RelationshipSnapshot,
    pending: &mut Vec<ChangeInternal>,
) {
    let mut old_map: BTreeMap<ImportKey, Vec<usize>> = BTreeMap::new();
    for (index, import) in before.imports.iter().enumerate() {
        old_map.entry(import_key(import)).or_default().push(index);
    }
    let mut new_map: BTreeMap<ImportKey, Vec<usize>> = BTreeMap::new();
    for (index, import) in after.imports.iter().enumerate() {
        new_map.entry(import_key(import)).or_default().push(index);
    }
    let keys: BTreeSet<ImportKey> = old_map.keys().chain(new_map.keys()).cloned().collect();
    for key in keys {
        let old_indices = old_map.get(&key).map(Vec::as_slice).unwrap_or(&[]);
        let new_indices = new_map.get(&key).map(Vec::as_slice).unwrap_or(&[]);
        let common = old_indices.len().min(new_indices.len());
        for old_index in &old_indices[common..] {
            let import = &before.imports[*old_index];
            pending.push(ChangeInternal {
                change: RelationshipChange {
                    kind: RelationshipChangeKind::ImportChanged,
                    name: import_display_name(import),
                    new_name: None,
                    before: Some(import.range),
                    after: None,
                    evidence: RelationshipEvidence::SyntaxFact,
                },
                before_index: None,
                affected_name: import_display_name(import),
            });
        }
        for new_index in &new_indices[common..] {
            let import = &after.imports[*new_index];
            pending.push(ChangeInternal {
                change: RelationshipChange {
                    kind: RelationshipChangeKind::ImportChanged,
                    name: import_display_name(import),
                    new_name: None,
                    before: None,
                    after: Some(import.range),
                    evidence: RelationshipEvidence::SyntaxFact,
                },
                before_index: None,
                affected_name: import_display_name(import),
            });
        }
    }
}

fn collect_export_changes(
    before: &RelationshipSnapshot,
    after: &RelationshipSnapshot,
    pending: &mut Vec<ChangeInternal>,
) {
    let mut old_map: BTreeMap<ExportKey, Vec<usize>> = BTreeMap::new();
    for (index, export) in before.exports.iter().enumerate() {
        old_map.entry(export_key(export)).or_default().push(index);
    }
    let mut new_map: BTreeMap<ExportKey, Vec<usize>> = BTreeMap::new();
    for (index, export) in after.exports.iter().enumerate() {
        new_map.entry(export_key(export)).or_default().push(index);
    }
    let keys: BTreeSet<ExportKey> = old_map.keys().chain(new_map.keys()).cloned().collect();
    for key in keys {
        let old_indices = old_map.get(&key).map(Vec::as_slice).unwrap_or(&[]);
        let new_indices = new_map.get(&key).map(Vec::as_slice).unwrap_or(&[]);
        let common = old_indices.len().min(new_indices.len());
        for old_index in &old_indices[common..] {
            let export = &before.exports[*old_index];
            pending.push(ChangeInternal {
                change: RelationshipChange {
                    kind: RelationshipChangeKind::ExportChanged,
                    name: export.exported_name.clone(),
                    new_name: None,
                    before: Some(export.range),
                    after: None,
                    evidence: RelationshipEvidence::SyntaxFact,
                },
                before_index: None,
                affected_name: export
                    .name
                    .clone()
                    .unwrap_or_else(|| export.exported_name.clone()),
            });
        }
        for new_index in &new_indices[common..] {
            let export = &after.exports[*new_index];
            pending.push(ChangeInternal {
                change: RelationshipChange {
                    kind: RelationshipChangeKind::ExportChanged,
                    name: export.exported_name.clone(),
                    new_name: None,
                    before: None,
                    after: Some(export.range),
                    evidence: RelationshipEvidence::SyntaxFact,
                },
                before_index: None,
                affected_name: export
                    .name
                    .clone()
                    .unwrap_or_else(|| export.exported_name.clone()),
            });
        }
    }
}

pub(super) fn delta_between(
    before: &RelationshipSnapshot,
    after: &RelationshipSnapshot,
    limits: RelationshipLimits,
) -> RelationshipDelta {
    let coverage_uncertain = before.coverage.truncated()
        || after.coverage.truncated()
        || !before.coverage.lexical_usages
        || !after.coverage.lexical_usages;
    if declarations_identical(before, after) {
        return RelationshipDelta {
            changes: Vec::new(),
            affected_usages: Vec::new(),
            changes_truncated: false,
            affected_truncated: false,
            coverage_uncertain,
        };
    }
    let old_by_key = keys(before);
    let new_by_key = keys(after);
    let mut consumed_old = vec![false; before.declarations.len()];
    let mut consumed_new = vec![false; after.declarations.len()];
    let mut pending: Vec<ChangeInternal> = Vec::new();

    for (key, old_indices) in &old_by_key {
        let new_indices = new_by_key.get(key).map(Vec::as_slice).unwrap_or(&[]);
        if old_indices.len() > 1 || new_indices.len() > 1 {
            pending.push(ChangeInternal {
                change: RelationshipChange {
                    kind: RelationshipChangeKind::Ambiguous,
                    name: key.1.clone(),
                    new_name: None,
                    before: old_indices
                        .first()
                        .map(|index| before.declarations[*index].range),
                    after: new_indices
                        .first()
                        .map(|index| after.declarations[*index].range),
                    evidence: RelationshipEvidence::SyntaxFact,
                },
                before_index: old_indices.first().copied(),
                affected_name: key.1.clone(),
            });
            for index in old_indices {
                consumed_old[*index] = true;
            }
            for index in new_indices {
                consumed_new[*index] = true;
            }
        } else if let Some(new_index) = new_indices.first() {
            let old_index = old_indices[0];
            consumed_old[old_index] = true;
            consumed_new[*new_index] = true;
            let old = &before.declarations[old_index];
            let new = &after.declarations[*new_index];
            if old.signature_fingerprint != new.signature_fingerprint
                || old.signature_len != new.signature_len
            {
                pending.push(ChangeInternal {
                    change: RelationshipChange {
                        kind: RelationshipChangeKind::SignatureChanged,
                        name: old.name.clone(),
                        new_name: None,
                        before: Some(old.range),
                        after: Some(new.range),
                        evidence: RelationshipEvidence::SyntaxFact,
                    },
                    before_index: Some(old_index),
                    affected_name: old.name.clone(),
                });
            }
            if old.exported != new.exported {
                pending.push(ChangeInternal {
                    change: RelationshipChange {
                        kind: RelationshipChangeKind::ExportChanged,
                        name: old.name.clone(),
                        new_name: None,
                        before: Some(old.range),
                        after: Some(new.range),
                        evidence: RelationshipEvidence::SyntaxFact,
                    },
                    before_index: Some(old_index),
                    affected_name: old.name.clone(),
                });
            }
        }
    }

    // Conservative rename candidate: same scope chain, kind, and signature
    // template (name excluded) with a different declaration name.
    let old_unmatched: Vec<usize> = (0..before.declarations.len())
        .filter(|index| !consumed_old[*index])
        .collect();
    let new_unmatched: Vec<usize> = (0..after.declarations.len())
        .filter(|index| !consumed_new[*index])
        .collect();
    for &old_index in &old_unmatched {
        if consumed_old[old_index] {
            continue;
        }
        let old = &before.declarations[old_index];
        let old_chain = declaration_chain(before, old_index);
        let candidates: Vec<usize> = new_unmatched
            .iter()
            .copied()
            .filter(|new_index| {
                !consumed_new[*new_index] && {
                    let new = &after.declarations[*new_index];
                    new.kind == old.kind
                        && new.name != old.name
                        && new.signature_fingerprint == old.signature_fingerprint
                        && new.signature_len == old.signature_len
                        && declaration_chain(after, *new_index) == old_chain
                }
            })
            .collect();
        if candidates.len() != 1 {
            continue;
        }
        let new_index = candidates[0];
        let reverse_matches = old_unmatched
            .iter()
            .filter(|candidate_old| {
                !consumed_old[**candidate_old] && {
                    let candidate = &before.declarations[**candidate_old];
                    let old = &before.declarations[old_index];
                    candidate.kind == old.kind
                        && candidate.name != after.declarations[new_index].name
                        && candidate.signature_fingerprint
                            == after.declarations[new_index].signature_fingerprint
                        && candidate.signature_len == after.declarations[new_index].signature_len
                        && declaration_chain(before, **candidate_old) == old_chain
                }
            })
            .count();
        if reverse_matches != 1 {
            continue;
        }
        consumed_old[old_index] = true;
        consumed_new[new_index] = true;
        let new = &after.declarations[new_index];
        pending.push(ChangeInternal {
            change: RelationshipChange {
                kind: RelationshipChangeKind::Renamed,
                name: old.name.clone(),
                new_name: Some(new.name.clone()),
                before: Some(old.range),
                after: Some(new.range),
                evidence: RelationshipEvidence::SyntaxFact,
            },
            before_index: Some(old_index),
            affected_name: old.name.clone(),
        });
    }

    // Remaining same kind/name with a changed container chain.
    for (old_index, old) in before.declarations.iter().enumerate() {
        if consumed_old[old_index] {
            continue;
        }
        let matches: Vec<usize> = (0..after.declarations.len())
            .filter(|new_index| {
                !consumed_new[*new_index] && {
                    let new = &after.declarations[*new_index];
                    new.kind == old.kind && new.name == old.name
                }
            })
            .collect();
        if matches.len() != 1 {
            continue;
        }
        let new_index = matches[0];
        consumed_old[old_index] = true;
        consumed_new[new_index] = true;
        pending.push(ChangeInternal {
            change: RelationshipChange {
                kind: RelationshipChangeKind::ContainerChanged,
                name: old.name.clone(),
                new_name: None,
                before: Some(old.range),
                after: Some(after.declarations[new_index].range),
                evidence: RelationshipEvidence::SyntaxFact,
            },
            before_index: Some(old_index),
            affected_name: old.name.clone(),
        });
    }

    for (index, declaration) in before.declarations.iter().enumerate() {
        if !consumed_old[index] {
            pending.push(ChangeInternal {
                change: RelationshipChange {
                    kind: RelationshipChangeKind::Removed,
                    name: declaration.name.clone(),
                    new_name: None,
                    before: Some(declaration.range),
                    after: None,
                    evidence: RelationshipEvidence::SyntaxFact,
                },
                before_index: Some(index),
                affected_name: declaration.name.clone(),
            });
        }
    }
    for (index, declaration) in after.declarations.iter().enumerate() {
        if !consumed_new[index] {
            pending.push(ChangeInternal {
                change: RelationshipChange {
                    kind: RelationshipChangeKind::Added,
                    name: declaration.name.clone(),
                    new_name: None,
                    before: None,
                    after: Some(declaration.range),
                    evidence: RelationshipEvidence::SyntaxFact,
                },
                before_index: None,
                affected_name: declaration.name.clone(),
            });
        }
    }

    collect_import_changes(before, after, &mut pending);
    collect_export_changes(before, after, &mut pending);
    let changes_truncated = pending.len() > limits.max_changes;
    pending.truncate(limits.max_changes);
    let mut changes = Vec::with_capacity(pending.len());
    let mut affected_usages = Vec::new();
    let mut seen = BTreeSet::new();
    let mut affected_truncated = false;
    for internal in &pending {
        changes.push(internal.change.clone());
        for usage in &before.usages {
            let selected = match internal.change.kind {
                RelationshipChangeKind::Added => {
                    usage.name == internal.affected_name
                        && usage.target.is_none()
                        && !usage.form.is_qualified()
                        && matches!(
                            usage.evidence,
                            RelationshipEvidence::Unresolved | RelationshipEvidence::Ambiguous
                        )
                }
                RelationshipChangeKind::Ambiguous => {
                    usage.name == internal.affected_name
                        && usage.target.is_none()
                        && usage.evidence != RelationshipEvidence::LocalBinding
                        && (!usage.form.is_qualified()
                            || usage.evidence == RelationshipEvidence::Ambiguous)
                }
                RelationshipChangeKind::ImportChanged => false,
                _ => {
                    usage.name == internal.affected_name
                        && usage.evidence != RelationshipEvidence::LocalBinding
                        && (!usage.form.is_qualified()
                            || matches!(
                                usage.evidence,
                                RelationshipEvidence::QualifiedCandidate
                                    | RelationshipEvidence::Ambiguous
                            ))
                        && (usage.target.is_none()
                            || usage.target.is_some_and(|target| {
                                internal.before_index == Some(target as usize)
                            }))
                }
            };
            if !selected {
                continue;
            }
            let key = (
                usage.name.clone(),
                usage.range.start,
                usage.range.end,
                usage.form as u8,
                internal.change.kind as u8,
            );
            if !seen.insert(key) {
                continue;
            }
            if affected_usages.len() >= limits.max_affected_usages {
                affected_truncated = true;
                continue;
            }
            affected_usages.push(AffectedUsage {
                name: usage.name.clone(),
                range: usage.range,
                form: usage.form,
                enclosing: usage.enclosing,
                evidence: usage.evidence,
                change_kind: internal.change.kind,
            });
        }
    }
    let coverage_uncertain = before.coverage.truncated()
        || after.coverage.truncated()
        || !before.coverage.lexical_usages
        || !after.coverage.lexical_usages;
    RelationshipDelta {
        changes,
        affected_usages,
        changes_truncated,
        affected_truncated,
        coverage_uncertain,
    }
}
