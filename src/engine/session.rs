//! Incremental parsing session: incremental lossless lexing, validated
//! conservative regional reparse with top-level and interior statement reuse,
//! and fresh-parse equivalence.

use crate::engine::budget::{ParseLimits, StructuralBlockCache, WorkCounters};
use crate::engine::cancel::CancelToken;
use crate::engine::diagnostics::{CoreDiagnostic, ParseStatus};
use crate::engine::frontend::{
    CoreParseResult, EngineError, Frontend, OpaqueRegion, ParsePlan, SourceSegment,
    parse_lexed_module_with_state,
};
use crate::engine::lex::{LosslessToken, validate_lossless_tokens};
use crate::engine::lex_incremental::LexDocument;
use crate::engine::query::{Capture, SyntaxQuery, query};
use crate::engine::query_text::{CompiledQuery, QueryError, QueryLimits};
use crate::engine::reuse::ReuseCandidates;
use crate::engine::schema::NodeFlags;
use crate::engine::session_state::{SessionParseState, SessionParseStats};
use crate::engine::source::Edit;
use crate::engine::tree::{AmbiguityForest, CoreTree};
use std::sync::Arc;

mod diagnostic;
#[path = "session/localized.rs"]
mod localized;
#[path = "session/memory.rs"]
mod memory;
#[path = "session/raw_tokens.rs"]
mod raw_tokens;
#[path = "session/reuse_collector.rs"]
mod reuse_collector;
mod snapshot;
mod source_edit;
mod validation;

pub use diagnostic::{DiagnosticMemoryStats, DiagnosticSession, DiagnosticSnapshot};
pub use memory::SessionMemoryStats;
pub use snapshot::DocumentSnapshot;

pub struct IncrementalSession<'frontend> {
    frontend: &'frontend dyn Frontend,
    plan: ParsePlan,
    limits: ParseLimits,
    source: Arc<str>,
    revision: u64,
    tree: CoreTree,
    diagnostics: Vec<CoreDiagnostic>,
    ambiguity_forests: Vec<AmbiguityForest>,
    opaque_regions: Vec<OpaqueRegion>,
    source_map: Vec<SourceSegment>,
    status: ParseStatus,
    work: WorkCounters,
    lex_document: LexDocument,
    last_fallback_reason: Option<&'static str>,
    last_lex_converged: bool,
    parser_state: Option<Box<dyn SessionParseState>>,
    structural_cache: Arc<std::sync::Mutex<StructuralBlockCache>>,
}

impl Clone for IncrementalSession<'_> {
    fn clone(&self) -> Self {
        Self {
            frontend: self.frontend,
            plan: self.plan,
            limits: self.limits,
            source: Arc::clone(&self.source),
            revision: self.revision,
            tree: self.tree.clone(),
            diagnostics: self.diagnostics.clone(),
            ambiguity_forests: self.ambiguity_forests.clone(),
            opaque_regions: self.opaque_regions.clone(),
            source_map: self.source_map.clone(),
            status: self.status,
            work: self.work.clone(),
            lex_document: self.lex_document.clone(),
            last_fallback_reason: self.last_fallback_reason,
            last_lex_converged: self.last_lex_converged,
            parser_state: self.frontend.open_session_state(),
            structural_cache: Arc::clone(&self.structural_cache),
        }
    }
}

impl<'frontend> IncrementalSession<'frontend> {
    pub fn open(
        frontend: &'frontend dyn Frontend,
        plan: ParsePlan,
        source: impl Into<String>,
        limits: ParseLimits,
    ) -> Result<Self, EngineError> {
        let source = Arc::from(source.into().into_boxed_str());
        Self::open_arc(frontend, plan, source, limits)
    }

    /// Open while sharing the caller's immutable source allocation.
    pub fn open_shared(
        frontend: &'frontend dyn Frontend,
        plan: ParsePlan,
        source: Arc<str>,
        limits: ParseLimits,
    ) -> Result<Self, EngineError> {
        Self::open_arc(frontend, plan, source, limits)
    }

