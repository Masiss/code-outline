use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use code_outline::application::QualifiedMatchKind;
use code_outline::application::{
    ApplicationRuntime, AppSymbolKind, ByteRange, CheckLimits, CheckReport,
    CrossFileAffectedUsage, DeclarationView, EvidenceLevel, IndexLimits, RelationshipDelta,
    RelationshipIndex, RelationshipLimits, RelationshipUpdate, RelationshipUpdateContext,
    RelationshipWorkspace, RuntimeLimits, SessionBackend, SourceIdentity, VerifiedSource,
    WorkspaceRoot, diagnostic_delta, structural_delta,
};
use code_outline::engine::budget::ParseLimits;
use code_outline::{Language, ParseResult, parse_outline};

/// Bounds for Core declaration lowering on helper open; larger files keep the
/// legacy parse path to bound transient fact-to-declaration memory.
const PYTHON_CORE_LOWERING_MAX_BYTES: usize = 256 * 1024;
const JAVASCRIPT_CORE_LOWERING_MAX_BYTES: usize = 6 * 1024 * 1024;

fn core_lowering_allowed(language: Language, source_len: usize) -> bool {
    match language {
        Language::Python => source_len <= PYTHON_CORE_LOWERING_MAX_BYTES,
        Language::JavaScript | Language::TypeScript => {
            source_len <= JAVASCRIPT_CORE_LOWERING_MAX_BYTES
        }
        _ => false,
    }
}
use serde_json::{Value, json};

use crate::protocol::{
    DEFAULT_SOURCE_WINDOW, MAX_BATCH_SOURCE_BYTES, MAX_FILES, MAX_ITEMS, MAX_LIVE_DOCUMENTS,
    MAX_PATHS_PER_REQUEST, MAX_REQUEST_BYTES, MAX_RESPONSE_BYTES, MAX_SOURCE_BYTES,
    MAX_SOURCE_WINDOW, PROTOCOL_VERSION, SCALE_MAX_FILES, SCALE_MAX_PATHS_PER_REQUEST,
    SCALE_MAX_SOURCE_BYTES, ServiceError, compact_snapshot, failure, line_range_json, minimal_edit,
    required_path, source_window, string_array, success, valid_id, validate_relative,
};
use crate::workspace::{DocumentState, SourceEvidence, SourceStamp, WorkspaceIndexStore};

const MAX_RELATIONSHIP_ITEMS: usize = 8;
const MAX_CHECK_ITEMS: usize = 8;

fn compact_checks(
    reports: &[CheckReport],
    coverage_extra: bool,
    primary: Option<&str>,
    edit: Option<(u32, u32)>,
) -> Value {
    let mut entries: Vec<(&CheckReport, &code_outline::application::CheckFinding)> = Vec::new();
    for report in reports {
        for finding in &report.findings {
            if finding.uncertain
                && let (Some(primary), Some((start, end))) = (primary, edit)
            {
                let overlaps = if start == end {
                    finding.range.start <= start && finding.range.end >= start
                } else {
                    finding.range.start < end && finding.range.end > start
                };
                if report.path != primary || !overlaps {
                    continue;
                }
            }
            entries.push((report, finding));
        }
    }
    entries.sort_by_key(|(report, finding)| {
        (
            Some(report.path.as_str()) != primary,
            finding.uncertain,
            finding.range.start,
            finding.range.end,
            finding.kind as u8,
        )
    });
    let mut items = Vec::new();
    let mut truncated = reports.iter().any(|report| report.truncated);
    for (report, finding) in entries {
        if items.len() >= MAX_CHECK_ITEMS {
            truncated = true;
            break;
        }
        items.push(json!({
            "path": report.path,
            "kind": finding.kind,
            "name": finding.name,
            "range": finding.range,
            "related_path": finding.related_path,
            "related_range": finding.related_range,
            "suggestion": finding.suggestion,
            "fix": finding.fix,
            "evidence": finding.evidence,
            "uncertain": finding.uncertain,
        }));
    }
    json!({
        "items": items,
        "truncated": truncated,
        "coverage_uncertain": coverage_extra || reports.iter().any(|report| report.coverage_uncertain),
    })
}

fn container_names_for(parsed: &ParseResult, source: &str, name: &str) -> Vec<String> {
    let mut names = Vec::new();
    for declaration in &parsed.declarations {
        let Some(declaration_name) = declaration.name.text(source) else {
            continue;
        };
        if declaration_name != name {
            continue;
        }
        let mut parent: Option<(u32, &str)> = None;
        for candidate in &parsed.declarations {
            if candidate.range == declaration.range {
                continue;
            }
            if candidate.range.start() <= declaration.range.start()
                && candidate.range.end() >= declaration.range.end()
            {
                let span = candidate.range.end().saturating_sub(candidate.range.start());
                if parent.is_none_or(|(best, _)| span < best)
                    && let Some(parent_name) = candidate.name.text(source)
                {
                    parent = Some((span, parent_name));
                }
            }
        }
        let resolved = parent.map_or(declaration_name, |(_, parent_name)| parent_name);
        if !resolved.is_empty() && !names.iter().any(|existing| existing == resolved) {
            names.push(resolved.to_owned());
        }
    }
    names
}

fn compact_relationship(update: Option<&RelationshipUpdate>, requested: bool) -> Value {
    let empty_delta = RelationshipDelta::default();
    let delta = update.map(|update| &update.delta).unwrap_or(&empty_delta);
    let unavailable = requested && update.is_none();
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
        "coverage_uncertain": delta.coverage_uncertain || unavailable,
        "cross_file_affected": cross,
        "cross_file_truncated": update.is_some_and(|update| update.cross_file_truncated) || cross_total > MAX_RELATIONSHIP_ITEMS,
    })
}

