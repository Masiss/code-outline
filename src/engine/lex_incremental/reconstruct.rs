//! Reconstruct lexical state at a non-checkpoint token boundary.

use super::{CHECKPOINT_STRIDE, IncrementalLexer, LexDocument};

/// Reconstruct the normalized state before `token_index` by replaying at most
/// one sparse checkpoint stride from the nearest stored checkpoint. Used only
/// to validate tail reuse at a token boundary that has no stored checkpoint.
pub(super) fn reconstructed_state_at_token<'a, L: IncrementalLexer<'a>>(
    old_source: &'a str,
    old: &LexDocument,
    token_index: usize,
) -> Option<(u32, Vec<u8>)> {
    let (entry_index, entry) = old.checkpoint_at_or_before_token(token_index)?;
    let checkpoint_token = entry.token_index as usize;
    let checkpoint_offset = old.checkpoint_byte_offset(checkpoint_token)?;
    if !entry.checkpoint.is_restartable_at(checkpoint_offset) {
        return None;
    }
    if checkpoint_token == token_index {
        return Some((
            entry.checkpoint.horizon,
            old.state_bytes(entry_index)?.to_vec(),
        ));
    }
    if token_index.saturating_sub(checkpoint_token) > CHECKPOINT_STRIDE {
        return None;
    }
    let mut lexer = L::resume(old_source, checkpoint_offset, old.state_bytes(entry_index)?)?;
    let mut state_buf = Vec::new();
    let token_count = old.lexed.tokens.len();
    if token_index == token_count {
        for index in checkpoint_token..token_index {
            state_buf.clear();
            let step = lexer.next_token_into(&mut state_buf)?;
            if step.token != old.lexed.tokens[index] {
                return None;
            }
        }
        state_buf.clear();
        let horizon = lexer.final_state_into(&mut state_buf, old_source.len() as u32);
        return Some((horizon, state_buf));
    }
    let mut horizon = 0u32;
    for index in checkpoint_token..=token_index {
        state_buf.clear();
        let step = lexer.next_token_into(&mut state_buf)?;
        if step.token != old.lexed.tokens[index] {
            return None;
        }
        horizon = step.horizon;
    }
    Some((horizon, state_buf))
}
