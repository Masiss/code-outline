//! Compact storage and lazy cross-file query helpers for `RelationshipIndex`.

use std::collections::{BTreeSet, HashMap};

use crate::language::Language;

use super::super::extract;
use super::super::resolve::{alias_change_kind, collect_alias_mappings};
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

#[derive(Clone, Copy, Debug)]
pub(crate) struct CompactFile {
    pub(super) id: u32,
    pub(super) language: Language,
    pub(super) revision: u64,
    pub(super) source_bytes: u32,
    pub(super) source_fingerprint: u64,
    pub(super) coverage_uncertain: bool,
    pub(super) remote_usage_count: u32,
    pub(super) name_start: u32,
    pub(super) name_len: u32,
}

pub(super) fn compact_remote_names(snapshot: &RelationshipSnapshot) -> (Vec<String>, usize) {
    let mut names: Vec<String> = snapshot
        .usages
        .iter()
        .filter(|usage| {
            usage.target.is_none()
                && (!usage.form.is_qualified()
                    || usage.evidence == RelationshipEvidence::ImportedCandidate)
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
        .saturating_add(16)
        .saturating_add(std::mem::size_of::<CompactFile>())
        .saturating_add(edge_count.saturating_mul(std::mem::size_of::<u32>()))
}

fn name_bytes(len: usize) -> usize {
    len.saturating_add(40)
}

pub(super) fn remove_file(index: &mut RelationshipIndex, path: &str) -> bool {
    let Some(file) = index.files.get(path).copied() else {
        return false;
    };
    let old_names: Vec<u32> = index.files.name_refs(&file).to_vec();
    let mut projected = index
        .retained_bytes
        .saturating_sub(file_bytes(path, old_names.len()));
    for &name_id in &old_names {
        index.names.remove_file(name_id, file.id);
        let remaining = index.names.dec_ref(name_id);
        if remaining == 0
            && let Some(len) = index.names.take(name_id)
        {
            projected = projected.saturating_sub(name_bytes(len));
        }
    }
    for key in super::super::path_index::path_index_keys(path) {
        let Some(key_id) = index.find_path_key(&key) else {
            continue;
        };
        index.path_keys.remove_file(key_id, file.id);
        let remaining = index.path_keys.dec_ref(key_id);
        if remaining == 0
            && let Some(len) = index.path_keys.take(key_id)
        {
            projected = projected.saturating_sub(name_bytes(len));
        }
    }
    let _ = index.files.remove(path);
    index.files.free_name_refs(file.name_start, file.name_len);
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
    let old = index.files.get(path).copied();
    let old_names: Vec<u32> = old
        .map(|file| index.files.name_refs(&file).to_vec())
        .unwrap_or_default();
    let path_keys = super::super::path_index::path_index_keys(path);
    let mut projected = projected_retained(index, path, old.is_some(), &old_names, names);
    if old.is_none() {
        for key in &path_keys {
            if index.find_path_key(key).is_none() {
                projected += name_bytes(key.len());
            }
        }
    }
    if projected > index.limits.max_retained_bytes {
        return Err(RelationshipError::RetainedBytesLimit);
    }
    let existing_ids: Vec<Option<u32>> =
        names.iter().map(|name| index.find_name_id(name)).collect();
    let mut kept_old = vec![false; old_names.len()];
    for id in existing_ids.iter().flatten() {
        if let Ok(position) = old_names.binary_search(id) {
            kept_old[position] = true;
        }
    }
    let file_id = if let Some(old) = &old {
        for (position, &name_id) in old_names.iter().enumerate() {
            if !kept_old[position] {
                index.names.remove_file(name_id, old.id);
                let _ = index.names.dec_ref(name_id);
            }
        }
        old.id
    } else {
        let id = index.next_id;
        index.next_id = index.next_id.saturating_add(1);
        id
    };
    for (position, &name_id) in old_names.iter().enumerate() {
        if !kept_old[position] && index.names.refs(name_id) == 0 {
            let _ = index.names.take(name_id);
        }
    }
    if let Some(old) = &old {
        index.files.free_name_refs(old.name_start, old.name_len);
    }
    let mut remote_names = Vec::with_capacity(names.len());
    for (name, existing) in names.iter().zip(existing_ids) {
        if let Some(name_id) = existing {
            if let Ok(position) = old_names.binary_search(&name_id)
                && kept_old[position]
            {
                remote_names.push(name_id);
                continue;
            }
            index.names.inc_ref(name_id);
            index.names.add_file(name_id, file_id);
            remote_names.push(name_id);
            continue;
        }
        let name_id = index.intern_name(name);
        index.names.inc_ref(name_id);
        index.names.add_file(name_id, file_id);
        remote_names.push(name_id);
    }
    remote_names.sort_unstable();
    remote_names.dedup();
    if old.is_none() {
        for key in &path_keys {
            let key_id = match index.find_path_key(key) {
                Some(key_id) => key_id,
                None => index.intern_path_key(key),
            };
            index.path_keys.inc_ref(key_id);
            index.path_keys.add_file(key_id, file_id);
        }
    }
    let (name_start, name_len) = index.files.alloc_name_refs(&remote_names);
    index.files.insert(
        path,
        CompactFile {
            id: file_id,
            language,
            revision,
            source_bytes: u32::try_from(source.len()).unwrap_or(u32::MAX),
            source_fingerprint: content_fingerprint(source),
            coverage_uncertain: metadata.coverage_uncertain,
            remote_usage_count: u32::try_from(metadata.usage_count).unwrap_or(u32::MAX),
            name_start,
            name_len,
        },
    );
    index.retained_bytes = projected;
    Ok(())
}

fn projected_retained(
    index: &RelationshipIndex,
    path: &str,
    had_old: bool,
    old_names: &[u32],
    new_names: &[String],
) -> usize {
    let mut projected = i128::try_from(index.retained_bytes).unwrap_or(i128::MAX);
    let mut old_counts: HashMap<u32, u32> = HashMap::new();
    if had_old {
        projected -= i128::try_from(file_bytes(path, old_names.len())).unwrap_or(0);
        for &name_id in old_names {
            *old_counts.entry(name_id).or_default() += 1;
        }
    }
    projected += i128::try_from(file_bytes(path, new_names.len())).unwrap_or(0);
    for name in new_names {
        if let Some(name_id) = index.find_name_id(name) {
            let old_refs = index.names.refs(name_id);
            let removed = old_counts.get(&name_id).copied().unwrap_or(0);
            let new_refs = old_refs.saturating_sub(removed).saturating_add(1);
            if old_refs == 0 && new_refs > 0 {
                projected += i128::try_from(name_bytes(name.len())).unwrap_or(0);
            } else if old_refs > 0 && new_refs == 0 {
                projected -= i128::try_from(name_bytes(name.len())).unwrap_or(0);
            }
        } else {
            projected += i128::try_from(name_bytes(name.len())).unwrap_or(0);
        }
    }
    for (name_id, count) in old_counts {
        let old_refs = index.names.refs(name_id);
        let new_refs = old_refs.saturating_sub(count);
        let old_name = index.names.name(name_id);
        let still_used = new_names
            .binary_search_by(|candidate| candidate.as_str().cmp(old_name))
            .is_ok();
        if new_refs == 0 && !still_used {
            projected -= i128::try_from(name_bytes(index.names.name_len(name_id))).unwrap_or(0);
        }
    }
    usize::try_from(projected.max(0)).unwrap_or(usize::MAX)
}

pub(super) fn cross_file(
    index: &RelationshipIndex,
    exclude_path: &str,
    delta: &RelationshipDelta,
    names: &[(&str, bool)],
    changed_snapshot: Option<&RelationshipSnapshot>,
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
        index.names.copy_files(name_id, &mut files_with_name);
    }
    files_with_name.sort_unstable_by(|left, right| {
        let left_path = index.files.path_of(*left);
        let right_path = index.files.path_of(*right);
        left_path.cmp(&right_path).then_with(|| left.cmp(right))
    });
    files_with_name.dedup();
    let wanted_set: BTreeSet<u32> = wanted.into_iter().collect();
    let mut affected = Vec::new();
    let mut truncated = false;
    'outer: for file_id in files_with_name {
        let Some(path) = index.files.path_of(file_id) else {
            continue;
        };
        if path == exclude_path {
            continue;
        }
        let Some(file) = index.files.get_by_id(file_id) else {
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
        let aliases = if delta.is_empty() {
            Vec::new()
        } else {
            collect_alias_mappings(
                path,
                file.language,
                &snapshot,
                exclude_path,
                changed_snapshot,
                &delta.changes,
            )
        };
        for usage in &snapshot.usages {
            let alias_kind = alias_change_kind(&aliases, &usage.name, usage.form);
            let direct = !usage.form.is_qualified()
                && index
                    .find_name_id(&usage.name)
                    .is_some_and(|name_id| wanted_set.contains(&name_id));
            if alias_kind.is_none() && !direct {
                continue;
            }
            if usage.target.is_some()
                || matches!(
                    usage.evidence,
                    RelationshipEvidence::SyntaxFact
                        | RelationshipEvidence::QualifiedCandidate
                        | RelationshipEvidence::LocalBinding
                )
            {
                continue;
            }
            if usage.form.is_qualified()
                && (alias_kind.is_none()
                    || usage.evidence != RelationshipEvidence::ImportedCandidate)
            {
                continue;
            }
            if affected.len() >= index.limits.max_affected_usages {
                truncated = true;
                break 'outer;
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
