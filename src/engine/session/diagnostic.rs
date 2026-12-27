//! Selectable diagnostic session: retain only lossless lexical checkpoints and
//! top-level item token ranges for clean full-syntax documents; fall back to a
//! full `IncrementalSession` when recovery/opaque/query materialization needs
//! the immutable syntax tree. This separates recognition for diagnostics from
//! persistent tree materialization while preserving revision/rollback/status
//! contracts.

use std::mem::size_of;
use std::sync::Arc;

use crate::engine::budget::{ParseLimits, WorkCounters};
use crate::engine::cancel::CancelToken;
use crate::engine::diagnostics::{CoreDiagnostic, ParseStatus};
use crate::engine::facts::DeclarationFact;
use crate::engine::frontend::{EngineError, Frontend, OpaqueRegion, ParsePlan, SourceSegment};
use crate::engine::lex::LosslessToken;
use crate::engine::lex_incremental::CheckpointEntry;
use crate::engine::query::{Capture, SyntaxQuery};
use crate::engine::session::IncrementalSession;
use crate::engine::source::Edit;

mod summary;
use summary::{ItemRange, SummaryState, build_summary, parse_clean_items};

enum State {
    Summary(Box<SummaryState>),
    Full(Box<IncrementalSession>),
}

/// Detached diagnostics-focused snapshot bound to one wrapper revision.
#[derive(Clone, Debug)]
pub struct DiagnosticSnapshot {
    pub revision: u64,
    pub source: Arc<str>,
    pub status: ParseStatus,
    pub diagnostics: Vec<CoreDiagnostic>,
    pub opaque_regions: Vec<OpaqueRegion>,
    pub source_map: Vec<SourceSegment>,
    pub work: WorkCounters,
}

/// Deterministic retained-memory estimate for a `DiagnosticSession`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DiagnosticMemoryStats {
    pub source_bytes: usize,
    pub tree_nodes: usize,
    pub tree_tokens: usize,
    pub tree_retained_bytes: usize,
    pub lex_tokens: usize,
    pub lex_token_capacity_bytes: usize,
    pub lex_checkpoint_bytes: usize,
    pub lex_state_bytes: usize,
    pub item_ranges: usize,
    pub item_range_capacity_bytes: usize,
    pub estimated_retained_bytes: usize,
}

/// Bounded revisioned diagnostic session that prefers compact item summaries
/// and falls back to full tree materialization for non-clean inputs/queries.
pub struct DiagnosticSession {
    frontend: &'static dyn Frontend,
    plan: ParsePlan,
    limits: ParseLimits,
    revision: u64,
    state: State,
}

impl DiagnosticSession {
    pub fn open(
        frontend: &'static dyn Frontend,
        plan: ParsePlan,
        source: impl Into<String>,
        limits: ParseLimits,
    ) -> Result<Self, EngineError> {
        Self::open_with_cancel(frontend, plan, source, limits, None)
    }

    pub fn open_with_cancel(
        frontend: &'static dyn Frontend,
        plan: ParsePlan,
        source: impl Into<String>,
        limits: ParseLimits,
        cancel: Option<&CancelToken>,
    ) -> Result<Self, EngineError> {
        let source = Arc::from(source.into().into_boxed_str());
        Self::open_shared_with_cancel_options(frontend, plan, source, limits, cancel, false)
    }

    pub fn open_shared(
        frontend: &'static dyn Frontend,
        plan: ParsePlan,
        source: Arc<str>,
        limits: ParseLimits,
    ) -> Result<Self, EngineError> {
        Self::open_shared_with_cancel_options(frontend, plan, source, limits, None, false)
    }

    /// Open a shared-source diagnostic session that also captures
    /// frontend-owned declaration facts during clean item parsing (consumable
    /// once via `take_declaration_facts`).
    pub fn open_shared_collecting_declarations(
        frontend: &'static dyn Frontend,
        plan: ParsePlan,
        source: Arc<str>,
        limits: ParseLimits,
    ) -> Result<Self, EngineError> {
        Self::open_shared_with_cancel_options(frontend, plan, source, limits, None, true)
    }

