//! Restartable lexical checkpoints and checkpoint-state incremental relexing
//! with relex-to-convergence and deterministic tail reuse.
//!
//! Frontends opt in by implementing [`IncrementalLexer`]. A checkpoint stores
//! a normalized (offset-independent) complete lexical state at a token
//! boundary plus the examined-input `horizon`. Incremental relexing restarts
//! from the last restartable checkpoint whose horizon is unaffected by the
//! edit, scans forward until the new state equals an old restartable state at
//! a mapped boundary with byte-identical suffix source, and then splices the
//! old tail tokens/diagnostics. Any invariant failure returns `Err` so the
//! caller falls back to a fresh full tokenization.

use crate::engine::diagnostics::CoreDiagnostic;
use crate::engine::lex::{LexedSource, LosslessToken, validate_lossless_tokens};
use crate::engine::source::Edit;
use crate::span::Span;

mod checkpoint;
mod prefix;
mod splice;
pub(super) mod state_store;
pub use checkpoint::{CHECKPOINT_STRIDE, CheckpointEntry, LexCheckpoint, LexDocument};
pub use prefix::{PrefixPreservingLex, incremental_lex_document_prefix_in_place};
pub use splice::{IncrementalLexInPlace, incremental_lex_document_in_place};
mod reconstruct;
use reconstruct::reconstructed_state_at_token;
use state_store::StateStore;

#[derive(Clone, Debug)]
pub struct LexStep {
    pub token: LosslessToken,
    /// Boundary byte offset the normalized `state_out` was captured at.
    pub boundary: u32,
    /// Maximum source byte offset the captured state depends on.
    pub horizon: u32,
}

/// A stateful lossless lexer that can write its complete lexical state at a
/// token boundary into a normalized, offset-independent byte encoding.
pub trait IncrementalLexer<'a>: Sized {
    type State: Clone + Eq;

    fn new(source: &'a str) -> Self;

    fn resume(source: &'a str, boundary: u32, state: &[u8]) -> Option<Self>;

    /// Produce the next token and write the normalized state *before* that
    /// token into `state_out`. Returns `None` at EOF.
    fn next_token_into(&mut self, state_out: &mut Vec<u8>) -> Option<LexStep>;

    /// Write the normalized state at EOF boundary and return its horizon.
    fn final_state_into(&mut self, state_out: &mut Vec<u8>, boundary: u32) -> u32;

    fn drain_diagnostics(&mut self, out: &mut Vec<CoreDiagnostic>);

    /// Maximum byte offset of the new source examined so far.
    fn examined(&self) -> u32;

    fn encode_state(state: &Self::State, boundary: u32, out: &mut Vec<u8>);
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReusedTokenSegment {
    pub old_start: usize,
    pub old_end: usize,
    pub new_start: usize,
    pub new_end: usize,
    pub span_delta: i64,
}

#[derive(Clone, Debug)]
pub struct IncrementalLex {
    pub document: LexDocument,
    pub bytes_scanned: u64,
    pub reused_prefix_tokens: u64,
    pub reused_tail_tokens: u64,
    pub reused_segments: Vec<ReusedTokenSegment>,
    /// True when the new lexer state matches an old mapped boundary, including
    /// EOF when there is no remaining token tail to reuse.
    pub converged: bool,
}

pub(super) fn eof_state_matches(document: &LexDocument, source_len: usize, state: &[u8]) -> bool {
    let Ok(offset) = u32::try_from(source_len) else {
        return false;
    };
    let token_index = document.lexed.tokens.len();
    let Some((entry_index, checkpoint)) = document.checkpoint_at_token(token_index) else {
        return false;
    };
    document.checkpoint_byte_offset(token_index) == Some(offset)
        && checkpoint.is_restartable_at(offset)
        && document.state_bytes(entry_index) == Some(state)
}

fn append_checkpoint(
    checkpoints: &mut Vec<CheckpointEntry>,
    token_index: usize,
    states: &mut StateStore,
    horizon: u32,
    state: &[u8],
    diagnostic_marker: u32,
) -> Result<(), &'static str> {
    let token_index = u32::try_from(token_index).map_err(|_| "checkpoint_index_overflow")?;
    let state_id = u16::try_from(states.intern_acquire(state)?).map_err(|_| "state_id_overflow")?;
    let diagnostic_marker = u16::try_from(diagnostic_marker).map_err(|_| "diagnostic_overflow")?;
    checkpoints.push(CheckpointEntry {
        token_index,
        checkpoint: LexCheckpoint {
            horizon,
            state_id,
            diagnostic_marker,
        },
    });
    Ok(())
}

fn should_store_checkpoint(token_index: usize, forced: bool) -> bool {
    forced || token_index == 0 || token_index.is_multiple_of(CHECKPOINT_STRIDE)
}

fn validate_sparse_checkpoints(document: &LexDocument) -> Result<(), &'static str> {
    if !document.has_checkpoints() {
        return Ok(());
    }
    let token_count =
        u32::try_from(document.lexed.tokens.len()).map_err(|_| "checkpoint_index_overflow")?;
    let mut previous: Option<u32> = None;
    for entry in &document.checkpoints {
        if entry.token_index > token_count {
            return Err("checkpoint_index_out_of_bounds");
        }
        if previous.is_some_and(|value| value >= entry.token_index) {
            return Err("checkpoint_order_invalid");
        }
        previous = Some(entry.token_index);
    }
    if document.checkpoints.first().map(|entry| entry.token_index) != Some(0)
        || document.checkpoints.last().map(|entry| entry.token_index) != Some(token_count)
    {
        return Err("checkpoint_boundary_missing");
    }
    Ok(())
}

