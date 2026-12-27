//! Core/outline backend storage and document-entry source access for ApplicationRuntime.

use std::sync::Arc;

use crate::engine::api::Engine;
use crate::engine::frontend::ParsePlan;
use crate::engine::session::{DiagnosticSession, IncrementalSession};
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
    pub(super) outline_cache: std::cell::RefCell<Option<crate::outline::ParseResult>>,
}

pub(super) enum Backend {
    Core(Box<IncrementalSession>),
    CoreDiagnostics(Box<DiagnosticSession>),
    Outline {
        source: Arc<str>,
        parsed: ParseResult,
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
    parsed_override: Option<&crate::outline::ParseResult>,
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
            Some(parsed) => parsed.clone(),
            None => crate::parse_outline(&source, language)?,
        };
        Ok(Backend::Outline { source, parsed })
    }
}

impl super::ApplicationRuntime {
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
}
