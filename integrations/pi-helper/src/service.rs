use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use code_outline::application::QualifiedMatchKind;
use code_outline::application::{
    ApplicationRuntime, CrossFileAffectedUsage, DeclarationView, RelationshipDelta,
    RelationshipLimits, RelationshipUpdate, RelationshipWorkspace, RuntimeLimits, SessionBackend,
    WorkspaceIndex, WorkspaceRoot, diagnostic_delta, structural_delta,
};
use code_outline::{Language, ParseResult, parse_outline};
use serde_json::{Value, json};

use crate::protocol::{
    DEFAULT_SOURCE_WINDOW, MAX_BATCH_SOURCE_BYTES, MAX_FILES, MAX_ITEMS, MAX_PATHS_PER_REQUEST,
    MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES, MAX_SOURCE_BYTES, MAX_SOURCE_WINDOW, PROTOCOL_VERSION,
    ServiceError, compact_snapshot, failure, line_range_json, minimal_edit, required_path,
    source_window, string_array, success, valid_id,
};
use crate::workspace::{ContentIdentity, DocumentState};

const MAX_RELATIONSHIP_ITEMS: usize = 8;

fn compact_relationship(update: Option<&RelationshipUpdate>) -> Value {
    let empty_delta = RelationshipDelta::default();
    let delta = update.map(|update| &update.delta).unwrap_or(&empty_delta);
    let changes: Vec<Value> = delta
        .changes
        .iter()
        .take(MAX_RELATIONSHIP_ITEMS)
        .map(|change| {
            json!({
                "kind": change.kind,
                "name": change.name,
                "new_name": change.new_name,
                "before": change.before,
                "after": change.after,
                "evidence": change.evidence,
            })
        })
        .collect();
    let affected: Vec<Value> = delta
        .affected_usages
        .iter()
        .take(MAX_RELATIONSHIP_ITEMS)
        .map(|usage| {
            json!({
                "name": usage.name,
                "range": usage.range,
                "form": usage.form,
                "evidence": usage.evidence,
                "change_kind": usage.change_kind,
            })
        })
        .collect();
    let cross: Vec<Value> = update
        .map(|update| update.cross_file_affected.as_slice())
        .unwrap_or(&[])
        .iter()
        .take(MAX_RELATIONSHIP_ITEMS)
        .map(|usage: &CrossFileAffectedUsage| {
            json!({
                "path": usage.path,
                "name": usage.name,
                "range": usage.range,
                "form": usage.form,
                "evidence": usage.evidence,
                "change_kind": usage.change_kind,
            })
        })
        .collect();
    let cross_total = update.map_or(0, |update| update.cross_file_affected.len());
    json!({
        "changes": changes,
        "affected_usages": affected,
        "changes_truncated": delta.changes_truncated || delta.changes.len() > MAX_RELATIONSHIP_ITEMS,
        "affected_truncated": delta.affected_truncated || delta.affected_usages.len() > MAX_RELATIONSHIP_ITEMS,
        "coverage_uncertain": delta.coverage_uncertain,
        "cross_file_affected": cross,
        "cross_file_truncated": update.is_some_and(|update| update.cross_file_truncated) || cross_total > MAX_RELATIONSHIP_ITEMS,
    })
}

