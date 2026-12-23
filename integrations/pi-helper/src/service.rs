use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use code_outline::application::{
    ApplicationRuntime, RuntimeLimits, WorkspaceIndex, WorkspaceRoot, diagnostic_delta,
    structural_delta,
};
use code_outline::{Language, parse_outline};
use serde_json::{Value, json};

use crate::protocol::{
    MAX_BATCH_SOURCE_BYTES, MAX_FILES, MAX_ITEMS, MAX_PATHS_PER_REQUEST, MAX_REQUEST_BYTES,
    MAX_RESPONSE_BYTES, MAX_SOURCE_BYTES, PROTOCOL_VERSION, ServiceError, bounded_source_excerpt,
    compact_snapshot, failure, minimal_edit, required_path, string_array, success, valid_id,
};
use crate::workspace::{ContentIdentity, DocumentState};

/// Owns one bounded runtime, workspace index, and at most eight live documents.
pub struct Service {
    pub(super) root: PathBuf,
    pub(super) runtime: ApplicationRuntime,
    pub(super) index: WorkspaceIndex,
    pub(super) indexed: BTreeMap<String, ContentIdentity>,
    pub(super) documents: BTreeMap<String, DocumentState>,
    shutdown_requested: bool,
    pub(super) registration_truncated: bool,
}

impl Service {
    pub fn new(root: impl AsRef<Path>) -> Result<Self, String> {
        let root = root.as_ref().canonicalize().map_err(|_| "invalid_root")?;
        if !root.is_dir() {
            return Err("invalid_root".to_owned());
        }
        let root_text = root.to_str().ok_or("invalid_root")?.to_owned();
        let workspace_root = WorkspaceRoot::new(root_text).map_err(|_| "invalid_root")?;
        Ok(Self {
            root,
            runtime: ApplicationRuntime::new(RuntimeLimits::default()),
            index: WorkspaceIndex::with_defaults(workspace_root),
            indexed: BTreeMap::new(),
            documents: BTreeMap::new(),
            shutdown_requested: false,
            registration_truncated: false,
        })
    }

    #[must_use]
    pub const fn shutdown_requested(&self) -> bool {
        self.shutdown_requested
    }

    #[must_use]
    pub fn handle_line(&mut self, line: &str) -> Value {
        if line.len() > MAX_REQUEST_BYTES {
            return failure(
                Value::Null,
                "request_too_large",
                "request exceeds protocol limit",
            );
        }
        match serde_json::from_str::<Value>(line) {
            Ok(request) => self.handle(request),
            Err(_) => failure(Value::Null, "invalid_json", "request is not valid JSON"),
        }
    }

    #[must_use]
    pub fn handle(&mut self, request: Value) -> Value {
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        if !valid_id(&id) {
            return failure(
                Value::Null,
                "invalid_request_id",
                "request id must be a short string or integer",
            );
        }
        if request.get("protocol").and_then(Value::as_u64) != Some(PROTOCOL_VERSION) {
            return failure(
                id,
                "protocol_mismatch",
                "unsupported helper protocol version",
            );
        }
        let Some(op) = request.get("op").and_then(Value::as_str) else {
            return failure(id, "invalid_request", "operation is required");
        };
        let result = match op {
            "hello" => Ok(json!({
                "protocol": PROTOCOL_VERSION,
                "server": "code-outline-pi-helper",
                "capabilities": ["context", "search", "verify", "verify_index", "sync", "sync_paths", "register_paths", "invalidate_workspace"],
                "limits": {
                    "max_request_bytes": MAX_REQUEST_BYTES,
                    "max_response_bytes": MAX_RESPONSE_BYTES,
                    "max_files": MAX_FILES,
                    "max_source_bytes_per_file": MAX_SOURCE_BYTES,
                    "max_results": MAX_ITEMS,
                    "max_context_bytes": 256,
                }
            })),
            "context" => self.context(&request),
            "verify" => self.verify(&request),
            "verify_index" => self.verify_index(&request),
            "invalidate_workspace" => self.invalidate_workspace(),
            "sync" => self.sync(&request),
            "search" => self.search(&request),
            "register_paths" => self.register_paths(&request),
            "sync_paths" => self.sync_paths(&request),
            "remove" => self.remove(&request),
            "stats" => Ok(self.stats_json()),
            "shutdown" => {
                self.shutdown_requested = true;
                Ok(json!({ "shutdown": true }))
            }
            _ => Err(ServiceError::new(
                "unknown_operation",
                "unsupported operation",
            )),
        };
        let response = match result {
            Ok(value) => success(id.clone(), value),
            Err(error) => failure(id.clone(), error.code, error.message),
        };
        if response.to_string().len() > MAX_RESPONSE_BYTES {
            failure(id, "response_too_large", "response exceeds protocol limit")
        } else {
            response
        }
    }

