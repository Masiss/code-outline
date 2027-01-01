//! Explicit retained-memory estimates for incremental sessions.
//!
//! These are deterministic logical structure sizes (source, tree node/child
//! storage, token vector capacity, checkpoint records and state arena), not
//! allocator/RSS measurements. They are intended for transparency, bounded
//! comparisons and diagnostics.

use super::IncrementalSession;
use crate::engine::lex::LosslessToken;
use crate::engine::tree::TreeStats;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct SessionMemoryStats {
    pub source_bytes: usize,
    pub tree_nodes: usize,
    pub tree_tokens: usize,
    pub tree_retained_bytes: usize,
    pub lex_tokens: usize,
    pub lex_token_capacity_bytes: usize,
    pub lex_checkpoint_bytes: usize,
    pub lex_state_bytes: usize,
    pub estimated_retained_bytes: usize,
}

impl IncrementalSession<'_> {
    #[must_use]
    pub fn tree_stats(&self) -> TreeStats {
        self.tree.stats()
    }

    #[must_use]
    pub fn lex_checkpoint_storage_bytes(&self) -> usize {
        self.lex_document.checkpoint_storage_bytes()
    }

    #[must_use]
    pub fn memory_stats(&self) -> SessionMemoryStats {
        let tree = self.tree.stats();
        let lex_tokens = self.lex_document.lexed.tokens.len();
        let lex_token_capacity_bytes = self
            .lex_document
            .lexed
            .tokens
            .capacity()
            .saturating_mul(std::mem::size_of::<LosslessToken>());
        let lex_checkpoint_bytes =
            self.lex_document
                .checkpoints
                .capacity()
                .saturating_mul(std::mem::size_of::<
                    crate::engine::lex_incremental::CheckpointEntry,
                >());
        let lex_state_bytes = self.lex_document.state_table_bytes();
        let source_bytes = self.source.len();
        let estimated_retained_bytes = source_bytes
            .saturating_add(tree.retained_bytes)
            .saturating_add(lex_token_capacity_bytes)
            .saturating_add(lex_checkpoint_bytes)
            .saturating_add(lex_state_bytes);
        SessionMemoryStats {
            source_bytes,
            tree_nodes: tree.nodes,
            tree_tokens: tree.tokens,
            tree_retained_bytes: tree.retained_bytes,
            lex_tokens,
            lex_token_capacity_bytes,
            lex_checkpoint_bytes,
            lex_state_bytes,
            estimated_retained_bytes,
        }
    }
}
