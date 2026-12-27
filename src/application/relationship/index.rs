//! Compact cross-file relationship index for scale workspaces.
//!
//! The index retains only per-file cross-file name membership in inverted
//! buckets; usage positions are re-extracted lazily from the current source
//! when a live edit produces a bounded cross-file query. Same-document deltas
//! come from the old/new parsed outlines supplied by the live session. All
//! usage evidence remains lexical candidates, never semantic resolution.

use std::collections::BTreeMap;

use crate::language::Language;
use crate::outline::ParseResult;

use super::active_snapshot::ActiveSnapshot;
use super::extract;
use super::types::{
    RelationshipDelta, RelationshipError, RelationshipLimits, RelationshipUpdate,
    content_fingerprint,
};

mod active;
mod files;
mod names;
mod names_hash;
mod storage;

use files::FileTable;
use names::NameTable;
use storage::{StoredMetadata, compact_remote_names};

/// Context for a live relationship update: optional pre-edit source/outline
/// and the source provider used only by lazy bounded cross-file queries.
pub struct RelationshipUpdateContext<'a> {
    pub before: Option<(&'a str, &'a ParseResult)>,
    pub source_provider: &'a dyn Fn(&str) -> Option<String>,
}

pub struct RelationshipIndex {
    pub(super) limits: RelationshipLimits,
    pub(super) files: FileTable,
    pub(super) names: NameTable,
    pub(super) path_keys: NameTable,
    pub(super) next_id: u32,
    pub(super) retained_bytes: usize,
    /// Single most recently live-edited document snapshot used for conservative
    /// incremental updates; never populated by passive registration.
    pub(super) active: Option<(String, u64, ActiveSnapshot)>,
}

impl RelationshipIndex {
    #[must_use]
    pub fn new(limits: RelationshipLimits) -> Self {
        Self {
            limits,
            files: FileTable::new(),
            names: NameTable::new(),
            path_keys: NameTable::new(),
            next_id: 1,
            retained_bytes: 0,
            active: None,
        }
    }

    #[must_use]
    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    #[must_use]
    pub fn retained_bytes(&self) -> usize {
        self.retained_bytes
            .saturating_add(self.active_retained_bytes())
    }

    pub(super) fn active_retained_bytes(&self) -> usize {
        self.active.as_ref().map_or(0, |(path, _, snapshot)| {
            path.len()
                .saturating_add(16)
                .saturating_add(snapshot.retained_bytes())
        })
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
        self.names.len()
    }

    /// Paths whose indexed usage/declaration name set contains `name`,
    /// sorted and bounded. Used by live checks to locate candidate callers for
    /// member signature changes whose receiver is a typed local binding.
    #[must_use]
    pub fn files_using_name(&self, name: &str, limit: usize) -> Vec<String> {
        let Some(id) = self.names.find(name) else {
            return Vec::new();
        };
        let mut files = Vec::new();
        self.names.copy_files(id, &mut files);
        let mut paths: Vec<String> = files
            .into_iter()
            .filter_map(|file_id| self.files.path_of(file_id).map(str::to_owned))
            .collect();
        paths.sort();
        paths.dedup();
        paths.truncate(limit);
        paths
    }

