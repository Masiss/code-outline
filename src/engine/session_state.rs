//! Optional per-session incremental parser state owned by an
//! [`IncrementalSession`](crate::engine::session::IncrementalSession).
//!
//! The trait is intentionally opaque: frontends may back it with packed
//! checkpoints, shared evidence, or a production incremental engine without
//! exposing any checkpoint layout in the public `Frontend` contract. The
//! default `Frontend` implementation returns `None` and keeps the stateless
//! procedural top-item path unchanged.

use crate::engine::budget::ParseBudget;
use crate::engine::lex::LosslessToken;
use crate::engine::lex_incremental::ReusedTokenSegment;
use crate::engine::parse_plan::{ItemParse, ParsePlan};
use crate::engine::reuse::ReuseCandidates;
use crate::engine::source::Edit;

/// Observable counters for session-owned incremental parser state.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SessionParseStats {
    pub items_parsed: u64,
    pub checkpoint_resumes: u64,
    pub prefix_tokens_reused: u64,
    /// Raw tokens in resumed prefixes that were not remapped on resume.
    pub raw_tokens_reused: u64,
    /// Source prefix bytes not rescanned/copied during trusted resume.
    pub source_bytes_reused: u64,
    /// Actual LR actions executed *after* restoring a checkpoint on resumed
    /// items (post-resume suffix work). Despite the legacy field name, this is
    /// not the number of prefix actions avoided or resumed.
    pub resumed_actions: u64,
    /// Actions from fresh (non-resumed) item parses only. In a session that
    /// resumes every edit this stays at the initial-open work and is not a
    /// per-edit full-reparse baseline by itself.
    pub fresh_actions: u64,
    pub checkpoints_recorded: u64,
    pub checkpoint_invalidations: u64,
    pub checkpoint_count: usize,
    pub retained_bytes: usize,
    pub peak_retained_bytes: usize,
}

/// Mutable incremental parse adapter owned by one `IncrementalSession`.
pub trait SessionParseState: Send {
    /// Parse one top-level item, optionally resuming from validated session
    /// state. `start` is the raw token index in `tokens`.
    fn parse_top_item(
        &mut self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
        reuse: &mut ReuseCandidates,
    ) -> Result<ItemParse, &'static str>;

    /// Observe the exact edit and incremental lex result before parsing the new
    /// revision. Implementations must invalidate any evidence not proven exact
    /// under the edit and reused token segments.
    #[allow(clippy::too_many_arguments)]
    fn note_edit(
        &mut self,
        _edit: &Edit,
        _old_source: &str,
        _new_source: &str,
        _old_tokens: &[LosslessToken],
        _new_tokens: &[LosslessToken],
        _segments: &[ReusedTokenSegment],
        _converged: bool,
    ) {
    }

    /// Drop all retained incremental parse state.
    fn reset(&mut self) {}

    /// Snapshot of incremental parser state stats and retention.
    fn stats(&self) -> SessionParseStats {
        SessionParseStats::default()
    }
}
