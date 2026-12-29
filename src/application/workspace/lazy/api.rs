//! Public index-compatible update/query support for the lazy workspace index.

use super::super::types::{
    FileRevision, IndexOutcome, IndexRejection, IndexStats, ScopeFrame, UnindexedFile,
    WorkspaceContext, WorkspaceError, WorkspacePath, WorkspaceRevision,
};
use super::SourceBackedWorkspaceIndex;
use crate::application::source_identity::VerifiedSource;
use crate::application::types::{ByteRange, truncate_utf8};
use crate::language::Language;
use std::sync::Arc;

impl SourceBackedWorkspaceIndex {
    pub fn upsert(
        &mut self,
        path: &str,
        language: Language,
        source: &str,
    ) -> Result<IndexOutcome, WorkspaceError> {
        self.upsert_verified(path, language, VerifiedSource::new(source))
    }

    pub fn upsert_verified(
        &mut self,
        path: &str,
        language: Language,
        source: VerifiedSource<'_>,
    ) -> Result<IndexOutcome, WorkspaceError> {
        if source.as_str().len() > self.limits.max_source_bytes_per_file {
            return self.install_rejected(path, IndexRejection::SourceLimit);
        }
        match crate::parse_outline(source.as_str(), language) {
            Ok(parsed) => self.upsert_parsed_verified(path, language, source, &parsed),
            Err(_) => self.install_rejected(path, IndexRejection::ParseFailure),
        }
    }

    pub fn upsert_bound_parsed(
        &mut self,
        path: &str,
        language: Language,
        source: &str,
        bound: crate::application::types::SourceBoundOutline<'_>,
    ) -> Result<IndexOutcome, WorkspaceError> {
        self.upsert_bound_parsed_verified(path, language, VerifiedSource::new(source), bound)
    }

    pub fn upsert_bound_parsed_verified(
        &mut self,
        path: &str,
        language: Language,
        source: VerifiedSource<'_>,
        bound: crate::application::types::SourceBoundOutline<'_>,
    ) -> Result<IndexOutcome, WorkspaceError> {
        if !bound.matches_verified(language, source) {
            return Err(WorkspaceError::SourceMismatch);
        }
        self.upsert_parsed_verified(path, language, source, bound.parsed())
    }

