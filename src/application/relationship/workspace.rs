//! Bounded per-document relationship cache with revision-aware reuse.
//! One document's snapshot is recomputed on change; unchanged snapshots are
//! reused and cross-file impact is limited to cached other snapshots.

use std::collections::BTreeMap;

use crate::application::source_identity::{SourceIdentity, VerifiedSource};
use crate::language::Language;
use crate::parse_outline;

use super::delta::delta_between;
use super::extract;
use super::types::{
    RelationshipDelta, RelationshipError, RelationshipLimits, RelationshipSnapshot,
    RelationshipUpdate,
};

mod active;
mod checks;
mod impact;
pub(super) mod incremental;
mod knowledge;

use knowledge::WorkspaceKnowledge;

pub const MAX_RELATIONSHIP_SOURCE_BYTES: usize = 1024 * 1024;

struct Cached {
    language: Language,
    revision: u64,
    source_identity: SourceIdentity,
    snapshot: RelationshipSnapshot,
}

/// Request-driven relationship workspace. No source text, syntax trees or
/// workspace-wide persistent relationship graph are stored.
pub struct RelationshipWorkspace {
    limits: RelationshipLimits,
    snapshots: BTreeMap<String, Cached>,
    knowledge: WorkspaceKnowledge,
    retained_bytes: usize,
}

impl RelationshipWorkspace {
    #[must_use]
    pub fn new(limits: RelationshipLimits) -> Self {
        Self {
            limits,
            snapshots: BTreeMap::new(),
            knowledge: WorkspaceKnowledge::default(),
            retained_bytes: 0,
        }
    }

    #[must_use]
    pub const fn limits(&self) -> RelationshipLimits {
        self.limits
    }

    #[must_use]
    pub fn file_count(&self) -> usize {
        self.snapshots.len()
    }

    #[must_use]
    pub const fn retained_bytes(&self) -> usize {
        self.retained_bytes
    }

    #[must_use]
    pub fn snapshot(&self, path: &str) -> Option<&RelationshipSnapshot> {
        self.snapshots.get(path).map(|cached| &cached.snapshot)
    }

    /// Bounded resolution target paths used when checking `path`.
    #[must_use]
    pub fn resolution_scope(&self, path: &str) -> Option<Vec<String>> {
        let cached = self.snapshots.get(path)?;
        Some(
            self.knowledge
                .scoped_target_paths(path, &cached.snapshot, &self.snapshots),
        )
    }

    #[must_use]
    pub fn revision(&self, path: &str) -> Option<u64> {
        self.snapshots.get(path).map(|cached| cached.revision)
    }

    #[must_use]
    pub fn matches_source(&self, path: &str, source: &str) -> bool {
        self.matches_source_verified(path, VerifiedSource::new(source))
    }

    #[must_use]
    pub fn matches_source_verified(&self, path: &str, source: VerifiedSource<'_>) -> bool {
        self.snapshots
            .get(path)
            .is_some_and(|cached| cached.source_identity == source.identity())
    }

    pub fn remove(&mut self, path: &str) -> bool {
        let Some(cached) = self.snapshots.remove(path) else {
            return false;
        };
        self.retained_bytes = self
            .retained_bytes
            .saturating_sub(cached.snapshot.retained_bytes());
        self.knowledge.remove_path(path);
        true
    }

    pub fn clear(&mut self) {
        self.snapshots.clear();
        self.knowledge.clear();
        self.retained_bytes = 0;
    }

    /// Store or refresh a snapshot during background indexing without
    /// computing a delta or scanning other cached files for impact. Returns
    /// `Ok(())` without recomputation when language and source already match.
    pub fn index_snapshot(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: &str,
    ) -> Result<(), RelationshipError> {
        self.index_snapshot_verified(path, language, revision, VerifiedSource::new(source))
    }