#[derive(Clone, Copy)]
pub(super) struct HelperLimits {
    pub(super) max_files: usize,
    pub(super) max_source_bytes: usize,
    pub(super) max_paths_per_request: usize,
    pub(super) max_batch_source_bytes: usize,
    pub(super) scale: bool,
}

impl HelperLimits {
    const fn default_limits() -> Self {
        Self {
            max_files: MAX_FILES,
            max_source_bytes: MAX_SOURCE_BYTES,
            max_paths_per_request: MAX_PATHS_PER_REQUEST,
            max_batch_source_bytes: MAX_BATCH_SOURCE_BYTES,
            scale: false,
        }
    }

    const fn scale_limits() -> Self {
        Self {
            max_files: SCALE_MAX_FILES,
            max_source_bytes: SCALE_MAX_SOURCE_BYTES,
            max_paths_per_request: SCALE_MAX_PATHS_PER_REQUEST,
            max_batch_source_bytes: MAX_BATCH_SOURCE_BYTES,
            scale: true,
        }
    }
}

pub(super) enum RelationshipStore {
    Bounded(RelationshipWorkspace),
    Scale(Box<RelationshipIndex>),
}

impl RelationshipStore {
    pub(super) fn clear(&mut self) {
        match self {
            Self::Bounded(workspace) => workspace.clear(),
            Self::Scale(index) => index.clear(),
        }
    }

    pub(super) fn remove(&mut self, path: &str) -> bool {
        match self {
            Self::Bounded(workspace) => workspace.remove(path),
            Self::Scale(index) => index.remove(path),
        }
    }

    pub(super) fn index_snapshot_verified(
        &mut self,
        path: &str,
        language: code_outline::Language,
        revision: u64,
        source: VerifiedSource<'_>,
    ) -> Result<(), code_outline::application::RelationshipError> {
        match self {
            Self::Bounded(workspace) => workspace
                .index_snapshot_verified(path, language, revision, source)
                .map(|_| ()),
            Self::Scale(index) => index.index_snapshot_verified(path, language, revision, source),
        }
    }

    pub(super) fn index_snapshot_parsed_verified(
        &mut self,
        path: &str,
        language: code_outline::Language,
        revision: u64,
        source: VerifiedSource<'_>,
        parsed: &ParseResult,
    ) -> Result<(), code_outline::application::RelationshipError> {
        match self {
            Self::Bounded(workspace) => workspace
                .index_snapshot_parsed_verified(path, language, revision, source, parsed)
                .map(|_| ()),
            Self::Scale(index) => {
                index.index_snapshot_parsed_verified(path, language, revision, source, parsed)
            }
        }
    }


    pub(super) fn restore_parsed(
        &mut self,
        path: &str,
        language: code_outline::Language,
        revision: u64,
        source: &str,
        parsed: &ParseResult,
    ) -> Result<(), code_outline::application::RelationshipError> {
        match self {
            Self::Bounded(workspace) => workspace
                .upsert_parsed(path, language, revision, source, parsed)
                .map(|_| ()),
            Self::Scale(index) => index.index_snapshot_parsed(path, language, revision, source, parsed),
        }
    }

    pub(super) fn matches_source_verified(&self, path: &str, source: VerifiedSource<'_>) -> bool {
        match self {
            Self::Bounded(workspace) => workspace.matches_source_verified(path, source),
            Self::Scale(index) => index.matches_source_verified(path, source),
        }
    }

