//! Prefix-preserving in-place lexical updates for EOF append and
//! same-length suffix-equal edits over sparse checkpoints.

use super::state_store::StateStore;
use super::{
    CheckpointEntry, IncrementalLexer, LexDocument, ReusedTokenSegment, append_checkpoint,
    restart_checkpoint, should_store_checkpoint, validate_sparse_checkpoints,
};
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
    if !old.has_checkpoints() {
        return Ok(None);
    }
    validate_sparse_checkpoints(old)?;
    let edit_end = edit
        .start
        .checked_add(u32::try_from(edit.replacement.len()).map_err(|_| "edit_too_large")?)
        .ok_or("edit_overflow")?;
    let old_token_count = old.lexed.tokens.len();
    let (c_entry_index, c, resume_offset) = match restart_checkpoint(old, edit.start) {
        Some(found) => found,
        None => return Ok(None),
    };
    let old_marker_c = u32::from(old.checkpoints[c_entry_index].checkpoint.diagnostic_marker);
    if old_marker_c as usize > old.lexed.diagnostics.len() {
        return Err("diagnostic_marker_out_of_bounds");
    }
    let state_slice = old
        .state_bytes(c_entry_index)
        .ok_or("state_out_of_bounds")?;
    let Some(mut lexer) = L::resume(new_source, resume_offset, state_slice) else {
        return Ok(None);
    };
    let mut suffix_tokens: Vec<LosslessToken> = Vec::new();
    let mut suffix_checkpoints: Vec<CheckpointEntry> = Vec::new();
    let mut suffix_states = StateStore::default();
    let mut fresh_diagnostics: Vec<CoreDiagnostic> = Vec::new();
    let mut state_buf: Vec<u8> = Vec::with_capacity(64);
    let mut last_end = resume_offset;
    let mut old_checkpoints_match = true;
    let mut unchanged_convergence = false;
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
                let token_index = c + suffix_tokens.len();
                if !is_append && old.lexed.tokens.get(token_index) != Some(&step.token) {
                    return Ok(None);
                }
                if !is_append
                    && let Some((_entry, old_checkpoint)) = old.checkpoint_at_token(token_index)
                {
                    let matches = old.state_at_token(token_index) == Some(state_buf.as_slice())
                        && old_checkpoint.horizon == step.horizon
                        && u32::from(old_checkpoint.diagnostic_marker) == marker;
                    if !matches {
                        old_checkpoints_match = false;
                    } else if old_checkpoints_match
                        && step.boundary >= edit_end
                        && step.boundary >= resume_offset
                        && old_checkpoint.is_restartable_at(step.boundary)
                    {
                        let emitted = token_index - c;
                        let old_end_marker = usize::from(old_checkpoint.diagnostic_marker);
                        let diagnostics_match = old_end_marker >= old_marker_c as usize
                            && old_end_marker <= old.lexed.diagnostics.len()
                            && fresh_diagnostics
                                == old.lexed.diagnostics[old_marker_c as usize..old_end_marker];
                        if diagnostics_match
                            && suffix_tokens.len() == emitted
                            && old.lexed.tokens[c..token_index]
                                .iter()
                                .zip(&suffix_tokens)
                                .all(|(old_token, token)| old_token == token)
                        {
                            unchanged_convergence = true;
                            break;
                        }
                    }
                }
                if should_store_checkpoint(token_index, token_index == c) {
                    append_checkpoint(
                        &mut suffix_checkpoints,
                        token_index,
                        &mut suffix_states,
                        step.horizon,
                        &state_buf,
                        marker,
                    )?;
                }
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
                if !is_append
                    && let Some((_entry, old_checkpoint)) = old.checkpoint_at_token(old_token_count)
                {
                    let matches = old.state_at_token(old_token_count) == Some(state_buf.as_slice())
                        && old_checkpoint.horizon == horizon
                        && u32::from(old_checkpoint.diagnostic_marker) == marker;
                    if !matches {
                        old_checkpoints_match = false;
                    }
                }
                if !is_append && old_checkpoints_match {
                    let diagnostics_match = {
                        let old_tail = &old.lexed.diagnostics[old_marker_c as usize..];
                        fresh_diagnostics == old_tail
                    };
                    if diagnostics_match
                        && suffix_tokens.len() == old_token_count.saturating_sub(c)
                        && old.lexed.tokens[c..]
                            .iter()
                            .zip(&suffix_tokens)
                            .all(|(old_token, token)| old_token == token)
                    {
                        unchanged_convergence = true;
                        break;
                    }
                }
                if is_append {
                    append_checkpoint(
                        &mut suffix_checkpoints,
                        token_index_end(c, suffix_tokens.len()),
                        &mut suffix_states,
                        horizon,
                        &state_buf,
                        marker,
                    )?;
                } else {
                    return Ok(None);
                }
                break;
            }
        }
    }
    let bytes_scanned = lexer.examined().saturating_sub(resume_offset) as u64;
    drop(lexer);
    if unchanged_convergence {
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
    if !is_append {
        return Ok(None);
    }
    let relexed_old_count = old_token_count.saturating_sub(c);
    if suffix_tokens.len() < relexed_old_count
        || !fresh_diagnostics.starts_with(&old.lexed.diagnostics[old_marker_c as usize..])
        || suffix_tokens
            .iter()
            .take(relexed_old_count)
            .zip(&old.lexed.tokens[c..])
            .any(|(new_token, old_token)| new_token != old_token)
    {
        return Ok(None);
    }
    let prefix_checkpoint_count = old
        .checkpoints
        .iter()
        .take_while(|entry| (entry.token_index as usize) < c)
        .count();
    for entry in &old.checkpoints[prefix_checkpoint_count..] {
        old.states.release(u32::from(entry.checkpoint.state_id))?;
    }
    for entry in &mut suffix_checkpoints {
        let bytes = suffix_states
            .state_bytes(u32::from(entry.checkpoint.state_id))
            .ok_or("state_out_of_bounds")?;
        entry.checkpoint.state_id =
            u16::try_from(old.states.intern_acquire(bytes)?).map_err(|_| "state_id_overflow")?;
    }
    old.lexed.tokens.truncate(c);
    old.lexed.tokens.extend_from_slice(&suffix_tokens);
    old.lexed.diagnostics.truncate(old_marker_c as usize);
    old.lexed.diagnostics.extend_from_slice(&fresh_diagnostics);
    old.checkpoints.truncate(prefix_checkpoint_count);
    old.checkpoints.extend_from_slice(&suffix_checkpoints);
    validate_sparse_checkpoints(old)?;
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
    Ok(Some(PrefixPreservingLex {
        old_token_count,
        bytes_scanned,
        reused_segments,
        converged: true,
        document_unchanged: false,
        parse_tree_invariant: false,
    }))
}

fn token_index_end(c: usize, suffix_count: usize) -> usize {
    c.saturating_add(suffix_count)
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