    pub fn index_snapshot_verified(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: VerifiedSource<'_>,
    ) -> Result<(), RelationshipError> {
        let text = source.as_str();
        validate_path(path)?;
        if text.len() > self.limits.max_source_bytes {
            return Err(RelationshipError::SourceTooLarge);
        }
        if let Some(cached) = self.snapshots.get(path) {
            if cached.language == language && cached.source_identity == source.identity() {
                if let Some(cached) = self.snapshots.get_mut(path) {
                    cached.revision = revision;
                }
                return Ok(());
            }
        } else if self.snapshots.len() >= self.limits.max_workspace_files {
            return Err(RelationshipError::FileLimit);
        }
        let after = Self::build_snapshot(language, text, self.limits)?;
        let after_bytes = after.retained_bytes();
        let previous_bytes = self
            .snapshots
            .get(path)
            .map(|cached| cached.snapshot.retained_bytes())
            .unwrap_or(0);
        let projected = self
            .retained_bytes
            .saturating_sub(previous_bytes)
            .saturating_add(after_bytes);
        if projected > self.limits.max_retained_bytes {
            return Err(RelationshipError::RetainedBytesLimit);
        }
        self.retained_bytes = projected;
        self.knowledge.replace_file(path, language, &after);
        self.snapshots.insert(
            path.to_owned(),
            Cached {
                language,
                revision,
                source_identity: source.identity(),
                snapshot: after,
            },
        );
        Ok(())
    }

    /// Passive snapshot refresh using an already parsed outline.
    pub fn index_snapshot_parsed(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: &str,
        parsed: &crate::outline::ParseResult,
    ) -> Result<(), RelationshipError> {
        self.index_snapshot_parsed_verified(
            path,
            language,
            revision,
            VerifiedSource::new(source),
            parsed,
        )
    }

    pub fn index_snapshot_parsed_verified(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: VerifiedSource<'_>,
        parsed: &crate::outline::ParseResult,
    ) -> Result<(), RelationshipError> {
        let text = source.as_str();
        validate_path(path)?;
        if text.len() > self.limits.max_source_bytes {
            return Err(RelationshipError::SourceTooLarge);
        }
        if let Some(cached) = self.snapshots.get(path) {
            if cached.language == language && cached.source_identity == source.identity() {
                if let Some(cached) = self.snapshots.get_mut(path) {
                    cached.revision = revision;
                }
                return Ok(());
            }
        } else if self.snapshots.len() >= self.limits.max_workspace_files {
            return Err(RelationshipError::FileLimit);
        }
        let after = extract::snapshot(text, language, parsed, self.limits);
        let after_bytes = after.retained_bytes();
        let previous_bytes = self
            .snapshots
            .get(path)
            .map(|cached| cached.snapshot.retained_bytes())
            .unwrap_or(0);
        let projected = self
            .retained_bytes
            .saturating_sub(previous_bytes)
            .saturating_add(after_bytes);
        if projected > self.limits.max_retained_bytes {
            return Err(RelationshipError::RetainedBytesLimit);
        }
        self.retained_bytes = projected;
        self.knowledge.replace_file(path, language, &after);
        self.snapshots.insert(
            path.to_owned(),
            Cached {
                language,
                revision,
                source_identity: source.identity(),
                snapshot: after,
            },
        );
        Ok(())
    }

    fn build_snapshot(
        language: Language,
        source: &str,
        limits: RelationshipLimits,
    ) -> Result<RelationshipSnapshot, RelationshipError> {
        let parsed =
            parse_outline(source, language).map_err(|_| RelationshipError::ParseFailure)?;
        Ok(extract::snapshot(source, language, &parsed, limits))
    }

    /// Recompute only this source. Unchanged cached source is reused; a
    /// changed source compares against the cached prior snapshot and consults
    /// other cached snapshots for bounded cross-file usage candidates. A new
    /// source is compared against an empty prior snapshot so added
    /// declarations can impact unresolved usages in already cached files.
    pub fn upsert(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: &str,
    ) -> Result<RelationshipUpdate, RelationshipError> {
        self.upsert_verified(path, language, revision, VerifiedSource::new(source))
    }