/// Owns one bounded runtime, workspace index, and at most eight live documents.
pub struct Service {
    pub(super) root: PathBuf,
    pub(super) runtime: ApplicationRuntime,
    pub(super) index: WorkspaceIndex,
    pub(super) relationship: RelationshipWorkspace,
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
            relationship: RelationshipWorkspace::new(RelationshipLimits {
                max_workspace_files: MAX_FILES,
                ..RelationshipLimits::default()
            }),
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
                "capabilities": ["context", "outline", "search", "verify", "verify_index", "sync", "sync_paths", "register_paths", "invalidate_workspace"],
                "limits": {
                    "max_request_bytes": MAX_REQUEST_BYTES,
                    "max_response_bytes": MAX_RESPONSE_BYTES,
                    "max_files": MAX_FILES,
                    "max_source_bytes_per_file": MAX_SOURCE_BYTES,
                    "max_results": MAX_ITEMS,
                    "default_source_window_bytes": DEFAULT_SOURCE_WINDOW,
                    "max_source_window_bytes": MAX_SOURCE_WINDOW,
                }
            })),
            "context" => self.context(&request),
            "outline" => self.outline(&request),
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
        let max_bytes = source_window_limit(request)?;
        let (language, source) = self.load_source(relative)?;
        let parsed = self.optional_parse_for_refresh(relative, language, &source);
        let _ = self.index_source_parsed(relative, language, &source, parsed.as_ref())?;
        let _ = self.update_document(relative, language, source, parsed.as_ref())?;
        let source = self
            .documents
            .get(relative)
            .expect("context document opened above")
            .source
            .clone();
        let state = self
            .documents
            .get(relative)
            .ok_or_else(|| ServiceError::new("document_unavailable", "document was not opened"))?;
        let snapshot = self
            .runtime
            .snapshot(state.id)
            .map_err(|_| ServiceError::new("runtime_error", "snapshot failed"))?;
        let declarations = self
            .runtime
            .declarations(state.id, state.revision)
            .map_err(|_| ServiceError::new("runtime_error", "declaration extraction failed"))?;
        let declaration_count = declarations.len();
        let offset = request
            .get("offset")
            .and_then(Value::as_u64)
            .and_then(|value| usize::try_from(value).ok());
        let (focus_index, focus_selection) = match offset {
            Some(offset) => {
                let index = declarations
                    .iter()
                    .enumerate()
                    .filter(|(_, declaration)| {
                        let start = declaration.range.start as usize;
                        let end = declaration.range.end as usize;
                        start <= offset && offset < end
                    })
                    .min_by_key(|(_, declaration)| {
                        declaration
                            .range
                            .end
                            .saturating_sub(declaration.range.start)
                    })
                    .map(|(index, _)| index);
                (index, if index.is_some() { "enclosing" } else { "none" })
            }
            None if declarations.is_empty() => (None, "none"),
            None => (Some(0), "first"),
        };
        let focus = focus_index.map(|index| compact_declaration(&declarations[index], &source));
        let source_range = requested_source_range(
            request,
            offset,
            focus_index.as_ref().map(|index| &declarations[*index]),
            &source,
            max_bytes,
        )?;
        let source_result =
            source_range.and_then(|(start, end)| source_window(&source, start, end, max_bytes));
        let diagnostics = bounded_items(&snapshot.diagnostics, |item| {
            serde_json::to_value(item).unwrap_or(Value::Null)
        });
        let opaque = bounded_opaque_regions(&snapshot);
        Ok(json!({
            "path": relative,
            "revision": snapshot.revision.0,
            "language_id": snapshot.language_id,
            "backend": backend_label(snapshot.backend),
            "status": snapshot.status,
            "diagnostics": diagnostics.0,
            "diagnostics_truncated": diagnostics.1,
            "opaque_regions": opaque.0,
            "opaque_regions_truncated": opaque.1,
            "source_bytes": snapshot.source_bytes,
            "declaration_count": declaration_count,
            "focus_selection": focus_selection,
            "focus": focus,
            "source": source_result,
            "index_file_revision": self.index.file_revision(relative).map(|revision| revision.0),
        }))
    }

    fn outline(&mut self, request: &Value) -> Result<Value, ServiceError> {
        let relative = required_path(request)?;
        let (language, source) = self.load_source(relative)?;
        let parsed = self.optional_parse_for_refresh(relative, language, &source);
        let _ = self.index_source_parsed(relative, language, &source, parsed.as_ref())?;
        let _ = self.update_document(relative, language, source, parsed.as_ref())?;
        let state = self
            .documents
            .get(relative)
            .ok_or_else(|| ServiceError::new("document_unavailable", "document was not opened"))?;
        let source = state.source.clone();
        let snapshot = self
            .runtime
            .snapshot(state.id)
            .map_err(|_| ServiceError::new("runtime_error", "snapshot failed"))?;
        let declarations = self
            .runtime
            .declarations(state.id, state.revision)
            .map_err(|_| ServiceError::new("runtime_error", "declaration extraction failed"))?;
        let declaration_count = declarations.len();
        let items: Vec<_> = declarations
            .iter()
            .take(MAX_ITEMS)
            .map(|declaration| compact_declaration(declaration, &source))
            .collect();
        let diagnostics = bounded_items(&snapshot.diagnostics, |item| {
            serde_json::to_value(item).unwrap_or(Value::Null)
        });
        let opaque = bounded_opaque_regions(&snapshot);
        Ok(json!({
            "path": relative,
            "revision": snapshot.revision.0,
            "language_id": snapshot.language_id,
            "backend": backend_label(snapshot.backend),
            "status": snapshot.status,
            "diagnostics": diagnostics.0,
            "diagnostics_truncated": diagnostics.1,
            "opaque_regions": opaque.0,
            "opaque_regions_truncated": opaque.1,
            "source_bytes": snapshot.source_bytes,
            "declaration_count": declaration_count,
            "declarations": items,
            "declarations_truncated": declaration_count > MAX_ITEMS,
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
        self.relationship.clear();
        self.registration_truncated = false;
        Ok(json!({ "invalidated": true, "stats": self.stats_json() }))
    }

    fn sync(&mut self, request: &Value) -> Result<Value, ServiceError> {
        let relative = required_path(request)?;
        let (language, source) = self.load_source(relative)?;
        let parsed = self.optional_parse_for_refresh(relative, language, &source);
        let feedback =
            self.update_document(relative, language, source.clone(), parsed.as_ref())?;
        let index_outcome =
            self.index_source_parsed(relative, language, &source, parsed.as_ref())?;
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

    fn optional_parse_for_refresh(
        &self,
        relative: &str,
        language: Language,
        source: &str,
    ) -> Option<ParseResult> {
        let document_current = self
            .documents
            .get(relative)
            .is_some_and(|state| state.source == source);
        if document_current {
            None
        } else {
            parse_outline(source, language).ok()
        }
    }

    fn update_document(
        &mut self,
        relative: &str,
        language: Language,
        source: String,
        parsed: Option<&ParseResult>,
    ) -> Result<Value, ServiceError> {
        let Some(state) = self.documents.get(relative) else {
            let opened = match parsed {
                Some(parsed) => self
                    .runtime
                    .open_with_parsed(language, source.clone(), parsed),
                None => self.runtime.open(language, source.clone()),
            };
            let snapshot = opened.map_err(|_| {
                ServiceError::new("resource_limit", "document open failed or limit reached")
            })?;
            let relationship = match parsed {
                Some(parsed) => self.relationship.upsert_parsed(
                    relative,
                    language,
                    snapshot.revision.0,
                    &source,
                    parsed,
                ),
                None => self
                    .relationship
                    .upsert(relative, language, snapshot.revision.0, &source),
            }
            .ok();
            self.documents.insert(
                relative.to_owned(),
                DocumentState {
                    id: snapshot.document_id,
                    revision: snapshot.revision,
                    language,
                    source,
                },
            );
            return Ok(json!({
                "changed": false,
                "opened": true,
                "relationship_delta": compact_relationship(relationship.as_ref()),
            }));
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
        let parsed_owned;
        let new_parse = match parsed {
            Some(parsed) => Some(parsed),
            None => {
                parsed_owned = parse_outline(&source, language).ok();
                parsed_owned.as_ref()
            }
        };
        let applied = match new_parse {
            Some(parsed) => self
                .runtime
                .apply_edit_with_parsed(id, revision, edit.clone(), parsed),
            None => self.runtime.apply_edit(id, revision, edit.clone()),
        };
        let after = applied
            .map_err(|_| ServiceError::new("runtime_error", "source synchronization failed"))?;
        let diagnostic = diagnostic_delta(
            &before.diagnostics,
            &after.diagnostics,
            &edit,
            before.status,
            after.status,
        );
        let structural = match (old_parse.as_ref(), new_parse) {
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
        let relationship = match new_parse {
            Some(new) => self
                .relationship
                .upsert_parsed(relative, language, after.revision.0, &source, new)
                .ok(),
            None => {
                self.relationship.remove(relative);
                None
            }
        };
        let relationship_json = compact_relationship(relationship.as_ref());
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
            "relationship_delta": relationship_json,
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
            let lookup = self.index.lookup_query(name);
            if lookup.query_truncated {
                return Err(ServiceError::new(
                    "query_too_large",
                    "symbol name exceeds index limit",
                ));
            }
            let mut stale = false;
            for qualified in &lookup.candidates {
                let candidate = &qualified.candidate;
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
            let exact_count = lookup
                .candidates
                .iter()
                .filter(|qualified| qualified.match_kind == Some(QualifiedMatchKind::Exact))
                .count();
            let suffix_count = lookup
                .candidates
                .iter()
                .filter(|qualified| qualified.match_kind == Some(QualifiedMatchKind::Suffix))
                .count();
            let fallback_count = lookup
                .candidates
                .iter()
                .filter(|qualified| qualified.match_kind == Some(QualifiedMatchKind::BareFallback))
                .count();
            let mut candidates = Vec::with_capacity(lookup.candidates.len());
            for qualified in lookup.candidates {
                let match_kind = qualified.match_kind;
                let candidate = qualified.candidate;
                let relative = candidate.path.as_str();
                let (_, source) = self.load_source(relative)?;
                let context = self.index.context(&candidate, &source).map_err(|_| {
                    ServiceError::new(
                        "stale_candidate",
                        "candidate failed source identity validation",
                    )
                })?;
                let scopes: Vec<_> = context
                    .enclosing_scopes
                    .iter()
                    .map(|scope| {
                        json!({
                            "kind": scope.kind,
                            "name": scope.name,
                            "range": scope.range,
                            "line_range": line_range_json(
                                &source,
                                scope.range.start as usize,
                                scope.range.end as usize,
                            ),
                        })
                    })
                    .collect();
                let mut item = json!({
                    "name": candidate.name,
                    "kind": candidate.kind,
                    "path": candidate.path.as_str(),
                    "evidence": candidate.evidence,
                    "range": candidate.declaration_range,
                    "line_range": line_range_json(
                        &source,
                        candidate.declaration_range.start as usize,
                        candidate.declaration_range.end as usize,
                    ),
                    "signature_excerpt": context.signature_excerpt,
                    "signature_truncated": context.signature_truncated,
                    "enclosing_scopes": scopes,
                    "scope_path_truncated": context.scope_path_truncated,
                    "file_revision": candidate.file_revision.0,
                });
                if let Some(kind) = match_kind {
                    item["qualified_match"] = serde_json::to_value(kind).unwrap_or(Value::Null);
                }
                candidates.push(item);
            }
            let _ = refresh;
            let mut payload = json!({
                "query": lookup.query,
                "candidates": candidates,
                "truncated": lookup.truncated,
                "coverage": lookup.coverage,
                "registration_truncated": self.registration_truncated,
            });
            if lookup.qualified {
                payload["qualified"] = json!({
                    "requested": true,
                    "syntax_issue": lookup.syntax_issue,
                    "exact_candidates": exact_count,
                    "suffix_candidates": suffix_count,
                    "bare_fallback_candidates": fallback_count,
                });
            }
            return Ok(payload);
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

fn backend_label(backend: SessionBackend) -> &'static str {
    match backend {
        SessionBackend::IncrementalCore => "incremental_core",
        SessionBackend::LegacyOutline => "outline_only",
    }
}

fn source_window_limit(request: &Value) -> Result<usize, ServiceError> {
    let Some(value) = request.get("max_bytes") else {
        return Ok(DEFAULT_SOURCE_WINDOW);
    };
    let max_bytes = value.as_u64().and_then(|value| usize::try_from(value).ok());
    match max_bytes {
        Some(1..=MAX_SOURCE_WINDOW) => Ok(max_bytes.expect("range checked")),
        _ => Err(ServiceError::new(
            "invalid_request",
            "max_bytes must be a positive integer within the source-window limit",
        )),
    }
}

fn bounded_byte(request: &Value, field: &str) -> Result<Option<usize>, ServiceError> {
    let Some(value) = request.get(field) else {
        return Ok(None);
    };
    value
        .as_u64()
        .and_then(|value| usize::try_from(value).ok())
        .map(Some)
        .ok_or_else(|| {
            ServiceError::new("invalid_request", "source byte offset must be non-negative")
        })
}

fn requested_source_range(
    request: &Value,
    offset: Option<usize>,
    focus: Option<&DeclarationView>,
    source: &str,
    max_bytes: usize,
) -> Result<Option<(usize, usize)>, ServiceError> {
    let start = bounded_byte(request, "source_start")?;
    let end = bounded_byte(request, "source_end")?;
    if let Some(start) = start {
        if start > source.len() {
            return Err(ServiceError::new(
                "invalid_request",
                "source_start is outside the file",
            ));
        }
        let end = end.unwrap_or_else(|| source.len().min(start.saturating_add(max_bytes)));
        if end < start || end > source.len() {
            return Err(ServiceError::new(
                "invalid_request",
                "source range is outside the file",
            ));
        }
        return Ok(Some((start, end)));
    }
    if end.is_some() {
        return Err(ServiceError::new(
            "invalid_request",
            "source_end requires source_start",
        ));
    }
    if let Some(declaration) = focus {
        return Ok(Some((
            declaration.range.start as usize,
            declaration.range.end as usize,
        )));
    }
    Ok(offset.map(|offset| {
        let start = offset.min(source.len());
        (start, source.len().min(start.saturating_add(max_bytes)))
    }))
}

fn compact_declaration(declaration: &DeclarationView, source: &str) -> Value {
    json!({
        "name": declaration.name,
        "kind": declaration.kind,
        "evidence": declaration.evidence,
        "range": declaration.range,
        "line_range": line_range_json(
            source,
            declaration.range.start as usize,
            declaration.range.end as usize,
        ),
        "signature_excerpt": declaration.signature_excerpt,
        "signature_truncated": declaration.signature_truncated,
    })
}

fn bounded_items<T: Clone>(
    items: &[T],
    mut convert: impl FnMut(&T) -> Value,
) -> (Vec<Value>, bool) {
    let truncated = items.len() > MAX_ITEMS;
    let values = items.iter().take(MAX_ITEMS).map(&mut convert).collect();
    (values, truncated)
}

fn bounded_opaque_regions(
    snapshot: &code_outline::application::ApplicationSnapshot,
) -> (Vec<Value>, bool) {
    let truncated = snapshot.opaque_regions.len() > MAX_ITEMS;
    let values = snapshot
        .opaque_regions
        .iter()
        .take(MAX_ITEMS)
        .map(|region| json!({ "range": region.range, "reason": region.reason }))
        .collect();
    (values, truncated)
}
