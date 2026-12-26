//! Incremental parsing session: incremental lossless lexing, validated
//! conservative regional reparse with top-level and interior statement reuse,
//! and fresh-parse equivalence.

use crate::engine::budget::{ParseLimits, WorkCounters};
use crate::engine::cancel::CancelToken;
use crate::engine::diagnostics::{CoreDiagnostic, ParseStatus};
use crate::engine::frontend::{
    CoreParseResult, EngineError, Frontend, OpaqueRegion, ParsePlan, SourceSegment,
    parse_lexed_module_with_state,
};
use crate::engine::lex::{LosslessToken, validate_lossless_tokens};
use crate::engine::lex_incremental::{LexDocument, ReusedTokenSegment};
use crate::engine::query::{Capture, SyntaxQuery, query};
use crate::engine::query_text::{CompiledQuery, QueryError, QueryLimits};
use crate::engine::reuse::ReuseCandidates;
use crate::engine::schema::NodeFlags;
use crate::engine::session_state::{SessionParseState, SessionParseStats};
use crate::engine::source::Edit;
use crate::engine::tree::{AmbiguityForest, CoreTree, GreenChild, TreeStats};
use crate::span::Span;
use std::sync::Arc;

#[path = "session/localized.rs"]
mod localized;
#[path = "session/reuse_collector.rs"]
mod reuse_collector;

use reuse_collector::ReuseCollector;

#[derive(Clone, Debug)]
pub struct DocumentSnapshot {
    pub revision: u64,
    pub source: Arc<str>,
    pub tree: CoreTree,
    pub diagnostics: Vec<CoreDiagnostic>,
    pub opaque_regions: Vec<OpaqueRegion>,
    pub source_map: Vec<SourceSegment>,
    pub status: ParseStatus,
    pub work: WorkCounters,
}

impl DocumentSnapshot {
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    #[must_use]
    pub fn tree(&self) -> &CoreTree {
        &self.tree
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

pub struct IncrementalSession {
    frontend: &'static dyn Frontend,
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
}

impl Clone for IncrementalSession {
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
        }
    }
}

