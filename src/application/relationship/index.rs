//! Compact cross-file relationship index for scale workspaces.
//!
//! The index retains only per-file cross-file name membership in inverted
//! buckets; usage positions are re-extracted lazily from the current source
//! when a live edit produces a bounded cross-file query. Same-document deltas
//! come from the old/new parsed outlines supplied by the live session. All
//! usage evidence remains lexical candidates, never semantic resolution.

use std::collections::HashMap;

use crate::language::Language;
use crate::outline::ParseResult;

use super::extract;
use super::types::{
    RelationshipDelta, RelationshipError, RelationshipLimits, RelationshipUpdate,
    content_fingerprint, fnv1a,
};

mod storage;

use storage::{CompactFile, StoredMetadata, compact_remote_names};

/// Context for a live relationship update: optional pre-edit source/outline
/// and the source provider used only by lazy bounded cross-file queries.
pub struct RelationshipUpdateContext<'a> {
    pub before: Option<(&'a str, &'a ParseResult)>,
    pub source_provider: &'a dyn Fn(&str) -> Option<String>,
}

pub struct RelationshipIndex {
    pub(super) limits: RelationshipLimits,
    pub(super) files: std::collections::BTreeMap<String, CompactFile>,
    pub(super) paths_by_id: Vec<Option<String>>,
    pub(super) name_single: HashMap<u64, u32>,
    pub(super) name_multi: HashMap<u64, Vec<u32>>,
    pub(super) names: Vec<Option<Box<str>>>,
    pub(super) name_refs: Vec<u32>,
    pub(super) free_names: Vec<u32>,
    pub(super) by_name_single: HashMap<u32, u32>,
    pub(super) by_name_multi: HashMap<u32, Vec<u32>>,
    pub(super) next_id: u32,
    pub(super) retained_bytes: usize,
}

impl RelationshipIndex {
    #[must_use]
    pub fn new(limits: RelationshipLimits) -> Self {
        Self {
            limits,
            files: std::collections::BTreeMap::new(),
            paths_by_id: Vec::new(),
            name_single: HashMap::new(),
            name_multi: HashMap::new(),
            names: Vec::new(),
            name_refs: Vec::new(),
            free_names: Vec::new(),
            by_name_single: HashMap::new(),
            by_name_multi: HashMap::new(),
            next_id: 1,
            retained_bytes: 0,
        }
    }

    #[must_use]
    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    #[must_use]
    pub fn retained_bytes(&self) -> usize {
        self.retained_bytes
    }

    #[must_use]
    pub fn remote_usage_count(&self) -> usize {
        self.files
            .values()
            .map(|file| file.remote_usage_count as usize)
            .sum()
    }

    #[must_use]
    pub fn name_count(&self) -> usize {
        self.name_single.len() + self.name_multi.values().map(Vec::len).sum::<usize>()
    }

    #[must_use]
    pub fn revision(&self, path: &str) -> Option<u64> {
        self.files.get(path).map(|file| file.revision)
    }

    #[must_use]
    pub fn matches_source(&self, path: &str, source: &str) -> bool {
        self.files.get(path).is_some_and(|file| {
            file.source_bytes as usize == source.len()
                && file.source_fingerprint == content_fingerprint(source)
        })
    }

    pub fn clear(&mut self) {
        self.files.clear();
        self.paths_by_id.clear();
        self.name_single.clear();
        self.name_multi.clear();
        self.names.clear();
        self.name_refs.clear();
        self.free_names.clear();
        self.by_name_single.clear();
        self.by_name_multi.clear();
        self.next_id = 1;
        self.retained_bytes = 0;
    }

    pub fn remove(&mut self, path: &str) -> bool {
        storage::remove_file(self, path)
    }

    pub fn index_snapshot(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: &str,
    ) -> Result<(), RelationshipError> {
        self.index_snapshot_impl(path, language, revision, source, None)
    }

    pub fn index_snapshot_parsed(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: &str,
        parsed: &ParseResult,
    ) -> Result<(), RelationshipError> {
        self.index_snapshot_impl(path, language, revision, source, Some(parsed))
    }

    fn index_snapshot_impl(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: &str,
        parsed: Option<&ParseResult>,
    ) -> Result<(), RelationshipError> {
        storage::validate_path(path)?;
        if source.len() > self.limits.max_source_bytes {
            return Err(RelationshipError::SourceTooLarge);
        }
        if let Some(cached) = self.files.get(path) {
            if cached.language == language && self.matches_source(path, source) {
                if let Some(cached) = self.files.get_mut(path) {
                    cached.revision = revision;
                }
                return Ok(());
            }
        } else if self.files.len() >= self.limits.max_workspace_files {
            return Err(RelationshipError::FileLimit);
        }
        let (snapshot, indexed_usage_count) = match parsed {
            Some(parsed) => extract::remote_name_index(source, language, parsed, self.limits),
            None => {
                let parsed = crate::parse_outline(source, language)
                    .map_err(|_| RelationshipError::ParseFailure)?;
                extract::remote_name_index(source, language, &parsed, self.limits)
            }
        };
        let (names, _) = compact_remote_names(&snapshot);
        storage::replace_file(
            self,
            path,
            language,
            revision,
            source,
            &names,
            StoredMetadata {
                usage_count: indexed_usage_count,
                coverage_uncertain: snapshot.coverage.truncated(),
            },
        )
    }

