use std::fs::{self, File};
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use code_outline::Language;
use code_outline::application::{
    DocumentId, DocumentRevision, FileRevision, IndexLimits, IndexOutcome, IndexRejection,
    IndexStats, QualifiedLookupResult, SourceBackedWorkspaceIndex, SourceBoundOutline,
    SourceIdentity, UnindexedFile, VerifiedSource, WorkspaceContext, WorkspaceError, WorkspaceIndex,
    WorkspacePath, WorkspaceRoot, WorkspaceSourceProvider, WorkspaceSourceStamp, detect_language,
};
use serde_json::{Value, json};

use crate::protocol::{
    MAX_LIVE_DOCUMENTS, ServiceError, excluded_component, required_path, validate_relative,
};
use crate::service::Service;

pub(super) struct SourceEvidence {
    pub(super) revision: u64,
    pub(super) identity: SourceIdentity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SourceStamp {
    pub(super) len: u64,
    pub(super) modified: Option<SystemTime>,
}

struct HelperSourceProvider {
    root: PathBuf,
    max_read_bytes: usize,
}

impl WorkspaceSourceProvider for HelperSourceProvider {
    fn stamp(&self, relative_path: &str) -> Option<WorkspaceSourceStamp> {
        let absolute = self.root.join(relative_path);
        let metadata = fs::symlink_metadata(&absolute).ok()?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return None;
        }
        Some(WorkspaceSourceStamp {
            len: metadata.len(),
            modified: metadata.modified().ok(),
        })
    }

    fn read(&self, relative_path: &str) -> Option<String> {
        let relative = validate_relative(relative_path).ok()?;
        let mut absolute = self.root.clone();
        let parts: Vec<_> = relative.split('/').collect();
        let mut capacity = 0usize;
        for (index, part) in parts.iter().enumerate() {
            if excluded_component(part, index + 1 == parts.len()) {
                return None;
            }
            absolute.push(part);
            let metadata = fs::symlink_metadata(&absolute).ok()?;
            if metadata.file_type().is_symlink() {
                return None;
            }
            if index + 1 == parts.len() {
                if !metadata.is_file() || metadata.len() > self.max_read_bytes as u64 {
                    return None;
                }
                capacity = usize::try_from(metadata.len()).unwrap_or(0);
            } else if !metadata.is_dir() {
                return None;
            }
        }
        let canonical = absolute.canonicalize().ok()?;
        if !canonical.starts_with(&self.root) {
            return None;
        }
        let mut source = String::with_capacity(capacity);
        File::open(&canonical)
            .and_then(|file| {
                file.take((self.max_read_bytes + 1) as u64)
                    .read_to_string(&mut source)
            })
            .ok()?;
        if source.len() > self.max_read_bytes {
            return None;
        }
        Some(source)
    }
}

pub(super) enum WorkspaceIndexStore {
    Eager(WorkspaceIndex),
    Lazy(Box<SourceBackedWorkspaceIndex>),
}

impl WorkspaceIndexStore {
    pub(super) fn new_eager(root: WorkspaceRoot, limits: IndexLimits) -> Self {
        Self::Eager(WorkspaceIndex::new(root, limits))
    }

    pub(super) fn new_lazy(
        _root: &WorkspaceRoot,
        root_path: &std::path::Path,
        limits: IndexLimits,
        cache_limit: usize,
    ) -> Self {
        let provider = HelperSourceProvider {
            root: root_path.to_path_buf(),
            max_read_bytes: limits.max_source_bytes_per_file,
        };
        Self::Lazy(Box::new(SourceBackedWorkspaceIndex::new(
            Box::new(provider),
            limits,
            cache_limit,
        )))
    }

    pub(super) fn source_matches_verified(
        &self,
        path: &str,
        source: VerifiedSource<'_>,
    ) -> bool {
        match self {
            Self::Eager(index) => index.source_matches_verified(path, source),
            Self::Lazy(index) => index.source_matches_verified(path, source),
        }
    }