    pub(super) fn file_count(&self) -> usize {
        match self {
            Self::Bounded(workspace) => workspace.file_count(),
            Self::Scale(index) => index.file_count(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn upsert_active_parsed_verified(
        &mut self,
        path: &str,
        language: code_outline::Language,
        revision: u64,
        source: VerifiedSource<'_>,
        before_identity: Option<SourceIdentity>,
        parsed: &ParseResult,
        runtime_tokens: Option<&[code_outline::engine::lex::LosslessToken]>,
        context: RelationshipUpdateContext<'_>,
    ) -> Result<RelationshipUpdate, code_outline::application::RelationshipError> {
        match self {
            Self::Bounded(workspace) => workspace.upsert_active_parsed_verified(
                path,
                language,
                revision,
                source,
                before_identity,
                parsed,
                context,
            ),
            Self::Scale(index) => index.upsert_active_parsed_verified(
                path,
                language,
                revision,
                source,
                before_identity,
                parsed,
                runtime_tokens,
                context,
            ),
        }
    }
}

/// Owns one bounded runtime, workspace index, and at most eight live documents.
pub struct Service {
    pub(super) root: PathBuf,
    pub(super) runtime: ApplicationRuntime,
    pub(super) index: WorkspaceIndexStore,
    pub(super) relationship: RelationshipStore,
    pub(super) documents: BTreeMap<String, DocumentState>,
    pub(super) source_evidence: BTreeMap<String, SourceEvidence>,
    pub(super) source_stamps: BTreeMap<String, SourceStamp>,
    pub(super) document_order: VecDeque<String>,
    pub(super) limits: HelperLimits,
    shutdown_requested: bool,
    pub(super) registration_truncated: bool,
}

impl Service {
    pub fn new(root: impl AsRef<Path>) -> Result<Self, String> {
        Self::with_limits(root, HelperLimits::default_limits())
    }

    /// Scale profile for large workspaces: preserves the bounded default
    /// constructor while allowing the 10k-file / 50k-file scale envelope.
    pub fn new_scaled(root: impl AsRef<Path>) -> Result<Self, String> {
        Self::with_limits(root, HelperLimits::scale_limits())
    }

    fn with_limits(root: impl AsRef<Path>, limits: HelperLimits) -> Result<Self, String> {
        let root = root.as_ref().canonicalize().map_err(|_| "invalid_root")?;
        if !root.is_dir() {
            return Err("invalid_root".to_owned());
        }
        let root_text = root.to_str().ok_or("invalid_root")?.to_owned();
        let workspace_root = WorkspaceRoot::new(root_text).map_err(|_| "invalid_root")?;
        let index_limits = if limits.scale {
            IndexLimits {
                max_files: limits.max_files,
                max_source_bytes_per_file: limits.max_source_bytes,
                max_declarations: 5_000_000,
                max_retained_logical_bytes: 320 * 1024 * 1024,
                ..IndexLimits::default()
            }
        } else {
            IndexLimits::default()
        };
        let relationship_limits = if limits.scale {
            RelationshipLimits {
                max_source_bytes: 5 * 1024 * 1024,
                max_declarations_per_file: 131_072,
                max_usages_per_file: 1_048_576,
                max_workspace_files: limits.max_files,
                max_retained_bytes: 128 * 1024 * 1024,
                ..RelationshipLimits::default()
            }
        } else {
            RelationshipLimits {
                max_workspace_files: MAX_FILES,
                ..RelationshipLimits::default()
            }
        };
        Ok(Self {
            root: root.clone(),
            runtime: ApplicationRuntime::diagnostics_only(if limits.scale {
                RuntimeLimits {
                    max_open_documents: MAX_LIVE_DOCUMENTS,
                    max_total_source_bytes: 40 * 1024 * 1024,
                    max_source_bytes: 5 * 1024 * 1024,
                    parse_limits: ParseLimits {
                        max_source_bytes: (5 * 1024 * 1024) as u64,
                        max_steps: 50_000_000,
                        max_tokens: 4_000_000,
                        max_nodes: 4_000_000,
                        max_diagnostics: 128,
                        max_depth: 128,
                        max_inspected_bytes: 20 * 1024 * 1024,
                        max_recovery_attempts: 10_000,
                        max_glr_branches: 8,
                    },
                }
            } else {
                RuntimeLimits::default()
            }),
            index: if limits.scale {
                WorkspaceIndexStore::new_lazy(
                    &workspace_root,
                    &root,
                    index_limits,
                    16 * 1024 * 1024,
                )
            } else {
                WorkspaceIndexStore::new_eager(workspace_root, index_limits)
            },
            relationship: if limits.scale {
                RelationshipStore::Scale(Box::new(RelationshipIndex::new(relationship_limits)))
            } else {
                RelationshipStore::Bounded(RelationshipWorkspace::new(relationship_limits))
            },
            documents: BTreeMap::new(),
            source_evidence: BTreeMap::new(),
            source_stamps: BTreeMap::new(),
            document_order: VecDeque::new(),
            limits,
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
                    "max_files": self.limits.max_files,
                    "max_source_bytes_per_file": self.limits.max_source_bytes,
                    "scale_profile": self.limits.scale,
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
        let source: Arc<str> = Arc::from(source);
        let verified = VerifiedSource::new(&source);
        let parsed = self.optional_parse_for_refresh(relative, language, &source, verified);
        let feedback = self.update_document(
            relative,
            language,
            Arc::clone(&source),
            parsed.clone(),
            verified,
        )?;
        let parsed = match parsed {
            Some(parsed) => Some(parsed),
            None => {
                let state = self.documents.get(relative).ok_or_else(|| {
                    ServiceError::new("document_unavailable", "document was not opened")
                })?;
                self.runtime
                    .cached_outline_artifact(state.id, state.revision)
                    .ok()
                    .flatten()
            }
        };
        let opened_checks = feedback
            .get("opened")
            .and_then(Value::as_bool)
            .filter(|opened| *opened)
            .and_then(|_| feedback.get("checks").cloned());
        let refresh_relationship = !self.relationship.matches_source_verified(relative, verified);
        let _ = self.index_source_parsed_with_before_verified(
            relative,
            language,
            verified,
            parsed.as_deref(),
            refresh_relationship,
            None,
        )?;
        if let Some(parsed) = parsed.as_ref() {
            self.seed_workspace_parsed(relative, language, verified, Arc::clone(&source), parsed);
        }
        let checks_json = match opened_checks {
            Some(checks) if !refresh_relationship => checks,
            _ => self.live_checks_json(relative, &[], None),
        };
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
        let (state_id, state_revision) = (state.id, state.revision);
        let snapshot = self
            .runtime
            .snapshot(state_id)
            .map_err(|_| ServiceError::new("runtime_error", "snapshot failed"))?;
        let cached_parsed = self
            .runtime
            .cached_outline_artifact(state_id, state_revision)
            .ok()
            .flatten();
        let offset = request
            .get("offset")
            .and_then(Value::as_u64)
            .and_then(|value| usize::try_from(value).ok());
        let (declaration_count, focus, focus_range, focus_selection) =
            if let Some(parsed) = cached_parsed.as_deref() {
                let declarations = &parsed.declarations;
                let (focus_index, selection) = match offset {
                    Some(offset) => {
                        let index = declarations
                            .iter()
                            .enumerate()
                            .filter(|(_, declaration)| {
                                let start = declaration.range.start() as usize;
                                let end = declaration.range.end() as usize;
                                start <= offset && offset < end
                            })
                            .min_by_key(|(_, declaration)| {
                                declaration
                                    .range
                                    .end()
                                    .saturating_sub(declaration.range.start())
                            })
                            .map(|(index, _)| index);
                        (index, if index.is_some() { "enclosing" } else { "none" })
                    }
                    None if declarations.is_empty() => (None, "none"),
                    None => (Some(0), "first"),
                };
                let focus = focus_index.and_then(|index| {
                    compact_outline_declaration(&declarations[index], &source)
                });
                let focus_range = focus_index.map(|index| {
                    (
                        declarations[index].range.start() as usize,
                        declarations[index].range.end() as usize,
                    )
                });
                (declarations.len(), focus, focus_range, selection)
            } else {
                let declarations = self.runtime.declarations(state.id, state.revision).map_err(|_| {
                    ServiceError::new("runtime_error", "declaration extraction failed")
                })?;
                let (focus_index, selection) = match offset {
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
                let focus_range = focus_index.map(|index| {
                    (
                        declarations[index].range.start as usize,
                        declarations[index].range.end as usize,
                    )
                });
                (declarations.len(), focus, focus_range, selection)
            };
        let source_range =
            requested_source_range(request, offset, focus_range, &source, max_bytes)?;
        let source_result =
            source_range.and_then(|(start, end)| source_window(&source, start, end, max_bytes));
        let diagnostics = bounded_items(&snapshot.diagnostics, |item| {
            serde_json::to_value(item).unwrap_or(Value::Null)
        });
        let opaque = bounded_opaque_regions(&snapshot);
        Ok(json!({
            "path": relative,
            "revision": snapshot.revision.0,
            "observed_revision": snapshot.observed_revision.0,
            "language_id": snapshot.language_id,
            "backend": backend_label(snapshot.backend),
            "status": snapshot.status,
            "diagnostics": diagnostics.0,
            "diagnostics_truncated": diagnostics.1,
            "opaque_regions": opaque.0,
            "opaque_regions_truncated": opaque.1,
            "source_bytes": snapshot.source_bytes,
            "observed_source_bytes": snapshot.observed_source_bytes,
            "observed_is_current": snapshot.observed_is_current,
            "declaration_count": declaration_count,
            "focus_selection": focus_selection,
            "focus": focus,
            "source": source_result,
            "checks": checks_json,
            "index_file_revision": self.accepted_index_revision(relative),
        }))
    }

    fn outline(&mut self, request: &Value) -> Result<Value, ServiceError> {
        let relative = required_path(request)?;
        let (language, source) = self.load_source(relative)?;
        let source: Arc<str> = Arc::from(source);
        let verified = VerifiedSource::new(&source);
        let parsed = self.optional_parse_for_refresh(relative, language, &source, verified);
        let feedback = self.update_document(
            relative,
            language,
            Arc::clone(&source),
            parsed.clone(),
            verified,
        )?;
        let parsed = match parsed {
            Some(parsed) => Some(parsed),
            None => {
                let state = self.documents.get(relative).ok_or_else(|| {
                    ServiceError::new("document_unavailable", "document was not opened")
                })?;
                self.runtime
                    .cached_outline_artifact(state.id, state.revision)
                    .ok()
                    .flatten()
            }
        };
        let opened_checks = feedback
            .get("opened")
            .and_then(Value::as_bool)
            .filter(|opened| *opened)
            .and_then(|_| feedback.get("checks").cloned());
        let refresh_relationship = !self.relationship.matches_source_verified(relative, verified);
        let _ = self.index_source_parsed_with_before_verified(
            relative,
            language,
            verified,
            parsed.as_deref(),
            refresh_relationship,
            None,
        )?;
        if let Some(parsed) = parsed.as_ref() {
            self.seed_workspace_parsed(relative, language, verified, Arc::clone(&source), parsed);
        }
        let checks_json = match opened_checks {
            Some(checks) if !refresh_relationship => checks,
            _ => self.live_checks_json(relative, &[], None),
        };
        let state = self
            .documents
            .get(relative)
            .ok_or_else(|| ServiceError::new("document_unavailable", "document was not opened"))?;
        let source = state.source.clone();
        let (state_id, state_revision) = (state.id, state.revision);
        let snapshot = self
            .runtime
            .snapshot(state_id)
            .map_err(|_| ServiceError::new("runtime_error", "snapshot failed"))?;
        let cached_parsed = self
            .runtime
            .cached_outline_artifact(state_id, state_revision)
            .ok()
            .flatten();
        let (declaration_count, items) = if let Some(parsed) = cached_parsed.as_deref() {
            let items: Vec<_> = parsed
                .declarations
                .iter()
                .take(MAX_ITEMS)
                .filter_map(|declaration| compact_outline_declaration(declaration, &source))
                .collect();
            (parsed.declarations.len(), items)
        } else {
            let declarations = self
                .runtime
                .declarations(state.id, state.revision)
                .map_err(|_| ServiceError::new("runtime_error", "declaration extraction failed"))?;
            let items: Vec<_> = declarations
                .iter()
                .take(MAX_ITEMS)
                .map(|declaration| compact_declaration(declaration, &source))
                .collect();
            (declarations.len(), items)
        };
        let diagnostics = bounded_items(&snapshot.diagnostics, |item| {
            serde_json::to_value(item).unwrap_or(Value::Null)
        });
        let opaque = bounded_opaque_regions(&snapshot);
        Ok(json!({
            "path": relative,
            "revision": snapshot.revision.0,
            "observed_revision": snapshot.observed_revision.0,
            "language_id": snapshot.language_id,
            "backend": backend_label(snapshot.backend),
            "status": snapshot.status,
            "diagnostics": diagnostics.0,
            "diagnostics_truncated": diagnostics.1,
            "opaque_regions": opaque.0,
            "opaque_regions_truncated": opaque.1,
            "source_bytes": snapshot.source_bytes,
            "observed_source_bytes": snapshot.observed_source_bytes,
            "observed_is_current": snapshot.observed_is_current,
            "declaration_count": declaration_count,
            "declarations": items,
            "declarations_truncated": declaration_count > MAX_ITEMS,
            "checks": checks_json,
        }))
    }

    fn accepted_index_revision(&self, relative: &str) -> Option<u64> {
        if self.index.rejection_reason(relative).is_some() {
            return None;
        }
        self.index
            .file_revision(relative)
            .map(|revision| revision.0)
    }

    fn verify(&self, request: &Value) -> Result<Value, ServiceError> {
        let relative = required_path(request)?;
        let expected = request
            .get("revision")
            .and_then(Value::as_u64)
            .ok_or_else(|| ServiceError::new("invalid_request", "revision is required"))?;
        if let Some(state) = self.documents.get(relative) {
            if state.revision.0 != expected {
                return Err(ServiceError::new(
                    "stale_revision",
                    "document revision changed",
                ));
            }
            let (_, source) = self.load_source(relative)?;
            if source != state.source.as_ref() {
                return Err(ServiceError::new(
                    "stale_revision",
                    "disk source changed after context was captured",
                ));
            }
            return Ok(json!({ "current": true, "path": relative, "revision": expected }));
        }
        let Some(evidence) = self.source_evidence.get(relative) else {
            return Err(ServiceError::new(
                "analysis_unavailable",
                "document context is not retained and no source evidence exists",
            ));
        };
        if evidence.revision != expected {
            return Err(ServiceError::new(
                "stale_revision",
                "document revision changed",
            ));
        }
        let (_, source) = self.load_source(relative)?;
        if SourceIdentity::from_source(&source) != evidence.identity {
            return Err(ServiceError::new(
                "stale_revision",
                "disk source changed after context was captured",
            ));
        }
        Ok(json!({
            "current": true,
            "path": relative,
            "revision": expected,
            "analysis_state": "evicted",
            "source_revalidated": true
        }))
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
        let verified = VerifiedSource::new(&source);
        let changed = !self.index.source_matches_verified(relative, verified);
        let _ = self.index_source_verified(relative, language, verified)?;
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
        self.document_order.clear();
        self.source_evidence.clear();
        self.source_stamps.clear();
        self.index
            .clear()
            .map_err(|_| ServiceError::new("runtime_error", "workspace invalidation failed"))?;
        self.relationship.clear();
        self.registration_truncated = false;
        Ok(json!({ "invalidated": true, "stats": self.stats_json() }))
    }

    fn sync(&mut self, request: &Value) -> Result<Value, ServiceError> {
        let relative = required_path(request)?;
        let (language, source) = self.load_source(relative)?;
        let source: Arc<str> = Arc::from(source);
        let verified = VerifiedSource::new(&source);
        let previous = self.documents.get(relative).and_then(|state| {
            self.runtime
                .cached_outline_artifact(state.id, state.revision)
                .ok()
                .flatten()
                .map(|parsed| (Arc::clone(&state.source), parsed))
        });
        let parsed = self.optional_parse_for_refresh(relative, language, &source, verified);
        let feedback = self.update_document(
            relative,
            language,
            Arc::clone(&source),
            parsed.clone(),
            verified,
        )?;
        let parsed = match parsed {
            Some(parsed) => Some(parsed),
            None => {
                let state = self.documents.get(relative).ok_or_else(|| {
                    ServiceError::new("document_unavailable", "document was not opened")
                })?;
                self.runtime
                    .cached_outline_artifact(state.id, state.revision)
                    .ok()
                    .flatten()
            }
        };
        let index_outcome = self.index_source_parsed_with_before_verified(
            relative,
            language,
            verified,
            parsed.as_deref(),
            false,
            previous
                .as_ref()
                .map(|(before_source, before_parsed)| {
                    (before_source.as_ref(), before_parsed.as_ref())
                }),
        )?;
        if let Some(parsed) = parsed.as_ref() {
            self.seed_workspace_parsed(relative, language, verified, Arc::clone(&source), parsed);
        }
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
            "index_file_revision": self.accepted_index_revision(relative),
        }))
    }

    fn optional_parse_for_refresh(
        &self,
        relative: &str,
        language: Language,
        source: &str,
        verified: VerifiedSource<'_>,
    ) -> Option<Arc<ParseResult>> {
        let document_current = self
            .documents
            .get(relative)
            .is_some_and(|state| state.source.as_ref() == source);
        if document_current {
            return None;
        }
        if let Some(parsed) = self.index.cached_parsed_verified(relative, verified) {
            return Some(parsed);
        }
        if core_lowering_allowed(language, source.len())
            && self.documents.get(relative).is_none()
        {
            return None;
        }
        if let Some(state) = self.documents.get(relative)
            && state.language == language
        {
            let previous_parsed = self
                .runtime
                .cached_outline_artifact(state.id, state.revision)
                .ok()
                .flatten();
            if let Some(parsed) = previous_parsed.as_deref()
                && let Ok(edit) = crate::protocol::minimal_edit(&state.source, source)
                && let Some(updated) = code_outline::application::incremental_outline_parse(
                    language,
                    &state.source,
                    parsed,
                    &edit,
                    source,
                )
            {
                return Some(Arc::new(updated));
            }
            parse_outline(source, language).ok().map(Arc::new)
        } else {
            parse_outline(source, language).ok().map(Arc::new)
        }
    }

    fn evict_live_document_if_needed(&mut self) {
        while self.documents.len() >= MAX_LIVE_DOCUMENTS {
            let Some(oldest) = self.document_order.pop_front().or_else(|| {
                self.documents.keys().next().cloned()
            }) else {
                break;
            };
            if let Some(document) = self.documents.remove(&oldest) {
                let _ = self.runtime.close(document.id, document.revision);
            }
        }
    }

    fn touch_document(&mut self, relative: &str) {
        if let Some(index) = self
            .document_order
            .iter()
            .position(|path| path == relative)
        {
            self.document_order.remove(index);
        }
        self.document_order.push_back(relative.to_owned());
    }

    fn live_checks_json(
        &mut self,
        path: &str,
        affected_paths: &[String],
        edit: Option<(u32, u32)>,
    ) -> Value {
        match &mut self.relationship {
            RelationshipStore::Bounded(workspace) => {
                let mut paths = BTreeSet::new();
                paths.insert(path.to_owned());
                for affected in affected_paths.iter().take(MAX_CHECK_ITEMS) {
                    paths.insert(affected.clone());
                }
                let mut reports = Vec::new();
                let mut coverage_extra = false;
                for check_path in paths {
                    match workspace.checks_cached(&check_path, CheckLimits::default()) {
                        Ok(report) => reports.push(report),
                        Err(_) => coverage_extra = true,
                    }
                }
                compact_checks(&reports, coverage_extra, Some(path), edit)
            }
            RelationshipStore::Scale(index) => {
                let reports = crate::checks::scale_checks(
                    &self.root,
                    &self.documents,
                    &self.runtime,
                    &mut self.index,
                    index,
                    path,
                    affected_paths,
                    CheckLimits::default(),
                );
                let coverage_extra = reports.is_empty();
                compact_checks(&reports, coverage_extra, Some(path), edit)
            }
        }
    }

    fn update_document(
        &mut self,
        relative: &str,
        language: Language,
        source: Arc<str>,
        parsed: Option<Arc<ParseResult>>,
        verified: VerifiedSource<'_>,
    ) -> Result<Value, ServiceError> {
        let before_identity = self
            .documents
            .contains_key(relative)
            .then(|| self.source_evidence.get(relative).map(|evidence| evidence.identity))
            .flatten();
        let Some(state) = self.documents.get(relative) else {
            self.evict_live_document_if_needed();
            let opened = match parsed.as_ref() {
                Some(parsed) => self.runtime.open_with_bound_parsed_shared(
                    language,
                    Arc::clone(&source),
                    Arc::clone(parsed),
                ),
                None if core_lowering_allowed(language, source.len()) => self
                    .runtime
                    .open_shared_with_declaration_lowering(language, Arc::clone(&source)),
                None => self.runtime.open_shared(language, Arc::clone(&source)),
            };
            let snapshot = opened.map_err(|_| {
                ServiceError::new("resource_limit", "document open failed or limit reached")
            })?;
            let mut effective_parsed = parsed.clone();
            if effective_parsed.is_none() && core_lowering_allowed(language, source.len()) {
                if let Some(lowered) = self
                    .runtime
                    .lower_outline_artifact(snapshot.document_id, snapshot.revision)
                    .ok()
                    .flatten()
                {
                    effective_parsed = Some(lowered);
                } else if let Some(legacy) =
                    parse_outline(&source, language).ok().map(Arc::new)
                {
                    let _ = self.runtime.cache_outline_artifact_shared(
                        snapshot.document_id,
                        snapshot.revision,
                        Arc::clone(&legacy),
                    );
                    effective_parsed = Some(legacy);
                }
            }
            let runtime_tokens = self
                .runtime
                .core_lexed_tokens(snapshot.document_id, snapshot.revision)
                .ok()
                .flatten();
            let relationship = match effective_parsed.as_deref() {
                Some(parsed) => {
                    let root = &self.root;
                    let provider = |path: &str| std::fs::read_to_string(root.join(path)).ok();
                    self.relationship
                        .upsert_active_parsed_verified(
                            relative,
                            language,
                            snapshot.revision.0,
                            verified,
                            None,
                            parsed,
                            runtime_tokens,
                            RelationshipUpdateContext {
                                before: None,
                                source_provider: &provider,
                            },
                        )
                        .ok()
                }
                None => match self.relationship.index_snapshot_verified(
                    relative,
                    language,
                    snapshot.revision.0,
                    verified,
                ) {
                    Ok(()) => Some(code_outline::application::RelationshipUpdate {
                        path: relative.to_owned(),
                        revision: snapshot.revision.0,
                        changed: false,
                        recomputed: true,
                        delta: RelationshipDelta::default(),
                        cross_file_affected: Vec::new(),
                        cross_file_truncated: false,
                        cached_other_files: 0,
                    }),
                    Err(_) => None,
                },
            };
            let identity = verified.identity();
            let evidence_revision = snapshot.revision.0;
            self.documents.insert(
                relative.to_owned(),
                DocumentState {
                    id: snapshot.document_id,
                    revision: snapshot.revision,
                    language,
                    source,
                },
            );
            self.source_evidence.insert(
                relative.to_owned(),
                SourceEvidence {
                    revision: evidence_revision,
                    identity,
                },
            );
            self.touch_document(relative);
            let checks_json = self.live_checks_json(relative, &[], None);
            return Ok(json!({
                "changed": false,
                "opened": true,
                "relationship_delta": compact_relationship(relationship.as_ref(), parsed.is_some()),
                "checks": checks_json,
            }));
        };
        if state.source.as_ref() == source.as_ref() {
            return Ok(json!({ "changed": false, "opened": false }));
        }

        let id = state.id;
        let revision = state.revision;
        let language = state.language;
        let old_source = Arc::clone(&state.source);
        let cached_old_parse = self
            .runtime
            .cached_outline_artifact(id, revision)
            .ok()
            .flatten();
        let before = self
            .runtime
            .snapshot(id)
            .map_err(|_| ServiceError::new("runtime_error", "pre-edit snapshot failed"))?;
        let old_parse = cached_old_parse.or_else(|| {
            parse_outline(&old_source, language)
                .ok()
                .map(Arc::new)
        });
        let edit = minimal_edit(&old_source, &source)?;
        let new_parse = match parsed {
            Some(parsed) => Some(parsed),
            None => parse_outline(&source, language).ok().map(Arc::new),
        };
        let runtime = &mut self.runtime;
        let relationship_workspace = &mut self.relationship;
        let root = &self.root;
        let next_revision = revision.0.checked_add(1);
        let (applied, structural, relationship) = std::thread::scope(|scope| {
            let structural_thread = scope.spawn(|| {
                let structural = match (old_parse.as_ref(), new_parse.as_ref()) {
                    (Some(old), Some(new)) if Arc::ptr_eq(old, new) => {
                        code_outline::application::StructuralDelta {
                            changes: Vec::new(),
                            coverage_uncertain: !old.diagnostics.is_empty(),
                        }
                    }
                    (Some(old), Some(new)) => {
                        structural_delta(&old_source, old, &source, new)
                    }
                    _ => code_outline::application::StructuralDelta {
                        changes: Vec::new(),
                        coverage_uncertain: true,
                    },
                };
                structural
            });
            let relationship_thread = next_revision.map(|next_revision| {
                let workspace = &mut *relationship_workspace;
                let root = root;
                let new_parse = &new_parse;
                let old_parse = &old_parse;
                let old_source = old_source.as_ref();
                let verified = verified;
                scope.spawn(move || {
                    let update = match new_parse.as_deref() {
                        Some(new) => {
                            let provider =
                                |path: &str| std::fs::read_to_string(root.join(path)).ok();
                            workspace
                                .upsert_active_parsed_verified(
                                    relative,
                                    language,
                                    next_revision,
                                    verified,
                                    before_identity,
                                    new,
                                    None,
                                    RelationshipUpdateContext {
                                        before: old_parse
                                            .as_deref()
                                            .map(|old| (old_source, old)),
                                        source_provider: &provider,
                                    },
                                )
                                .ok()
                        }
                        None => {
                            workspace.remove(relative);
                            None
                        }
                    };
                    update
                })
            });
            let applied = runtime.apply_edit_with_source_shared(
                id,
                revision,
                edit.clone(),
                Arc::clone(&source),
                new_parse.clone(),
            );
            let structural = structural_thread.join().unwrap_or_else(|_| {
                code_outline::application::StructuralDelta {
                    changes: Vec::new(),
                    coverage_uncertain: true,
                }
            });
            let relationship = relationship_thread
                .map(|handle| handle.join().unwrap_or(None))
                .unwrap_or(None);
            (applied, structural, relationship)
        });
        if applied.is_err() {
            if let Some(old) = old_parse.as_deref() {
                let _ = self.relationship.restore_parsed(
                    relative,
                    language,
                    revision.0,
                    old_source.as_ref(),
                    old,
                );
            } else {
                self.relationship.remove(relative);
            }
        }
        let after = applied
            .map_err(|_| ServiceError::new("runtime_error", "source synchronization failed"))?;
        let runtime_source = self
            .runtime
            .source(id, after.revision)
            .map_err(|_| ServiceError::new("runtime_error", "source synchronization failed"))?;
        if matches!(
            after.status,
            code_outline::application::AppParseStatus::ResourceExceeded(_)
                | code_outline::application::AppParseStatus::Cancelled
        ) {
            if let Some(old) = old_parse.as_deref() {
                let _ = self.relationship.restore_parsed(
                    relative,
                    language,
                    revision.0,
                    old_source.as_ref(),
                    old,
                );
            } else {
                self.relationship.remove(relative);
            }
            return Err(ServiceError::new(
                "resource_limit",
                "analysis update was rolled back after resource exhaustion/cancellation",
            ));
        }
        let diagnostic = diagnostic_delta(
            &before.diagnostics,
            &after.diagnostics,
            &edit,
            before.status,
            after.status,
        );
        let structural_total = structural.changes.len();
        let structural_changes: Vec<_> = structural
            .changes
            .into_iter()
            .take(MAX_ITEMS)
            .map(|change| serde_json::to_value(change).unwrap_or(Value::Null))
            .collect();
        let relationship_json = compact_relationship(relationship.as_ref(), new_parse.is_some());
        let mut affected_paths: Vec<String> = relationship
            .as_ref()
            .map(|update| {
                update
                    .cross_file_affected
                    .iter()
                    .map(|usage| usage.path.clone())
                    .collect()
            })
            .unwrap_or_default();
        if let RelationshipStore::Bounded(workspace) = &self.relationship {
            for dependent in workspace.dependent_paths(relative) {
                if dependent != relative
                    && !affected_paths.contains(&dependent)
                    && affected_paths.len() < MAX_CHECK_ITEMS
                {
                    affected_paths.push(dependent);
                }
            }
        }
        if let Some(update) = relationship.as_ref()
            && let RelationshipStore::Scale(index) = &self.relationship
        {
            let mut seen: std::collections::BTreeSet<String> =
                affected_paths.iter().cloned().collect();
            for change in &update.delta.changes {
                if !matches!(
                    change.kind,
                    code_outline::application::RelationshipChangeKind::SignatureChanged
                        | code_outline::application::RelationshipChangeKind::Added
                        | code_outline::application::RelationshipChangeKind::Removed
                ) {
                    continue;
                }
                let mut names = vec![change.name.clone()];
                if let Some(parsed) = new_parse.as_deref() {
                    for container in container_names_for(parsed, &source, &change.name) {
                        if !names.contains(&container) {
                            names.push(container);
                        }
                    }
                }
                'names: for name in names {
                    for candidate in index.files_using_name(&name, MAX_CHECK_ITEMS) {
                        if candidate == relative || !seen.insert(candidate.clone()) {
                            continue;
                        }
                        affected_paths.push(candidate);
                        if affected_paths.len() >= MAX_CHECK_ITEMS {
                            break 'names;
                        }
                    }
                }
                if affected_paths.len() >= MAX_CHECK_ITEMS {
                    break;
                }
            }
        }
        let edit_window = (
            edit.start,
            edit.start.saturating_add(edit.replacement.len() as u32),
        );
        let identity = verified.identity();
        let state = self
            .documents
            .get_mut(relative)
            .expect("document checked above");
        state.revision = after.revision;
        state.source = runtime_source;
        self.source_evidence.insert(
            relative.to_owned(),
            SourceEvidence {
                revision: after.revision.0,
                identity,
            },
        );
        self.touch_document(relative);
        let checks_json = self.live_checks_json(relative, &affected_paths, Some(edit_window));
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
            "checks": checks_json,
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
        let path_filter = request
            .get("path")
            .and_then(Value::as_str)
            .map(validate_relative)
            .transpose()?;
        let changed = string_array(request, "changed", self.limits.max_paths_per_request)?;
        let deleted = string_array(request, "deleted", self.limits.max_paths_per_request)?;
        let refresh = self.sync_paths_inner(&changed, &deleted)?;
        if refresh["truncated"] == true {
            return Err(ServiceError::new(
                "workspace_refresh_incomplete",
                "changed-file refresh exceeded the bounded batch; retry with fewer paths",
            ));
        }
        let verify_freshness = match request.get("verify_freshness") {
            Some(Value::Bool(value)) => *value,
            Some(_) => {
                return Err(ServiceError::new(
                    "invalid_request",
                    "verify_freshness must be a boolean",
                ));
            }
            None => !self.limits.scale,
        };
        let freshness = if verify_freshness {
            self.verify_registered_freshness()
        } else {
            json!({
                "mode": "unverified",
                "basis": "metadata",
                "checked": 0,
                "refreshed": 0,
                "removed": 0,
                "truncated": false,
            })
        };

        for _ in 0..3 {
            let lookup = self
                .index
                .lookup_query_in_path(name, path_filter)
                .map_err(|_| {
                    ServiceError::new(
                        "stale_candidate",
                        "indexed source changed while resolving candidates",
                    )
                })?;
            if lookup.query_truncated {
                return Err(ServiceError::new(
                    "query_too_large",
                    "symbol name exceeds index limit",
                ));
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
            let mut stale = false;
            let mut candidates = Vec::with_capacity(lookup.candidates.len());
            for qualified in &lookup.candidates {
                let candidate = &qualified.candidate;
                let relative = candidate.path.as_str();
                let (language, source) = match self.load_source(relative) {
                    Ok(loaded) => loaded,
                    Err(error) if error.code == "not_found" => {
                        self.remove_path(relative)?;
                        stale = true;
                        break;
                    }
                    Err(error) => return Err(error),
                };
                let verified = VerifiedSource::new(&source);
                if !self.index.source_matches_verified(relative, verified) {
                    self.index_source_verified(relative, language, verified)?;
                    stale = true;
                    break;
                }
                let context = self.index.context_verified(candidate, verified).map_err(|_| {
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
                if let Some(kind) = qualified.match_kind {
                    item["qualified_match"] = serde_json::to_value(kind).unwrap_or(Value::Null);
                }
                candidates.push(item);
            }
            if stale {
                continue;
            }
            let _ = refresh;
            let (unindexed, unindexed_truncated) = self.index.unindexed_files(MAX_ITEMS);
            let unindexed: Vec<_> = unindexed
                .into_iter()
                .map(|entry| json!({ "path": entry.path.as_str(), "reason": entry.reason }))
                .collect();
            let mut payload = json!({
                "query": lookup.query,
                "candidates": candidates,
                "truncated": lookup.truncated,
                "coverage": lookup.coverage,
                "registration_truncated": self.registration_truncated,
                "unindexed": unindexed,
                "unindexed_truncated": unindexed_truncated,
                "freshness": freshness,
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
        let paths = string_array(request, "paths", self.limits.max_paths_per_request)?;
        let unique: BTreeSet<_> = paths.into_iter().collect();
        let unique_requested = unique.len();
        self.registration_truncated = unique_requested > self.limits.max_files;
        let selected: Vec<_> = unique.into_iter().take(self.limits.max_files).collect();
        let mut outcomes = Vec::with_capacity(selected.len());
        let mut source_bytes = 0usize;
        let mut processed = 0usize;
        let mut indexed = 0usize;
        for relative in &selected {
            match self.source_len(relative) {
                Ok(bytes) if source_bytes.saturating_add(bytes) <= self.limits.max_batch_source_bytes => {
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
                Ok(Some(outcome)) => {
                    let accepted = outcome.get("state").and_then(Value::as_str)
                        == Some("indexed");
                    indexed += usize::from(accepted);
                    outcomes.push(json!({ "path": relative, "outcome": outcome }));
                }
                Ok(None) => {
                    indexed += 1;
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
        let changed = string_array(request, "changed", self.limits.max_paths_per_request)?;
        let deleted = string_array(request, "deleted", self.limits.max_paths_per_request)?;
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
    focus: Option<(usize, usize)>,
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
    if let Some((start, end)) = focus {
        return Ok(Some((start, end)));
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

fn compact_outline_declaration(
    declaration: &code_outline::Declaration,
    source: &str,
) -> Option<Value> {
    let name = declaration.name.text(source)?;
    let signature = declaration.signature.text(source)?;
    let (signature_excerpt, signature_truncated) = truncate_utf8_excerpt(signature, 256);
    let range = ByteRange {
        start: declaration.range.start(),
        end: declaration.range.end(),
    };
    Some(json!({
        "name": name,
        "kind": serde_json::to_value(AppSymbolKind::from(declaration.kind)).unwrap_or(Value::Null),
        "evidence": serde_json::to_value(EvidenceLevel::Candidate).unwrap_or(Value::Null),
        "range": range,
        "line_range": line_range_json(source, range.start as usize, range.end as usize),
        "signature_excerpt": signature_excerpt,
        "signature_truncated": signature_truncated,
    }))
}

fn truncate_utf8_excerpt(text: &str, max_bytes: usize) -> (String, bool) {
    if text.len() <= max_bytes {
        return (text.to_owned(), false);
    }
    let mut end = max_bytes;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    (text[..end].to_owned(), true)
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