    fn open_arc(
        frontend: &'frontend dyn Frontend,
        plan: ParsePlan,
        source: Arc<str>,
        limits: ParseLimits,
    ) -> Result<Self, EngineError> {
        if !frontend.supports_plan(plan) {
            return Err(EngineError::UnsupportedPlan(plan.name()));
        }
        if source.len() > u32::MAX as usize || source.len() as u64 > limits.max_source_bytes {
            return Err(EngineError::SourceTooLarge);
        }
        let lex_document = frontend.tokenize_document(&source);
        validate_lossless_tokens(&source, &lex_document.lexed.tokens)
            .map_err(EngineError::InvalidTokenStream)?;
        let mut empty = ReuseCandidates::new();
        let mut parser_state = frontend.open_session_state();
        let structural_cache = Arc::new(std::sync::Mutex::new(StructuralBlockCache::default()));
        let outcome = parse_lexed_module_with_state(
            frontend,
            &source,
            plan,
            limits,
            &lex_document.lexed,
            source.len() as u64,
            &mut empty,
            parser_state.as_deref_mut(),
            None,
            Some(Arc::clone(&structural_cache)),
        )?;
        let result = outcome.result;
        Ok(Self {
            frontend,
            plan,
            limits,
            source,
            revision: 1,
            tree: result.tree,
            diagnostics: result.diagnostics,
            ambiguity_forests: result.ambiguity_forests,
            opaque_regions: result.opaque_regions,
            source_map: result.source_map,
            status: result.status,
            work: result.work,
            lex_document,
            last_fallback_reason: None,
            last_lex_converged: true,
            parser_state,
            structural_cache,
        })
    }

    #[must_use]
    pub fn source(&self) -> Arc<str> {
        Arc::clone(&self.source)
    }

    /// Borrow the canonical lossless token sequence for this revision.
    #[must_use]
    pub fn lexed_tokens(&self) -> &[LosslessToken] {
        &self.lex_document.lexed.tokens
    }

    #[must_use]
    pub fn revision(&self) -> u64 {
        self.revision
    }

    #[must_use]
    pub fn tree(&self) -> CoreTree {
        self.tree.clone()
    }

    #[must_use]
    pub fn diagnostics(&self) -> &[CoreDiagnostic] {
        &self.diagnostics
    }

    #[must_use]
    pub fn status(&self) -> ParseStatus {
        self.status
    }

    #[must_use]
    pub fn work(&self) -> &WorkCounters {
        &self.work
    }

    #[must_use]
    pub fn limits(&self) -> &ParseLimits {
        &self.limits
    }

