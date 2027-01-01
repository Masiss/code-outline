//! Retained-memory accounting for diagnostic summary/full sessions.

use super::*;

impl DiagnosticSession<'_> {
    #[must_use]
    pub fn memory_stats(&self) -> DiagnosticMemoryStats {
        match &self.state {
            State::Summary(summary) => {
                let tokens = &summary.lex.lexed.tokens;
                let lex_tokens = tokens.len();
                let lex_token_capacity_bytes = tokens
                    .capacity()
                    .saturating_mul(size_of::<crate::engine::lex::LosslessToken>());
                let lex_checkpoint_bytes = summary
                    .lex
                    .checkpoints
                    .capacity()
                    .saturating_mul(size_of::<CheckpointEntry>());
                let lex_state_bytes = summary.lex.state_table_bytes();
                let item_range_capacity_bytes = summary
                    .items
                    .capacity()
                    .saturating_mul(size_of::<ItemRange>());
                let source_bytes = summary.source.len();
                let declaration_facts = summary.declaration_facts.as_ref().map_or(0, Vec::len);
                let declaration_fact_bytes = summary
                    .declaration_facts
                    .as_ref()
                    .map_or(0, |facts| {
                        facts.capacity().saturating_mul(core::mem::size_of::<
                            crate::engine::facts::DeclarationFact,
                        >())
                    })
                    .saturating_add(summary.item_fact_counts.as_ref().map_or(0, |counts| {
                        counts
                            .capacity()
                            .saturating_mul(core::mem::size_of::<u32>())
                    }));
                let estimated_retained_bytes = source_bytes
                    .saturating_add(lex_token_capacity_bytes)
                    .saturating_add(lex_checkpoint_bytes)
                    .saturating_add(lex_state_bytes)
                    .saturating_add(item_range_capacity_bytes)
                    .saturating_add(declaration_fact_bytes);
                DiagnosticMemoryStats {
                    source_bytes,
                    tree_nodes: 0,
                    tree_tokens: 0,
                    tree_retained_bytes: 0,
                    lex_tokens,
                    lex_token_capacity_bytes,
                    lex_checkpoint_bytes,
                    lex_state_bytes,
                    item_ranges: summary.items.len(),
                    item_range_capacity_bytes,
                    declaration_facts,
                    declaration_fact_bytes,
                    estimated_retained_bytes,
                }
            }
            State::Full(session) => {
                let stats = session.memory_stats();
                let tree = session.tree_stats();
                DiagnosticMemoryStats {
                    source_bytes: stats.source_bytes,
                    tree_nodes: tree.nodes,
                    tree_tokens: tree.tokens,
                    tree_retained_bytes: stats.tree_retained_bytes,
                    lex_tokens: stats.lex_tokens,
                    lex_token_capacity_bytes: stats.lex_token_capacity_bytes,
                    lex_checkpoint_bytes: stats.lex_checkpoint_bytes,
                    lex_state_bytes: stats.lex_state_bytes,
                    item_ranges: 0,
                    item_range_capacity_bytes: 0,
                    declaration_facts: 0,
                    declaration_fact_bytes: 0,
                    estimated_retained_bytes: stats.estimated_retained_bytes,
                }
            }
        }
    }
}