    pub fn paths(&self) -> impl Iterator<Item = (&str, Language)> + '_ {
        self.files
            .entries()
            .filter(|(path, _)| !path.is_empty())
            .map(|(path, file)| (path, file.language))
    }

    /// Resolve import specifiers to workspace paths without scanning every
    /// indexed path. Candidate lookup is indexed by path stem/directory and
    /// verified by the same authoritative `import_resolves_to` rules.
    #[must_use]
    pub fn resolve_import_targets(
        &self,
        consumer_path: &str,
        language: Language,
        specifier: &str,
    ) -> Vec<(String, Language)> {
        let mut matches: BTreeMap<String, Language> = BTreeMap::new();
        if super::path_index::has_exact_relative_resolution(specifier, language)
            && let Some(candidates) =
                super::path_index::exact_relative_candidates(consumer_path, specifier, language)
        {
            for candidate in candidates {
                if candidate == consumer_path {
                    continue;
                }
                let Some(file) = self.files.get(&candidate) else {
                    continue;
                };
                if super::path_index::languages_compatible(language, file.language)
                    && super::resolve::import_resolves_to(
                        consumer_path,
                        specifier,
                        language,
                        &candidate,
                    )
                {
                    matches.insert(candidate, file.language);
                }
            }
            return matches.into_iter().collect();
        }
        let mut candidate_ids = Vec::new();
        for key in super::path_index::specifier_lookup_keys(consumer_path, specifier, language) {
            let Some(key_id) = self.path_keys.find(&key) else {
                continue;
            };
            self.path_keys.copy_files(key_id, &mut candidate_ids);
        }
        candidate_ids.sort_unstable();
        candidate_ids.dedup();
        for file_id in candidate_ids {
            let Some(file) = self.files.get_by_id(file_id) else {
                continue;
            };
            let Some(path) = self.files.path_of(file_id) else {
                continue;
            };
            if path == consumer_path
                || !super::path_index::languages_compatible(language, file.language)
                || !super::resolve::import_resolves_to(consumer_path, specifier, language, path)
            {
                continue;
            }
            matches.insert(path.to_owned(), file.language);
        }
        matches.into_iter().collect()
    }

    #[must_use]
    pub fn language(&self, path: &str) -> Option<Language> {
        self.files.get(path).map(|file| file.language)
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
        self.names.clear();
        self.path_keys.clear();
        self.next_id = 1;
        self.retained_bytes = 0;
        self.active = None;
    }

    pub fn remove(&mut self, path: &str) -> bool {
        if self
            .active
            .as_ref()
            .is_some_and(|(active, _, _)| active == path)
        {
            self.active = None;
        }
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
        )?;
        if self
            .active
            .as_ref()
            .is_some_and(|(active_path, _, _)| active_path == path)
        {
            self.active = None;
        }
        Ok(())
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
        if self.files.len() == 1
            && let Some((old_source, old_parsed)) = before
            && let Some(update) = self.try_incremental_active(
                path, language, revision, old_source, old_parsed, source, parsed,
            )
        {
            return Ok(update);
        }
        let existing = self.files.contains_key(path);
        if before.is_none() {
            let (snapshot, remote_names) =
                extract::active_snapshot(source, language, parsed, self.limits);
            let delta = if existing {
                RelationshipDelta {
                    coverage_uncertain: true,
                    ..RelationshipDelta::default()
                }
            } else {
                RelationshipDelta::default()
            };
            let coverage_uncertain = snapshot.coverage.truncated();
            let has_other_files = self.files.len() > usize::from(existing);
            let mut added_names: Vec<(&str, bool)> = Vec::new();
            if !existing && has_other_files {
                for index in 0..snapshot.declarations_len() {
                    if let Some(name) = snapshot.declaration_name(index, source) {
                        added_names.push((name, true));
                    }
                }
            }
            storage::replace_file(
                self,
                path,
                language,
                revision,
                source,
                &remote_names,
                StoredMetadata {
                    usage_count: snapshot.usage_count(),
                    coverage_uncertain,
                },
            )?;
            let (cross_file_affected, cross_file_truncated) = if added_names.is_empty() {
                (Vec::new(), false)
            } else {
                storage::cross_file(self, path, &delta, &added_names, None, source_provider)
            };
            let active_bytes = path
                .len()
                .saturating_add(16)
                .saturating_add(snapshot.retained_bytes());
            self.active = if self.retained_bytes.saturating_add(active_bytes)
                <= self.limits.max_retained_bytes
            {
                Some((path.to_owned(), revision, snapshot))
            } else {
                None
            };
            let cached_other_files = self.files.len().saturating_sub(1);
            return Ok(RelationshipUpdate {
                path: path.to_owned(),
                revision,
                changed: true,
                recomputed: true,
                delta,
                cross_file_affected,
                cross_file_truncated,
                cached_other_files,
            });
        }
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
            let after = extract::lexical_snapshot(source, language, parsed, self.limits);
            let stored_usage_count = after.usages.len();
            let delta = match before {
                Some((old_source, old_parsed)) => {
                    let old =
                        extract::lexical_snapshot(old_source, language, old_parsed, self.limits);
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
        let changed_snapshot = if declarations_unchanged {
            None
        } else {
            Some(&after_remote)
        };
        let (cross_file_affected, cross_file_truncated) = storage::cross_file(
            self,
            path,
            &delta,
            &cross_names,
            changed_snapshot,
            source_provider,
        );
        if !declarations_unchanged {
            self.active =
                ActiveSnapshot::from_snapshot(after_remote, source).and_then(|snapshot| {
                    let active_bytes = path
                        .len()
                        .saturating_add(16)
                        .saturating_add(snapshot.retained_bytes());
                    if self.retained_bytes.saturating_add(active_bytes)
                        <= self.limits.max_retained_bytes
                    {
                        Some((path.to_owned(), revision, snapshot))
                    } else {
                        None
                    }
                });
        } else {
            self.active = None;
        }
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
        self.names.find(name)
    }

    pub(super) fn intern_name(&mut self, name: &str) -> u32 {
        self.names.intern(name)
    }

    pub(super) fn find_path_key(&self, key: &str) -> Option<u32> {
        self.path_keys.find(key)
    }

    pub(super) fn intern_path_key(&mut self, key: &str) -> u32 {
        self.path_keys.intern(key)
    }
}
