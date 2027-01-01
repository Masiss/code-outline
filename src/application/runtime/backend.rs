//! Core/outline backend storage and document-entry source access for ApplicationRuntime.

use std::sync::Arc;

use crate::engine::api::Engine;
use crate::engine::cancel::CancelToken;
use crate::engine::facts::{DeclarationFact, DeclarationFactKind};
use crate::engine::frontend::ParsePlan;
use crate::engine::lex_incremental::LexDocument;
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
    pub(super) declaration_facts: bool,
    pub(super) outline_cache: std::cell::RefCell<Option<Arc<ParseResult>>>,
}

pub(super) enum Backend {
    Core(Box<IncrementalSession<'static>>),
    CoreDiagnostics(Box<DiagnosticSession<'static>>),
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
    collect_declaration_facts: bool,
    precomputed_lex: Option<Arc<LexDocument>>,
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
            let session = if collect_declaration_facts {
                if let Some(lex) = precomputed_lex {
                    Engine::new().open_diagnostic_session_shared_collecting_declarations_with_lex(
                        language_id,
                        ParsePlan::FullSyntax,
                        source,
                        limits.parse_limits,
                        lex,
                    )?
                } else {
                    Engine::new().open_diagnostic_session_shared_collecting_declarations(
                        language_id,
                        ParsePlan::FullSyntax,
                        source,
                        limits.parse_limits,
                    )?
                }
            } else {
                Engine::new().open_diagnostic_session_shared(
                    language_id,
                    ParsePlan::FullSyntax,
                    source,
                    limits.parse_limits,
                )?
            };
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
        self.open_internal_arc(language, source, None, false, None)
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

impl super::ApplicationRuntime {
    /// Open a Core diagnostics document while capturing frontend-owned
    /// declaration facts during clean item parsing.
    pub fn open_shared_with_declaration_lowering(
        &mut self,
        language: Language,
        source: Arc<str>,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        self.open_internal_arc(language, source, None, true, None)
    }

    /// Open a Core diagnostics document while reusing a caller-tokenized
    /// lossless token document for summary parsing.
    pub fn open_shared_with_declaration_lowering_with_lex(
        &mut self,
        language: Language,
        source: Arc<str>,
        lex: Arc<LexDocument>,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        self.open_internal_arc(language, source, None, true, Some(lex))
    }

    /// Lower declaration facts captured by a Core session into a shared
    /// legacy-shaped outline artifact and cache it in the runtime. Returns
    /// `None` when the session has no captured clean facts.
    pub fn lower_outline_artifact(
        &mut self,
        id: DocumentId,
        expected: DocumentRevision,
    ) -> Result<Option<Arc<ParseResult>>, ApplicationError> {
        let entry = self.entry(id)?;
        self.check_revision(id, expected, entry.revision)?;
        if let Some(parsed) = entry.outline_cache.borrow().clone()
            && !parsed.is_coverage_uncertain()
        {
            return Ok(Some(parsed));
        }
        let source = entry.source();
        let parsed = match materialize_outline_artifact(
            &entry.backend,
            &source,
            entry.language,
            entry.declaration_facts,
        )? {
            Some(parsed) => Some(parsed),
            None if backend_is_clean(&entry.backend)
                && core_language_id(entry.language).is_some() =>
            {
                core_fact_artifact(entry.language, &source)?
            }
            None => None,
        };
        let Some(parsed) = parsed else {
            return Ok(None);
        };
        *entry.outline_cache.borrow_mut() = Some(Arc::clone(&parsed));
        Ok(Some(parsed))
    }

    /// Cache a trusted-caller shared outline artifact for the current Core
    /// document revision (used after explicit legacy fallback parsing).
    pub fn cache_outline_artifact_shared(
        &mut self,
        id: DocumentId,
        expected: DocumentRevision,
        parsed: Arc<ParseResult>,
    ) -> Result<(), ApplicationError> {
        let entry = self.entry(id)?;
        self.check_revision(id, expected, entry.revision)?;
        if matches!(
            entry.backend,
            Backend::Core(_) | Backend::CoreDiagnostics(_)
        ) {
            *entry.outline_cache.borrow_mut() = Some(parsed);
        }
        Ok(())
    }
}

pub(super) fn materialize_outline_artifact(
    backend: &Backend,
    source: &str,
    language: Language,
    declaration_facts: bool,
) -> Result<Option<Arc<ParseResult>>, ApplicationError> {
    let uncertain = backend_coverage_uncertain(backend)
        || crate::engine::regions::unsupported_region_reason(language, source).is_some();
    let parsed = match backend {
        Backend::CoreDiagnostics(session) if declaration_facts => session
            .declaration_facts_ref()
            .map(|facts| outline_from_facts(facts, uncertain))
            .or_else(|| {
                session
                    .declaration_facts()
                    .map(|facts| outline_from_facts(&facts, uncertain))
            }),
        Backend::CoreDiagnostics(_) => None,
        Backend::Core(session) => session
            .declaration_facts()
            .map(|facts| outline_from_facts(&facts, uncertain)),
        Backend::Outline { .. } => None,
    };
    Ok(parsed.map(Arc::new))
}

fn backend_is_clean(backend: &Backend) -> bool {
    use crate::engine::diagnostics::ParseStatus;
    match backend {
        Backend::Core(session) => {
            let snapshot = session.snapshot();
            snapshot.status == ParseStatus::Complete
                && snapshot.diagnostics.is_empty()
                && snapshot.opaque_regions.is_empty()
        }
        Backend::CoreDiagnostics(session) => {
            let snapshot = session.snapshot();
            snapshot.status == ParseStatus::Complete
                && snapshot.diagnostics.is_empty()
                && snapshot.opaque_regions.is_empty()
        }
        Backend::Outline { .. } => false,
    }
}

fn core_fact_artifact(
    language: Language,
    source: &str,
) -> Result<Option<Arc<ParseResult>>, ApplicationError> {
    if core_language_id(language).is_none() {
        return Ok(None);
    }
    let source: Arc<str> = Arc::from(source);
    let backend = open_backend(
        language,
        Arc::clone(&source),
        RuntimeLimits::default(),
        None,
        false,
        true,
        None,
    )?;
    materialize_outline_artifact(&backend, &source, language, true)
}

fn backend_coverage_uncertain(backend: &Backend) -> bool {
    use crate::engine::diagnostics::ParseStatus;
    match backend {
        Backend::Core(session) => {
            let snapshot = session.snapshot();
            snapshot.status != ParseStatus::Complete
                || !snapshot.diagnostics.is_empty()
                || !snapshot.opaque_regions.is_empty()
        }
        Backend::CoreDiagnostics(session) => {
            let snapshot = session.snapshot();
            snapshot.status != ParseStatus::Complete
                || !snapshot.diagnostics.is_empty()
                || !snapshot.opaque_regions.is_empty()
        }
        Backend::Outline { .. } => false,
    }
}

pub(super) fn declaration_artifact(
    backend: &Backend,
    source: &str,
    language: Language,
    declaration_facts: bool,
) -> Result<Arc<ParseResult>, ApplicationError> {
    if let Some(parsed) =
        materialize_outline_artifact(backend, source, language, declaration_facts)?
    {
        return Ok(parsed);
    }
    if let Some(parsed) = core_fact_artifact(language, source)? {
        return Ok(parsed);
    }
    let mut parsed = crate::parse_outline(source, language)?;
    parsed.coverage_uncertain = true;
    Ok(Arc::new(parsed))
}

pub(super) fn outline_from_facts(
    facts: &[DeclarationFact],
    coverage_uncertain: bool,
) -> ParseResult {
    use crate::outline::{
        Declaration, ParseResult as OutlineResult, ScopeId, SymbolKind, TextRange,
    };
    let range =
        |span: crate::span::Span| TextRange::from_usize(span.start as usize, span.end as usize);
    let mut declarations = Vec::with_capacity(facts.len());
    for (index, fact) in facts.iter().enumerate() {
        let kind = match fact.kind {
            DeclarationFactKind::Function => SymbolKind::Function,
            DeclarationFactKind::Class => SymbolKind::Class,
            DeclarationFactKind::Interface => SymbolKind::Interface,
            DeclarationFactKind::Enum => SymbolKind::Enum,
            DeclarationFactKind::Module => SymbolKind::Module,
            DeclarationFactKind::Value => SymbolKind::Value,
            DeclarationFactKind::Alias => SymbolKind::Alias,
        };
        declarations.push(Declaration {
            kind,
            name: range(fact.name),
            range: range(fact.range),
            signature: range(fact.signature),
            parent_scope: fact.parent.map(ScopeId),
            own_scope: fact
                .opens_scope
                .then(|| ScopeId(u32::try_from(index).unwrap_or(u32::MAX))),
            documentation: fact.documentation.map(range),
        });
    }
    OutlineResult {
        declarations,
        documentation_fragments: Vec::new(),
        diagnostics: Vec::new(),
        coverage_uncertain,
    }
}

pub(super) fn source_outline_artifact(
    language: Language,
    source: &str,
) -> Result<Arc<ParseResult>, ApplicationError> {
    let source: Arc<str> = Arc::from(source);
    let backend = open_backend(
        language,
        Arc::clone(&source),
        RuntimeLimits::default(),
        None,
        false,
        true,
        None,
    )?;
    if let Some(parsed) = materialize_outline_artifact(&backend, &source, language, true)? {
        return Ok(parsed);
    }
    if let Backend::Outline { parsed, .. } = backend {
        return Ok(parsed);
    }
    let mut parsed = crate::parse_outline(&source, language)?;
    parsed.coverage_uncertain = true;
    Ok(Arc::new(parsed))
}
