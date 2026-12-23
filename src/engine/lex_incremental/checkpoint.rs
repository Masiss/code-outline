//! Compact lexical checkpoint records and documents. Byte boundaries are
//! derived from the same-index lossless tokens rather than duplicated here.

use crate::engine::lex::LexedSource;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LexCheckpoint {
    /// Maximum source byte offset examined to compute this state. A restart is
    /// safe only when `horizon <= edit.start`.
    pub horizon: u32,
    pub state_start: u32,
    pub state_len: u32,
    /// Number of diagnostics emitted strictly before this token boundary.
    pub diagnostic_marker: u32,
}

impl LexCheckpoint {
    #[must_use]
    pub const fn is_restartable_at(&self, byte_offset: u32) -> bool {
        self.horizon == byte_offset
    }
}

#[derive(Clone, Debug)]
pub struct LexDocument {
    pub lexed: LexedSource,
    /// Checkpoints at token boundaries: checkpoint `i` is the state before
    /// token `i`; the final checkpoint is the EOF boundary.
    pub checkpoints: Vec<LexCheckpoint>,
    /// Concatenated normalized lexical states (compact arena, no per-token
    /// allocation).
    pub states: Vec<u8>,
}

impl LexDocument {
    #[must_use]
    pub fn without_checkpoints(lexed: LexedSource) -> Self {
        Self {
            lexed,
            checkpoints: Vec::new(),
            states: Vec::new(),
        }
    }

    /// Derive a checkpoint boundary from the lossless token stream rather
    /// than storing the same byte offset in every checkpoint record.
    #[must_use]
    pub fn checkpoint_byte_offset(&self, checkpoint_index: usize) -> Option<u32> {
        if self.checkpoints.len() != self.lexed.tokens.len().checked_add(1)?
            || checkpoint_index >= self.checkpoints.len()
        {
            return None;
        }
        if let Some(token) = self.lexed.tokens.get(checkpoint_index) {
            Some(token.span.start)
        } else {
            Some(self.lexed.tokens.last().map_or(0, |token| token.span.end))
        }
    }

    #[must_use]
    pub fn checkpoint_is_restartable(&self, checkpoint_index: usize) -> Option<bool> {
        let checkpoint = self.checkpoints.get(checkpoint_index)?;
        let byte_offset = self.checkpoint_byte_offset(checkpoint_index)?;
        Some(checkpoint.is_restartable_at(byte_offset))
    }

    #[must_use]
    pub fn state_bytes(&self, checkpoint_index: usize) -> Option<&[u8]> {
        let checkpoint = self.checkpoints.get(checkpoint_index)?;
        let start = checkpoint.state_start as usize;
        let end = start.checked_add(checkpoint.state_len as usize)?;
        self.states.get(start..end)
    }

    #[must_use]
    pub fn has_checkpoints(&self) -> bool {
        !self.checkpoints.is_empty()
    }

    #[must_use]
    pub fn checkpoint_storage_bytes(&self) -> usize {
        self.checkpoints.len() * std::mem::size_of::<LexCheckpoint>() + self.states.len()
    }
}
