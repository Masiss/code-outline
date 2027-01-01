//! Source-adopting incremental edits.

use crate::engine::budget::WorkCounters;
use crate::engine::cancel::CancelToken;
use crate::engine::diagnostics::ParseStatus;
use crate::engine::frontend::{CoreParseResult, EngineError};
use crate::engine::lex::validate_lossless_tokens;
use crate::engine::source::Edit;
use std::sync::Arc;

use super::IncrementalSession;

impl IncrementalSession<'_> {
    /// Apply a validated edit and perform conservative incremental lexing and
    /// reparsing. The old snapshots remain immutable and valid for their source.
    pub fn apply_edit(&mut self, edit: Edit) -> Result<CoreParseResult, EngineError> {
        self.apply_edit_inner(edit, None, None)
    }

    /// Apply an edit with cooperative cancellation. If cancellation is
    /// observed, the committed source/tree/revision are left unchanged and
    /// the returned result has `ParseStatus::Cancelled`.
    pub fn apply_edit_cancellable(
        &mut self,
        edit: Edit,
        cancel: &CancelToken,
    ) -> Result<CoreParseResult, EngineError> {
        self.apply_edit_inner(edit, Some(cancel), None)
    }

    /// Apply an edit while adopting a caller-owned replacement source Arc.
    /// The source must equal `edit` applied to the current committed source;
    /// otherwise the edit is rejected and state is unchanged.
    pub fn apply_edit_with_source(
        &mut self,
        edit: Edit,
        source: Arc<str>,
    ) -> Result<CoreParseResult, EngineError> {
        self.apply_edit_inner(edit, None, Some(source))
    }

    pub fn apply_edit_with_source_cancellable(
        &mut self,
        edit: Edit,
        source: Arc<str>,
        cancel: &CancelToken,
    ) -> Result<CoreParseResult, EngineError> {
        self.apply_edit_inner(edit, Some(cancel), Some(source))
    }

    pub(super) fn rolled_back_result(
        &self,
        status: ParseStatus,
        work: WorkCounters,
    ) -> CoreParseResult {
        CoreParseResult {
            language_id: self.frontend.spec().id.clone(),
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

    pub(super) fn cancelled_result(&self, work: WorkCounters) -> CoreParseResult {
        self.rolled_back_result(ParseStatus::Cancelled, work)
    }

    pub(super) fn restore_lex_after_rollback(&mut self, lex_document_touched: bool) {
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
}
