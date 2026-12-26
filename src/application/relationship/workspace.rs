//! Bounded per-document relationship cache with revision-aware reuse.
//! One document's snapshot is recomputed on change; unchanged snapshots are
//! reused and cross-file impact is limited to cached other snapshots.

use std::collections::BTreeMap;

use crate::language::Language;
use crate::parse_outline;

use super::delta::delta_between;
use super::extract;
use super::resolve::{alias_change_kind, collect_alias_mappings};
use super::types::{
    CrossFileAffectedUsage, RelationshipDelta, RelationshipError, RelationshipLimits,
    RelationshipSnapshot, RelationshipUpdate,
};

mod active;
mod checks;
pub(super) mod incremental;
mod knowledge;

use knowledge::WorkspaceKnowledge;

pub const MAX_RELATIONSHIP_SOURCE_BYTES: usize = 1024 * 1024;

struct Cached {
    language: Language,
    revision: u64,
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
        self.snapshots
            .get(path)
            .is_some_and(|cached| cached.snapshot.matches_source(source))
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
        validate_path(path)?;
        if source.len() > self.limits.max_source_bytes {
            return Err(RelationshipError::SourceTooLarge);
        }
        if let Some(cached) = self.snapshots.get(path) {
            if cached.language == language && cached.snapshot.matches_source(source) {
                if let Some(cached) = self.snapshots.get_mut(path) {
                    cached.revision = revision;
                }
                return Ok(());
            }
        } else if self.snapshots.len() >= self.limits.max_workspace_files {
            return Err(RelationshipError::FileLimit);
        }
        let after = Self::build_snapshot(language, source, self.limits)?;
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
        validate_path(path)?;
        if source.len() > self.limits.max_source_bytes {
            return Err(RelationshipError::SourceTooLarge);
        }
        if let Some(cached) = self.snapshots.get(path) {
            if cached.language == language && cached.snapshot.matches_source(source) {
                if let Some(cached) = self.snapshots.get_mut(path) {
                    cached.revision = revision;
                }
                return Ok(());
            }
        } else if self.snapshots.len() >= self.limits.max_workspace_files {
            return Err(RelationshipError::FileLimit);
        }
        let after = extract::snapshot(source, language, parsed, self.limits);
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
        validate_path(path)?;
        if source.len() > self.limits.max_source_bytes {
            return Err(RelationshipError::SourceTooLarge);
        }
        if let Some(cached) = self.snapshots.get(path) {
            if cached.language == language && cached.snapshot.matches_source(source) {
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
        let parsed =
            parse_outline(source, language).map_err(|_| RelationshipError::ParseFailure)?;
        self.upsert_parsed_checked(path, language, revision, source, &parsed)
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
        validate_path(path)?;
        if source.len() > self.limits.max_source_bytes {
            return Err(RelationshipError::SourceTooLarge);
        }
        if let Some(cached) = self.snapshots.get(path) {
            if cached.language == language && cached.snapshot.matches_source(source) {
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
        source: &str,
        parsed: &crate::outline::ParseResult,
    ) -> Result<RelationshipUpdate, RelationshipError> {
        let after = extract::snapshot(source, language, parsed, self.limits);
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
        let mut cross_file_affected = Vec::new();
        let mut cross_file_truncated = false;
        let added_names: Vec<(&str, bool)> = if is_new {
            after
                .declarations
                .iter()
                .map(|declaration| (declaration.name.as_str(), true))
                .collect()
        } else {
            Vec::new()
        };
        if !delta.is_empty() || !added_names.is_empty() {
            let names: Vec<(&str, bool)> = if delta.is_empty() {
                added_names.clone()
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
            let synthetic_changes: Vec<super::types::RelationshipChange> = if delta.is_empty() {
                added_names
                    .iter()
                    .map(|(name, _)| super::types::RelationshipChange {
                        kind: super::types::RelationshipChangeKind::Added,
                        name: (*name).to_owned(),
                        new_name: None,
                        before: None,
                        after: None,
                        evidence: super::types::RelationshipEvidence::SyntaxFact,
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
            let candidates = self.knowledge.cross_file_candidates(
                path,
                &names
                    .iter()
                    .map(|(name, added)| (*name, *added))
                    .collect::<Vec<_>>(),
            );
            for other_path in &candidates {
                let Some(cached) = self.snapshots.get(other_path) else {
                    continue;
                };
                let aliases = collect_alias_mappings(
                    other_path,
                    cached.language,
                    &cached.snapshot,
                    path,
                    Some(&after),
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
                            || usage.evidence
                                != super::types::RelationshipEvidence::ImportedCandidate)
                    {
                        continue;
                    }
                    if matches!(
                        usage.evidence,
                        super::types::RelationshipEvidence::SyntaxFact
                            | super::types::RelationshipEvidence::QualifiedCandidate
                            | super::types::RelationshipEvidence::LocalBinding
                    ) {
                        continue;
                    }
                    if cross_file_affected.len() >= self.limits.max_affected_usages {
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
                                super::types::RelationshipChangeKind::Added
                            } else {
                                super::types::RelationshipChangeKind::Removed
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
        }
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