impl IncrementalSession {
    pub fn open(
        frontend: &'static dyn Frontend,
        plan: ParsePlan,
        source: impl Into<String>,
        limits: ParseLimits,
    ) -> Result<Self, EngineError> {
        let source = source.into();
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
        )?;
        let result = outcome.result;
        Ok(Self {
            frontend,
            plan,
            limits,
            source: Arc::from(source.into_boxed_str()),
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
        })
    }

    #[must_use]
    pub fn source(&self) -> Arc<str> {
        Arc::clone(&self.source)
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

    #[must_use]
    pub fn lex_checkpoint_storage_bytes(&self) -> usize {
        self.lex_document.checkpoint_storage_bytes()
    }

    #[must_use]
    pub fn snapshot(&self) -> DocumentSnapshot {
        DocumentSnapshot {
            revision: self.revision,
            source: Arc::clone(&self.source),
            tree: self.tree.clone(),
            diagnostics: self.diagnostics.clone(),
            opaque_regions: self.opaque_regions.clone(),
            source_map: self.source_map.clone(),
            status: self.status,
            work: self.work.clone(),
        }
    }

    #[must_use]
    pub fn tree_stats(&self) -> TreeStats {
        self.tree.stats()
    }

    /// Apply a validated edit and perform conservative incremental lexing and
    /// reparsing. The old snapshots remain immutable and valid for their source.
    pub fn apply_edit(&mut self, edit: Edit) -> Result<CoreParseResult, EngineError> {
        self.apply_edit_inner(edit, None)
    }

    /// Apply an edit with cooperative cancellation. If cancellation is
    /// observed, the committed source/tree/revision are left unchanged and
    /// the returned result has `ParseStatus::Cancelled`.
    pub fn apply_edit_cancellable(
        &mut self,
        edit: Edit,
        cancel: &CancelToken,
    ) -> Result<CoreParseResult, EngineError> {
        self.apply_edit_inner(edit, Some(cancel))
    }

    fn rolled_back_result(&self, status: ParseStatus, work: WorkCounters) -> CoreParseResult {
        CoreParseResult {
            language_id: self.frontend.spec().id,
            plan: self.plan,
            tree: self.tree.clone(),
            diagnostics: self.diagnostics.clone(),
            ambiguity_forests: self.ambiguity_forests.clone(),
            opaque_regions: self.opaque_regions.clone(),
            source_map: self.source_map.clone(),
            status,
            work,
        }
    }

    fn cancelled_result(&self, work: WorkCounters) -> CoreParseResult {
        self.rolled_back_result(ParseStatus::Cancelled, work)
    }

    fn restore_lex_after_rollback(&mut self, lex_document_touched: bool) {
        if let Some(state) = self.parser_state.as_mut() {
            state.reset();
        }
        if lex_document_touched {
            let restored = self.frontend.tokenize_document(&self.source);
            if validate_lossless_tokens(&self.source, &restored.lexed.tokens).is_ok() {
                self.lex_document = restored;
            }
        }
    }

    fn apply_edit_inner(
        &mut self,
        edit: Edit,
        cancel: Option<&CancelToken>,
    ) -> Result<CoreParseResult, EngineError> {
        if cancel.is_some_and(CancelToken::is_cancelled) {
            return Ok(self.cancelled_result(self.work.clone()));
        }
        edit.validate(&self.source)
            .map_err(EngineError::InvalidEdit)?;
        let new_source = edit.apply(&self.source).map_err(EngineError::InvalidEdit)?;
        if new_source.len() > u32::MAX as usize {
            return Err(EngineError::SourceTooLarge);
        }

        let old_token_count = self.lex_document.lexed.tokens.len();
        let mut replacement_lex_document = None;
        let mut reused_old_prefix = None;
        let mut document_unchanged = false;
        let mut parse_tree_invariant = false;
        let mut lex_document_touched = false;
        let (bytes_scanned, segments, mut fallback_reason, converged) = match self
            .frontend
            .lex_prefix_in_place(&self.source, &mut self.lex_document, &edit, &new_source)
        {
            Ok(Some(appended)) => {
                reused_old_prefix = Some(appended.old_token_count);
                document_unchanged = appended.document_unchanged;
                parse_tree_invariant = appended.parse_tree_invariant;
                lex_document_touched = true;
                (
                    appended.bytes_scanned,
                    appended.reused_segments,
                    None,
                    appended.converged,
                )
            }
            Ok(None) | Err(_) => {
                let in_place = if self.parser_state.is_none() {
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
        // Recovered trees do not encode per-subtree diagnostic ownership;
        // reuse/localization could drop or duplicate diagnostics. Fall back to
        // a fresh parse of the new token stream while keeping incremental lex.
        let conservative_reparse = self.status != ParseStatus::Complete
            || !self.diagnostics.is_empty()
            || self
                .tree
                .root
                .flags
                .intersects(NodeFlags::ERROR | NodeFlags::RECOVERED | NodeFlags::PARTIAL);
        if conservative_reparse && fallback_reason.is_none() {
            fallback_reason = Some("recovered_state_conservative");
        }
        let current_tokens = match replacement_lex_document.as_ref() {
            Some(document) => &document.lexed.tokens,
            None => &self.lex_document.lexed.tokens,
        };

        let direct_trivia_reuse = !conservative_reparse
            && document_unchanged
            && self.parser_state.is_none()
            && parse_tree_invariant;
        let result = if direct_trivia_reuse {
            let mut work = self.work.clone();
            work.input_bytes = new_source.len() as u64;
            work.inspected_bytes = work.input_bytes;
            work.tokens = current_tokens.len() as u64;
            work.reused_tokens = current_tokens.len() as u64;
            work.reused_nodes = u64::from(self.tree.root.token_count);
            work.reused_bytes = new_source.len() as u64;
            work.reparsed_tokens = 0;
            work.bytes_lexed = bytes_scanned;
            work.bytes_reparsed = 0;
            work.incremental_fallbacks = 0;
            CoreParseResult {
                language_id: self.frontend.spec().id,
                plan: self.plan,
                tree: self.tree.clone(),
                diagnostics: self.diagnostics.clone(),
                ambiguity_forests: self.ambiguity_forests.clone(),
                opaque_regions: self.opaque_regions.clone(),
                source_map: self.source_map.clone(),
                status: self.status,
                work,
            }
        } else {
            let lexed_diagnostics = match replacement_lex_document.as_ref() {
                Some(document) => document.lexed.diagnostics.as_slice(),
                None => self.lex_document.lexed.diagnostics.as_slice(),
            };
            let localized = if fallback_reason.is_none() && !conservative_reparse {
                self.try_apply_localized(
                    &edit,
                    old_token_count,
                    current_tokens,
                    &segments,
                    &new_source,
                    bytes_scanned,
                    lexed_diagnostics,
                    cancel,
                )
            } else {
                None
            };
            if let Some(result) = localized {
                result
            } else {
                let mut candidates = ReuseCandidates::new();
                if !conservative_reparse {
                    self.collect_reuse_candidates(
                        &edit,
                        &new_source,
                        old_token_count,
                        current_tokens,
                        &segments,
                        &mut candidates,
                    );
                }

                if self.parser_state.is_some() {
                    let old_tokens_slice: &[LosslessToken] = match replacement_lex_document.as_ref()
                    {
                        Some(_) => &self.lex_document.lexed.tokens,
                        None => match reused_old_prefix {
                            Some(count) => current_tokens.get(..count).ok_or_else(|| {
                                EngineError::InvalidTokenStream("append prefix".into())
                            })?,
                            None => &self.lex_document.lexed.tokens,
                        },
                    };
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
                let outcome = match parse_lexed_module_with_state(
                    self.frontend,
                    &new_source,
                    self.plan,
                    self.limits,
                    lexed_for_parse,
                    bytes_scanned,
                    &mut candidates,
                    self.parser_state.as_deref_mut(),
                    cancel.cloned(),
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
            }
        };

        if result.status == ParseStatus::Cancelled
            || matches!(result.status, ParseStatus::ResourceExceeded(_))
        {
            let status = result.status;
            let work = result.work;
            self.restore_lex_after_rollback(lex_document_touched);
            return Ok(self.rolled_back_result(status, work));
        }
        self.source = Arc::from(new_source.into_boxed_str());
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

    fn collect_reuse_candidates(
        &self,
        edit: &Edit,
        new_source: &str,
        old_token_count: usize,
        new_tokens: &[LosslessToken],
        segments: &[ReusedTokenSegment],
        candidates: &mut ReuseCandidates,
    ) {
        // Tree leaves include zero-width MISSING recovery tokens that are not
        // in the lexer token stream. Only collect when the old tree consumed
        // exactly the lexer token stream so token indices align with leaves.
        if self.tree.root.token_count as usize != old_token_count {
            return;
        }
        let spec = self.frontend.spec();
        let mut collector = ReuseCollector {
            frontend: self.frontend,
            plan: self.plan,
            edit,
            new_source,
            new_tokens,
            segments,
            allow_top_items: self.status == crate::engine::diagnostics::ParseStatus::Complete,
            candidates,
        };
        let mut token_cursor = 0usize;
        let mut offset = 0u32;
        for child in self.tree.root.children.iter() {
            match child {
                GreenChild::Token(token) => {
                    token_cursor += 1;
                    offset = offset.saturating_add(token.width);
                }
                GreenChild::Node { node, .. } => {
                    let old_span = Span::new(offset, offset.saturating_add(node.width));
                    collector.visit_node(node, old_span, token_cursor, spec.root_kind);
                    token_cursor += node.token_count as usize;
                    offset = offset.saturating_add(node.width);
                }
            }
        }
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
