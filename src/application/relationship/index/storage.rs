//! Compact storage and lazy cross-file query helpers for `RelationshipIndex`.

use std::collections::{BTreeSet, HashMap};

use crate::language::Language;

use super::super::extract;
use super::super::types::{
    CrossFileAffectedUsage, RelationshipChangeKind, RelationshipDelta, RelationshipError,
    RelationshipEvidence, RelationshipSnapshot, content_fingerprint,
};
use super::RelationshipIndex;

#[derive(Clone, Copy)]
pub(super) struct StoredMetadata {
    pub(super) usage_count: usize,
    pub(super) coverage_uncertain: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct CompactFile {
    pub(super) id: u32,
    pub(super) language: Language,
    pub(super) revision: u64,
    pub(super) source_bytes: u32,
    pub(super) source_fingerprint: u64,
    pub(super) coverage_uncertain: bool,
    pub(super) remote_usage_count: u32,
    pub(super) remote_names: Vec<u32>,
}

pub(super) fn compact_remote_names(snapshot: &RelationshipSnapshot) -> (Vec<String>, usize) {
    let mut names: Vec<String> = snapshot
        .usages
        .iter()
        .filter(|usage| {
            usage.target.is_none()
                && !usage.form.is_qualified()
                && !matches!(
                    usage.evidence,
                    RelationshipEvidence::SyntaxFact
                        | RelationshipEvidence::QualifiedCandidate
                        | RelationshipEvidence::LocalBinding
                )
        })
        .map(|usage| usage.name.clone())
        .collect();
    let usage_count = names.len();
    names.sort_unstable();
    names.dedup();
    (names, usage_count)
}

pub(super) fn validate_path(path: &str) -> Result<(), RelationshipError> {
    if path.is_empty()
        || path.len() > 256
        || path.starts_with('/')
        || path.contains('\\')
        || path.contains(':')
        || path.chars().any(char::is_control)
        || path
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(RelationshipError::InvalidPath);
    }
    Ok(())
}

fn file_bytes(path: &str, edge_count: usize) -> usize {
    path.len()
        .saturating_mul(2)
        .saturating_add(std::mem::size_of::<CompactFile>())
        .saturating_add(edge_count.saturating_mul(std::mem::size_of::<u32>()))
}

fn entry_bytes() -> usize {
    std::mem::size_of::<u32>()
}

fn name_bytes(name: &str) -> usize {
    name.len()
        .saturating_mul(2)
        .saturating_add(std::mem::size_of::<Box<str>>().saturating_mul(2))
        .saturating_add(24)
}

pub(super) fn remove_file(index: &mut RelationshipIndex, path: &str) -> bool {
    let Some(file) = index.files.get(path).cloned() else {
        return false;
    };
    let mut projected = index
        .retained_bytes
        .saturating_sub(file_bytes(path, file.remote_names.len()))
        .saturating_sub(file.remote_names.len().saturating_mul(entry_bytes()));
    for &name_id in &file.remote_names {
        index.remove_by_name_file(name_id, file.id);
        if let Some(refs) = index.name_refs.get_mut(name_id as usize) {
            *refs = refs.saturating_sub(1);
            if *refs == 0
                && let Some(name) = index.take_name(name_id)
            {
                projected = projected.saturating_sub(name_bytes(&name));
            }
        }
    }
    index.files.remove(path);
    if let Some(slot) = index.paths_by_id.get_mut(file.id as usize) {
        *slot = None;
    }
    index.retained_bytes = projected;
    true
}

pub(super) fn replace_file(
    index: &mut RelationshipIndex,
    path: &str,
    language: Language,
    revision: u64,
    source: &str,
    names: &[String],
    metadata: StoredMetadata,
) -> Result<(), RelationshipError> {
    let old = index.files.get(path).cloned();
    let projected = projected_retained(index, path, old.as_ref(), names);
    if projected > index.limits.max_retained_bytes {
        return Err(RelationshipError::RetainedBytesLimit);
    }
    let file_id = if let Some(old) = &old {
        for &name_id in &old.remote_names {
            index.remove_by_name_file(name_id, old.id);
            if let Some(refs) = index.name_refs.get_mut(name_id as usize) {
                *refs = refs.saturating_sub(1);
            }
        }
        old.id
    } else {
        let id = index.next_id;
        index.next_id = index.next_id.saturating_add(1);
        if index.paths_by_id.len() <= id as usize {
            index.paths_by_id.resize(id as usize + 1, None);
        }
        index.paths_by_id[id as usize] = Some(path.to_owned());
        id
    };
    if let Some(old) = &old {
        for &name_id in &old.remote_names {
            if index.name_refs.get(name_id as usize).copied() == Some(0) {
                let _ = index.take_name(name_id);
            }
        }
    }
    let mut remote_names = Vec::with_capacity(names.len());
    for name in names {
        let name_id = index.intern_name(name);
        index.name_refs[name_id as usize] = index.name_refs[name_id as usize].saturating_add(1);
        index.add_by_name_file(name_id, file_id);
        remote_names.push(name_id);
    }
    remote_names.sort_unstable();
    remote_names.dedup();
    remote_names.shrink_to_fit();
    index.files.insert(
        path.to_owned(),
        CompactFile {
            id: file_id,
            language,
            revision,
            source_bytes: u32::try_from(source.len()).unwrap_or(u32::MAX),
            source_fingerprint: content_fingerprint(source),
            coverage_uncertain: metadata.coverage_uncertain,
            remote_usage_count: u32::try_from(metadata.usage_count).unwrap_or(u32::MAX),
            remote_names,
        },
    );
    index.retained_bytes = projected;
    Ok(())
}

