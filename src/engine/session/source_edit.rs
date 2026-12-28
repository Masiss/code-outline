//! Source-adopting incremental edits.

use crate::engine::budget::WorkCounters;
use crate::engine::cancel::CancelToken;
use crate::engine::diagnostics::ParseStatus;
use crate::engine::frontend::{CoreParseResult, EngineError};
use crate::engine::lex::validate_lossless_tokens;
use crate::engine::schema::NodeFlags;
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

    pub(super) fn try_apply_token_substitution(
        &mut self,
        new_source: &Arc<str>,
        edit: &Edit,
    ) -> Option<CoreParseResult> {
        if self.status != ParseStatus::Complete
            || !self.diagnostics.is_empty()
            || self.tree.root.flags.intersects(
                NodeFlags::ERROR | NodeFlags::RECOVERED | NodeFlags::PARTIAL | NodeFlags::OPAQUE,
            )
        {
            return None;
        }
        let scanned = same_token_substitution(
            self.frontend,
            new_source,
            &self.lex_document.lexed.tokens,
            edit,
        )?;
        if let Some(state) = self.parser_state.as_mut() {
            state.reset();
        }
        let mut work = self.work.clone();
        let token_count = self.lex_document.lexed.tokens.len() as u64;
        work.input_bytes = new_source.len() as u64;
        work.inspected_bytes = work.input_bytes;
        work.tokens = token_count;
        work.reused_tokens = token_count;
        work.reused_nodes = u64::from(self.tree.root.token_count);
        work.reused_bytes = new_source.len() as u64;
        work.reparsed_tokens = 0;
        work.bytes_lexed = scanned;
        work.bytes_reparsed = 0;
        work.incremental_fallbacks = 0;
        let result = CoreParseResult {
            language_id: self.frontend.spec().id,
            plan: self.plan,
            tree: self.tree.clone(),
            diagnostics: self.diagnostics.clone(),
            ambiguity_forests: self.ambiguity_forests.clone(),
            opaque_regions: self.opaque_regions.clone(),
            source_map: self.source_map.clone(),
            status: self.status,
            work,
        };
        self.source = Arc::clone(new_source);
        self.revision = self.revision.saturating_add(1);
        self.last_fallback_reason = None;
        self.last_lex_converged = true;
        Some(result)
    }

    pub(super) fn rolled_back_result(
        &self,
        status: ParseStatus,
        work: WorkCounters,
    ) -> CoreParseResult {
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

use crate::engine::frontend::Frontend;
use crate::engine::lex::LosslessToken;

fn safe_token_kind(name: &str) -> bool {
    matches!(
        name,
        "ident" | "number" | "string" | "char" | "rune" | "comment"
    )
}

/// Detect a same-length edit wholly inside one conservative leaf token whose
/// re-lexed token remains identical in kind, flags, width and position.
/// Returns the scanned token width as lexing work accounted.
pub(super) fn same_token_substitution(
    frontend: &dyn Frontend,
    new_source: &str,
    tokens: &[LosslessToken],
    edit: &Edit,
) -> Option<u64> {
    if edit.end <= edit.start || edit.end - edit.start != edit.replacement.len() as u32 {
        return None;
    }
    let index = tokens.partition_point(|token| token.span.end <= edit.start);
    let old_token = *tokens.get(index)?;
    if old_token.span.start > edit.start || old_token.span.end < edit.end {
        return None;
    }
    let spec = frontend.spec();
    if !spec.token_name(old_token.kind).is_some_and(safe_token_kind) {
        return None;
    }
    let text = new_source.get(old_token.span.start as usize..old_token.span.end as usize)?;
    let lexed = frontend.tokenize(text);
    if !lexed.diagnostics.is_empty() {
        return None;
    }
    let new_token = *lexed.tokens.first()?;
    if lexed
        .tokens
        .iter()
        .skip(1)
        .any(|token| token.width() > 0 || !token.is_synthetic())
    {
        return None;
    }
    if new_token.kind != old_token.kind
        || new_token.flags != old_token.flags
        || new_token.width() != old_token.width()
        || new_token.span.start != 0
        || new_token.span.end != old_token.width()
    {
        return None;
    }
    Some(u64::from(old_token.width()))
}
