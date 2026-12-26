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
pub use checkpoint::{LexCheckpoint, LexDocument};
pub use prefix::{PrefixPreservingLex, incremental_lex_document_prefix_in_place};
pub use splice::{IncrementalLexInPlace, incremental_lex_document_in_place};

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
    pub converged: bool,
}

pub(super) fn append_checkpoint(
    checkpoints: &mut Vec<LexCheckpoint>,
    states: &mut Vec<u8>,
    horizon: u32,
    state: &[u8],
    diagnostic_marker: u32,
) -> Result<(), &'static str> {
    let state_start = u32::try_from(states.len()).map_err(|_| "state_arena_overflow")?;
    let state_len = u32::try_from(state.len()).map_err(|_| "state_arena_overflow")?;
    states.extend_from_slice(state);
    checkpoints.push(LexCheckpoint {
        horizon,
        state_start,
        state_len,
        diagnostic_marker,
    });
    Ok(())
}

/// Tokenize a source into a lossless document with per-token checkpoints.
pub fn build_lex_document<'a, L: IncrementalLexer<'a>>(
    source: &'a str,
) -> Result<LexDocument, &'static str> {
    if source.len() > u32::MAX as usize {
        return Err("source_too_large");
    }
    let mut lexer = L::new(source);
    let mut tokens: Vec<LosslessToken> = Vec::new();
    let mut diagnostics: Vec<CoreDiagnostic> = Vec::new();
    let mut checkpoints: Vec<LexCheckpoint> = Vec::new();
    let mut states: Vec<u8> = Vec::new();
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
                append_checkpoint(
                    &mut checkpoints,
                    &mut states,
                    step.horizon,
                    &state_buf,
                    marker,
                )?;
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
                append_checkpoint(&mut checkpoints, &mut states, horizon, &state_buf, marker)?;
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
    states.shrink_to_fit();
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