    pub(super) fn file_revision(&self, path: &str) -> Option<FileRevision> {
        match self {
            Self::Eager(index) => index.file_revision(path),
            Self::Lazy(index) => index.file_revision(path),
        }
    }

    pub(super) fn rejection_reason(&self, path: &str) -> Option<IndexRejection> {
        match self {
            Self::Eager(index) => index.rejection_reason(path),
            Self::Lazy(index) => index.rejection_reason(path),
        }
    }

    pub(super) fn remove(&mut self, path: &str) -> Result<bool, WorkspaceError> {
        match self {
            Self::Eager(index) => index.remove(path),
            Self::Lazy(index) => Ok(index.remove(path)),
        }
    }

    pub(super) fn clear(&mut self) -> Result<(), WorkspaceError> {
        match self {
            Self::Eager(index) => index.clear(),
            Self::Lazy(index) => index.clear(),
        }
    }

    pub(super) fn seed_parsed_verified(
        &mut self,
        path: &str,
        language: Language,
        source: VerifiedSource<'_>,
        source_text: Arc<str>,
        parsed: Arc<code_outline::ParseResult>,
    ) -> Result<(), WorkspaceError> {
        match self {
            Self::Eager(_) => Ok(()),
            Self::Lazy(index) => {
                index.seed_parsed_verified(path, language, source, source_text, parsed)
            }
        }
    }

    pub(super) fn cached_parsed_verified(
        &self,
        path: &str,
        source: VerifiedSource<'_>,
    ) -> Option<std::sync::Arc<code_outline::ParseResult>> {
        match self {
            Self::Eager(_) => None,
            Self::Lazy(index) => index.cached_parsed_verified(path, source),
        }
    }

    pub(super) fn upsert_verified(
        &mut self,
        path: &str,
        language: Language,
        source: VerifiedSource<'_>,
    ) -> Result<IndexOutcome, WorkspaceError> {
        match self {
            Self::Eager(index) => index.upsert_verified(path, language, source),
            Self::Lazy(index) => index.upsert_verified(path, language, source),
        }
    }

