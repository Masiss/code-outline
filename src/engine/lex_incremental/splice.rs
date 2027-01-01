//! In-place length-changing lex splice over sparse checkpoints: reuse
//! prefix/tail token storage and mutate the owned `LexDocument` only after the
//! relex-to-convergence scan succeeds.

use super::state_store::StateStore;
use super::{
    CheckpointEntry, IncrementalLexer, LexDocument, ReusedTokenSegment, append_checkpoint,
    eof_state_matches, restart_checkpoint, shifted_offset, should_store_checkpoint,
    validate_sparse_checkpoints,
};
use crate::engine::diagnostics::CoreDiagnostic;
use crate::engine::lex::{LosslessToken, validate_lossless_tokens};
use crate::engine::schema::TokenFlags;
use crate::engine::source::Edit;
use crate::span::Span;

/// Result metadata for an in-place lex splice. The owned document is already
/// updated on `Ok`.
#[derive(Clone, Debug)]
pub struct IncrementalLexInPlace {
    pub bytes_scanned: u64,
    pub reused_prefix_tokens: u64,
    pub reused_tail_tokens: u64,
    pub reused_segments: Vec<ReusedTokenSegment>,
    /// True when the new lexer state matches an old mapped boundary, including
    /// EOF when there is no remaining token tail to reuse.
    pub converged: bool,
}

struct TailInfo {
    old_index: usize,
    old_tail_marker: usize,
    new_tail_marker: u32,
    new_tail_start: usize,
    tail_diagnostics: Vec<CoreDiagnostic>,
}