/// Incrementally relex `new_source` after `edit` from an old checkpointed
/// document. Returns an error reason on any invariant failure/fallback need.
pub fn incremental_lex_document<'a, L: IncrementalLexer<'a>>(
    old_source: &str,
    old: &LexDocument,
    edit: &Edit,
    new_source: &'a str,
) -> Result<IncrementalLex, &'static str> {
    if !old.has_checkpoints() || old.checkpoints.len() != old.lexed.tokens.len() + 1 {
        return Err("frontend_lexer_not_incremental");
    }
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

    // Choose the latest restartable checkpoint whose state cannot have been
    // affected by the edit and whose prefix tokens end strictly before the
    // replaced region (zero-width tokens at the edit start are relexed).
    let mut restart_index = None;
    for index in (0..=old.lexed.tokens.len()).rev() {
        let Some(checkpoint) = old.checkpoints.get(index) else {
            continue;
        };
        let Some(checkpoint_offset) = old.checkpoint_byte_offset(index) else {
            return Err("checkpoint_offset_unavailable");
        };
        if !checkpoint.is_restartable_at(checkpoint_offset) || checkpoint.horizon > edit.start {
            continue;
        }
        if checkpoint_offset > edit.start {
            continue;
        }
        if index == 0 {
            restart_index = Some(0);
            break;
        }
        let last = old.lexed.tokens[index - 1];
        // Relex the token adjacent to the edit start as well: inserting an
        // identifier/whitespace character at a boundary can merge with the
        // previous token (identifier/number/string/whitespace run).
        if last.span.end >= edit.start {
            continue;
        }
        if checkpoint_offset < last.span.end {
            continue;
        }
        restart_index = Some(index);
        break;
    }
    let c = restart_index.ok_or("no_restart_checkpoint")?;
    let resume_offset = old
        .checkpoint_byte_offset(c)
        .ok_or("checkpoint_offset_unavailable")?;
    let old_marker_c = old.checkpoints[c].diagnostic_marker;
    if old_marker_c as usize > old.lexed.diagnostics.len() {
        return Err("diagnostic_marker_out_of_bounds");
    }
    let state_start = old.checkpoints[c].state_start as usize;
    let state_end = state_start
        .checked_add(old.checkpoints[c].state_len as usize)
        .ok_or("state_range_overflow")?;
    let state_slice = old
        .states
        .get(state_start..state_end)
        .ok_or("state_out_of_bounds")?;
    let Some(mut lexer) = L::resume(new_source, resume_offset, state_slice) else {
        return Err("state_resume_failed");
    };

    // Allocate each prefix output at its final/amortized capacity once and
    // copy the token/diagnostic/checkpoint/state prefix in bulk. The previous
    // to_vec()+reserve path could reallocate and recopy the entire prefix, and
    // per-checkpoint state appends repeated the arena copy byte slice by slice.
    let replacement_len = edit.replacement.len();
    let token_margin = 16usize.saturating_add(replacement_len / 2);
    let state_margin = 256usize.saturating_add(replacement_len.saturating_mul(4));
    let mut tokens: Vec<LosslessToken> =
        Vec::with_capacity(old.lexed.tokens.len().saturating_add(token_margin));
    tokens.extend_from_slice(&old.lexed.tokens[..c]);
    let mut diagnostics: Vec<CoreDiagnostic> =
        Vec::with_capacity(old.lexed.diagnostics.len().saturating_add(8));
    diagnostics.extend_from_slice(&old.lexed.diagnostics[..old_marker_c as usize]);
    let mut checkpoints: Vec<LexCheckpoint> = Vec::with_capacity(
        old.checkpoints
            .len()
            .saturating_add(token_margin)
            .saturating_add(1),
    );
    checkpoints.extend_from_slice(&old.checkpoints[..c]);
    let prefix_state_end = if c == 0 {
        0
    } else {
        let last = old.checkpoints[c - 1];
        (last.state_start as usize)
            .checked_add(last.state_len as usize)
            .ok_or("state_range_overflow")?
    };
    let mut states: Vec<u8> = Vec::with_capacity(old.states.len().saturating_add(state_margin));
    states.extend_from_slice(
        old.states
            .get(..prefix_state_end)
            .ok_or("state_out_of_bounds")?,
    );
    let mut fresh_diagnostics: Vec<CoreDiagnostic> = Vec::new();
    let mut tail_diagnostics: Vec<CoreDiagnostic> = Vec::new();
    let state_buf_capacity = old
        .checkpoints
        .iter()
        .map(|checkpoint| checkpoint.state_len as usize)
        .max()
        .unwrap_or(0)
        .max(16)
        .saturating_add(16);
    let mut state_buf: Vec<u8> = Vec::with_capacity(state_buf_capacity);
    let mut converged = false;
    let mut reused_tail_start_old = old.lexed.tokens.len();
    let mut reused_tail_start_new = tokens.len();
    let mut tail_marker_old = 0usize;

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
                            let range_start = old
                                .lexed
                                .tokens
                                .partition_point(|token| token.span.start < oldoff);
                            let mut range_end = old
                                .lexed
                                .tokens
                                .partition_point(|token| token.span.start <= oldoff);
                            let old_eof = old
                                .checkpoint_byte_offset(old.lexed.tokens.len())
                                .ok_or("checkpoint_offset_unavailable")?;
                            if oldoff == old_eof {
                                range_end += 1;
                            }
                            for old_index in range_start..range_end {
                                if old_index < c || old_index > old.lexed.tokens.len() {
                                    continue;
                                }
                                let Some(old_checkpoint) = old.checkpoints.get(old_index) else {
                                    continue;
                                };
                                let Some(old_checkpoint_offset) =
                                    old.checkpoint_byte_offset(old_index)
                                else {
                                    continue;
                                };
                                if !old_checkpoint.is_restartable_at(old_checkpoint_offset) {
                                    continue;
                                }
                                if old_index < old.lexed.tokens.len()
                                    && old.lexed.tokens[old_index].span.start != oldoff
                                {
                                    continue;
                                }
                                let Some(old_state) = old.state_bytes(old_index) else {
                                    continue;
                                };
                                if old_state != state_buf.as_slice() {
                                    continue;
                                }
                                // Converged: splice old tokens/checkpoints/diagnostics
                                // starting at boundary before old token `old_index`.
                                let tail_start_new = tokens.len();
                                append_checkpoint(
                                    &mut checkpoints,
                                    &mut states,
                                    step.horizon,
                                    &state_buf,
                                    marker_before_token,
                                )?;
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
                                let old_tail_marker = old_checkpoint.diagnostic_marker as usize;
                                if old_tail_marker > old.lexed.diagnostics.len() {
                                    return Err("tail_diagnostic_marker_out_of_bounds");
                                }
                                let new_tail_marker = old_marker_c
                                    .checked_add(
                                        u32::try_from(fresh_diagnostics.len())
                                            .map_err(|_| "diagnostic_overflow")?,
                                    )
                                    .ok_or("diagnostic_overflow")?;
                                let first_tail_cp = old_index + 1;
                                if first_tail_cp <= old.lexed.tokens.len() {
                                    let tail_state_start =
                                        old.checkpoints[first_tail_cp].state_start as usize;
                                    let state_base = u32::try_from(states.len())
                                        .map_err(|_| "state_arena_overflow")?;
                                    states.extend_from_slice(
                                        old.states
                                            .get(tail_state_start..)
                                            .ok_or("state_out_of_bounds")?,
                                    );
                                    for old_cp_index in first_tail_cp..=old.lexed.tokens.len() {
                                        let mut checkpoint = old.checkpoints[old_cp_index];
                                        checkpoint.horizon =
                                            shifted_offset(checkpoint.horizon, delta)
                                                .ok_or("checkpoint_shift_overflow")?;
                                        let marker_delta =
                                            checkpoint.diagnostic_marker as usize - old_tail_marker;
                                        checkpoint.diagnostic_marker = new_tail_marker
                                            .checked_add(
                                                u32::try_from(marker_delta)
                                                    .map_err(|_| "diagnostic_overflow")?,
                                            )
                                            .ok_or("diagnostic_overflow")?;
                                        let relative = (checkpoint.state_start as usize)
                                            .checked_sub(tail_state_start)
                                            .ok_or("state_range_overflow")?;
                                        checkpoint.state_start = state_base
                                            .checked_add(
                                                u32::try_from(relative)
                                                    .map_err(|_| "state_arena_overflow")?,
                                            )
                                            .ok_or("state_arena_overflow")?;
                                        checkpoints.push(checkpoint);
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
                                tail_marker_old = old_tail_marker;
                                reused_tail_start_old = old_index;
                                reused_tail_start_new = tail_start_new;
                                converged = true;
                                break;
                            }
                        }
                    }
                }
                if converged {
                    break;
                }
                // Accept the fresh token.
                append_checkpoint(
                    &mut checkpoints,
                    &mut states,
                    step.horizon,
                    &state_buf,
                    marker_before_token,
                )?;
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
                if tokens
                    .last()
                    .is_some_and(|token| token.span.end != eof_offset)
                    || (tokens.is_empty() && eof_offset != 0)
                {
                    return Err("checkpoint_boundary_mismatch");
                }
                append_checkpoint(&mut checkpoints, &mut states, horizon, &state_buf, marker)?;
                break;
            }
        }
    }

    diagnostics.extend(fresh_diagnostics);
    diagnostics.extend(tail_diagnostics);
    let _ = tail_marker_old;
    let old_token_count = old.lexed.tokens.len();
    if checkpoints.len() != tokens.len() + 1 {
        return Err("checkpoint_count_mismatch");
    }
    validate_lossless_tokens(new_source, &tokens).map_err(|_| "invalid_incremental_tokens")?;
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
        document: LexDocument {
            lexed: LexedSource {
                tokens,
                diagnostics,
            },
            checkpoints,
            states,
        },
        bytes_scanned,
        reused_prefix_tokens,
        reused_tail_tokens,
        reused_segments,
        converged,
    })
}