    pub(super) fn upsert_bound_parsed_verified(
        &mut self,
        path: &str,
        language: Language,
        source: VerifiedSource<'_>,
        bound: SourceBoundOutline<'_>,
    ) -> Result<IndexOutcome, WorkspaceError> {
        match self {
            Self::Eager(index) => index.upsert_bound_parsed_verified(path, language, source, bound),
            Self::Lazy(index) => index.upsert_bound_parsed_verified(path, language, source, bound),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn upsert_bound_parsed_incremental_verified(
        &mut self,
        path: &str,
        language: Language,
        source: VerifiedSource<'_>,
        bound: SourceBoundOutline<'_>,
        before_source: &str,
        before_parsed: &code_outline::ParseResult,
    ) -> Result<Option<IndexOutcome>, WorkspaceError> {
        match self {
            Self::Eager(index) => index.upsert_bound_parsed_incremental_verified(
                path,
                language,
                source,
                bound,
                before_source,
                before_parsed,
            ),
            Self::Lazy(index) => index.upsert_bound_parsed_incremental_verified(
                path,
                language,
                source,
                bound,
                before_source,
                before_parsed,
            ),
        }
    }

    pub(super) fn lookup_query_in_path(
        &mut self,
        name: &str,
        path_filter: Option<&str>,
    ) -> Result<QualifiedLookupResult, WorkspaceError> {
        match self {
            Self::Eager(index) => Ok(index.lookup_query_in_path(name, path_filter)),
            Self::Lazy(index) => index.lookup_query_in_path(name, path_filter),
        }
    }

    pub(super) fn context_verified(
        &self,
        candidate: &code_outline::application::SymbolCandidate,
        source: VerifiedSource<'_>,
    ) -> Result<WorkspaceContext, WorkspaceError> {
        match self {
            Self::Eager(index) => index.context_verified(candidate, source),
            Self::Lazy(index) => index.context_verified(candidate, source),
        }
    }

    pub(super) fn registered_paths(&self, limit: usize) -> (Vec<WorkspacePath>, bool) {
        match self {
            Self::Eager(index) => index.registered_paths(limit),
            Self::Lazy(index) => index.registered_paths(limit),
        }
    }

    pub(super) fn unindexed_files(&self, limit: usize) -> (Vec<UnindexedFile>, bool) {
        match self {
            Self::Eager(index) => index.unindexed_files(limit),
            Self::Lazy(index) => index.unindexed_files(limit),
        }
    }

    pub(super) fn stats(&self) -> IndexStats {
        match self {
            Self::Eager(index) => index.stats(),
            Self::Lazy(index) => index.stats(),
        }
    }
}

pub(super) struct DocumentState {
    pub(super) id: DocumentId,
    pub(super) revision: DocumentRevision,
    pub(super) language: Language,
    pub(super) source: Arc<str>,
}

impl Service {
    pub(super) fn sync_paths_inner(
        &mut self,
        changed: &[String],
        deleted: &[String],
    ) -> Result<Value, ServiceError> {
        let mut updates = 0usize;
        let mut removals = 0usize;
        for relative in deleted {
            if self.remove_path(relative)? {
                removals += 1;
            }
        }
        let mut source_bytes = 0usize;
        let mut truncated = false;
        for relative in changed {
            match self.source_len(relative) {
                Ok(bytes) if source_bytes.saturating_add(bytes) <= self.limits.max_batch_source_bytes => {
                    source_bytes += bytes;
                }
                Ok(_) => {
                    truncated = true;
                    break;
                }
                Err(error)
                    if error.code == "not_found"
                        || error.code == "excluded_path"
                        || error.code == "unsupported_language" =>
                {
                    if self.remove_path(relative)? {
                        removals += 1;
                    }
                    continue;
                }
                Err(error) => return Err(error),
            }
            match self.sync_index_path(relative) {
                Ok(Some(outcome)) => {
                    if outcome.get("state").and_then(Value::as_str) == Some("indexed") {
                        updates += 1;
                    } else {
                        return Err(ServiceError::new(
                            "workspace_refresh_incomplete",
                            "changed source was rejected by the workspace index",
                        ));
                    }
                }
                Ok(None) => {}
                Err(error)
                    if error.code == "not_found"
                        || error.code == "excluded_path"
                        || error.code == "unsupported_language" =>
                {
                    if self.remove_path(relative)? {
                        removals += 1;
                    }
                }
                Err(error) => return Err(error),
            }
        }
        Ok(json!({ "updated": updates, "removed": removals, "truncated": truncated }))
    }

    pub(super) fn remove(&mut self, request: &Value) -> Result<Value, ServiceError> {
        let relative = required_path(request)?;
        let removed = self.remove_path(relative)?;
        Ok(json!({ "path": relative, "removed": removed }))
    }

    pub(super) fn remove_path(&mut self, relative: &str) -> Result<bool, ServiceError> {
        let relative = validate_relative(relative)?;
        let removed_index = self.index.remove(relative).unwrap_or(false);
        if let Some(state) = self.documents.remove(relative) {
            let _ = self.runtime.close(state.id, state.revision);
        }
        self.document_order.retain(|path| path != relative);
        self.source_evidence.remove(relative);
        self.source_stamps.remove(relative);
        self.relationship.remove(relative);
        Ok(removed_index)
    }

    pub(super) fn seed_workspace_parsed(
        &mut self,
        relative: &str,
        language: Language,
        source: VerifiedSource<'_>,
        source_text: Arc<str>,
        parsed: &Arc<code_outline::ParseResult>,
    ) {
        if self.index.source_matches_verified(relative, source) {
            let _ = self.index.seed_parsed_verified(
                relative,
                language,
                source,
                source_text,
                Arc::clone(parsed),
            );
        }
    }

    pub(super) fn index_source_verified(
        &mut self,
        relative: &str,
        language: Language,
        source: VerifiedSource<'_>,
    ) -> Result<Value, ServiceError> {
        self.index_source_parsed_with_before_verified(
            relative, language, source, None, true, None,
        )
    }

    pub(super) fn index_source_parsed_with_before_verified(
        &mut self,
        relative: &str,
        language: Language,
        source: VerifiedSource<'_>,
        parsed: Option<&code_outline::ParseResult>,
        refresh_relationship: bool,
        before: Option<(&str, &code_outline::ParseResult)>,
    ) -> Result<Value, ServiceError> {
        if self.index.source_matches_verified(relative, source) {
            if refresh_relationship
                && !self.relationship.matches_source_verified(relative, source)
            {
                let stored = match parsed {
                    Some(parsed) => self.relationship.index_snapshot_parsed_verified(
                        relative,
                        language,
                        self.index
                            .file_revision(relative)
                            .map(|revision| revision.0)
                            .unwrap_or(0),
                        source,
                        parsed,
                    ),
                    None => self.relationship.index_snapshot_verified(
                        relative,
                        language,
                        self.index
                            .file_revision(relative)
                            .map(|revision| revision.0)
                            .unwrap_or(0),
                        source,
                    ),
                };
                if stored.is_err() {
                    self.relationship.remove(relative);
                }
            }
            return Ok(json!({ "unchanged": true }));
        }
        let parsed_owned;
        let parsed = match parsed {
            Some(parsed) => Some(parsed),
            None if before.is_none() => match code_outline::parse_outline(source.as_str(), language) {
                Ok(parsed) => {
                    parsed_owned = parsed;
                    Some(&parsed_owned)
                }
                Err(_) => None,
            },
            None => None,
        };
        let bound = parsed.map(|parsed| SourceBoundOutline::from_verified(language, source, parsed));
        let indexed = match (bound, before) {
            (Some(bound), Some((before_source, before_parsed))) => {
                match self.index.upsert_bound_parsed_incremental_verified(
                    relative,
                    language,
                    source,
                    bound,
                    before_source,
                    before_parsed,
                ) {
                    Ok(Some(outcome)) => Ok(outcome),
                    Ok(None) => {
                        self.index
                            .upsert_bound_parsed_verified(relative, language, source, bound)
                    }
                    Err(error) => Err(error),
                }
            }
            (Some(bound), None) => {
                self.index
                    .upsert_bound_parsed_verified(relative, language, source, bound)
            }
            (None, _) => self.index.upsert_verified(relative, language, source),
        };
        let outcome =
            indexed.map_err(|_| ServiceError::new("invalid_path", "index path was rejected"))?;
        let accepted = matches!(outcome, IndexOutcome::Indexed { .. });
        if accepted {
            self.record_source_stamp(relative);

            if refresh_relationship {
                let revision = self
                    .index
                    .file_revision(relative)
                    .map(|revision| revision.0)
                    .unwrap_or(0);
                let stored = match parsed {
                    Some(parsed) => self.relationship.index_snapshot_parsed_verified(
                        relative, language, revision, source, parsed,
                    ),
                    None => self
                        .relationship
                        .index_snapshot_verified(relative, language, revision, source),
                };
                if stored.is_err() {
                    self.relationship.remove(relative);
                }
            }
        } else {
            self.source_stamps.remove(relative);
            self.relationship.remove(relative);
        }
        Ok(serde_json::to_value(outcome).unwrap_or(Value::Null))
    }

    pub(super) fn record_source_stamp(&mut self, relative: &str) {
        let stamp = self
            .root
            .join(relative)
            .symlink_metadata()
            .ok()
            .filter(|metadata| metadata.is_file() && !metadata.file_type().is_symlink())
            .map(|metadata| SourceStamp {
                len: metadata.len(),
                modified: metadata.modified().ok(),
            });
        match stamp {
            Some(stamp) => {
                self.source_stamps.insert(relative.to_owned(), stamp);
            }
            None => {
                self.source_stamps.remove(relative);
            }
        }
    }

    pub(super) fn verify_registered_freshness(&mut self) -> Value {
        let (paths, _) = self.index.registered_paths(self.limits.max_files);
        let mut changed = Vec::new();
        let mut deleted = Vec::new();
        let mut checked = 0usize;
        let mut uncertain = false;
        let mut truncated = false;
        for path in paths {
            if changed.len() + deleted.len() >= self.limits.max_paths_per_request {
                truncated = true;
                break;
            }
            checked += 1;
            let relative = path.as_str().to_owned();
            match std::fs::symlink_metadata(self.root.join(&relative)) {
                Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {
                    let stamp = SourceStamp {
                        len: metadata.len(),
                        modified: metadata.modified().ok(),
                    };
                    if self.source_stamps.get(&relative).copied() != Some(stamp) {
                        changed.push(relative);
                    }
                }
                Ok(_) => deleted.push(relative),
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    deleted.push(relative)
                }
                Err(_) => uncertain = true,
            }
        }
        let (mut updated, mut removed) = (0usize, 0usize);
        if !changed.is_empty() || !deleted.is_empty() {
            match self.sync_paths_inner(&changed, &deleted) {
                Ok(refresh) => {
                    updated = refresh["updated"].as_u64().unwrap_or(0) as usize;
                    removed = refresh["removed"].as_u64().unwrap_or(0) as usize;
                    if refresh["truncated"] == true {
                        truncated = true;
                    }
                }
                Err(_) => uncertain = true,
            }
        }
        let mode = if uncertain || truncated {
            "partial"
        } else {
            "verified"
        };
        json!({
            "mode": mode,
            "basis": "metadata",
            "checked": checked,
            "refreshed": updated,
            "removed": removed,
            "truncated": truncated || uncertain,
        })
    }

    pub(super) fn sync_index_path(
        &mut self,
        relative: &str,
    ) -> Result<Option<Value>, ServiceError> {
        let (language, source) = self.load_source(relative)?;
        let verified = VerifiedSource::new(&source);
        if self.index.source_matches_verified(relative, verified) {
            return Ok(None);
        }
        self.index_source_verified(relative, language, verified).map(Some)
    }

    pub(super) fn source_len(&self, relative: &str) -> Result<usize, ServiceError> {
        let (workspace_path, absolute) = self.resolve_path(relative)?;
        detect_language(&workspace_path).map_err(|_| {
            ServiceError::new("unsupported_language", "file extension is not supported")
        })?;
        let metadata = fs::symlink_metadata(&absolute)
            .map_err(|_| ServiceError::new("not_found", "source file does not exist"))?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return Err(ServiceError::new(
                "excluded_path",
                "only regular non-symlink files are supported",
            ));
        }
        if metadata.len() > self.limits.max_source_bytes as u64 {
            return Err(ServiceError::new(
                "source_limit",
                "source exceeds the per-file limit",
            ));
        }
        usize::try_from(metadata.len())
            .map_err(|_| ServiceError::new("source_limit", "source size overflow"))
    }

