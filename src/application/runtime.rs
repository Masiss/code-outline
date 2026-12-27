use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::engine::cancel::CancelToken;
use crate::engine::query::SyntaxQuery;
use crate::engine::source::Edit;
use crate::language::Language;

use super::types::{
    AppDiagnostic, AppParseStatus, ApplicationError, ApplicationSnapshot, DeclarationView,
    DocumentId, DocumentRevision, ObservedRevision, QueryCapture, RuntimeLimits, RuntimeWork,
    SessionBackend, language_id,
};

mod backend;
mod bound;
mod stats;

use backend::{Backend, DocumentEntry, backend_source_len, open_backend};

/// A bounded, request-driven owner of active documents. All mutations require
/// the caller's expected revision; snapshots and query results are detached DTOs.
pub struct ApplicationRuntime {
    limits: RuntimeLimits,
    retain_trees: bool,
    next_id: u64,
    live_source_bytes: usize,
    documents: BTreeMap<DocumentId, DocumentEntry>,
}

impl ApplicationRuntime {
    #[must_use]
    pub fn new(limits: RuntimeLimits) -> Self {
        Self::with_retention(limits, true)
    }

    /// Construct a runtime that keeps compact item summaries for clean
    /// full-syntax documents and materializes a tree only for recovery/opaque
    /// fallback or structural queries. Declarations/workspace/relationship
    /// consumers that only need diagnostics can use substantially less memory.
    #[must_use]
    pub fn diagnostics_only(limits: RuntimeLimits) -> Self {
        Self::with_retention(limits, false)
    }