    /// Active update used for live edits. `before` is the pre-edit source and
    /// parsed outline when available; lazy cross-file queries read candidate
    /// sources through `source_provider` and verify their cached fingerprints.
    pub fn upsert_active_parsed(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: &str,
        parsed: &ParseResult,
        context: RelationshipUpdateContext<'_>,
    ) -> Result<RelationshipUpdate, RelationshipError> {
        let RelationshipUpdateContext {
            before,
            source_provider,
        } = context;
        storage::validate_path(path)?;
        if source.len() > self.limits.max_source_bytes {
            return Err(RelationshipError::SourceTooLarge);
        }
        if let Some(cached) = self.files.get(path) {
            if cached.language == language && self.matches_source(path, source) {
                let cached_other_files = self.files.len().saturating_sub(1);
                if let Some(cached) = self.files.get_mut(path) {
                    cached.revision = revision;
                }
                return Ok(RelationshipUpdate {
                    path: path.to_owned(),
                    revision,
                    changed: false,
                    recomputed: false,
                    delta: RelationshipDelta::default(),
                    cross_file_affected: Vec::new(),
                    cross_file_truncated: false,
                    cached_other_files,
                });
            }
        } else if self.files.len() >= self.limits.max_workspace_files {
            return Err(RelationshipError::FileLimit);
        }
        let existing = self.files.contains_key(path);
        let declarations_unchanged = before.is_some_and(|(old_source, old_parsed)| {
            old_parsed.declarations == parsed.declarations
                && old_parsed
                    .declarations
                    .iter()
                    .zip(&parsed.declarations)
                    .all(|(old, new)| {
                        old.name.text(old_source) == new.name.text(source)
                            && old.signature.text(old_source) == new.signature.text(source)
                    })
        });
        let trivia_suffix = declarations_unchanged
            && before.is_some_and(|(old_source, old_parsed)| {
                self.files.get(path).is_some_and(|cached| {
                    cached.language == language
                        && cached.source_bytes as usize == old_source.len()
                        && cached.source_fingerprint == content_fingerprint(old_source)
                }) && super::trivia_only_tail_change(old_source, source, language)
                    && !old_parsed.diagnostics.is_empty() == !parsed.diagnostics.is_empty()
            });
        if trivia_suffix {
            let coverage_uncertain = self
                .files
                .get(path)
                .is_some_and(|cached| cached.coverage_uncertain)
                || before.is_some_and(|(_, old_parsed)| !old_parsed.diagnostics.is_empty());
            if let Some(cached) = self.files.get_mut(path) {
                cached.revision = revision;
                cached.source_bytes = u32::try_from(source.len()).unwrap_or(u32::MAX);
                cached.source_fingerprint = content_fingerprint(source);
            }
            return Ok(RelationshipUpdate {
                path: path.to_owned(),
                revision,
                changed: true,
                recomputed: false,
                delta: RelationshipDelta {
                    coverage_uncertain,
                    ..RelationshipDelta::default()
                },
                cross_file_affected: Vec::new(),
                cross_file_truncated: false,
                cached_other_files: self.files.len().saturating_sub(1),
            });
        }
        let (after_remote, delta, stored_usage_count) = if declarations_unchanged {
            let (after, indexed_usage_count) =
                extract::remote_name_index(source, language, parsed, self.limits);
            let before_diagnostics =
                before.is_some_and(|(_, old_parsed)| !old_parsed.diagnostics.is_empty());
            let delta = RelationshipDelta {
                coverage_uncertain: before_diagnostics
                    || !after.coverage.lexical_usages
                    || after.coverage.truncated(),
                ..RelationshipDelta::default()
            };
            (after, delta, indexed_usage_count)
        } else {
            let after = extract::snapshot(source, language, parsed, self.limits);
            let stored_usage_count = after.usages.len();
            let delta = match before {
                Some((old_source, old_parsed)) => {
                    let old = extract::snapshot(old_source, language, old_parsed, self.limits);
                    super::delta::delta_between(&old, &after, self.limits)
                }
                None if !existing => RelationshipDelta::default(),
                None => RelationshipDelta {
                    coverage_uncertain: true,
                    ..RelationshipDelta::default()
                },
            };
            (after, delta, stored_usage_count)
        };
        let (names, _usage_count) = compact_remote_names(&after_remote);
        storage::replace_file(
            self,
            path,
            language,
            revision,
            source,
            &names,
            StoredMetadata {
                usage_count: stored_usage_count,
                coverage_uncertain: after_remote.coverage.truncated(),
            },
        )?;
        let added_names: Vec<(&str, bool)> = if !existing {
            after_remote
                .declarations
                .iter()
                .map(|declaration| (declaration.name.as_str(), true))
                .collect()
        } else {
            Vec::new()
        };
        let cross_names: Vec<(&str, bool)> = if delta.is_empty() {
            added_names
        } else {
            delta
                .changes
                .iter()
                .map(|change| {
                    (
                        change.name.as_str(),
                        change.kind == super::types::RelationshipChangeKind::Added,
                    )
                })
                .collect()
        };
        let (cross_file_affected, cross_file_truncated) =
            storage::cross_file(self, path, &delta, &cross_names, source_provider);
        let cached_other_files = self.files.len().saturating_sub(1);
        Ok(RelationshipUpdate {
            path: path.to_owned(),
            revision,
            changed: true,
            recomputed: true,
            delta,
            cross_file_affected,
            cross_file_truncated,
            cached_other_files,
        })
    }

