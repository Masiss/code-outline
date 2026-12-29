use super::{ApplicationRuntime, Backend};
use crate::application::types::RuntimeStats;

impl ApplicationRuntime {
    #[must_use]
    pub fn stats(&self) -> RuntimeStats {
        let mut estimated_tree_bytes = 0usize;
        let mut estimated_lex_bytes = 0usize;
        let mut estimated_facts_bytes = 0usize;
        for entry in self.documents.values() {
            match &entry.backend {
                Backend::Core(session) => {
                    let stats = session.memory_stats();
                    estimated_tree_bytes =
                        estimated_tree_bytes.saturating_add(stats.tree_retained_bytes);
                    estimated_lex_bytes = estimated_lex_bytes
                        .saturating_add(stats.lex_token_capacity_bytes)
                        .saturating_add(stats.lex_checkpoint_bytes)
                        .saturating_add(stats.lex_state_bytes);
                }
                Backend::CoreDiagnostics(session) => {
                    let stats = session.memory_stats();
                    estimated_tree_bytes =
                        estimated_tree_bytes.saturating_add(stats.tree_retained_bytes);
                    estimated_lex_bytes = estimated_lex_bytes
                        .saturating_add(stats.lex_token_capacity_bytes)
                        .saturating_add(stats.lex_checkpoint_bytes)
                        .saturating_add(stats.lex_state_bytes);
                    estimated_facts_bytes =
                        estimated_facts_bytes.saturating_add(stats.declaration_fact_bytes);
                }
                Backend::Outline { .. } => {}
            }
        }
        RuntimeStats {
            open_documents: self.documents.len(),
            live_source_bytes: self.live_source_bytes,
            estimated_tree_bytes,
            estimated_lex_bytes,
            estimated_facts_bytes,
            estimated_retained_bytes: self
                .live_source_bytes
                .saturating_add(estimated_tree_bytes)
                .saturating_add(estimated_lex_bytes)
                .saturating_add(estimated_facts_bytes),
        }
    }
}