    pub fn upsert_bound_parsed_incremental(
        &mut self,
        path: &str,
        language: Language,
        source: &str,
        bound: crate::application::types::SourceBoundOutline<'_>,
        before_source: &str,
        before_parsed: &crate::outline::ParseResult,
    ) -> Result<Option<IndexOutcome>, WorkspaceError> {
        self.upsert_bound_parsed_incremental_verified(
            path,
            language,
            VerifiedSource::new(source),
            bound,
            before_source,
            before_parsed,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_bound_parsed_incremental_verified(
        &mut self,
        path: &str,
        language: Language,
        source: VerifiedSource<'_>,
        bound: crate::application::types::SourceBoundOutline<'_>,
        before_source: &str,
        before_parsed: &crate::outline::ParseResult,
    ) -> Result<Option<IndexOutcome>, WorkspaceError> {
        if !bound.matches_verified(language, source) {
            return Err(WorkspaceError::SourceMismatch);
        }
        self.upsert_parsed_incremental_verified(
            path,
            language,
            source,
            bound.parsed(),
            before_source,
            before_parsed,
        )
    }

    pub fn clear(&mut self) -> Result<(), WorkspaceError> {
        self.files.clear();
        self.path_arena.clear();
        self.path_spans.clear();
        self.path_hashes.clear();
        self.path_ids.clear();
        self.path_occupied = 0;
        self.refs.clear();
        self.wide_refs.clear();
        self.qual_refs.clear();
        self.pending_refs.clear();
        self.pending_wide_refs.clear();
        self.pending_qual_refs.clear();
        self.dirty_files.clear();
        self.finalized = false;
        self.rejected.clear();
        self.rejected_files = 0;
        self.rejected_at_file_limit = 0;
        self.declarations = 0;
        self.uncertain_files = 0;
        self.cache.clear();
        self.cache_order.clear();
        self.cache_bytes = 0;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn registered_paths(&self, limit: usize) -> (Vec<WorkspacePath>, bool) {
        let mut paths = Vec::new();
        for id in 1..self.path_spans.len() {
            let present = self.files.get(id).is_some_and(Option::is_some)
                || self.rejected.contains_key(&(id as u32));
            if !present {
                continue;
            }
            if let Some(path) = self.stored_path(id)
                && let Ok(path) = WorkspacePath::new(path)
            {
                paths.push(path);
            }
        }
        paths.sort();
        let truncated = paths.len() > limit;
        paths.truncate(limit);
        (paths, truncated)
    }

    pub fn unindexed_files(&self, limit: usize) -> (Vec<UnindexedFile>, bool) {
        let mut files = Vec::new();
        for (&id, (_, reason)) in &self.rejected {
            if let Some(path) = self.stored_path(id as usize)
                && let Ok(path) = WorkspacePath::new(path)
            {
                files.push(UnindexedFile {
                    path,
                    reason: *reason,
                });
            }
        }
        files.sort_by(|left, right| left.path.cmp(&right.path));
        let truncated = files.len() > limit;
        files.truncate(limit);
        (files, truncated)
    }

    pub fn rejection_reason(&self, path: &str) -> Option<IndexRejection> {
        let path = WorkspacePath::new(path).ok()?;
        let id = self.find_path(path.as_str())?;
        self.rejected.get(&id).map(|(_, reason)| *reason)
    }

    pub fn file_revision(&self, path: &str) -> Option<FileRevision> {
        let path = WorkspacePath::new(path).ok()?;
        let id = self.find_path(path.as_str())?;
        if let Some(file) = self.files.get(id as usize).and_then(Option::as_ref) {
            return Some(FileRevision(file.revision));
        }
        self.rejected
            .get(&id)
            .map(|(revision, _)| FileRevision(*revision))
    }

    pub fn stats(&self) -> IndexStats {
        let indexed_files = self.files.iter().filter(|entry| entry.is_some()).count();
        IndexStats {
            workspace_revision: WorkspaceRevision(self.revision),
            registered_files: indexed_files.saturating_add(self.rejected_files),
            indexed_files,
            rejected_files: self.rejected_files,
            declarations: self.declarations,
            retained_logical_bytes: self.retained_bytes(),
            rejected_registrations_at_file_limit: self.rejected_at_file_limit,
        }
    }

    /// Seed the bounded source/parsed cache with an artifact already produced
    /// by another capability (for example runtime lowering), sharing the same
    /// source and parsed allocations for later verified lookups.
    pub fn seed_parsed_verified(
        &mut self,
        path: &str,
        language: Language,
        source: VerifiedSource<'_>,
        source_text: Arc<str>,
        parsed: Arc<crate::outline::ParseResult>,
    ) -> Result<(), WorkspaceError> {
        if !std::ptr::eq(source_text.as_ptr(), source.as_str().as_ptr())
            && source_text.as_ref() != source.as_str()
        {
            return Err(WorkspaceError::SourceMismatch);
        }
        let path = WorkspacePath::new(path)?;
        let id = self
            .find_path(path.as_str())
            .ok_or(WorkspaceError::StaleCandidate)?;
        let file = self
            .files
            .get(id as usize)
            .and_then(Option::as_ref)
            .ok_or(WorkspaceError::StaleCandidate)?;
        let identity = source.identity();
        if file.language != language || file.identity != identity.as_u128() {
            return Err(WorkspaceError::SourceMismatch);
        }
        let Some(stamp) = self.provider.stamp(path.as_str()) else {
            return Ok(());
        };
        self.insert_cache(id, identity.as_u128(), Some(stamp), source_text, parsed);
        Ok(())
    }

    /// Borrow the cached parsed outline for a caller-verified source identity
    /// without reparsing; used by helper document/relationship consumers after
    /// workspace lookup materialized the same file.
    #[must_use]
    pub fn cached_parsed_verified(
        &self,
        path: &str,
        source: VerifiedSource<'_>,
    ) -> Option<std::sync::Arc<crate::outline::ParseResult>> {
        let id = self.find_path(path)?;
        let file = self.files.get(id as usize).and_then(Option::as_ref)?;
        let identity = source.identity();
        if file.identity != identity.as_u128() {
            return None;
        }
        let entry = self.cache.get(&id)?;
        (entry.identity == identity.as_u128()).then(|| std::sync::Arc::clone(&entry.parsed))
    }

    pub fn context(
        &self,
        candidate: &crate::application::workspace::types::SymbolCandidate,
        source: &str,
    ) -> Result<WorkspaceContext, WorkspaceError> {
        self.context_verified(candidate, VerifiedSource::new(source))
    }

    pub fn context_verified(
        &self,
        candidate: &crate::application::workspace::types::SymbolCandidate,
        source: VerifiedSource<'_>,
    ) -> Result<WorkspaceContext, WorkspaceError> {
        let source_text = source.as_str();
        if source_text.len() > self.limits.max_source_bytes_per_file {
            return Err(WorkspaceError::SourceTooLarge {
                actual: source_text.len(),
                max: self.limits.max_source_bytes_per_file,
            });
        }
        let path = WorkspacePath::new(candidate.path.as_str())?;
        let id = self
            .find_path(path.as_str())
            .ok_or(WorkspaceError::StaleCandidate)?;
        let file = self
            .files
            .get(id as usize)
            .and_then(Option::as_ref)
            .ok_or(WorkspaceError::StaleCandidate)?;
        if u64::from(id) != candidate.file_id
            || crate::application::workspace::types::FileRevision(file.revision)
                != candidate.file_revision
        {
            return Err(WorkspaceError::StaleCandidate);
        }
        let identity = source.identity();
        if file.identity != identity.as_u128() {
            return Err(WorkspaceError::SourceMismatch);
        }
        let language = file.language;
        let cached = self
            .cache
            .get(&id)
            .filter(|entry| entry.identity == identity.as_u128())
            .map(|entry| std::sync::Arc::clone(&entry.parsed));
        let parsed_owned;
        let parsed: &crate::outline::ParseResult = match cached.as_deref() {
            Some(parsed) => parsed,
            None => {
                parsed_owned = crate::parse_outline(source_text, language)
                    .map_err(|_| WorkspaceError::SourceMismatch)?;
                &parsed_owned
            }
        };
        let declaration = parsed
            .declarations
            .get(candidate.symbol_index)
            .ok_or(WorkspaceError::StaleCandidate)?;
        let Some(name) = declaration.name.text(source_text) else {
            return Err(WorkspaceError::StaleCandidate);
        };
        let kind = crate::application::types::AppSymbolKind::from(declaration.kind);
        let declaration_range = ByteRange {
            start: declaration.range.start(),
            end: declaration.range.end(),
        };
        let signature_range = ByteRange {
            start: declaration.signature.start(),
            end: declaration.signature.end(),
        };
        if name != candidate.name
            || kind != candidate.kind
            || declaration_range != candidate.declaration_range
            || signature_range != candidate.signature_range
            || declaration.parent_scope.map(|scope| scope.index()) != candidate.parent_scope_index
            || declaration.own_scope.map(|scope| scope.index()) != candidate.own_scope_index
        {
            return Err(WorkspaceError::StaleCandidate);
        }
        let signature = source_text
            .get(signature_range.start as usize..signature_range.end as usize)
            .ok_or(WorkspaceError::SourceMismatch)?;
        let (signature_excerpt, signature_truncated) =
            truncate_utf8(signature, self.limits.max_context_bytes);
        let mut scopes = Vec::new();
        let mut scope_index = candidate.parent_scope_index;
        let mut scope_path_truncated = false;
        while let Some(index) = scope_index {
            if scopes.len() >= self.limits.max_scope_depth {
                scope_path_truncated = true;
                break;
            }
            let Some(parent) = parsed.declarations.get(index as usize) else {
                break;
            };
            let Some(parent_name) = parent.name.text(source_text) else {
                break;
            };
            scopes.push(ScopeFrame {
                kind: crate::application::types::AppSymbolKind::from(parent.kind),
                name: parent_name.to_owned(),
                range: ByteRange {
                    start: parent.range.start(),
                    end: parent.range.end(),
                },
            });
            scope_index = parent.parent_scope.map(|scope| scope.index());
        }
        scopes.reverse();
        Ok(WorkspaceContext {
            candidate: candidate.clone(),
            signature_excerpt,
            signature_truncated,
            enclosing_scopes: scopes,
            scope_path_truncated,
        })
    }
}