/// Locate the last persisted restartable checkpoint before `edit_start`.
/// Returns `(entry_index, token_index, byte_offset)`.
fn restart_checkpoint(document: &LexDocument, edit_start: u32) -> Option<(usize, usize, u32)> {
    let tokens = &document.lexed.tokens;
    for (entry_index, entry) in document.checkpoints.iter().enumerate().rev() {
        let token_index = entry.token_index as usize;
        if token_index > tokens.len() {
            continue;
        }
        let checkpoint = entry.checkpoint;
        let offset = document.checkpoint_byte_offset(token_index)?;
        if !checkpoint.is_restartable_at(offset)
            || checkpoint.horizon > edit_start
            || offset > edit_start
        {
            continue;
        }
        if token_index == 0 {
            return Some((entry_index, 0, offset));
        }
        if token_index > tokens.len() {
            continue;
        }
        let last = tokens[token_index - 1];
        if last.span.end >= edit_start || offset < last.span.end {
            continue;
        }
        return Some((entry_index, token_index, offset));
    }
    None
}

/// Tokenize a source into a lossless document with sparse token-boundary
/// checkpoints (token 0, stride boundaries and EOF).
pub fn build_lex_document<'a, L: IncrementalLexer<'a>>(
    source: &'a str,
) -> Result<LexDocument, &'static str> {
    if source.len() > u32::MAX as usize {
        return Err("source_too_large");
    }
    let mut lexer = L::new(source);
    let mut tokens: Vec<LosslessToken> = Vec::new();
    let mut diagnostics: Vec<CoreDiagnostic> = Vec::new();
    let mut checkpoints: Vec<CheckpointEntry> = Vec::new();
    let mut states = StateStore::default();
    let mut state_buf: Vec<u8> = Vec::with_capacity(64);
    loop {
        let marker = u32::try_from(diagnostics.len()).map_err(|_| "diagnostic_overflow")?;
        state_buf.clear();
        match lexer.next_token_into(&mut state_buf) {
            Some(step) => {
                if step.boundary != step.token.span.start
                    || tokens
                        .last()
                        .is_some_and(|previous: &LosslessToken| previous.span.end != step.boundary)
                    || (tokens.is_empty() && step.boundary != 0)
                {
                    return Err("checkpoint_boundary_mismatch");
                }
                let token_index = tokens.len();
                if should_store_checkpoint(token_index, false) {
                    append_checkpoint(
                        &mut checkpoints,
                        token_index,
                        &mut states,
                        step.horizon,
                        &state_buf,
                        marker,
                    )?;
                }
                tokens.push(step.token);
                lexer.drain_diagnostics(&mut diagnostics);
            }
            None => {
                lexer.drain_diagnostics(&mut diagnostics);
                let marker = u32::try_from(diagnostics.len()).map_err(|_| "diagnostic_overflow")?;
                state_buf.clear();
                let eof_offset = source.len() as u32;
                let horizon = lexer.final_state_into(&mut state_buf, eof_offset);
                if tokens
                    .last()
                    .is_some_and(|token| token.span.end != eof_offset)
                    || (tokens.is_empty() && eof_offset != 0)
                {
                    return Err("checkpoint_boundary_mismatch");
                }
                append_checkpoint(
                    &mut checkpoints,
                    tokens.len(),
                    &mut states,
                    horizon,
                    &state_buf,
                    marker,
                )?;
                break;
            }
        }
    }
    // Build loops grow vectors geometrically; trim spare capacity once so
    // retained sessions reflect token/checkpoint/state counts rather than the
    // last doubling. Incremental splice paths reuse this storage later.
    tokens.shrink_to_fit();
    diagnostics.shrink_to_fit();
    checkpoints.shrink_to_fit();
    Ok(LexDocument {
        lexed: LexedSource {
            tokens,
            diagnostics,
        },
        checkpoints,
        states,
    })
}