    pub(super) fn find_name_id(&self, name: &str) -> Option<u32> {
        let hash = fnv1a(name);
        if let Some(id) = self.name_single.get(&hash).copied() {
            return self
                .names
                .get(id as usize)
                .and_then(Option::as_deref)
                .is_some_and(|existing| existing == name)
                .then_some(id);
        }
        self.name_multi.get(&hash)?.iter().copied().find(|id| {
            self.names
                .get(*id as usize)
                .and_then(Option::as_deref)
                .is_some_and(|existing| existing == name)
        })
    }

    pub(super) fn intern_name(&mut self, name: &str) -> u32 {
        if let Some(id) = self.find_name_id(name) {
            return id;
        }
        let owned: Box<str> = name.into();
        let id = if let Some(id) = self.free_names.pop() {
            self.names[id as usize] = Some(owned);
            id
        } else {
            let id = self.names.len() as u32;
            self.names.push(Some(owned));
            self.name_refs.push(0);
            id
        };
        let hash = fnv1a(name);
        if let Some(ids) = self.name_multi.get_mut(&hash) {
            ids.push(id);
        } else if let Some(existing) = self.name_single.remove(&hash) {
            self.name_multi.insert(hash, vec![existing, id]);
        } else {
            self.name_single.insert(hash, id);
        }
        id
    }

    pub(super) fn take_name(&mut self, id: u32) -> Option<Box<str>> {
        let name = self.names.get_mut(id as usize)?.take()?;
        let hash = fnv1a(&name);
        if self.name_single.get(&hash) == Some(&id) {
            self.name_single.remove(&hash);
        } else if let Some(ids) = self.name_multi.get_mut(&hash) {
            ids.retain(|existing| *existing != id);
            if ids.len() == 1 {
                let only = ids[0];
                self.name_multi.remove(&hash);
                self.name_single.insert(hash, only);
            } else if ids.is_empty() {
                self.name_multi.remove(&hash);
            }
        }
        self.free_names.push(id);
        Some(name)
    }

    pub(super) fn add_by_name_file(&mut self, name_id: u32, file_id: u32) {
        if let Some(files) = self.by_name_multi.get_mut(&name_id) {
            files.push(file_id);
        } else if let Some(existing) = self.by_name_single.remove(&name_id) {
            self.by_name_multi.insert(name_id, vec![existing, file_id]);
        } else {
            self.by_name_single.insert(name_id, file_id);
        }
    }

    pub(super) fn remove_by_name_file(&mut self, name_id: u32, file_id: u32) {
        if self.by_name_single.get(&name_id) == Some(&file_id) {
            self.by_name_single.remove(&name_id);
        } else if let Some(files) = self.by_name_multi.get_mut(&name_id) {
            files.retain(|existing| *existing != file_id);
            if files.len() == 1 {
                let only = files[0];
                self.by_name_multi.remove(&name_id);
                self.by_name_single.insert(name_id, only);
            } else if files.is_empty() {
                self.by_name_multi.remove(&name_id);
            }
        }
    }

    pub(super) fn copy_by_name_files(&self, name_id: u32, output: &mut Vec<u32>) {
        if let Some(file_id) = self.by_name_single.get(&name_id) {
            output.push(*file_id);
        } else if let Some(files) = self.by_name_multi.get(&name_id) {
            output.extend(files.iter().copied());
        }
    }
}