    pub fn upsert_verified(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: VerifiedSource<'_>,
    ) -> Result<RelationshipUpdate, RelationshipError> {
        let text = source.as_str();
        validate_path(path)?;
        if text.len() > self.limits.max_source_bytes {
            return Err(RelationshipError::SourceTooLarge);
        }
        if let Some(cached) = self.snapshots.get(path) {
            if cached.language == language && cached.source_identity == source.identity() {
                let cached_other_files = self.snapshots.len().saturating_sub(1);
                if let Some(cached) = self.snapshots.get_mut(path) {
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
        } else if self.snapshots.len() >= self.limits.max_workspace_files {
            return Err(RelationshipError::FileLimit);
        }
        let parsed = parse_outline(text, language).map_err(|_| RelationshipError::ParseFailure)?;
        self.upsert_parsed_checked(path, language, revision, source, &parsed)
    }

    /// Upsert using a parsed outline bound to its source/language.
    pub fn upsert_bound_parsed(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: &str,
        bound: crate::application::types::SourceBoundOutline<'_>,
    ) -> Result<RelationshipUpdate, RelationshipError> {
        self.upsert_bound_parsed_verified(
            path,
            language,
            revision,
            VerifiedSource::new(source),
            bound,
        )
    }

    pub fn upsert_bound_parsed_verified(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: VerifiedSource<'_>,
        bound: crate::application::types::SourceBoundOutline<'_>,
    ) -> Result<RelationshipUpdate, RelationshipError> {
        if !bound.matches_verified(language, source) {
            return Err(RelationshipError::ParseFailure);
        }
        self.upsert_parsed_verified(path, language, revision, source, bound.parsed())
    }

    /// Recompute using an already parsed outline to avoid redundant parsing.
    pub fn upsert_parsed(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: &str,
        parsed: &crate::outline::ParseResult,
    ) -> Result<RelationshipUpdate, RelationshipError> {
        self.upsert_parsed_verified(
            path,
            language,
            revision,
            VerifiedSource::new(source),
            parsed,
        )
    }

    pub fn upsert_parsed_verified(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: VerifiedSource<'_>,
        parsed: &crate::outline::ParseResult,
    ) -> Result<RelationshipUpdate, RelationshipError> {
        let text = source.as_str();
        validate_path(path)?;
        if text.len() > self.limits.max_source_bytes {
            return Err(RelationshipError::SourceTooLarge);
        }
        if let Some(cached) = self.snapshots.get(path) {
            if cached.language == language
                && cached.source_identity == source.identity()
                && cached.snapshot.coverage.parse_uncertain == parsed.is_coverage_uncertain()
                && extract::declarations_match_parsed(&cached.snapshot, text, language, parsed)
            {
                let cached_other_files = self.snapshots.len().saturating_sub(1);
                if let Some(cached) = self.snapshots.get_mut(path) {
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
        } else if self.snapshots.len() >= self.limits.max_workspace_files {
            return Err(RelationshipError::FileLimit);
        }
        self.upsert_parsed_checked(path, language, revision, source, parsed)
    }

    fn upsert_parsed_checked(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: VerifiedSource<'_>,
        parsed: &crate::outline::ParseResult,
    ) -> Result<RelationshipUpdate, RelationshipError> {
        let text = source.as_str();
        let after = extract::snapshot(text, language, parsed, self.limits);
        let after_bytes = after.retained_bytes();
        let previous_bytes = self
            .snapshots
            .get(path)
            .map(|cached| cached.snapshot.retained_bytes())
            .unwrap_or(0);
        let projected = self
            .retained_bytes
            .saturating_sub(previous_bytes)
            .saturating_add(after_bytes);
        if projected > self.limits.max_retained_bytes {
            return Err(RelationshipError::RetainedBytesLimit);
        }
        let existing = self.snapshots.get(path);
        let is_new = existing.is_none();
        let delta = existing
            .map(|cached| delta_between(&cached.snapshot, &after, self.limits))
            .unwrap_or_default();
        let added_names: Vec<(&str, bool)> = if is_new {
            after
                .declarations
                .iter()
                .map(|declaration| (declaration.name.as_str(), true))
                .collect()
        } else {
            Vec::new()
        };
        let (cross_file_affected, cross_file_truncated) = impact::cross_file_affected(
            &self.knowledge,
            &self.snapshots,
            path,
            &after,
            &delta,
            &added_names,
            self.limits,
        );
        let cached_other_files = self
            .snapshots
            .len()
            .saturating_sub(usize::from(existing.is_some()));
        self.retained_bytes = projected;
        self.knowledge.replace_file(path, language, &after);
        self.snapshots.insert(
            path.to_owned(),
            Cached {
                language,
                revision,
                source_identity: source.identity(),
                snapshot: after,
            },
        );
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
}

fn validate_path(path: &str) -> Result<(), RelationshipError> {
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