    fn context(&mut self, request: &Value) -> Result<Value, ServiceError> {
        let relative = required_path(request)?;
        let (language, source) = self.load_source(relative)?;
        let index_outcome = self.index_source(relative, language, &source)?;
        let feedback = self.update_document(relative, language, source)?;
        let state = self.documents.get(relative).ok_or_else(|| {
            ServiceError::new("document_unavailable", "document session was not opened")
        })?;
        let snapshot = self
            .runtime
            .snapshot(state.id)
            .map_err(|_| ServiceError::new("runtime_error", "snapshot failed"))?;
        let declarations = self
            .runtime
            .declarations(state.id, state.revision)
            .map_err(|_| ServiceError::new("runtime_error", "declaration extraction failed"))?;
        let declaration_count = declarations.len();
        let declarations: Vec<_> = declarations
            .into_iter()
            .take(MAX_ITEMS)
            .map(|declaration| serde_json::to_value(declaration).unwrap_or(Value::Null))
            .collect();
        let requested_offset = request.get("offset").and_then(Value::as_u64);
        let focus = requested_offset
            .and_then(|offset| u32::try_from(offset).ok())
            .and_then(|offset| {
                declarations
                    .iter()
                    .filter(|declaration| {
                        declaration["range"]["start"].as_u64().unwrap_or(u64::MAX)
                            <= u64::from(offset)
                            && declaration["range"]["end"].as_u64().unwrap_or(0)
                                >= u64::from(offset)
                    })
                    .min_by_key(|declaration| {
                        declaration["range"]["end"]
                            .as_u64()
                            .unwrap_or(u64::MAX)
                            .saturating_sub(declaration["range"]["start"].as_u64().unwrap_or(0))
                    })
                    .cloned()
            })
            .or_else(|| declarations.first().cloned());
        let focused_excerpt = focus.as_ref().and_then(|declaration| {
            let start = declaration["range"]["start"].as_u64()?;
            let end = declaration["range"]["end"].as_u64()?;
            let current_source = &self.documents.get(relative)?.source;
            bounded_source_excerpt(current_source, start, end, requested_offset)
        });
        Ok(json!({
            "path": relative,
            "snapshot": compact_snapshot(snapshot),
            "declarations": declarations,
            "declarations_truncated": declaration_count > MAX_ITEMS,
            "focus": focus,
            "focused_excerpt": focused_excerpt,
            "index_outcome": index_outcome,
            "index_file_revision": self.index.file_revision(relative).map(|revision| revision.0),
            "edit_feedback": feedback,
        }))
    }

    fn verify(&self, request: &Value) -> Result<Value, ServiceError> {
        let relative = required_path(request)?;
        let expected = request
            .get("revision")
            .and_then(Value::as_u64)
            .ok_or_else(|| ServiceError::new("invalid_request", "revision is required"))?;
        let Some(state) = self.documents.get(relative) else {
            return Err(ServiceError::new(
                "stale_revision",
                "document context is no longer current",
            ));
        };
        if state.revision.0 != expected {
            return Err(ServiceError::new(
                "stale_revision",
                "document revision changed",
            ));
        }
        let (_, source) = self.load_source(relative)?;
        if source != state.source {
            return Err(ServiceError::new(
                "stale_revision",
                "disk source changed after context was captured",
            ));
        }
        Ok(json!({ "current": true, "path": relative, "revision": expected }))
    }

    fn verify_index(&mut self, request: &Value) -> Result<Value, ServiceError> {
        let relative = required_path(request)?;
        let expected = request
            .get("revision")
            .and_then(Value::as_u64)
            .ok_or_else(|| {
                ServiceError::new("invalid_request", "workspace file revision is required")
            })?;
        let (language, source) = self.load_source(relative)?;
        let identity = ContentIdentity::of(&source);
        let changed = self.indexed.get(relative).copied() != Some(identity);
        let _ = self.index_source(relative, language, &source)?;
        let current = self
            .index
            .file_revision(relative)
            .map(|revision| revision.0);
        if changed || current != Some(expected) {
            return Err(ServiceError::new(
                "stale_candidate",
                "indexed source identity or file revision changed",
            ));
        }
        Ok(json!({ "current": true, "path": relative, "file_revision": expected }))
    }

