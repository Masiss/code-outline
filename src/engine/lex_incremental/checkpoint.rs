//! Sparse compact lexical checkpoint records and documents. Byte boundaries
//! are derived from lossless token starts rather than duplicated here;
//! normalized states are interned in a refcounted table and referenced by id.

use std::mem::size_of;

use crate::engine::lex::LexedSource;

use super::state_store::StateStore;

/// Token-boundary stride between persisted lexical checkpoints. Incremental
/// relexing deliberately trades at most `CHECKPOINT_STRIDE` tokens of relex
/// work for an order-of-magnitude smaller checkpoint table.
pub const CHECKPOINT_STRIDE: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LexCheckpoint {
    /// Maximum source byte offset examined to compute this state. A restart is
    /// safe only when `horizon <= edit.start`.
    pub horizon: u32,
    /// Id of the interned normalized lexical state in the owning document.
    pub state_id: u16,
    /// Number of diagnostics emitted strictly before this token boundary.
    pub diagnostic_marker: u16,
}

impl LexCheckpoint {
    #[must_use]
    pub const fn is_restartable_at(&self, byte_offset: u32) -> bool {
        self.horizon == byte_offset
    }
}

/// One sparse checkpoint: `checkpoint` is the lexical state before token
/// `token_index` (or the EOF boundary when `token_index == token_count`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CheckpointEntry {
    pub token_index: u32,
    pub checkpoint: LexCheckpoint,
}

#[derive(Clone, Debug)]
pub struct LexDocument {
    pub lexed: LexedSource,
    /// Sparse checkpoints in ascending token-boundary order. Token 0, every
    /// persisted stride boundary, convergence boundaries introduced by edits
    /// and the EOF token boundary are present.
    pub checkpoints: Vec<CheckpointEntry>,
    pub(super) states: StateStore,
}

impl LexDocument {
    #[must_use]
    pub fn without_checkpoints(lexed: LexedSource) -> Self {
        Self {
            lexed,
            checkpoints: Vec::new(),
            states: StateStore::default(),
        }
    }

    /// Derive a byte offset from the lossless token stream for any token
    /// boundary (`token_count` is the EOF boundary).
    #[must_use]
    pub fn checkpoint_byte_offset(&self, token_index: usize) -> Option<u32> {
        if token_index > self.lexed.tokens.len() {
            return None;
        }
        if let Some(token) = self.lexed.tokens.get(token_index) {
            Some(token.span.start)
        } else {
            Some(self.lexed.tokens.last().map_or(0, |token| token.span.end))
        }
    }

    /// Find the checkpoint entry at an exact token boundary.
    #[must_use]
    pub fn checkpoint_at_token(&self, token_index: usize) -> Option<(usize, LexCheckpoint)> {
        let target = u32::try_from(token_index).ok()?;
        let index = self
            .checkpoints
            .binary_search_by_key(&target, |entry| entry.token_index)
            .ok()?;
        Some((index, self.checkpoints[index].checkpoint))
    }

    /// Find the nearest persisted checkpoint at or before a token boundary.
    #[must_use]
    pub fn checkpoint_at_or_before_token(
        &self,
        token_index: usize,
    ) -> Option<(usize, CheckpointEntry)> {
        let target = u32::try_from(token_index).ok()?;
        let end = self
            .checkpoints
            .partition_point(|entry| entry.token_index <= target);
        end.checked_sub(1)
            .map(|index| (index, self.checkpoints[index]))
    }

    /// Restartability of one stored checkpoint entry relative to its token
    /// boundary.
    #[must_use]
    pub fn checkpoint_is_restartable(&self, entry_index: usize) -> Option<bool> {
        let entry = self.checkpoints.get(entry_index)?;
        let byte_offset = self.checkpoint_byte_offset(entry.token_index as usize)?;
        Some(entry.checkpoint.is_restartable_at(byte_offset))
    }

    /// Resolve normalized state bytes for one stored checkpoint entry.
    #[must_use]
    pub fn state_bytes(&self, entry_index: usize) -> Option<&[u8]> {
        let entry = self.checkpoints.get(entry_index)?;
        self.states
            .state_bytes(u32::from(entry.checkpoint.state_id))
    }

    /// Resolve normalized state bytes at an exact token boundary, if present.
    #[must_use]
    pub fn state_at_token(&self, token_index: usize) -> Option<&[u8]> {
        let (entry_index, _) = self.checkpoint_at_token(token_index)?;
        self.state_bytes(entry_index)
    }

    #[must_use]
    pub fn has_checkpoints(&self) -> bool {
        !self.checkpoints.is_empty()
    }

    #[must_use]
    pub fn state_table_bytes(&self) -> usize {
        self.states.retained_bytes()
    }

    #[must_use]
    pub fn checkpoint_storage_bytes(&self) -> usize {
        self.checkpoints
            .capacity()
            .saturating_mul(size_of::<CheckpointEntry>())
            .saturating_add(self.states.retained_bytes())
    }
}