    pub(super) fn load_source(&self, relative: &str) -> Result<(Language, String), ServiceError> {
        let (workspace_path, absolute) = self.resolve_path(relative)?;
        let language = detect_language(&workspace_path).map_err(|_| {
            ServiceError::new("unsupported_language", "file extension is not supported")
        })?;
        let metadata = fs::symlink_metadata(&absolute)
            .map_err(|_| ServiceError::new("not_found", "source file does not exist"))?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return Err(ServiceError::new(
                "excluded_path",
                "only regular non-symlink files are supported",
            ));
        }
        if metadata.len() > self.limits.max_source_bytes as u64 {
            return Err(ServiceError::new(
                "source_limit",
                "source exceeds the per-file limit",
            ));
        }
        let mut source = String::with_capacity(usize::try_from(metadata.len()).unwrap_or(0));
        File::open(&absolute)
            .and_then(|file| {
                file.take((self.limits.max_source_bytes + 1) as u64)
                    .read_to_string(&mut source)
            })
            .map_err(|_| {
                ServiceError::new("invalid_source", "source must be readable UTF-8 text")
            })?;
        if source.len() > self.limits.max_source_bytes {
            return Err(ServiceError::new(
                "source_limit",
                "source exceeds the per-file limit",
            ));
        }
        let canonical = absolute
            .canonicalize()
            .map_err(|_| ServiceError::new("not_found", "source file disappeared during read"))?;
        if !canonical.starts_with(&self.root) {
            return Err(ServiceError::new(
                "excluded_path",
                "source resolves outside the workspace",
            ));
        }
        Ok((language, source))
    }

    pub(super) fn resolve_path(&self, relative: &str) -> Result<(String, PathBuf), ServiceError> {
        let relative = validate_relative(relative)?;
        let mut absolute = self.root.clone();
        let parts: Vec<_> = relative.split('/').collect();
        for (index, part) in parts.iter().enumerate() {
            if excluded_component(part, index + 1 == parts.len()) {
                return Err(ServiceError::new(
                    "excluded_path",
                    "path matches an excluded source class",
                ));
            }
            absolute.push(part);
            match fs::symlink_metadata(&absolute) {
                Ok(metadata) if metadata.file_type().is_symlink() => {
                    return Err(ServiceError::new(
                        "excluded_path",
                        "symlink paths are not indexed",
                    ));
                }
                Ok(metadata) if index + 1 < parts.len() && !metadata.is_dir() => {
                    return Err(ServiceError::new(
                        "invalid_path",
                        "path parent is not a directory",
                    ));
                }
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => {
                    return Err(ServiceError::new(
                        "invalid_path",
                        "path cannot be inspected",
                    ));
                }
            }
        }
        if absolute.exists() {
            let canonical = absolute
                .canonicalize()
                .map_err(|_| ServiceError::new("invalid_path", "path cannot be canonicalized"))?;
            if !canonical.starts_with(&self.root) {
                return Err(ServiceError::new(
                    "excluded_path",
                    "path resolves outside the workspace",
                ));
            }
        }
        Ok((relative.to_owned(), absolute))
    }

    pub(super) fn stats_json(&self) -> Value {
        let stats: IndexStats = self.index.stats();
        let runtime = self.runtime.stats();
        let (unindexed, unindexed_truncated) = self.index.unindexed_files(crate::protocol::MAX_ITEMS);
        let unindexed: Vec<_> = unindexed
            .into_iter()
            .map(|entry| json!({ "path": entry.path.as_str(), "reason": entry.reason }))
            .collect();
        let relationship_files = self.relationship.file_count();
        let indexed_files = stats.indexed_files;
        json!({
            "unindexed": unindexed,
            "unindexed_truncated": unindexed_truncated,
            "workspace": stats,
            "relationships": {
                "files": relationship_files,
                "indexed_files": indexed_files,
                "complete_for_indexed_inputs": relationship_files >= indexed_files,
            },
            "documents": {
                "open": self.documents.len(),
                "live_source_bytes": runtime.live_source_bytes,
                "estimated_tree_bytes": runtime.estimated_tree_bytes,
                "estimated_lex_bytes": runtime.estimated_lex_bytes,
                "estimated_retained_bytes": runtime.estimated_retained_bytes,
                "max_open": MAX_LIVE_DOCUMENTS,
                "max_live_source_bytes": if self.limits.scale {
                    40 * 1024 * 1024
                } else {
                    4 * 1024 * 1024
                },
            },
            "registration_truncated": self.registration_truncated,
        })
    }
}
