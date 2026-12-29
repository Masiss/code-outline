//! Verified source identity and passive snapshot indexing methods.

use crate::application::source_identity::{SourceIdentity, VerifiedSource};
use crate::language::Language;
use crate::outline::ParseResult;

use super::super::extract;
use super::super::types::RelationshipError;
use super::RelationshipIndex;
use super::storage::{self, StoredMetadata, compact_remote_names};

impl RelationshipIndex {
    #[must_use]
    pub fn matches_source(&self, path: &str, source: &str) -> bool {
        self.matches_source_verified(path, VerifiedSource::new(source))
    }

    #[must_use]
    pub fn matches_source_verified(&self, path: &str, source: VerifiedSource<'_>) -> bool {
        self.matches_identity(path, source.identity())
    }

    fn matches_identity(&self, path: &str, source_identity: SourceIdentity) -> bool {
        self.files.get(path).is_some_and(|file| {
            file.source_bytes == source_identity.byte_len()
                && file.source_fingerprint == source_identity.fingerprint()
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
        let source = VerifiedSource::new(source);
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
        let source = VerifiedSource::new(source);
        self.index_snapshot_impl(path, language, revision, source, Some(parsed))
    }

    pub fn index_snapshot_verified(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: VerifiedSource<'_>,
    ) -> Result<(), RelationshipError> {
        self.index_snapshot_impl(path, language, revision, source, None)
    }

    pub fn index_snapshot_parsed_verified(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: VerifiedSource<'_>,
        parsed: &ParseResult,
    ) -> Result<(), RelationshipError> {
        self.index_snapshot_impl(path, language, revision, source, Some(parsed))
    }

    fn index_snapshot_impl(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: VerifiedSource<'_>,
        parsed: Option<&ParseResult>,
    ) -> Result<(), RelationshipError> {
        storage::validate_path(path)?;
        let source_text = source.as_str();
        let source_identity = source.identity();
        if source_text.len() > self.limits.max_source_bytes {
            return Err(RelationshipError::SourceTooLarge);
        }
        if let Some(cached) = self.files.get(path) {
            if cached.language == language
                && self.matches_source_verified(path, source)
                && parsed.is_none_or(|parsed| {
                    cached.coverage_uncertain == parsed.is_coverage_uncertain()
                })
            {
                if let Some(cached) = self.files.get_mut(path) {
                    cached.revision = revision;
                }
                return Ok(());
            }
        } else if self.files.len() >= self.limits.max_workspace_files {
            return Err(RelationshipError::FileLimit);
        }
        let (snapshot, indexed_usage_count) = match parsed {
            Some(parsed) => extract::remote_name_index(source_text, language, parsed, self.limits),
            None => {
                let parsed = crate::parse_outline(source_text, language)
                    .map_err(|_| RelationshipError::ParseFailure)?;
                extract::remote_name_index(source_text, language, &parsed, self.limits)
            }
        };
        let (names, _) = compact_remote_names(&snapshot);
        storage::replace_file(
            self,
            path,
            language,
            revision,
            source_text,
            &names,
            StoredMetadata {
                usage_count: indexed_usage_count,
                coverage_uncertain: snapshot.coverage.truncated(),
                source_fingerprint: source_identity.fingerprint(),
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
}