fn projected_retained(
    index: &RelationshipIndex,
    path: &str,
    old: Option<&CompactFile>,
    names: &[String],
) -> usize {
    let mut projected = i128::try_from(index.retained_bytes).unwrap_or(i128::MAX);
    let mut old_counts: HashMap<u32, u32> = HashMap::new();
    if let Some(old) = old {
        projected -= i128::try_from(file_bytes(path, old.remote_names.len())).unwrap_or(0);
        projected -=
            i128::try_from(old.remote_names.len().saturating_mul(entry_bytes())).unwrap_or(0);
        for &name_id in &old.remote_names {
            *old_counts.entry(name_id).or_default() += 1;
        }
    }
    projected += i128::try_from(file_bytes(path, names.len())).unwrap_or(0);
    projected += i128::try_from(names.len().saturating_mul(entry_bytes())).unwrap_or(0);
    for name in names {
        if let Some(name_id) = index.find_name_id(name) {
            let old_refs = index.name_refs.get(name_id as usize).copied().unwrap_or(0);
            let removed = old_counts.get(&name_id).copied().unwrap_or(0);
            let new_refs = old_refs.saturating_sub(removed).saturating_add(1);
            if old_refs == 0 && new_refs > 0 {
                projected += i128::try_from(name_bytes(name)).unwrap_or(0);
            } else if old_refs > 0 && new_refs == 0 {
                projected -= i128::try_from(name_bytes(name)).unwrap_or(0);
            }
        } else {
            projected += i128::try_from(name_bytes(name)).unwrap_or(0);
        }
    }
    for (name_id, count) in old_counts {
        let old_refs = index.name_refs.get(name_id as usize).copied().unwrap_or(0);
        let new_refs = old_refs.saturating_sub(count);
        let still_used = index
            .names
            .get(name_id as usize)
            .and_then(Option::as_deref)
            .is_some_and(|name| names.iter().any(|candidate| candidate == name));
        if new_refs == 0
            && !still_used
            && let Some(name) = index.names.get(name_id as usize).and_then(Option::as_deref)
        {
            projected -= i128::try_from(name_bytes(name)).unwrap_or(0);
        }
    }
    usize::try_from(projected.max(0)).unwrap_or(usize::MAX)
}

pub(super) fn cross_file(
    index: &RelationshipIndex,
    exclude_path: &str,
    delta: &RelationshipDelta,
    names: &[(&str, bool)],
    source_provider: &dyn Fn(&str) -> Option<String>,
) -> (Vec<CrossFileAffectedUsage>, bool) {
    if names.is_empty() {
        return (Vec::new(), false);
    }
    let mut wanted: Vec<u32> = names
        .iter()
        .filter_map(|(name, _)| index.find_name_id(name))
        .collect();
    wanted.sort_unstable();
    wanted.dedup();
    if wanted.is_empty() {
        return (Vec::new(), false);
    }
    let mut files_with_name: Vec<u32> = Vec::new();
    for &name_id in &wanted {
        index.copy_by_name_files(name_id, &mut files_with_name);
    }
    files_with_name.sort_unstable_by(|left, right| {
        let left_path = index
            .paths_by_id
            .get(*left as usize)
            .and_then(Option::as_deref);
        let right_path = index
            .paths_by_id
            .get(*right as usize)
            .and_then(Option::as_deref);
        left_path.cmp(&right_path).then_with(|| left.cmp(right))
    });
    files_with_name.dedup();
    let wanted_set: BTreeSet<u32> = wanted.into_iter().collect();
    let mut affected = Vec::new();
    let mut truncated = false;
    'outer: for file_id in files_with_name {
        let Some(path) = index
            .paths_by_id
            .get(file_id as usize)
            .and_then(Option::as_deref)
        else {
            continue;
        };
        if path == exclude_path {
            continue;
        }
        let Some(file) = index.files.get(path) else {
            continue;
        };
        if file.coverage_uncertain {
            truncated = true;
        }
        let Some(source) = source_provider(path) else {
            truncated = true;
            continue;
        };
        if source.len() != file.source_bytes as usize
            || content_fingerprint(&source) != file.source_fingerprint
        {
            truncated = true;
            continue;
        }
        let Ok(parsed) = crate::parse_outline(&source, file.language) else {
            truncated = true;
            continue;
        };
        let snapshot = extract::remote_snapshot(&source, file.language, &parsed, index.limits);
        if snapshot.coverage.truncated() {
            truncated = true;
        }
        for usage in &snapshot.usages {
            let Some(name_id) = index.find_name_id(&usage.name) else {
                continue;
            };
            if !wanted_set.contains(&name_id) {
                continue;
            }
            if affected.len() >= index.limits.max_affected_usages {
                truncated = true;
                break 'outer;
            }
            let change_kind = delta
                .changes
                .iter()
                .find(|change| change.name == usage.name)
                .map(|change| change.kind)
                .unwrap_or(if delta.is_empty() {
                    RelationshipChangeKind::Added
                } else {
                    RelationshipChangeKind::Removed
                });
            affected.push(CrossFileAffectedUsage {
                path: path.to_owned(),
                name: usage.name.clone(),
                range: usage.range,
                form: usage.form,
                evidence: usage.evidence,
                change_kind,
            });
        }
    }
    (affected, truncated)
}