fn shifted_offset(offset: u32, delta: i64) -> Option<u32> {
    let mapped = i64::from(offset) + delta;
    if mapped < 0 || mapped > i64::from(u32::MAX) {
        None
    } else {
        Some(mapped as u32)
    }
}

/// Incrementally relex `new_source` after `edit` from an old sparse
/// checkpointed document. Returns an error reason on any invariant
/// failure/fallback need.
pub fn incremental_lex_document<'a, L: IncrementalLexer<'a>>(
    old_source: &'a str,
    old: &LexDocument,
    edit: &Edit,
    new_source: &'a str,
) -> Result<IncrementalLex, &'static str> {
    if !old.has_checkpoints() {
        return Err("frontend_lexer_not_incremental");
    }
    validate_sparse_checkpoints(old)?;
    if new_source.len() > u32::MAX as usize {
        return Err("source_too_large");
    }
    let old_len = old_source.len();
    let delta = edit.delta();
    let new_edit_end = edit
        .start
        .checked_add(u32::try_from(edit.replacement.len()).map_err(|_| "edit_too_large")?)
        .ok_or("edit_overflow")?;
    let old_edit_end = edit.end;

    let (c_entry_index, c, resume_offset) =
        restart_checkpoint(old, edit.start).ok_or("no_restart_checkpoint")?;
    let old_marker_c = u32::from(old.checkpoints[c_entry_index].checkpoint.diagnostic_marker);
    if old_marker_c as usize > old.lexed.diagnostics.len() {
        return Err("diagnostic_marker_out_of_bounds");
    }
    let state_slice = old
        .state_bytes(c_entry_index)
        .ok_or("state_out_of_bounds")?;
    let Some(mut lexer) = L::resume(new_source, resume_offset, state_slice) else {
        return Err("state_resume_failed");
    };

    let replacement_len = edit.replacement.len();
    let token_margin = 16usize.saturating_add(replacement_len / 2);
    let mut tokens: Vec<LosslessToken> =
        Vec::with_capacity(old.lexed.tokens.len().saturating_add(token_margin));
    tokens.extend_from_slice(&old.lexed.tokens[..c]);
    let mut diagnostics: Vec<CoreDiagnostic> =
        Vec::with_capacity(old.lexed.diagnostics.len().saturating_add(8));
    diagnostics.extend_from_slice(&old.lexed.diagnostics[..old_marker_c as usize]);
    let mut checkpoints: Vec<CheckpointEntry> = Vec::with_capacity(
        old.checkpoints
            .len()
            .saturating_add(token_margin / CHECKPOINT_STRIDE + 4),
    );
    for entry in &old.checkpoints {
        if entry.token_index as usize >= c {
            break;
        }
        checkpoints.push(*entry);
    }
    let mut states = old.states.clone();
    let mut fresh_diagnostics: Vec<CoreDiagnostic> = Vec::new();
    let mut tail_diagnostics: Vec<CoreDiagnostic> = Vec::new();
    let mut state_buf: Vec<u8> = Vec::with_capacity(64);
    let mut converged = false;
    let mut reused_tail_start_old = old.lexed.tokens.len();
    let mut reused_tail_start_new = tokens.len();
    let mut dropped_old_checkpoint_end = old.lexed.tokens.len();

    loop {
        state_buf.clear();
        let marker_before_token = old_marker_c
            .checked_add(u32::try_from(fresh_diagnostics.len()).map_err(|_| "diagnostic_overflow")?)
            .ok_or("diagnostic_overflow")?;
        match lexer.next_token_into(&mut state_buf) {
            Some(step) => {
                let boundary = step.boundary;
                if step.token.span.start != boundary
                    || tokens
                        .last()
                        .is_some_and(|previous| previous.span.end != boundary)
                    || (tokens.is_empty() && boundary != 0)
                {
                    return Err("checkpoint_boundary_mismatch");
                }
                let state_is_restartable = step.horizon == boundary;
                if state_is_restartable
                    && step.horizon >= new_edit_end
                    && boundary >= new_edit_end
                    && (boundary as i64) >= delta
                {
                    let oldoff_i64 = i64::from(boundary) - delta;
                    if oldoff_i64 >= i64::from(old_edit_end)
                        && oldoff_i64 >= i64::from(resume_offset)
                        && oldoff_i64 <= old_len as i64
                    {
                        let oldoff = oldoff_i64 as u32;
                        let suffix_equal = new_source
                            .get(boundary as usize..)
                            .zip(old_source.get(oldoff as usize..))
                            .is_some_and(|(new_tail, old_tail)| new_tail == old_tail);
                        if suffix_equal {
                            let old_index = old
                                .lexed
                                .tokens
                                .partition_point(|token| token.span.start < oldoff);
                            if old_index >= c
                                && old.checkpoint_byte_offset(old_index) == Some(oldoff)
                            {
                                let exact = old.checkpoint_at_token(old_index).and_then(
                                    |(entry_index, checkpoint)| {
                                        let state = old.state_bytes(entry_index)?;
                                        checkpoint
                                            .is_restartable_at(oldoff)
                                            .then_some((checkpoint, state.to_vec()))
                                    },
                                );
                                let reconstructed = if exact.is_none()
                                    && old.lexed.tokens.len() < CHECKPOINT_STRIDE
                                    && old.lexed.diagnostics.is_empty()
                                {
                                    reconstructed_state_at_token::<L>(old_source, old, old_index)
                                        .filter(|(horizon, _)| *horizon == oldoff)
                                } else {
                                    None
                                };
                                let chosen = exact
                                    .as_ref()
                                    .map(|(checkpoint, state)| (*checkpoint, state.as_slice()))
                                    .or_else(|| {
                                        reconstructed.as_ref().map(|(_, state)| {
                                            (
                                                LexCheckpoint {
                                                    horizon: oldoff,
                                                    state_id: 0,
                                                    diagnostic_marker: 0,
                                                },
                                                state.as_slice(),
                                            )
                                        })
                                    });
                                if !chosen.is_some_and(|(_, state)| state == state_buf.as_slice()) {
                                    // No matching checkpoint state at this boundary.
                                } else {
                                    let (old_checkpoint, _) =
                                        chosen.expect("checked matching state");
                                    let tail_start_new = tokens.len();
                                    append_checkpoint(
                                        &mut checkpoints,
                                        tail_start_new,
                                        &mut states,
                                        step.horizon,
                                        &state_buf,
                                        marker_before_token,
                                    )?;
                                    let old_tail_marker =
                                        usize::from(old_checkpoint.diagnostic_marker);
                                    if old_tail_marker > old.lexed.diagnostics.len() {
                                        return Err("tail_diagnostic_marker_out_of_bounds");
                                    }
                                    for entry in &old.checkpoints {
                                        let old_token_index = entry.token_index as usize;
                                        if old_token_index <= old_index {
                                            continue;
                                        }
                                        let mut shifted = *entry;
                                        let new_token_index = tail_start_new
                                            .checked_add(old_token_index - old_index)
                                            .ok_or("checkpoint_index_overflow")?;
                                        shifted.token_index = u32::try_from(new_token_index)
                                            .map_err(|_| "checkpoint_index_overflow")?;
                                        shifted.checkpoint.horizon =
                                            shifted_offset(entry.checkpoint.horizon, delta)
                                                .ok_or("checkpoint_shift_overflow")?;
                                        let marker_delta =
                                            usize::from(entry.checkpoint.diagnostic_marker)
                                                .checked_sub(old_tail_marker)
                                                .ok_or("tail_diagnostic_marker_out_of_order")?;
                                        let new_marker = (marker_before_token as usize)
                                            .checked_add(marker_delta)
                                            .ok_or("diagnostic_overflow")?;
                                        shifted.checkpoint.diagnostic_marker =
                                            u16::try_from(new_marker)
                                                .map_err(|_| "diagnostic_overflow")?;
                                        checkpoints.push(shifted);
                                    }
                                    if delta == 0 {
                                        tokens.extend_from_slice(&old.lexed.tokens[old_index..]);
                                    } else {
                                        for old_token_index in old_index..old.lexed.tokens.len() {
                                            let mut token = old.lexed.tokens[old_token_index];
                                            let start = shifted_offset(token.span.start, delta)
                                                .ok_or("shift_overflow")?;
                                            let end = shifted_offset(token.span.end, delta)
                                                .ok_or("shift_overflow")?;
                                            if start > end || end as usize > new_source.len() {
                                                return Err("shifted_token_out_of_bounds");
                                            }
                                            token.span = Span::new(start, end);
                                            tokens.push(token);
                                        }
                                    }
                                    for diagnostic in &old.lexed.diagnostics[old_tail_marker..] {
                                        let start = shifted_offset(diagnostic.span.start, delta)
                                            .ok_or("shift_overflow")?;
                                        let end = shifted_offset(diagnostic.span.end, delta)
                                            .ok_or("shift_overflow")?;
                                        if start > end || end as usize > new_source.len() {
                                            return Err("shifted_diagnostic_out_of_bounds");
                                        }
                                        let mut shifted = *diagnostic;
                                        shifted.span = Span::new(start, end);
                                        tail_diagnostics.push(shifted);
                                    }
                                    dropped_old_checkpoint_end = old_index;
                                    reused_tail_start_old = old_index;
                                    reused_tail_start_new = tail_start_new;
                                    converged = true;
                                    break;
                                }
                            }
                        }
                    }
                }
                if converged {
                    break;
                }
                let token_index = tokens.len();
                if should_store_checkpoint(token_index, token_index == c) {
                    append_checkpoint(
                        &mut checkpoints,
                        token_index,
                        &mut states,
                        step.horizon,
                        &state_buf,
                        marker_before_token,
                    )?;
                }
                tokens.push(step.token);
                lexer.drain_diagnostics(&mut fresh_diagnostics);
            }
            None => {
                lexer.drain_diagnostics(&mut fresh_diagnostics);
                let marker = old_marker_c
                    .checked_add(
                        u32::try_from(fresh_diagnostics.len())
                            .map_err(|_| "diagnostic_overflow")?,
                    )
                    .ok_or("diagnostic_overflow")?;
                state_buf.clear();
                let eof_offset = new_source.len() as u32;
                let horizon = lexer.final_state_into(&mut state_buf, eof_offset);
                let old_eof = i64::try_from(old_len).ok();
                if i64::from(eof_offset).checked_sub(delta) == old_eof
                    && eof_state_matches(old, old_len, &state_buf)
                {
                    converged = true;
                }
                if tokens
                    .last()
                    .is_some_and(|token| token.span.end != eof_offset)
                    || (tokens.is_empty() && eof_offset != 0)
                {
                    return Err("checkpoint_boundary_mismatch");
                }
                append_checkpoint(
                    &mut checkpoints,
                    tokens.len(),
                    &mut states,
                    horizon,
                    &state_buf,
                    marker,
                )?;
                break;
            }
        }
    }
    for entry in &old.checkpoints {
        let token_index = entry.token_index as usize;
        if token_index >= c && token_index <= dropped_old_checkpoint_end {
            states.release(u32::from(entry.checkpoint.state_id))?;
        }
    }
    diagnostics.extend(fresh_diagnostics);
    diagnostics.extend(tail_diagnostics);
    let old_token_count = old.lexed.tokens.len();
    validate_lossless_tokens(new_source, &tokens).map_err(|_| "invalid_incremental_tokens")?;
    let result = LexDocument {
        lexed: LexedSource {
            tokens,
            diagnostics,
        },
        checkpoints,
        states,
    };
    validate_sparse_checkpoints(&result)?;
    let reused_prefix_tokens = c as u64;
    let reused_tail_tokens = if converged {
        (old_token_count - reused_tail_start_old) as u64
    } else {
        0
    };
    let mut reused_segments = Vec::new();
    if c > 0 {
        reused_segments.push(ReusedTokenSegment {
            old_start: 0,
            old_end: c,
            new_start: 0,
            new_end: c,
            span_delta: 0,
        });
    }
    if reused_tail_tokens > 0 {
        let old_start = reused_tail_start_old;
        let new_start = reused_tail_start_new;
        let new_end = new_start + reused_tail_tokens as usize;
        reused_segments.push(ReusedTokenSegment {
            old_start,
            old_end: old_token_count,
            new_start,
            new_end,
            span_delta: delta,
        });
    }
    let examined = lexer.examined();
    let bytes_scanned = examined.saturating_sub(resume_offset) as u64;
    Ok(IncrementalLex {
        document: result,
        bytes_scanned,
        reused_prefix_tokens,
        reused_tail_tokens,
        reused_segments,
        converged,
    })
}
