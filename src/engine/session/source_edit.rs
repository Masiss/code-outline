//! Source-adopting incremental edits.

use crate::engine::cancel::CancelToken;
use crate::engine::frontend::{CoreParseResult, EngineError};
use crate::engine::source::Edit;
use std::sync::Arc;

use super::IncrementalSession;

impl IncrementalSession {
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
}
