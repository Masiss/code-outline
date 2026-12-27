//! Prefix-preserving in-place lexical updates for EOF append and
//! same-length suffix-equal edits.

use super::state_store::StateStore;
use super::{IncrementalLexer, LexCheckpoint, LexDocument, ReusedTokenSegment, append_checkpoint};
use crate::engine::diagnostics::CoreDiagnostic;
use crate::engine::lex::LosslessToken;
use crate::engine::source::Edit;

/// Result of an in-place append that preserved the complete old token
/// prefix without copying old token/checkpoint/state arenas.
#[derive(Clone, Debug)]
pub struct PrefixPreservingLex {
    pub old_token_count: usize,
    pub bytes_scanned: u64,
    pub reused_segments: Vec<ReusedTokenSegment>,
    pub converged: bool,
    /// True when the entire lex document (tokens/checkpoints/states) is unchanged.
    pub document_unchanged: bool,
    /// True when changed bytes are guaranteed not to affect parser decisions.
    pub parse_tree_invariant: bool,
}

/// Lex an end-of-source append or same-length suffix-preserving edit in
/// place when the old token/checkpoint/state prefix remains identical. Other
/// edits return `Ok(None)` so the general incremental/fresh path handles them.
pub fn incremental_lex_document_prefix_in_place<'a, L: IncrementalLexer<'a>>(
    old_source: &str,
    old: &mut LexDocument,
    edit: &Edit,
    new_source: &'a str,
) -> Result<Option<PrefixPreservingLex>, &'static str> {
    let old_len = old_source.len();
    let is_append = edit.start as usize == old_len
        && edit.end as usize == old_len
        && !edit.replacement.is_empty()
        && new_source.starts_with(old_source)
        && new_source.len() > old_len;
    let is_suffix_preserving_candidate =
        !is_append && edit.delta() == 0 && !edit.replacement.is_empty();
    if !is_append && !is_suffix_preserving_candidate {
        return Ok(None);
    }
    if !old.has_checkpoints() || old.checkpoints.len() != old.lexed.tokens.len() + 1 {
        return Ok(None);
    }
    let edit_end = edit
        .start
        .checked_add(u32::try_from(edit.replacement.len()).map_err(|_| "edit_too_large")?)
        .ok_or("edit_overflow")?;
    let old_token_count = old.lexed.tokens.len();
    let mut restart_index = None;
    for index in (0..=old_token_count).rev() {
        let Some(checkpoint) = old.checkpoints.get(index) else {
            continue;
        };
        let Some(checkpoint_offset) = old.checkpoint_byte_offset(index) else {
            return Ok(None);
        };
        if !checkpoint.is_restartable_at(checkpoint_offset)
            || checkpoint.horizon > edit.start
            || checkpoint_offset > edit.start
        {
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
    let Some(c) = restart_index else {
        return Ok(None);
    };
    let resume_offset = old
        .checkpoint_byte_offset(c)
        .ok_or("checkpoint_offset_unavailable")?;
    let old_marker_c = u32::from(old.checkpoints[c].diagnostic_marker);
    if old_marker_c as usize > old.lexed.diagnostics.len() {
        return Err("diagnostic_marker_out_of_bounds");
    }
    let state_slice = old.state_bytes(c).ok_or("state_out_of_bounds")?;
    let Some(mut lexer) = L::resume(new_source, resume_offset, state_slice) else {
        return Ok(None);
    };
    let mut suffix_tokens: Vec<LosslessToken> = Vec::new();
    let mut suffix_checkpoints: Vec<LexCheckpoint> = Vec::new();
    let mut suffix_states = StateStore::default();
    let mut fresh_diagnostics: Vec<CoreDiagnostic> = Vec::new();
    let mut state_buf: Vec<u8> = Vec::with_capacity(64);
    let mut last_end = resume_offset;
    loop {
        state_buf.clear();
        let marker = old_marker_c
            .checked_add(u32::try_from(fresh_diagnostics.len()).map_err(|_| "diagnostic_overflow")?)
            .ok_or("diagnostic_overflow")?;
        match lexer.next_token_into(&mut state_buf) {
            Some(step) => {
                let token_start = step.token.span.start as usize;
                let token_end = step.token.span.end as usize;
                if step.boundary != step.token.span.start
                    || step.token.span.start != last_end
                    || token_end > new_source.len()
                    || token_start > token_end
                    || !new_source.is_char_boundary(token_start)
                    || !new_source.is_char_boundary(token_end)
                {
                    return Ok(None);
                }
                if !is_append {
                    let expected = c.checked_add(suffix_tokens.len());
                    if let Some(expected) = expected
                        && old.lexed.tokens.get(expected) != Some(&step.token)
                    {
                        return Ok(None);
                    }
                }
                if !is_append && step.boundary >= edit_end && step.boundary >= resume_offset {
                    let old_index = old
                        .lexed
                        .tokens
                        .partition_point(|token| token.span.start < step.boundary);
                    let old_state_matches = old_index >= c
                        && old.checkpoint_byte_offset(old_index) == Some(step.boundary)
                        && old.checkpoint_is_restartable(old_index) == Some(true)
                        && old.state_bytes(old_index) == Some(state_buf.as_slice());
                    if old_state_matches {
                        append_checkpoint(
                            &mut suffix_checkpoints,
                            &mut suffix_states,
                            step.horizon,
                            &state_buf,
                            marker,
                        )?;
                        let emitted = old_index - c;
                        let old_end_marker = old
                            .checkpoints
                            .get(old_index)
                            .map_or(0, |checkpoint| u32::from(checkpoint.diagnostic_marker))
                            as usize;
                        let diagnostics_match = old_end_marker >= old_marker_c as usize
                            && fresh_diagnostics
                                == old.lexed.diagnostics[old_marker_c as usize
                                    ..old_end_marker.min(old.lexed.diagnostics.len())];
                        let mut tokens_match = diagnostics_match
                            && suffix_tokens.len() == emitted
                            && suffix_checkpoints.len() == emitted + 1;
                        if tokens_match {
                            for (offset, token) in suffix_tokens.iter().enumerate() {
                                if *token != old.lexed.tokens[c + offset] {
                                    tokens_match = false;
                                    break;
                                }
                            }
                        }
                        if tokens_match {
                            for offset in 0..=emitted {
                                let Some(new_cp) = suffix_checkpoints.get(offset) else {
                                    tokens_match = false;
                                    break;
                                };
                                let Some(old_cp) = old.checkpoints.get(c + offset) else {
                                    tokens_match = false;
                                    break;
                                };
                                let Some(new_state) =
                                    suffix_states.state_bytes(u32::from(new_cp.state_id))
                                else {
                                    tokens_match = false;
                                    break;
                                };
                                let Some(old_state) = old.state_bytes(c + offset) else {
                                    tokens_match = false;
                                    break;
                                };
                                if old_cp.horizon != new_cp.horizon
                                    || old_cp.diagnostic_marker != new_cp.diagnostic_marker
                                    || new_state != old_state
                                {
                                    tokens_match = false;
                                    break;
                                }
                            }
                        }
                        if tokens_match {
                            let reused_segments = if old_token_count > 0 {
                                vec![ReusedTokenSegment {
                                    old_start: 0,
                                    old_end: old_token_count,
                                    new_start: 0,
                                    new_end: old_token_count,
                                    span_delta: 0,
                                }]
                            } else {
                                Vec::new()
                            };
                            return Ok(Some(PrefixPreservingLex {
                                old_token_count,
                                bytes_scanned: lexer.examined().saturating_sub(resume_offset)
                                    as u64,
                                reused_segments,
                                converged: true,
                                document_unchanged: true,
                                parse_tree_invariant: edit_touches_only_trivia(
                                    &old.lexed.tokens,
                                    edit,
                                ),
                            }));
                        }
                    }
                }
                append_checkpoint(
                    &mut suffix_checkpoints,
                    &mut suffix_states,
                    step.horizon,
                    &state_buf,
                    marker,
                )?;
                last_end = step.token.span.end;
                suffix_tokens.push(step.token);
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
                if last_end != eof_offset {
                    return Ok(None);
                }
                let horizon = lexer.final_state_into(&mut state_buf, eof_offset);
                append_checkpoint(
                    &mut suffix_checkpoints,
                    &mut suffix_states,
                    horizon,
                    &state_buf,
                    marker,
                )?;
                break;
            }
        }
    }
    let bytes_scanned = lexer.examined().saturating_sub(resume_offset) as u64;
    let relexed_old_count = old_token_count.saturating_sub(c);
    let old_diagnostics_tail = &old.lexed.diagnostics[old_marker_c as usize..];
    if is_append {
        if suffix_tokens.len() < relexed_old_count
            || suffix_checkpoints.len() < relexed_old_count + 1
            || !fresh_diagnostics.starts_with(old_diagnostics_tail)
        {
            return Ok(None);
        }
    } else if suffix_tokens.len() != relexed_old_count
        || suffix_checkpoints.len() != relexed_old_count + 1
        || fresh_diagnostics != old_diagnostics_tail
    {
        return Ok(None);
    }
    for (offset, token) in suffix_tokens.iter().take(relexed_old_count).enumerate() {
        if *token != old.lexed.tokens[c + offset] {
            return Ok(None);
        }
    }
    let checkpoint_end = if is_append {
        relexed_old_count
    } else {
        relexed_old_count + 1
    };
    for offset in 0..checkpoint_end {
        let Some(new_checkpoint) = suffix_checkpoints.get(offset) else {
            return Ok(None);
        };
        let Some(old_checkpoint) = old.checkpoints.get(c + offset) else {
            return Ok(None);
        };
        if old_checkpoint.horizon != new_checkpoint.horizon
            || old_checkpoint.diagnostic_marker != new_checkpoint.diagnostic_marker
        {
            return Ok(None);
        }
        let Some(new_state) = suffix_states.state_bytes(u32::from(new_checkpoint.state_id)) else {
            return Ok(None);
        };
        let Some(old_state) = old.state_bytes(c + offset) else {
            return Ok(None);
        };
        if new_state != old_state {
            return Ok(None);
        }
    }
    let old_lexed_tokens = old.lexed.tokens.len();
    if !is_append {
        let reused_segments = if old_token_count > 0 {
            vec![ReusedTokenSegment {
                old_start: 0,
                old_end: old_token_count,
                new_start: 0,
                new_end: old_token_count,
                span_delta: 0,
            }]
        } else {
            Vec::new()
        };
        return Ok(Some(PrefixPreservingLex {
            old_token_count,
            bytes_scanned,
            reused_segments,
            converged: true,
            document_unchanged: true,
            parse_tree_invariant: edit_touches_only_trivia(&old.lexed.tokens, edit),
        }));
    }
    for checkpoint in &old.checkpoints[c..=old_token_count] {
        old.states.release(u32::from(checkpoint.state_id))?;
    }
    for checkpoint in &mut suffix_checkpoints {
        let bytes = suffix_states
            .state_bytes(u32::from(checkpoint.state_id))
            .ok_or("state_out_of_bounds")?;
        checkpoint.state_id =
            u16::try_from(old.states.intern_acquire(bytes)?).map_err(|_| "state_id_overflow")?;
    }
    old.lexed.tokens.truncate(c);
    old.lexed.tokens.extend_from_slice(&suffix_tokens);
    old.lexed.diagnostics.truncate(old_marker_c as usize);
    old.lexed.diagnostics.extend_from_slice(&fresh_diagnostics);
    old.checkpoints.truncate(c);
    old.checkpoints.extend_from_slice(&suffix_checkpoints);
    if old.checkpoints.len() != old.lexed.tokens.len() + 1 {
        return Err("checkpoint_count_mismatch");
    }
    let reused_segments = if old_lexed_tokens > 0 {
        vec![ReusedTokenSegment {
            old_start: 0,
            old_end: old_lexed_tokens,
            new_start: 0,
            new_end: old_lexed_tokens,
            span_delta: 0,
        }]
    } else {
        Vec::new()
    };
    Ok(Some(PrefixPreservingLex {
        old_token_count: old_lexed_tokens,
        bytes_scanned,
        reused_segments,
        converged: true,
        document_unchanged: false,
        parse_tree_invariant: false,
    }))
}

fn edit_touches_only_trivia(tokens: &[LosslessToken], edit: &Edit) -> bool {
    if edit.end <= edit.start {
        return false;
    }
    let start_index = tokens.partition_point(|token| token.span.end <= edit.start);
    let mut found = false;
    for token in &tokens[start_index..] {
        if token.span.start >= edit.end {
            break;
        }
        found = true;
        if !token.is_trivia() {
            return false;
        }
    }
    found
}
