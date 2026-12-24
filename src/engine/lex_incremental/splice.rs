//! In-place length-changing lex splice: reuse prefix/tail storage and mutate
//! the owned `LexDocument` only after the relex-to-convergence scan succeeds.

use super::{
    IncrementalLexer, LexCheckpoint, LexDocument, ReusedTokenSegment, append_checkpoint,
    shifted_offset,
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
    pub converged: bool,
}

struct TailInfo {
    old_index: usize,
    old_tail_marker: usize,
    new_tail_marker: u32,
    first_tail_cp: usize,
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
    if !old.has_checkpoints() || old.checkpoints.len() != old.lexed.tokens.len() + 1 {
        return Err("frontend_lexer_not_incremental");
    }
    if new_source.len() > u32::MAX as usize {
        return Err("source_too_large");
    }
    let old_source_len = old_source.len();
    let old_token_count = old.lexed.tokens.len();
    let old_checkpoint_count = old.checkpoints.len();
    let old_states_len = old.states.len();
    let delta = edit.delta();
    let new_edit_end = edit
        .start
        .checked_add(u32::try_from(edit.replacement.len()).map_err(|_| "edit_too_large")?)
        .ok_or("edit_overflow")?;
    let old_edit_end = edit.end;

    let mut restart_index = None;
    for index in (0..=old_token_count).rev() {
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
        if last.span.end >= edit.start || checkpoint_offset < last.span.end {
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
    // `L::resume` owns its state copy; the immutable state slice ends here.
    let prefix_state_end = if c == 0 {
        0
    } else {
        let last = old.checkpoints[c - 1];
        (last.state_start as usize)
            .checked_add(last.state_len as usize)
            .ok_or("state_range_overflow")?
    };
    if old.states.get(..prefix_state_end).is_none() {
        return Err("state_out_of_bounds");
    }

    let mut fresh_tokens: Vec<LosslessToken> = Vec::new();
    let mut fresh_checkpoints: Vec<LexCheckpoint> = Vec::new();
    let mut fresh_states: Vec<u8> = Vec::new();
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
                            let range_start = old
                                .lexed
                                .tokens
                                .partition_point(|token| token.span.start < oldoff);
                            let mut range_end = old
                                .lexed
                                .tokens
                                .partition_point(|token| token.span.start <= oldoff);
                            let old_eof = old
                                .checkpoint_byte_offset(old_token_count)
                                .ok_or("checkpoint_offset_unavailable")?;
                            if oldoff == old_eof {
                                range_end += 1;
                            }
                            for old_index in range_start..range_end {
                                if old_index < c || old_index > old_token_count {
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
                                if old_index < old_token_count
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
                                append_checkpoint(
                                    &mut fresh_checkpoints,
                                    &mut fresh_states,
                                    step.horizon,
                                    &state_buf,
                                    marker_before_token,
                                )?;
                                let old_tail_marker = old_checkpoint.diagnostic_marker as usize;
                                if old_tail_marker > old.lexed.diagnostics.len() {
                                    return Err("tail_diagnostic_marker_out_of_bounds");
                                }
                                let first_tail_cp = old_index + 1;
                                if first_tail_cp <= old_token_count {
                                    let tail_state_start =
                                        old.checkpoints[first_tail_cp].state_start as usize;
                                    if tail_state_start > old_states_len {
                                        return Err("state_out_of_bounds");
                                    }
                                    for cp in &old.checkpoints[first_tail_cp..=old_token_count] {
                                        let _ = shifted_offset(cp.horizon, delta)
                                            .ok_or("checkpoint_shift_overflow")?;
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
                                tail = Some(TailInfo {
                                    old_index,
                                    old_tail_marker,
                                    new_tail_marker: marker_before_token,
                                    first_tail_cp,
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
                append_checkpoint(
                    &mut fresh_checkpoints,
                    &mut fresh_states,
                    step.horizon,
                    &state_buf,
                    marker_before_token,
                )?;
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
                let has_tokens = c > 0 || !fresh_tokens.is_empty();
                if previous_end != eof_offset || (!has_tokens && eof_offset != 0) {
                    return Err("checkpoint_boundary_mismatch");
                }
                append_checkpoint(
                    &mut fresh_checkpoints,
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
    let tail_count = tail
        .as_ref()
        .map_or(0usize, |info| old_token_count - info.old_index);
    let final_tokens_len = c + fresh_len + tail_count;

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
            if dest >= info.old_index {
                for offset in (0..tail_count).rev() {
                    let mut token = old.lexed.tokens[info.old_index + offset];
                    token.span = Span::new(
                        token.span.start.wrapping_add(shift),
                        token.span.end.wrapping_add(shift),
                    );
                    old.lexed.tokens[dest + offset] = token;
                }
            } else {
                for offset in 0..tail_count {
                    let mut token = old.lexed.tokens[info.old_index + offset];
                    token.span = Span::new(
                        token.span.start.wrapping_add(shift),
                        token.span.end.wrapping_add(shift),
                    );
                    old.lexed.tokens[dest + offset] = token;
                }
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

    // ---- states (prefix stays; fresh inserted; old tail moved) ----
    let fresh_state_len = fresh_states.len();
    let new_tail_state_base = prefix_state_end
        .checked_add(fresh_state_len)
        .ok_or("state_arena_overflow")?;
    let (tail_state_start, tail_state_len) = match tail.as_ref() {
        Some(info) if info.first_tail_cp <= old_token_count => {
            let start = old.checkpoints[info.first_tail_cp].state_start as usize;
            if start > old_states_len {
                return Err("state_out_of_bounds");
            }
            (start, old_states_len - start)
        }
        _ => (old_states_len, 0),
    };
    let final_states_len = new_tail_state_base
        .checked_add(tail_state_len)
        .ok_or("state_arena_overflow")?;
    if final_states_len > old_states_len {
        old.states.resize(final_states_len, 0);
    }
    if tail_state_len > 0 {
        old.states
            .copy_within(tail_state_start..old_states_len, new_tail_state_base);
    }
    if fresh_state_len > 0 {
        old.states[prefix_state_end..new_tail_state_base].copy_from_slice(&fresh_states);
    }
    if final_states_len < old_states_len {
        old.states.truncate(final_states_len);
    }
    let prefix_state_end_u32 =
        u32::try_from(prefix_state_end).map_err(|_| "state_arena_overflow")?;
    let new_tail_state_base_u32 =
        u32::try_from(new_tail_state_base).map_err(|_| "state_arena_overflow")?;

    // ---- checkpoints (prefix stays; fresh inserted; old tail moved/shifted) ----
    let fresh_cp_len = fresh_checkpoints.len();
    let tail_cp_count = tail.as_ref().map_or(0usize, |info| {
        if info.first_tail_cp <= old_token_count {
            old_checkpoint_count - info.first_tail_cp
        } else {
            0
        }
    });
    let final_cp_len = c + fresh_cp_len + tail_cp_count;
    if final_cp_len != final_tokens_len + 1 {
        return Err("checkpoint_count_mismatch");
    }
    let cp_placeholder = if old_checkpoint_count > 0 {
        old.checkpoints[old_checkpoint_count - 1]
    } else {
        LexCheckpoint {
            horizon: 0,
            state_start: 0,
            state_len: 0,
            diagnostic_marker: 0,
        }
    };
    if final_cp_len > old_checkpoint_count {
        old.checkpoints.resize(final_cp_len, cp_placeholder);
    }
    if let Some(info) = tail.as_ref()
        && tail_cp_count > 0
    {
        let source_tail_cp = info.first_tail_cp;
        let dest_tail_cp = c + fresh_cp_len;
        let old_tail_marker_u32 =
            u32::try_from(info.old_tail_marker).map_err(|_| "diagnostic_overflow")?;
        let state_start_u32 =
            u32::try_from(tail_state_start).map_err(|_| "state_range_overflow")?;
        let marker_shift = info.new_tail_marker.wrapping_sub(old_tail_marker_u32);
        let state_shift = new_tail_state_base_u32.wrapping_sub(state_start_u32);
        let horizon_shift = delta;
        let first = old.checkpoints[source_tail_cp];
        let last = old.checkpoints[old_checkpoint_count - 1];
        if (first.state_start as usize) < tail_state_start
            || (last.state_start as usize) > old_states_len
            || first.diagnostic_marker < old_tail_marker_u32
            || last.diagnostic_marker as usize > old.lexed.diagnostics.len()
        {
            return Err("state_range_overflow");
        }
        let port = |mut checkpoint: LexCheckpoint| -> Result<LexCheckpoint, &'static str> {
            let horizon = i64::from(checkpoint.horizon) + horizon_shift;
            if horizon < 0 || horizon > i64::from(u32::MAX) {
                return Err("checkpoint_shift_overflow");
            }
            checkpoint.horizon = horizon as u32;
            checkpoint.diagnostic_marker = checkpoint.diagnostic_marker.wrapping_add(marker_shift);
            checkpoint.state_start = checkpoint.state_start.wrapping_add(state_shift);
            Ok(checkpoint)
        };
        if dest_tail_cp >= source_tail_cp {
            for offset in (0..tail_cp_count).rev() {
                let checkpoint = port(old.checkpoints[source_tail_cp + offset])?;
                old.checkpoints[dest_tail_cp + offset] = checkpoint;
            }
        } else {
            for offset in 0..tail_cp_count {
                let checkpoint = port(old.checkpoints[source_tail_cp + offset])?;
                old.checkpoints[dest_tail_cp + offset] = checkpoint;
            }
        }
    }
    for (offset, mut checkpoint) in fresh_checkpoints.into_iter().enumerate() {
        checkpoint.state_start = prefix_state_end_u32
            .checked_add(checkpoint.state_start)
            .ok_or("state_arena_overflow")?;
        old.checkpoints[c + offset] = checkpoint;
    }
    if final_cp_len < old_checkpoint_count {
        old.checkpoints.truncate(final_cp_len);
    }
    if old.checkpoints.len() != old.lexed.tokens.len() + 1 {
        return Err("checkpoint_count_mismatch");
    }

    // ---- diagnostics ----
    old.lexed.diagnostics.truncate(old_marker_c as usize);
    old.lexed.diagnostics.extend_from_slice(&fresh_diagnostics);
    old.lexed.diagnostics.extend_from_slice(&tail_diagnostics);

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
            new_start: c + fresh_len,
            new_end: c + fresh_len + tail_count,
            span_delta: delta,
        });
    }
    Ok(IncrementalLexInPlace {
        bytes_scanned,
        reused_prefix_tokens: c as u64,
        reused_tail_tokens,
        reused_segments,
        converged,
    })
}
