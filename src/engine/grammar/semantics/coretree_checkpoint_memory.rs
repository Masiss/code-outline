//! Session checkpoint reachable-node memory accounting helper.

use std::collections::HashSet;
use std::sync::Arc;

use crate::engine::tree::GreenNode;

pub(super) struct NodeMemoryScratch {
    pub(super) seen: HashSet<usize>,
    pub(super) stack: Vec<Arc<GreenNode>>,
    pub(super) evidence_seen: Vec<usize>,
}

impl NodeMemoryScratch {
    pub(super) fn new() -> Self {
        Self {
            seen: HashSet::new(),
            stack: Vec::new(),
            evidence_seen: Vec::new(),
        }
    }

    pub(super) fn reset(&mut self) {
        self.seen.clear();
        self.stack.clear();
        self.evidence_seen.clear();
    }
}