    fn invalidate_workspace(&mut self) -> Result<Value, ServiceError> {
        for (_, document) in std::mem::take(&mut self.documents) {
            let _ = self.runtime.close(document.id, document.revision);
        }
        self.index
            .clear()
            .map_err(|_| ServiceError::new("runtime_error", "workspace invalidation failed"))?;
        self.indexed.clear();
        self.registration_truncated = false;
        Ok(json!({ "invalidated": true, "stats": self.stats_json() }))
    }

    fn sync(&mut self, request: &Value) -> Result<Value, ServiceError> {
        let relative = required_path(request)?;
        let (language, source) = self.load_source(relative)?;
        let index_outcome = self.index_source(relative, language, &source)?;
        let feedback = self.update_document(relative, language, source)?;
        let state = self.documents.get(relative).ok_or_else(|| {
            ServiceError::new("document_unavailable", "document session was not opened")
        })?;
        let snapshot = self
            .runtime
            .snapshot(state.id)
            .map_err(|_| ServiceError::new("runtime_error", "snapshot failed"))?;
        Ok(json!({
            "path": relative,
            "changed": feedback["changed"],
            "snapshot": compact_snapshot(snapshot),
            "edit_feedback": feedback,
            "index_outcome": index_outcome,
            "index_file_revision": self.index.file_revision(relative).map(|revision| revision.0),
        }))
    }

    fn update_document(
        &mut self,
        relative: &str,
        language: Language,
        source: String,
    ) -> Result<Value, ServiceError> {
        let Some(state) = self.documents.get(relative) else {
            let snapshot = self.runtime.open(language, source.clone()).map_err(|_| {
                ServiceError::new("resource_limit", "document open failed or limit reached")
            })?;
            self.documents.insert(
                relative.to_owned(),
                DocumentState {
                    id: snapshot.document_id,
                    revision: snapshot.revision,
                    language,
                    source,
                },
            );
            return Ok(json!({ "changed": false, "opened": true }));
        };
        if state.source == source {
            return Ok(json!({ "changed": false, "opened": false }));
        }

        let id = state.id;
        let revision = state.revision;
        let language = state.language;
        let old_source = state.source.clone();
        let before = self
            .runtime
            .snapshot(id)
            .map_err(|_| ServiceError::new("runtime_error", "pre-edit snapshot failed"))?;
        let old_parse = parse_outline(&old_source, language).ok();
        let edit = minimal_edit(&old_source, &source)?;
        let after = self
            .runtime
            .apply_edit(id, revision, edit.clone())
            .map_err(|_| ServiceError::new("runtime_error", "source synchronization failed"))?;
        let diagnostic = diagnostic_delta(
            &before.diagnostics,
            &after.diagnostics,
            &edit,
            before.status,
            after.status,
        );
        let new_parse = parse_outline(&source, language).ok();
        let structural = match (old_parse.as_ref(), new_parse.as_ref()) {
            (Some(old), Some(new)) => structural_delta(&old_source, old, &source, new),
            _ => code_outline::application::StructuralDelta {
                changes: Vec::new(),
                coverage_uncertain: true,
            },
        };
        let structural_total = structural.changes.len();
        let structural_changes: Vec<_> = structural
            .changes
            .into_iter()
            .take(MAX_ITEMS)
            .map(|change| serde_json::to_value(change).unwrap_or(Value::Null))
            .collect();
        let state = self
            .documents
            .get_mut(relative)
            .expect("document checked above");
        state.revision = after.revision;
        state.source = source;
        Ok(json!({
            "changed": true,
            "opened": false,
            "revision": after.revision.0,
            "diagnostic_delta": diagnostic,
            "structural_delta": {
                "changes": structural_changes,
                "truncated": structural_total > MAX_ITEMS,
                "coverage_uncertain": structural.coverage_uncertain,
            },
        }))
    }

    fn search(&mut self, request: &Value) -> Result<Value, ServiceError> {
        let name = request
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| ServiceError::new("invalid_request", "symbol name is required"))?;
        if name.len() > 512 || name.chars().any(char::is_control) {
            return Err(ServiceError::new(
                "invalid_request",
                "symbol name exceeds limit or contains controls",
            ));
        }
        let changed = string_array(request, "changed", MAX_PATHS_PER_REQUEST)?;
        let deleted = string_array(request, "deleted", MAX_PATHS_PER_REQUEST)?;
        let refresh = self.sync_paths_inner(&changed, &deleted)?;
        if refresh["truncated"] == true {
            return Err(ServiceError::new(
                "workspace_refresh_incomplete",
                "changed-file refresh exceeded the bounded batch; retry with fewer paths",
            ));
        }