/// Incrementally relex `new_source` after `edit`, mutating `old` in place when
/// convergence invariants hold. Returns `Err` on any invariant failure; the
/// caller must then rebuild a fresh token document.
pub fn incremental_lex_document_in_place<'a, L: IncrementalLexer<'a>>(
    old_source: &str,
    old: &mut LexDocument,
    edit: &Edit,
    new_source: &'a str,
) -> Result<IncrementalLexInPlace, &'static str> {
    if !old.has_checkpoints() {
        return Err("frontend_lexer_not_incremental");
    }
    validate_sparse_checkpoints(old)?;
    if new_source.len() > u32::MAX as usize {
        return Err("source_too_large");
    }
    let old_source_len = old_source.len();
    let old_token_count = old.lexed.tokens.len();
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

    let mut fresh_tokens: Vec<LosslessToken> = Vec::new();
    let mut fresh_checkpoints: Vec<CheckpointEntry> = Vec::new();
    let mut fresh_states = StateStore::default();
    let mut fresh_diagnostics: Vec<CoreDiagnostic> = Vec::new();
    let mut state_buf: Vec<u8> = Vec::with_capacity(state_slice.len().max(64).saturating_add(16));
    let mut previous_end = if c > 0 {
        old.lexed.tokens[c - 1].span.end
    } else {
        0
    };
    let mut tail: Option<TailInfo> = None;
    let mut converged = false;

    loop {
        state_buf.clear();
        let marker_before_token = old_marker_c
            .checked_add(u32::try_from(fresh_diagnostics.len()).map_err(|_| "diagnostic_overflow")?)
            .ok_or("diagnostic_overflow")?;
        match lexer.next_token_into(&mut state_buf) {
            Some(step) => {
                let boundary = step.boundary;
                let has_tokens = c > 0 || !fresh_tokens.is_empty();
                if step.token.span.start != boundary
                    || (has_tokens && previous_end != boundary)
                    || (!has_tokens && boundary != 0)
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
                        && oldoff_i64 <= old_source_len as i64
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
                                && let Some((old_entry_index, old_checkpoint)) =
                                    old.checkpoint_at_token(old_index)
                                && old_checkpoint.is_restartable_at(oldoff)
                                && old.state_bytes(old_entry_index) == Some(state_buf.as_slice())
                            {
                                let new_tail_start =
                                    c.checked_add(fresh_tokens.len()).ok_or("index_overflow")?;
                                append_checkpoint(
                                    &mut fresh_checkpoints,
                                    new_tail_start,
                                    &mut fresh_states,
                                    step.horizon,
                                    &state_buf,
                                    marker_before_token,
                                )?;
                                let old_tail_marker = usize::from(old_checkpoint.diagnostic_marker);
                                if old_tail_marker > old.lexed.diagnostics.len() {
                                    return Err("tail_diagnostic_marker_out_of_bounds");
                                }
                                // Validate all shifted tail state entries and diagnostics
                                // before mutating the owned document.
                                for entry in &old.checkpoints {
                                    let old_token_index = entry.token_index as usize;
                                    if old_token_index <= old_index {
                                        continue;
                                    }
                                    let new_token_index = i64::try_from(new_tail_start)
                                        .ok()
                                        .and_then(|start| {
                                            start.checked_add(
                                                i64::try_from(old_token_index - old_index).ok()?,
                                            )
                                        })
                                        .and_then(|value| u32::try_from(value).ok())
                                        .ok_or("checkpoint_index_overflow")?;
                                    let _ = new_token_index;
                                    let _ = shifted_offset(entry.checkpoint.horizon, delta)
                                        .ok_or("checkpoint_shift_overflow")?;
                                    let marker_delta =
                                        usize::from(entry.checkpoint.diagnostic_marker)
                                            .checked_sub(old_tail_marker)
                                            .ok_or("tail_diagnostic_marker_out_of_order")?;
                                    let new_marker = (marker_before_token as usize)
                                        .checked_add(marker_delta)
                                        .ok_or("diagnostic_overflow")?;
                                    let _ = u16::try_from(new_marker)
                                        .map_err(|_| "diagnostic_overflow")?;
                                }
                                let mut tail_diagnostics = Vec::new();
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
                                tail = Some(TailInfo {
                                    old_index,
                                    old_tail_marker,
                                    new_tail_marker: marker_before_token,
                                    new_tail_start,
                                    tail_diagnostics,
                                });
                                converged = true;
                                break;
                            }
                        }
                    }
                }
                if converged {
                    break;
                }
                let token_index = c.checked_add(fresh_tokens.len()).ok_or("index_overflow")?;
                if should_store_checkpoint(token_index, token_index == c) {
                    append_checkpoint(
                        &mut fresh_checkpoints,
                        token_index,
                        &mut fresh_states,
                        step.horizon,
                        &state_buf,
                        marker_before_token,
                    )?;
                }
                fresh_tokens.push(step.token);
                lexer.drain_diagnostics(&mut fresh_diagnostics);
                previous_end = step.token.span.end;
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
                let old_eof = i64::try_from(old_source_len).ok();
                if i64::from(eof_offset).checked_sub(delta) == old_eof
                    && eof_state_matches(old, old_source_len, &state_buf)
                {
                    converged = true;
                }
                let has_tokens = c > 0 || !fresh_tokens.is_empty();
                if previous_end != eof_offset || (!has_tokens && eof_offset != 0) {
                    return Err("checkpoint_boundary_mismatch");
                }
                let token_index = c.checked_add(fresh_tokens.len()).ok_or("index_overflow")?;
                append_checkpoint(
                    &mut fresh_checkpoints,
                    token_index,
                    &mut fresh_states,
                    horizon,
                    &state_buf,
                    marker,
                )?;
                break;
            }
        }
    }
    let bytes_scanned = lexer.examined().saturating_sub(resume_offset) as u64;
    drop(lexer);

    let fresh_len = fresh_tokens.len();
    let tail_count = tail.as_ref().map_or(0usize, |info| {
        old_token_count.saturating_sub(info.old_index)
    });
    let final_tokens_len = c
        .checked_add(fresh_len)
        .and_then(|value| value.checked_add(tail_count))
        .ok_or("index_overflow")?;

    // ---- tokens (prefix stays; fresh inserted; old tail moved/shifted) ----
    let placeholder = if old_token_count > 0 {
        old.lexed.tokens[old_token_count - 1]
    } else {
        LosslessToken::new(0, Span::new(0, 0), TokenFlags::NONE)
    };
    if final_tokens_len > old_token_count {
        old.lexed.tokens.resize(final_tokens_len, placeholder);
    }
    if let Some(info) = tail.as_ref()
        && tail_count > 0
    {
        let dest = c + fresh_len;
        if delta == 0 {
            old.lexed
                .tokens
                .copy_within(info.old_index..old_token_count, dest);
        } else {
            let first = old.lexed.tokens[info.old_index];
            let last = old.lexed.tokens[old_token_count - 1];
            let first_start = i64::from(first.span.start) + delta;
            let last_end = i64::from(last.span.end) + delta;
            if first_start < 0
                || last_end < 0
                || last_end as usize > new_source.len()
                || last_end > i64::from(u32::MAX)
            {
                return Err("shifted_token_out_of_bounds");
            }
            let shift = delta as u32;
            if dest != info.old_index {
                old.lexed
                    .tokens
                    .copy_within(info.old_index..old_token_count, dest);
            }
            for token in &mut old.lexed.tokens[dest..dest + tail_count] {
                token.span = Span::new(
                    token.span.start.wrapping_add(shift),
                    token.span.end.wrapping_add(shift),
                );
            }
        }
    }
    if fresh_len > 0 {
        old.lexed.tokens[c..c + fresh_len].copy_from_slice(&fresh_tokens);
    }
    if final_tokens_len < old_token_count {
        old.lexed.tokens.truncate(final_tokens_len);
    }
    if cfg!(debug_assertions) {
        validate_lossless_tokens(new_source, &old.lexed.tokens)
            .map_err(|_| "invalid_incremental_tokens")?;
    }

    // ---- states/checkpoints: release replaced old refs, merge fresh states ----
    let dropped_old_end = tail.as_ref().map_or(old_token_count, |info| info.old_index);
    for entry in &old.checkpoints {
        let token_index = entry.token_index as usize;
        if token_index >= c && token_index <= dropped_old_end {
            old.states.release(u32::from(entry.checkpoint.state_id))?;
        }
    }
    for entry in &mut fresh_checkpoints {
        let bytes = fresh_states
            .state_bytes(u32::from(entry.checkpoint.state_id))
            .ok_or("state_out_of_bounds")?;
        entry.checkpoint.state_id =
            u16::try_from(old.states.intern_acquire(bytes)?).map_err(|_| "state_id_overflow")?;
    }
    let mut checkpoints: Vec<CheckpointEntry> = Vec::new();
    for entry in &old.checkpoints {
        if (entry.token_index as usize) >= c {
            break;
        }
        checkpoints.push(*entry);
    }
    checkpoints.extend_from_slice(&fresh_checkpoints);
    if let Some(info) = tail.as_ref() {
        for entry in &old.checkpoints {
            let old_token_index = entry.token_index as usize;
            if old_token_index <= info.old_index {
                continue;
            }
            let new_token_index = i64::try_from(info.new_tail_start)
                .ok()
                .and_then(|start| {
                    start.checked_add(i64::try_from(old_token_index - info.old_index).ok()?)
                })
                .and_then(|value| u32::try_from(value).ok())
                .ok_or("checkpoint_index_overflow")?;
            let mut shifted = *entry;
            shifted.token_index = new_token_index;
            shifted.checkpoint.horizon = shifted_offset(entry.checkpoint.horizon, delta)
                .ok_or("checkpoint_shift_overflow")?;
            let marker_delta = usize::from(entry.checkpoint.diagnostic_marker)
                .saturating_sub(info.old_tail_marker);
            let new_marker = (info.new_tail_marker as usize)
                .checked_add(marker_delta)
                .ok_or("diagnostic_overflow")?;
            shifted.checkpoint.diagnostic_marker =
                u16::try_from(new_marker).map_err(|_| "diagnostic_overflow")?;
            checkpoints.push(shifted);
        }
    }
    old.checkpoints = checkpoints;
    validate_sparse_checkpoints(old)?;

    // ---- diagnostics ----
    old.lexed.diagnostics.truncate(old_marker_c as usize);
    old.lexed.diagnostics.extend_from_slice(&fresh_diagnostics);
    if let Some(info) = tail.as_ref() {
        old.lexed
            .diagnostics
            .extend_from_slice(&info.tail_diagnostics);
    }

    let reused_tail_tokens = if tail.is_some() { tail_count as u64 } else { 0 };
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
        let info = tail.as_ref().expect("tail count implies tail info");
        reused_segments.push(ReusedTokenSegment {
            old_start: info.old_index,
            old_end: old_token_count,
            new_start: info.new_tail_start,
            new_end: info.new_tail_start + tail_count,
            span_delta: delta,
        });
    }
    Ok(IncrementalLexInPlace {
        bytes_scanned,
        reused_prefix_tokens: c as u64,
        reused_tail_tokens,
        converged,
        reused_segments,
    })
}