    fn with_retention(limits: RuntimeLimits, retain_trees: bool) -> Self {
        Self {
            limits,
            retain_trees,
            next_id: 1,
            live_source_bytes: 0,
            documents: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn with_defaults() -> Self {
        Self::new(RuntimeLimits::default())
    }

    pub fn open(
        &mut self,
        language: Language,
        source: impl Into<String>,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        let source = Arc::from(source.into().into_boxed_str());
        self.open_internal_arc(language, source, None)
    }

    /// Open a document using an already parsed outline for outline-only
    /// backends; core backends still build their incremental session.
    pub fn open_with_parsed(
        &mut self,
        language: Language,
        source: impl Into<String>,
        parsed: &crate::outline::ParseResult,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        let source = Arc::from(source.into().into_boxed_str());
        self.open_internal_arc(language, source, Some(Arc::new(parsed.clone())))
    }

    fn open_internal_arc(
        &mut self,
        language: Language,
        source: Arc<str>,
        parsed: Option<Arc<crate::outline::ParseResult>>,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        if self.documents.len() >= self.limits.max_open_documents {
            return Err(ApplicationError::DocumentLimit);
        }
        self.check_source_limits(source.len(), self.live_source_bytes)?;
        let id = DocumentId(self.next_id);
        let next_id = self
            .next_id
            .checked_add(1)
            .ok_or(ApplicationError::RevisionExhausted(id))?;
        let backend = open_backend(language, source, self.limits, parsed, self.retain_trees)?;
        let source_bytes = backend_source_len(&backend);
        let entry = DocumentEntry {
            language,
            revision: DocumentRevision(1),
            observed_revision: ObservedRevision(1),
            observed_source_bytes: u32::try_from(source_bytes).unwrap_or(u32::MAX),
            observed_is_current: true,
            backend,
            outline_cache: RefCell::new(None),
        };
        self.live_source_bytes += source_bytes;
        self.documents.insert(id, entry);
        self.next_id = next_id;
        self.snapshot(id)
    }

    /// Replace the current source with a fresh parser session/outline.
    pub fn replace(
        &mut self,
        id: DocumentId,
        expected: DocumentRevision,
        source: impl Into<String>,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        let entry = self.entry(id)?;
        self.check_revision(id, expected, entry.revision)?;
        let revision = next_revision(id, entry.revision)?;
        let observed_revision = next_observed_revision(id, entry.observed_revision)?;
        let source = source.into();
        let old_len = entry.source().len();
        let requested_total = self
            .live_source_bytes
            .saturating_sub(old_len)
            .saturating_add(source.len());
        self.check_source_limits(source.len(), requested_total.saturating_sub(source.len()))?;
        if requested_total > self.limits.max_total_source_bytes {
            return Err(ApplicationError::TotalSourceByteLimit {
                requested: requested_total,
                limit: self.limits.max_total_source_bytes,
            });
        }
        let source = Arc::from(source.into_boxed_str());
        let backend = open_backend(entry.language, source, self.limits, None, self.retain_trees)?;
        let new_len = backend_source_len(&backend);
        let entry = self.documents.get_mut(&id).expect("entry checked above");
        entry.backend = backend;
        entry.revision = revision;
        entry.observed_revision = observed_revision;
        entry.observed_source_bytes = u32::try_from(new_len).unwrap_or(u32::MAX);
        entry.observed_is_current = true;
        *entry.outline_cache.borrow_mut() = None;
        self.live_source_bytes = self.live_source_bytes - old_len + new_len;
        self.snapshot(id)
    }

    /// Apply an edit against an exact current revision. Failed validation or
    /// parsing does not advance the application revision.
    pub fn apply_edit(
        &mut self,
        id: DocumentId,
        expected: DocumentRevision,
        edit: Edit,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        self.apply_edit_internal(id, expected, edit, None, None)
    }

    /// Apply an edit with cooperative cancellation. Cancellation leaves the
    /// committed revision/source/tree unchanged and returns a snapshot with
    /// `AppParseStatus::Cancelled`.
    pub fn apply_edit_cancellable(
        &mut self,
        id: DocumentId,
        expected: DocumentRevision,
        edit: Edit,
        cancel: &CancelToken,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        self.apply_edit_internal(id, expected, edit, None, Some(cancel))
    }

    /// Apply an edit using an already parsed replacement outline for
    /// outline-only backends; core backends still apply incrementally.
    pub fn apply_edit_with_parsed(
        &mut self,
        id: DocumentId,
        expected: DocumentRevision,
        edit: Edit,
        parsed: &crate::outline::ParseResult,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        self.apply_edit_internal(id, expected, edit, Some(Arc::new(parsed.clone())), None)
    }

    fn apply_edit_internal(
        &mut self,
        id: DocumentId,
        expected: DocumentRevision,
        edit: Edit,
        parsed_override: Option<Arc<crate::outline::ParseResult>>,
        cancel: Option<&CancelToken>,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        let entry = self.entry(id)?;
        self.check_revision(id, expected, entry.revision)?;
        if cancel.is_some_and(CancelToken::is_cancelled) {
            let mut snapshot = self.snapshot(id)?;
            snapshot.status = AppParseStatus::Cancelled;
            return Ok(snapshot);
        }
        let revision = next_revision(id, entry.revision)?;
        let old_source = entry.source();
        edit.validate(&old_source)
            .map_err(crate::engine::frontend::EngineError::InvalidEdit)?;
        let new_len = old_source
            .len()
            .saturating_sub((edit.end - edit.start) as usize)
            .saturating_add(edit.replacement.len());
        self.check_source_limits(new_len, self.live_source_bytes - old_source.len())?;
        let requested_total = self.live_source_bytes - old_source.len() + new_len;
        if requested_total > self.limits.max_total_source_bytes {
            return Err(ApplicationError::TotalSourceByteLimit {
                requested: requested_total,
                limit: self.limits.max_total_source_bytes,
            });
        }
        let observed_revision = next_observed_revision(id, self.entry(id)?.observed_revision)?;
        let entry = self.documents.get_mut(&id).expect("entry checked above");
        let mut rollback_status: Option<AppParseStatus> = None;
        match &mut entry.backend {
            Backend::Core(session) => {
                let result = match cancel {
                    Some(token) => session.apply_edit_cancellable(edit, token)?,
                    None => session.apply_edit(edit)?,
                };
                if result.status == crate::engine::diagnostics::ParseStatus::Cancelled
                    || matches!(
                        result.status,
                        crate::engine::diagnostics::ParseStatus::ResourceExceeded(_)
                    )
                {
                    rollback_status = Some(result.status.into());
                }
            }
            Backend::CoreDiagnostics(session) => {
                let result = match cancel {
                    Some(token) => session.apply_edit_cancellable(edit, token)?,
                    None => session.apply_edit(edit)?,
                };
                if result.status == crate::engine::diagnostics::ParseStatus::Cancelled
                    || matches!(
                        result.status,
                        crate::engine::diagnostics::ParseStatus::ResourceExceeded(_)
                    )
                {
                    rollback_status = Some(result.status.into());
                }
            }
            Backend::Outline { source, parsed } => {
                let new_source = edit
                    .apply(source)
                    .map_err(crate::engine::frontend::EngineError::InvalidEdit)?;
                if cancel.is_some_and(CancelToken::is_cancelled) {
                    rollback_status = Some(AppParseStatus::Cancelled);
                } else {
                    let new_parsed = match parsed_override {
                        Some(parsed) => parsed,
                        None => Arc::new(crate::parse_outline(&new_source, entry.language)?),
                    };
                    if cancel.is_some_and(CancelToken::is_cancelled) {
                        rollback_status = Some(AppParseStatus::Cancelled);
                    } else {
                        *source = Arc::from(new_source);
                        *parsed = new_parsed;
                    }
                }
            }
        }
        if let Some(status) = rollback_status {
            entry.observed_revision = observed_revision;
            entry.observed_source_bytes = u32::try_from(new_len).unwrap_or(u32::MAX);
            entry.observed_is_current = false;
            let mut snapshot = self.snapshot(id)?;
            snapshot.status = status;
            return Ok(snapshot);
        }
        entry.revision = revision;
        entry.observed_revision = observed_revision;
        entry.observed_source_bytes = u32::try_from(new_len).unwrap_or(u32::MAX);
        entry.observed_is_current = true;
        *entry.outline_cache.borrow_mut() = None;
        self.live_source_bytes = requested_total;
        self.snapshot(id)
    }

    /// Return a compact immutable snapshot without transferring tree/source ownership.
    pub fn snapshot(&self, id: DocumentId) -> Result<ApplicationSnapshot, ApplicationError> {
        let entry = self.entry(id)?;
        let language = language_id(entry.language);
        match &entry.backend {
            Backend::Core(session) => {
                let snapshot = session.snapshot();
                Ok(ApplicationSnapshot {
                    document_id: id,
                    revision: entry.revision,
                    observed_revision: entry.observed_revision,
                    language_id: language,
                    source_bytes: u32::try_from(snapshot.source.len()).unwrap_or(u32::MAX),
                    observed_source_bytes: entry.observed_source_bytes,
                    observed_is_current: entry.observed_is_current,
                    backend: SessionBackend::IncrementalCore,
                    status: snapshot.status.into(),
                    diagnostics: snapshot
                        .diagnostics
                        .into_iter()
                        .map(AppDiagnostic::from)
                        .collect(),
                    opaque_regions: snapshot
                        .opaque_regions
                        .into_iter()
                        .map(Into::into)
                        .collect(),
                    work: Some(RuntimeWork::from(&snapshot.work)),
                })
            }
            Backend::CoreDiagnostics(session) => {
                let snapshot = session.snapshot();
                Ok(ApplicationSnapshot {
                    document_id: id,
                    revision: entry.revision,
                    observed_revision: entry.observed_revision,
                    language_id: language,
                    source_bytes: u32::try_from(snapshot.source.len()).unwrap_or(u32::MAX),
                    observed_source_bytes: entry.observed_source_bytes,
                    observed_is_current: entry.observed_is_current,
                    backend: SessionBackend::IncrementalCore,
                    status: snapshot.status.into(),
                    diagnostics: snapshot
                        .diagnostics
                        .into_iter()
                        .map(AppDiagnostic::from)
                        .collect(),
                    opaque_regions: snapshot
                        .opaque_regions
                        .into_iter()
                        .map(Into::into)
                        .collect(),
                    work: Some(RuntimeWork::from(&snapshot.work)),
                })
            }
            Backend::Outline { source, parsed } => Ok(ApplicationSnapshot {
                document_id: id,
                revision: entry.revision,
                observed_revision: entry.observed_revision,
                language_id: language,
                source_bytes: u32::try_from(source.len()).unwrap_or(u32::MAX),
                observed_source_bytes: entry.observed_source_bytes,
                observed_is_current: entry.observed_is_current,
                backend: SessionBackend::LegacyOutline,
                status: AppParseStatus::OutlineOnly,
                diagnostics: parsed
                    .diagnostics
                    .iter()
                    .copied()
                    .map(AppDiagnostic::from)
                    .collect(),
                opaque_regions: Vec::new(),
                work: None,
            }),
        }
    }

    /// Extract compact declaration candidates from the current source on demand.
    pub fn declarations(
        &self,
        id: DocumentId,
        expected: DocumentRevision,
    ) -> Result<Vec<DeclarationView>, ApplicationError> {
        let entry = self.entry(id)?;
        self.check_revision(id, expected, entry.revision)?;
        let source = entry.source();
        match &entry.backend {
            Backend::Outline { parsed, .. } => Ok(parsed
                .declarations
                .iter()
                .filter_map(|declaration| {
                    DeclarationView::from_outline(
                        id,
                        entry.revision,
                        entry.language,
                        &source,
                        *declaration,
                        256,
                    )
                })
                .collect()),
            Backend::Core(_) | Backend::CoreDiagnostics(_) => {
                if let Some(parsed) = entry.outline_cache.borrow().as_ref() {
                    return Ok(parsed
                        .declarations
                        .iter()
                        .filter_map(|declaration| {
                            DeclarationView::from_outline(
                                id,
                                entry.revision,
                                entry.language,
                                &source,
                                *declaration,
                                256,
                            )
                        })
                        .collect());
                }
                let parsed = crate::parse_outline(&source, entry.language)?;
                let declarations = parsed
                    .declarations
                    .iter()
                    .filter_map(|declaration| {
                        DeclarationView::from_outline(
                            id,
                            entry.revision,
                            entry.language,
                            &source,
                            *declaration,
                            256,
                        )
                    })
                    .collect();
                *entry.outline_cache.borrow_mut() = Some(parsed);
                Ok(declarations)
            }
        }
    }

    /// Query a core syntax tree. Outline-only languages return Unsupported rather
    /// than an empty result that could be mistaken for no matches.
    pub fn query(
        &self,
        id: DocumentId,
        expected: DocumentRevision,
        syntax: &SyntaxQuery,
    ) -> Result<Vec<QueryCapture>, ApplicationError> {
        let entry = self.entry(id)?;
        self.check_revision(id, expected, entry.revision)?;
        match &entry.backend {
            Backend::Core(session) => {
                let snapshot = session.snapshot();
                let opaque = !snapshot.opaque_regions.is_empty();
                Ok(session
                    .query(syntax)
                    .into_iter()
                    .map(|capture| {
                        QueryCapture::from_core(
                            id,
                            entry.revision,
                            language_id(entry.language),
                            capture,
                            snapshot.status,
                            opaque,
                        )
                    })
                    .collect())
            }
            Backend::CoreDiagnostics(session) => {
                let snapshot = session.snapshot();
                let opaque = !snapshot.opaque_regions.is_empty();
                let captures = session.query(syntax).map_err(ApplicationError::Engine)?;
                Ok(captures
                    .into_iter()
                    .map(|capture| {
                        QueryCapture::from_core(
                            id,
                            entry.revision,
                            language_id(entry.language),
                            capture,
                            snapshot.status,
                            opaque,
                        )
                    })
                    .collect())
            }
            Backend::Outline { .. } => Err(ApplicationError::UnsupportedCapability {
                language_id: language_id(entry.language),
                capability: "structural_query",
            }),
        }
    }

    /// Drop an active document only when the caller names its current revision.
    pub fn close(
        &mut self,
        id: DocumentId,
        expected: DocumentRevision,
    ) -> Result<(), ApplicationError> {
        let entry = self.entry(id)?;
        self.check_revision(id, expected, entry.revision)?;
        let entry = self.documents.remove(&id).expect("entry checked above");
        self.live_source_bytes -= entry.source().len();
        Ok(())
    }

    #[cfg(feature = "analysis")]
    pub fn analyze(
        &self,
        id: DocumentId,
        expected: DocumentRevision,
        options: crate::analysis::AnalysisOptions,
    ) -> Result<RevisionedAnalysis, ApplicationError> {
        let entry = self.entry(id)?;
        self.check_revision(id, expected, entry.revision)?;
        if !matches!(entry.language, Language::JavaScript | Language::TypeScript) {
            return Err(ApplicationError::UnsupportedCapability {
                language_id: language_id(entry.language),
                capability: "bounded_semantic_analysis",
            });
        }
        let source = entry.source();
        let analysis = crate::analysis::analyze(&source, options);
        Ok(RevisionedAnalysis {
            document_id: id,
            revision: entry.revision,
            language_id: language_id(entry.language),
            parse_status: entry.status(),
            result: analysis,
        })
    }

    fn check_source_limits(
        &self,
        source_len: usize,
        other_live_source_bytes: usize,
    ) -> Result<(), ApplicationError> {
        if source_len > self.limits.max_source_bytes {
            return Err(ApplicationError::SourceByteLimit {
                requested: source_len,
                limit: self.limits.max_source_bytes,
            });
        }
        let total = source_len.saturating_add(other_live_source_bytes);
        if total > self.limits.max_total_source_bytes {
            return Err(ApplicationError::TotalSourceByteLimit {
                requested: total,
                limit: self.limits.max_total_source_bytes,
            });
        }
        Ok(())
    }

    fn entry(&self, id: DocumentId) -> Result<&DocumentEntry, ApplicationError> {
        self.documents
            .get(&id)
            .ok_or(ApplicationError::UnknownDocument(id))
    }

    fn check_revision(
        &self,
        id: DocumentId,
        expected: DocumentRevision,
        current: DocumentRevision,
    ) -> Result<(), ApplicationError> {
        if expected != current {
            Err(ApplicationError::StaleRevision {
                document_id: id,
                expected,
                current,
            })
        } else {
            Ok(())
        }
    }
}

fn next_revision(
    id: DocumentId,
    current: DocumentRevision,
) -> Result<DocumentRevision, ApplicationError> {
    current
        .0
        .checked_add(1)
        .map(DocumentRevision)
        .ok_or(ApplicationError::RevisionExhausted(id))
}

fn next_observed_revision(
    id: DocumentId,
    current: ObservedRevision,
) -> Result<ObservedRevision, ApplicationError> {
    current
        .0
        .checked_add(1)
        .map(ObservedRevision)
        .ok_or(ApplicationError::RevisionExhausted(id))
}

#[cfg(feature = "analysis")]
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct RevisionedAnalysis {
    pub document_id: DocumentId,
    pub revision: DocumentRevision,
    pub language_id: &'static str,
    pub parse_status: AppParseStatus,
    pub result: crate::analysis::AnalysisResult,
}