        for _ in 0..3 {
            let lookup = self.index.lookup(name);
            if lookup.query_truncated {
                return Err(ServiceError::new(
                    "query_too_large",
                    "symbol name exceeds index limit",
                ));
            }
            let mut stale = false;
            for candidate in &lookup.candidates {
                let relative = candidate.path.as_str();
                match self.load_source(relative) {
                    Ok((language, source)) => {
                        if self.indexed.get(relative).copied() != Some(ContentIdentity::of(&source))
                        {
                            self.index_source(relative, language, &source)?;
                            stale = true;
                        }
                    }
                    Err(error) if error.code == "not_found" => {
                        self.remove_path(relative)?;
                        stale = true;
                    }
                    Err(error) => return Err(error),
                }
            }
            if stale {
                continue;
            }
            let mut contexts = Vec::with_capacity(lookup.candidates.len());
            for candidate in lookup.candidates {
                let relative = candidate.path.as_str();
                let (_, source) = self.load_source(relative)?;
                let context = self.index.context(&candidate, &source).map_err(|_| {
                    ServiceError::new(
                        "stale_candidate",
                        "candidate failed source identity validation",
                    )
                })?;
                contexts.push(serde_json::to_value(context).unwrap_or(Value::Null));
            }
            return Ok(json!({
                "query": lookup.query,
                "contexts": contexts,
                "truncated": lookup.truncated,
                "coverage": lookup.coverage,
                "workspace_revision": lookup.workspace_revision.0,
                "refresh": refresh,
                "registration_truncated": self.registration_truncated,
            }));
        }
        Err(ServiceError::new(
            "stale_workspace",
            "workspace changed during lookup; retry against fresh context",
        ))
    }

    fn register_paths(&mut self, request: &Value) -> Result<Value, ServiceError> {
        let paths = string_array(request, "paths", MAX_PATHS_PER_REQUEST)?;
        let unique: BTreeSet<_> = paths.into_iter().collect();
        let unique_requested = unique.len();
        self.registration_truncated = unique_requested > MAX_FILES;
        let selected: Vec<_> = unique.into_iter().take(MAX_FILES).collect();
        let mut outcomes = Vec::with_capacity(selected.len());
        let mut source_bytes = 0usize;
        let mut processed = 0usize;
        let mut indexed = 0usize;
        for relative in &selected {
            match self.source_len(relative) {
                Ok(bytes) if source_bytes.saturating_add(bytes) <= MAX_BATCH_SOURCE_BYTES => {
                    source_bytes += bytes;
                    processed += 1;
                }
                Ok(_) => {
                    self.registration_truncated = true;
                    break;
                }
                Err(error) if error.code == "not_found" || error.code == "excluded_path" => {
                    continue;
                }
                Err(error) if error.code == "unsupported_language" => continue,
                Err(error) => {
                    self.registration_truncated = true;
                    outcomes.push(json!({ "path": relative, "error": error.code }));
                    continue;
                }
            }
            match self.sync_index_path(relative) {
                Ok(outcome) => {
                    indexed += usize::from(self.index.file_revision(relative).is_some());
                    outcomes.push(json!({ "path": relative, "outcome": outcome }));
                }
                Err(error) if error.code == "not_found" || error.code == "excluded_path" => {}
                Err(error) => outcomes.push(json!({ "path": relative, "error": error.code })),
            }
        }
        Ok(json!({
            "processed": processed,
            "indexed": indexed,
            "source_bytes": source_bytes,
            "unique_requested": unique_requested,
            "registration_truncated": self.registration_truncated,
            "outcomes": outcomes.into_iter().take(MAX_ITEMS).collect::<Vec<_>>(),
            "stats": self.stats_json(),
        }))
    }

    fn sync_paths(&mut self, request: &Value) -> Result<Value, ServiceError> {
        let changed = string_array(request, "changed", MAX_PATHS_PER_REQUEST)?;
        let deleted = string_array(request, "deleted", MAX_PATHS_PER_REQUEST)?;
        let result = self.sync_paths_inner(&changed, &deleted)?;
        Ok(json!({ "refresh": result, "stats": self.stats_json() }))
    }
}