    fn open_shared_with_cancel_options(
        frontend: &'static dyn Frontend,
        plan: ParsePlan,
        source: Arc<str>,
        limits: ParseLimits,
        cancel: Option<&CancelToken>,
        collect_declaration_facts: bool,
    ) -> Result<Self, EngineError> {
        if !frontend.supports_plan(plan) {
            return Err(EngineError::UnsupportedPlan(plan.name()));
        }
        if source.len() > u32::MAX as usize || source.len() as u64 > limits.max_source_bytes {
            return Err(EngineError::SourceTooLarge);
        }
        if plan == ParsePlan::FullSyntax
            && !cancel.is_some_and(CancelToken::is_cancelled)
            && let Ok(summary) = build_summary(
                frontend,
                Arc::clone(&source),
                plan,
                limits,
                cancel,
                collect_declaration_facts,
            )
        {
            return Ok(Self {
                frontend,
                plan,
                limits,
                revision: 1,
                state: State::Summary(Box::new(summary)),
            });
        }
        let session = IncrementalSession::open_shared(frontend, plan, source, limits)?;
        Ok(Self {
            frontend,
            plan,
            limits,
            revision: 1,
            state: State::Full(Box::new(session)),
        })
    }

    /// Take and flatten frontend-owned declaration facts captured at open.
    /// Parent indices are remapped to the flattened declaration order; returns
    /// `None` after consumption, when unsupported, or when any item required
    /// legacy fallback.
    pub fn take_declaration_facts(&mut self) -> Option<Vec<DeclarationFact>> {
        let State::Summary(summary) = &mut self.state else {
            return None;
        };
        summary.item_fact_counts = None;
        summary.declaration_facts.take()
    }

    /// Borrow the canonical lossless token sequence for this revision.
    #[must_use]
    pub fn lexed_tokens(&self) -> &[LosslessToken] {
        match &self.state {
            State::Summary(summary) => &summary.lex.lexed.tokens,
            State::Full(session) => session.lexed_tokens(),
        }
    }

    pub fn source(&self) -> Arc<str> {
        match &self.state {
            State::Summary(summary) => Arc::clone(&summary.source),
            State::Full(session) => session.source(),
        }
    }

    #[must_use]
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    #[must_use]
    pub fn status(&self) -> ParseStatus {
        match &self.state {
            State::Summary(_) => ParseStatus::Complete,
            State::Full(session) => session.status(),
        }
    }

    #[must_use]
    pub fn diagnostics(&self) -> &[CoreDiagnostic] {
        match &self.state {
            State::Summary(_) => &[],
            State::Full(session) => session.diagnostics(),
        }
    }

    #[must_use]
    pub fn work(&self) -> WorkCounters {
        match &self.state {
            State::Summary(summary) => summary.work.clone(),
            State::Full(session) => session.work().clone(),
        }
    }

    #[must_use]
    pub fn snapshot(&self) -> DiagnosticSnapshot {
        match &self.state {
            State::Summary(summary) => DiagnosticSnapshot {
                revision: self.revision,
                source: Arc::clone(&summary.source),
                status: ParseStatus::Complete,
                diagnostics: Vec::new(),
                opaque_regions: Vec::new(),
                source_map: Vec::new(),
                work: summary.work.clone(),
            },
            State::Full(session) => {
                let snapshot = session.snapshot();
                DiagnosticSnapshot {
                    revision: self.revision,
                    source: snapshot.source,
                    status: snapshot.status,
                    diagnostics: snapshot.diagnostics,
                    opaque_regions: snapshot.opaque_regions,
                    source_map: snapshot.source_map,
                    work: snapshot.work,
                }
            }
        }
    }