    #[must_use]
    pub fn last_fallback_reason(&self) -> Option<&'static str> {
        self.last_fallback_reason
    }

    #[must_use]
    pub fn last_lex_converged(&self) -> bool {
        self.last_lex_converged
    }

    /// Session-owned incremental parser checkpoint stats. Zero counters for
    /// frontends without mutable incremental parser state.
    #[must_use]
    pub fn incremental_state_stats(&self) -> SessionParseStats {
        self.parser_state
            .as_ref()
            .map_or_else(SessionParseStats::default, |state| state.stats())
    }

    /// Drop retained session incremental parser checkpoints.
    pub fn reset_incremental_state(&mut self) {
        if let Some(state) = self.parser_state.as_mut() {
            state.reset();
        }
    }

    fn apply_edit_inner(
        &mut self,
        edit: Edit,
        cancel: Option<&CancelToken>,
        source_override: Option<Arc<str>>,
    ) -> Result<CoreParseResult, EngineError> {
        if cancel.is_some_and(CancelToken::is_cancelled) {
            return Ok(self.cancelled_result(self.work.clone()));
        }
        edit.validate(&self.source)
            .map_err(EngineError::InvalidEdit)?;
        let new_source: Arc<str> = match source_override {
            Some(source) => {
                if !edit.matches_result(&self.source, &source) {
                    return Err(EngineError::InvalidEdit(
                        crate::engine::source::SourceError::SourceMismatch,
                    ));
                }
                source
            }
            None => Arc::from(
                edit.apply(&self.source)
                    .map_err(EngineError::InvalidEdit)?
                    .into_boxed_str(),
            ),
        };
        if new_source.len() > u32::MAX as usize {
            return Err(EngineError::SourceTooLarge);
        }
        let old_token_count = self.lex_document.lexed.tokens.len();
        let mut replacement_lex_document = None;
        let mut reused_old_prefix = None;
        let mut lex_document_touched = false;
        // Subdivided tree leaves (component templates, JSX/TSX) need the old
        // lex document for byte-boundary mapping during localized reuse.
        let tree_subdivides_raw_tokens = raw_tokens::tree_subdivides_raw_tokens(
            &self.tree.root,
            old_token_count,
            &self.lex_document.lexed.tokens,
        );
        let prefer_out_of_place_lex = tree_subdivides_raw_tokens
            || self.frontend.prefer_out_of_place_lex(
                &self.source,
                &self.lex_document.lexed.tokens,
                &edit,
                &new_source,
            );
        let prefix_in_place = if prefer_out_of_place_lex {
            Ok(None)
        } else {
            self.frontend.lex_prefix_in_place(
                &self.source,
                &mut self.lex_document,
                &edit,
                &new_source,
            )
        };
        let (bytes_scanned, segments, mut fallback_reason, converged) = match prefix_in_place {
            Ok(Some(appended)) => {
                reused_old_prefix = Some(appended.old_token_count);
                lex_document_touched = true;
                (
                    appended.bytes_scanned,
                    appended.reused_segments,
                    None,
                    appended.converged,
                )
            }
            Ok(None) | Err(_) => {
                let allow_in_place = self.parser_state.is_none() && !prefer_out_of_place_lex;
                let in_place = if allow_in_place {
                    self.frontend.lex_incremental_in_place(
                        &self.source,
                        &mut self.lex_document,
                        &edit,
                        &new_source,
                    )
                } else {
                    Ok(None)
                };
                match in_place {
                    Ok(Some(in_place)) => {
                        lex_document_touched = true;
                        (
                            in_place.bytes_scanned,
                            in_place.reused_segments,
                            None,
                            in_place.converged,
                        )
                    }
                    Ok(None) => match self.frontend.lex_incremental(
                        &self.source,
                        &self.lex_document,
                        &edit,
                        &new_source,
                    ) {
                        Ok(incremental) => {
                            let segments = incremental.reused_segments;
                            replacement_lex_document = Some(incremental.document);
                            (
                                incremental.bytes_scanned,
                                segments,
                                None,
                                incremental.converged,
                            )
                        }
                        Err(reason) => {
                            let document = self.frontend.tokenize_document(&new_source);
                            validate_lossless_tokens(&new_source, &document.lexed.tokens)
                                .map_err(EngineError::InvalidTokenStream)?;
                            replacement_lex_document = Some(document);
                            (new_source.len() as u64, Vec::new(), Some(reason), false)
                        }
                    },
                    Err(reason) => {
                        lex_document_touched = true;
                        let document = self.frontend.tokenize_document(&new_source);
                        validate_lossless_tokens(&new_source, &document.lexed.tokens)
                            .map_err(EngineError::InvalidTokenStream)?;
                        replacement_lex_document = Some(document);
                        (new_source.len() as u64, Vec::new(), Some(reason), false)
                    }
                }
            }
        };
        if cancel.is_some_and(CancelToken::is_cancelled) {
            self.restore_lex_after_rollback(lex_document_touched);
            return Ok(self.cancelled_result(self.work.clone()));
        }
        // Recovered trees lack per-subtree diagnostic ownership; parse fresh.
        let root_flags = self.tree.root.flags;
        let conservative_reparse = self.status != ParseStatus::Complete
            || !self.diagnostics.is_empty()
            || root_flags.intersects(NodeFlags::ERROR | NodeFlags::RECOVERED | NodeFlags::PARTIAL);
        if let Some(result) = self.try_reuse_parse_invariant_tree(
            &edit,
            &new_source,
            &mut replacement_lex_document,
            &segments,
            fallback_reason,
            bytes_scanned,
            converged,
        ) {
            return Ok(result);
        }
        let current_tokens = match replacement_lex_document.as_ref() {
            Some(document) => &document.lexed.tokens,
            None => &self.lex_document.lexed.tokens,
        };
        let current_lexed_diagnostics = match replacement_lex_document.as_ref() {
            Some(document) => document.lexed.diagnostics.as_slice(),
            None => self.lex_document.lexed.diagnostics.as_slice(),
        };
        let force_fresh = validation::document_validation_has_findings(
            self.frontend,
            &new_source,
            current_tokens,
            replacement_lex_document
                .as_ref()
                .map(|_| self.lex_document.lexed.tokens.as_slice()),
            &segments,
            &edit,
            self.status == ParseStatus::Complete && self.diagnostics.is_empty(),
            current_lexed_diagnostics.is_empty(),
        );
        let (mut result, localized_used) = {
            let lexed_diagnostics = match replacement_lex_document.as_ref() {
                Some(document) => document.lexed.diagnostics.as_slice(),
                None => self.lex_document.lexed.diagnostics.as_slice(),
            };
            let mut state_noted = false;
            if fallback_reason.is_none()
                && !force_fresh
                && !conservative_reparse
                && let Some(state) = self.parser_state.as_mut()
            {
                let old_tokens_slice = raw_tokens::old_tokens_for_edit(
                    replacement_lex_document.as_ref(),
                    &self.lex_document,
                    reused_old_prefix,
                    current_tokens,
                )?;
                state.note_edit(
                    &edit,
                    &self.source,
                    &new_source,
                    old_tokens_slice,
                    current_tokens,
                    &segments,
                    converged,
                );
                state_noted = true;
            }
            let mut local_state = self.parser_state.take();
            let loc_state = (!conservative_reparse && !force_fresh)
                .then_some(local_state.as_mut())
                .flatten();
            let validation_local =
                force_fresh && self.frontend.localized_region_owns_validation_diagnostics();
            let localized = if fallback_reason.is_none()
                && (!force_fresh || validation_local)
                && (!conservative_reparse || self.frontend.localized_region_owns_diagnostics())
            {
                self.try_apply_localized(
                    &edit,
                    old_token_count,
                    current_tokens,
                    &segments,
                    &new_source,
                    bytes_scanned,
                    lexed_diagnostics,
                    cancel,
                    loc_state,
                    replacement_lex_document.is_some(),
                )
            } else {
                None
            };
            self.parser_state = local_state;
            let localized_used = localized.is_some();
            let result = if let Some(result) = localized {
                if (conservative_reparse || force_fresh)
                    && let Some(state) = self.parser_state.as_mut()
                {
                    state.reset();
                }
                result
            } else {
                if conservative_reparse && fallback_reason.is_none() {
                    fallback_reason = Some("recovered_state_conservative");
                }
                let mut candidates = ReuseCandidates::new();
                if !conservative_reparse && !force_fresh {
                    self.collect_reuse_candidates(
                        &edit,
                        &new_source,
                        old_token_count,
                        current_tokens,
                        &segments,
                        &mut candidates,
                    );
                }
                if conservative_reparse || force_fresh {
                    // Recovered/diagnostic stateful checkpoints or whole-document
                    // validation findings require the canonical fresh parse path
                    // for exact diagnostics/tree equivalence.
                    if let Some(state) = self.parser_state.as_mut() {
                        state.reset();
                    }
                } else if self.parser_state.is_some() && !state_noted {
                    let old_tokens_slice = raw_tokens::old_tokens_for_edit(
                        replacement_lex_document.as_ref(),
                        &self.lex_document,
                        reused_old_prefix,
                        current_tokens,
                    )?;
                    if let Some(state) = self.parser_state.as_mut() {
                        state.note_edit(
                            &edit,
                            &self.source,
                            &new_source,
                            old_tokens_slice,
                            current_tokens,
                            &segments,
                            converged,
                        );
                    }
                }
                let lexed_for_parse = match replacement_lex_document.as_ref() {
                    Some(document) => &document.lexed,
                    None => &self.lex_document.lexed,
                };
                let state_for_parse = if conservative_reparse || force_fresh {
                    None
                } else {
                    self.parser_state.as_deref_mut()
                };
                let outcome = match parse_lexed_module_with_state(
                    self.frontend,
                    &new_source,
                    self.plan,
                    self.limits,
                    lexed_for_parse,
                    bytes_scanned,
                    &mut candidates,
                    state_for_parse,
                    cancel.cloned(),
                    Some(Arc::clone(&self.structural_cache)),
                ) {
                    Ok(outcome) => outcome,
                    Err(error) => {
                        self.restore_lex_after_rollback(lex_document_touched);
                        return Err(error);
                    }
                };
                let mut result = outcome.result;
                result.work.incremental_fallbacks = u64::from(fallback_reason.is_some());
                result
            };
            (result, localized_used)
        };
        if (result.status != ParseStatus::Complete || !result.diagnostics.is_empty())
            && !force_fresh
            && !conservative_reparse
            && !localized_used
        {
            if let Some(state) = self.parser_state.as_mut() {
                state.reset();
            }
            let lexed_for_fresh = match replacement_lex_document.as_ref() {
                Some(document) => &document.lexed,
                None => &self.lex_document.lexed,
            };
            let mut fresh_candidates = ReuseCandidates::new();
            let fresh_outcome = match parse_lexed_module_with_state(
                self.frontend,
                &new_source,
                self.plan,
                self.limits,
                lexed_for_fresh,
                bytes_scanned,
                &mut fresh_candidates,
                None,
                cancel.cloned(),
                Some(Arc::clone(&self.structural_cache)),
            ) {
                Ok(outcome) => outcome,
                Err(error) => {
                    self.restore_lex_after_rollback(lex_document_touched);
                    return Err(error);
                }
            };
            let mut fresh_result = fresh_outcome.result;
            fresh_result.work.incremental_fallbacks = u64::from(fallback_reason.is_some());
            result = fresh_result;
        }
        if result.status == ParseStatus::Cancelled
            || matches!(result.status, ParseStatus::ResourceExceeded(_))
        {
            let status = result.status;
            let work = result.work;
            self.restore_lex_after_rollback(lex_document_touched);
            return Ok(self.rolled_back_result(status, work));
        }
        self.source = new_source;
        self.revision = self.revision.saturating_add(1);
        self.tree = result.tree.clone();
        self.diagnostics = result.diagnostics.clone();
        self.ambiguity_forests = result.ambiguity_forests.clone();
        self.opaque_regions = result.opaque_regions.clone();
        self.source_map = result.source_map.clone();
        self.status = result.status;
        self.work = result.work.clone();
        if let Some(document) = replacement_lex_document {
            self.lex_document = document;
        }
        self.last_fallback_reason = fallback_reason;
        self.last_lex_converged = converged;
        Ok(result)
    }
    #[must_use]
    pub fn query(&self, syntax: &SyntaxQuery) -> Vec<Capture> {
        query(&self.tree, syntax)
    }
    /// Execute a compiled textual structural query over this snapshot.
    pub fn query_text(
        &self,
        query: &CompiledQuery,
        range: Option<crate::span::Span>,
        limits: QueryLimits,
    ) -> Result<Vec<Capture>, QueryError> {
        query.execute(&self.tree, &self.source, range, limits)
    }
}
#[cfg(test)]
mod tests;
