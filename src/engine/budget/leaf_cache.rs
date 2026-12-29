use super::ParseBudget;
use crate::engine::tree::leaf_cache::LeafCache;

impl Clone for ParseBudget {
    fn clone(&self) -> Self {
        let counters = self.work_counters.clone();
        Self {
            limits: self.limits,
            work_counters: counters,
            depth: self.depth,
            halted: self.halted,
            halt_reason: self.halt_reason,
            status: self.status,
            cancel: self.cancel.clone(),
            // Speculative parse branches start with an empty cache; interned
            // green leaves are immutable, so dropped branches cannot leak
            // observable state into the committed tree.
            leaf_cache: LeafCache::default(),
            structural_block_cache: self.structural_block_cache.clone(),
        }
    }
}

impl ParseBudget {
    #[must_use]
    #[inline]
    pub(crate) fn leaf_cache_mut(&mut self) -> &mut LeafCache {
        &mut self.leaf_cache
    }

    pub(crate) fn record_reused_leaf(&mut self) {
        self.work_counters.reused_leaves = self.work_counters.reused_leaves.saturating_add(1);
    }
}