    #[must_use]
    pub fn memory_stats(&self) -> DiagnosticMemoryStats {
        match &self.state {
            State::Summary(summary) => {
                let tokens = &summary.lex.lexed.tokens;
                let lex_tokens = tokens.len();
                let lex_token_capacity_bytes = tokens
                    .capacity()
                    .saturating_mul(size_of::<crate::engine::lex::LosslessToken>());
                let lex_checkpoint_bytes = summary
                    .lex
                    .checkpoints
                    .capacity()
                    .saturating_mul(size_of::<CheckpointEntry>());
                let lex_state_bytes = summary.lex.state_table_bytes();
                let item_range_capacity_bytes = summary
                    .items
                    .capacity()
                    .saturating_mul(size_of::<ItemRange>());
                let source_bytes = summary.source.len();
                let estimated_retained_bytes = source_bytes
                    .saturating_add(lex_token_capacity_bytes)
                    .saturating_add(lex_checkpoint_bytes)
                    .saturating_add(lex_state_bytes)
                    .saturating_add(item_range_capacity_bytes);
                DiagnosticMemoryStats {
                    source_bytes,
                    tree_nodes: 0,
                    tree_tokens: 0,
                    tree_retained_bytes: 0,
                    lex_tokens,
                    lex_token_capacity_bytes,
                    lex_checkpoint_bytes,
                    lex_state_bytes,
                    item_ranges: summary.items.len(),
                    item_range_capacity_bytes,
                    estimated_retained_bytes,
                }
            }
            State::Full(session) => {
                let stats = session.memory_stats();
                let tree = session.tree_stats();
                DiagnosticMemoryStats {
                    source_bytes: stats.source_bytes,
                    tree_nodes: tree.nodes,
                    tree_tokens: tree.tokens,
                    tree_retained_bytes: stats.tree_retained_bytes,
                    lex_tokens: stats.lex_tokens,
                    lex_token_capacity_bytes: stats.lex_token_capacity_bytes,
                    lex_checkpoint_bytes: stats.lex_checkpoint_bytes,
                    lex_state_bytes: stats.lex_state_bytes,
                    item_ranges: 0,
                    item_range_capacity_bytes: 0,
                    estimated_retained_bytes: stats.estimated_retained_bytes,
                }
            }
        }
    }

