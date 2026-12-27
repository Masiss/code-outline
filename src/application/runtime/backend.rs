//! Core/outline backend storage and document-entry source access for ApplicationRuntime.

use std::sync::Arc;

use crate::engine::api::Engine;
use crate::engine::cancel::CancelToken;
use crate::engine::frontend::ParsePlan;
use crate::engine::session::{DiagnosticSession, IncrementalSession};
use crate::engine::source::Edit;
use crate::outline::ParseResult;

use super::super::types::{ApplicationError, RuntimeLimits, core_language_id};

use super::super::types::{ApplicationSnapshot, DocumentId, DocumentRevision, ObservedRevision};
use crate::language::Language;

pub(super) struct DocumentEntry {
    pub(super) language: Language,
    pub(super) revision: DocumentRevision,
    pub(super) observed_revision: ObservedRevision,
    pub(super) observed_source_bytes: u32,
    pub(super) observed_is_current: bool,
    pub(super) backend: Backend,
    pub(super) outline_cache: std::cell::RefCell<Option<Arc<ParseResult>>>,
}

pub(super) enum Backend {
    Core(Box<IncrementalSession>),
    CoreDiagnostics(Box<DiagnosticSession>),
    Outline {
        source: Arc<str>,
        parsed: Arc<ParseResult>,
    },
}

impl DocumentEntry {
    #[cfg(feature = "analysis")]
    pub(super) fn status(&self) -> super::super::types::AppParseStatus {
        match &self.backend {
            Backend::Core(session) => session.status().into(),
            Backend::CoreDiagnostics(session) => session.status().into(),
            Backend::Outline { .. } => super::super::types::AppParseStatus::OutlineOnly,
        }
    }

    pub(super) fn source(&self) -> Arc<str> {
        match &self.backend {
            Backend::Core(session) => session.source(),
            Backend::CoreDiagnostics(session) => session.source(),
            Backend::Outline { source, .. } => Arc::clone(source),
        }
    }
}

pub(super) fn backend_source_len(backend: &Backend) -> usize {
    match backend {
        Backend::Core(session) => session.source().len(),
        Backend::CoreDiagnostics(session) => session.source().len(),
        Backend::Outline { source, .. } => source.len(),
    }
}

pub(super) fn open_backend(
    language: Language,
    source: Arc<str>,
    limits: RuntimeLimits,
    parsed_override: Option<Arc<ParseResult>>,
    retain_trees: bool,
) -> Result<Backend, ApplicationError> {
    if source.len() > limits.max_source_bytes {
        return Err(ApplicationError::SourceByteLimit {
            requested: source.len(),
            limit: limits.max_source_bytes,
        });
    }
    if let Some(language_id) = core_language_id(language) {
        if retain_trees {
            let session = Engine::new().open_session_shared(
                language_id,
                ParsePlan::FullSyntax,
                source,
                limits.parse_limits,
            )?;
            Ok(Backend::Core(Box::new(session)))
        } else {
            let session = Engine::new().open_diagnostic_session_shared(
                language_id,
                ParsePlan::FullSyntax,
                source,
                limits.parse_limits,
            )?;
            Ok(Backend::CoreDiagnostics(Box::new(session)))
        }
    } else {
        let parsed = match parsed_override {
            Some(parsed) => parsed,
            None => Arc::new(crate::parse_outline(&source, language)?),
        };
        Ok(Backend::Outline { source, parsed })
    }
}

impl super::ApplicationRuntime {
    /// Apply an edit against an exact current revision. Failed validation or
    /// parsing does not advance the application revision.
    pub fn apply_edit(
        &mut self,
        id: DocumentId,
        expected: DocumentRevision,
        edit: Edit,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        self.apply_edit_internal(id, expected, edit, None, None, None)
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
        self.apply_edit_internal(id, expected, edit, None, Some(cancel), None)
    }

    /// Apply an edit using an already parsed replacement outline for
    /// outline-only backends; core backends still apply incrementally.
    pub fn apply_edit_with_parsed(
        &mut self,
        id: DocumentId,
        expected: DocumentRevision,
        edit: Edit,
        parsed: &ParseResult,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        self.apply_edit_internal(
            id,
            expected,
            edit,
            Some(Arc::new(parsed.clone())),
            None,
            None,
        )
    }

    /// Apply an edit while adopting a caller-owned replacement source Arc.
    /// The source must equal `edit` applied to the current committed source.
    pub fn apply_edit_with_source_shared(
        &mut self,
        id: DocumentId,
        expected: DocumentRevision,
        edit: Edit,
        source: Arc<str>,
        parsed: Option<Arc<ParseResult>>,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        self.apply_edit_internal(id, expected, edit, parsed, None, Some(source))
    }

    /// Open while sharing the caller's immutable source allocation.
    pub fn open_shared(
        &mut self,
        language: Language,
        source: Arc<str>,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        self.open_internal_arc(language, source, None)
    }

    /// Borrow a shared source allocation for the current document revision.
    pub fn source(
        &self,
        id: DocumentId,
        expected: DocumentRevision,
    ) -> Result<Arc<str>, ApplicationError> {
        let entry = self.entry(id)?;
        self.check_revision(id, expected, entry.revision)?;
        Ok(entry.source())
    }

    /// Apply an edit using a shared parsed outline artifact for outline-only
    /// backends; core backends still apply incrementally from source.
    pub fn apply_edit_with_parsed_shared(
        &mut self,
        id: DocumentId,
        expected: DocumentRevision,
        edit: Edit,
        parsed: Arc<ParseResult>,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        self.apply_edit_internal(id, expected, edit, Some(parsed), None, None)
    }

    /// Borrow the canonical runtime lexical document token slice when the
    /// document uses a Core backend.
    pub fn core_lexed_tokens(
        &self,
        id: DocumentId,
        expected: DocumentRevision,
    ) -> Result<Option<&[crate::engine::lex::LosslessToken]>, ApplicationError> {
        let entry = self.entry(id)?;
        self.check_revision(id, expected, entry.revision)?;
        Ok(match &entry.backend {
            Backend::Core(session) => Some(session.lexed_tokens()),
            Backend::CoreDiagnostics(session) => Some(session.lexed_tokens()),
            Backend::Outline { .. } => None,
        })
    }

    /// Return the shared legacy outline artifact for an Outline backend:
    /// `Some(None)` when not outline-backed, `Some(Some(artifact))` when shared.
    pub fn outline_artifact(
        &self,
        id: DocumentId,
        expected: DocumentRevision,
    ) -> Result<Option<Arc<ParseResult>>, ApplicationError> {
        let entry = self.entry(id)?;
        self.check_revision(id, expected, entry.revision)?;
        Ok(match &entry.backend {
            Backend::Outline { parsed, .. } => Some(Arc::clone(parsed)),
            Backend::Core(_) | Backend::CoreDiagnostics(_) => None,
        })
    }

    /// Return the shared legacy outline artifact for either backend: the
    /// backend-owned artifact for outline-only languages or the caller-bound
    /// cached artifact for Core backends (without reparsing). Returns `None`
    /// when no artifact has been supplied and none has been materialized yet.
    pub fn cached_outline_artifact(
        &self,
        id: DocumentId,
        expected: DocumentRevision,
    ) -> Result<Option<Arc<ParseResult>>, ApplicationError> {
        let entry = self.entry(id)?;
        self.check_revision(id, expected, entry.revision)?;
        Ok(match &entry.backend {
            Backend::Outline { parsed, .. } => Some(Arc::clone(parsed)),
            Backend::Core(_) | Backend::CoreDiagnostics(_) => entry.outline_cache.borrow().clone(),
        })
    }
}