    fn apply_summary_edit(
        &mut self,
        edit: Edit,
        cancel: Option<&CancelToken>,
        source_override: Option<Arc<str>>,
    ) -> Result<DiagnosticSnapshot, EngineError> {
        let State::Summary(summary) = &mut self.state else {
            return Err(EngineError::UnsupportedPlan("summary_expected"));
        };
        let old_source = Arc::clone(&summary.source);
        let old_token_count = summary.lex.lexed.tokens.len();
        let new_source: Arc<str> = match source_override {
            Some(source) => {
                edit.validate(&old_source)
                    .map_err(EngineError::InvalidEdit)?;
                if !edit.matches_result(&old_source, &source) {
                    return Err(EngineError::InvalidEdit(
                        crate::engine::source::SourceError::SourceMismatch,
                    ));
                }
                source
            }
            None => Arc::from(
                edit.apply(&old_source)
                    .map_err(EngineError::InvalidEdit)?
                    .into_boxed_str(),
            ),
        };
        if new_source.len() > u32::MAX as usize
            || new_source.len() as u64 > self.limits.max_source_bytes
        {
            return Err(EngineError::SourceTooLarge);
        }
        if cancel.is_some_and(CancelToken::is_cancelled) {
            return Ok(self.snapshot_with_status(ParseStatus::Cancelled));
        }
        let lex_result = match self.frontend.lex_incremental_in_place(
            &old_source,
            &mut summary.lex,
            &edit,
            &new_source,
        ) {
            Ok(Some(result)) => result,
            _ => {
                // Fall through to full tree fallback below after restoring lex if needed.
                summary.lex = self.frontend.tokenize_document(&old_source);
                return self.fallback_full_edit(new_source, cancel);
            }
        };
        let prefix_end = lex_result.reused_prefix_tokens as usize;
        let new_token_count = summary.lex.lexed.tokens.len();
        let tail = lex_result
            .reused_segments
            .iter()
            .find(|segment| segment.old_start >= prefix_end && segment.old_end == old_token_count);
        let (tail_old_start, tail_new_start) = match tail {
            Some(segment) => {
                let token_delta = segment.new_start as i64 - segment.old_start as i64;
                if (segment.old_end as i64 + token_delta) as usize != segment.new_end
                    || segment.new_end > new_token_count
                {
                    summary.lex = self.frontend.tokenize_document(&old_source);
                    return self.fallback_full_edit(new_source, cancel);
                }
                (segment.old_start, segment.new_start)
            }
            None => (old_token_count, new_token_count),
        };
        let mut new_items = Vec::with_capacity(summary.items.len());
        let mut prefix_item_count = 0usize;
        for item in &summary.items {
            if item.end_tok as usize <= prefix_end {
                new_items.push(*item);
                prefix_item_count += 1;
            }
        }
        let token_delta = tail_new_start as i64 - tail_old_start as i64;
        let mut suffix = Vec::new();
        let mut suffix_old_indices = Vec::new();
        for (old_index, item) in summary.items.iter().enumerate().rev() {
            if (item.start_tok as usize) < tail_old_start {
                break;
            }
            if (item.end_tok as usize) > old_token_count {
                break;
            }
            let start = item.start_tok as i64 + token_delta;
            let end = item.end_tok as i64 + token_delta;
            if start < 0 || end < 0 || end as usize > new_token_count || start >= end {
                summary.lex = self.frontend.tokenize_document(&old_source);
                return self.fallback_full_edit(new_source, cancel);
            }
            suffix.push(ItemRange {
                start_tok: start as u32,
                end_tok: end as u32,
            });
            suffix_old_indices.push(old_index);
        }
        suffix.reverse();
        suffix_old_indices.reverse();
        let prefix_end_tok = new_items.last().map_or(0, |item| item.end_tok as usize);
        let suffix_start_tok = suffix
            .first()
            .map_or(new_token_count, |item| item.start_tok as usize);
        if prefix_end_tok > suffix_start_tok {
            summary.lex = self.frontend.tokenize_document(&old_source);
            return self.fallback_full_edit(new_source, cancel);
        }
        let lowering = (summary.declaration_facts.is_some() && summary.item_fact_counts.is_some())
            .then(|| self.frontend.declaration_lowering())
            .flatten();
        let middle = parse_clean_items(
            self.frontend,
            &new_source,
            &summary.lex.lexed.tokens,
            prefix_end_tok,
            suffix_start_tok,
            self.plan,
            self.limits,
            cancel,
            lowering,
        );
        let (middle_items, work, middle_facts, middle_counts) = match middle {
            Ok((items, work, facts, counts)) if !cancel.is_some_and(CancelToken::is_cancelled) => {
                (items, work, facts, counts)
            }
            _ => {
                if cancel.is_some_and(CancelToken::is_cancelled) {
                    summary.lex = self.frontend.tokenize_document(&old_source);
                    let snapshot = self.snapshot_with_status(ParseStatus::Cancelled);
                    return Ok(snapshot);
                }
                summary.lex = self.frontend.tokenize_document(&old_source);
                return self.fallback_full_edit(new_source, cancel);
            }
        };
        let (new_facts, new_counts) = if lowering.is_some() {
            summary::merge_edit_declaration_facts(
                summary.declaration_facts.as_deref(),
                summary.item_fact_counts.as_deref(),
                summary.items.len(),
                prefix_item_count,
                &suffix_old_indices,
                middle_facts,
                middle_counts,
                old_source.len(),
                new_source.len(),
                edit.end,
            )
        } else {
            (None, None)
        };
        let has_new_facts = new_facts.is_some();
        // Commit only after every check succeeded.
        let mut work = work;
        let reused_prefix_tokens = prefix_end_tok.saturating_sub(0) as u64;
        let reused_suffix_tokens = new_token_count.saturating_sub(suffix_start_tok) as u64;
        work.tokens = work.tokens.min(new_token_count as u64);
        work.reused_tokens = reused_prefix_tokens.saturating_add(reused_suffix_tokens);
        work.input_bytes = new_source.len() as u64;
        work.inspected_bytes = new_source.len() as u64;
        summary.source = new_source;
        new_items.extend(middle_items);
        new_items.extend(suffix);
        summary.items = new_items;
        summary.declaration_facts = new_facts;
        summary.item_fact_counts = if has_new_facts { new_counts } else { None };
        summary.work = work;
        self.revision = self.revision.saturating_add(1);
        Ok(self.snapshot())
    }

    fn fallback_full_edit(
        &mut self,
        new_source: Arc<str>,
        cancel: Option<&CancelToken>,
    ) -> Result<DiagnosticSnapshot, EngineError> {
        let session =
            IncrementalSession::open_shared(self.frontend, self.plan, new_source, self.limits)?;
        let status = session.status();
        if status == ParseStatus::Cancelled
            || matches!(status, ParseStatus::ResourceExceeded(_))
            || cancel.is_some_and(CancelToken::is_cancelled)
        {
            let failure = if cancel.is_some_and(CancelToken::is_cancelled) {
                ParseStatus::Cancelled
            } else {
                status
            };
            return Ok(self.snapshot_with_status(failure));
        }
        self.revision = self.revision.saturating_add(1);
        self.state = State::Full(Box::new(session));
        Ok(self.snapshot())
    }

    fn snapshot_with_status(&self, status: ParseStatus) -> DiagnosticSnapshot {
        let mut snapshot = self.snapshot();
        snapshot.status = status;
        snapshot
    }

    /// Apply a source edit. Failed/cancelled/resource-exhausted attempts keep
    /// the committed source/revision/diagnostics unchanged and return that
    /// snapshot with the requested failure status.
    pub fn apply_edit(&mut self, edit: Edit) -> Result<DiagnosticSnapshot, EngineError> {
        self.apply_edit_inner(edit, None, None)
    }

    pub fn apply_edit_cancellable(
        &mut self,
        edit: Edit,
        cancel: &CancelToken,
    ) -> Result<DiagnosticSnapshot, EngineError> {
        self.apply_edit_inner(edit, Some(cancel), None)
    }

    /// Apply an edit while adopting a caller-owned replacement source Arc.
    /// The source must equal `edit` applied to the current committed source.
    pub fn apply_edit_with_source(
        &mut self,
        edit: Edit,
        source: Arc<str>,
    ) -> Result<DiagnosticSnapshot, EngineError> {
        self.apply_edit_inner(edit, None, Some(source))
    }

    pub fn apply_edit_with_source_cancellable(
        &mut self,
        edit: Edit,
        source: Arc<str>,
        cancel: &CancelToken,
    ) -> Result<DiagnosticSnapshot, EngineError> {
        self.apply_edit_inner(edit, Some(cancel), Some(source))
    }

    fn apply_edit_inner(
        &mut self,
        edit: Edit,
        cancel: Option<&CancelToken>,
        source_override: Option<Arc<str>>,
    ) -> Result<DiagnosticSnapshot, EngineError> {
        if matches!(self.state, State::Summary(_)) {
            return self.apply_summary_edit(edit, cancel, source_override);
        }
        let State::Full(session) = &mut self.state else {
            unreachable!("summary state handled above");
        };
        let result = match (cancel, source_override) {
            (Some(cancel), Some(source)) => {
                session.apply_edit_with_source_cancellable(edit, source, cancel)?
            }
            (Some(cancel), None) => session.apply_edit_cancellable(edit, cancel)?,
            (None, Some(source)) => session.apply_edit_with_source(edit, source)?,
            (None, None) => session.apply_edit(edit)?,
        };
        let status = result.status;
        if status == ParseStatus::Cancelled || matches!(status, ParseStatus::ResourceExceeded(_)) {
            return Ok(self.snapshot_with_status(status));
        }
        self.revision = self.revision.saturating_add(1);
        Ok(self.snapshot())
    }

    /// Execute a structural query. Summary docs materialize a temporary full
    /// session from the committed source and release it after the query.
    pub fn query(&self, syntax: &SyntaxQuery) -> Result<Vec<Capture>, EngineError> {
        match &self.state {
            State::Full(session) => Ok(session.query(syntax)),
            State::Summary(summary) => {
                let session = IncrementalSession::open(
                    self.frontend,
                    self.plan,
                    summary.source.to_string(),
                    self.limits,
                )?;
                Ok(session.query(syntax))
            }
        }
    }

    /// True when this session currently retains a materialized syntax tree.
    #[must_use]
    pub const fn retains_tree(&self) -> bool {
        matches!(self.state, State::Full(_))
    }
}

impl IncrementalSession {
    /// Lower declaration facts from the already-retained Core tree without a
    /// second legacy outline parse. Returns `None` unless the session is a
    /// clean full-syntax tree whose frontend lowering covers every item.
    #[must_use]
    pub fn declaration_facts(&self) -> Option<Vec<DeclarationFact>> {
        if self.plan != ParsePlan::FullSyntax
            || self.status != ParseStatus::Complete
            || !self.diagnostics.is_empty()
            || !self.ambiguity_forests.is_empty()
            || !self.opaque_regions.is_empty()
        {
            return None;
        }
        crate::engine::facts::declaration_facts_from_tree(self.frontend, &self.source, &self.tree)
    }
}
