//! Parse-scoped structural interning for single-token green leaf nodes.
//!
//! Green nodes do not store source text or spans; width/kind/flags/token data
//! fully identify a leaf's structure. Reusing identical leaf Arcs within one
//! parse therefore preserves lossless trees and red-tree semantics while
//! avoiding duplicate allocations for repeated identifier/literal shapes.

use std::collections::HashMap;
use std::sync::Arc;

use super::{GreenNode, GreenToken};
use crate::engine::schema::{NodeFlags, NodeKindId, TokenKindId};

const MAX_CACHED_LEAVES: usize = 8192;

pub(crate) type LeafKey = (NodeKindId, u16, TokenKindId, u32, u16);

#[derive(Clone, Debug, Default)]
pub struct LeafCache {
    entries: HashMap<LeafKey, Arc<GreenNode>>,
}

impl LeafCache {
    pub(crate) fn key(kind: NodeKindId, flags: NodeFlags, token: GreenToken) -> LeafKey {
        (kind, flags.0, token.kind, token.width, token.flags.0)
    }

    pub(crate) fn get(&self, key: LeafKey) -> Option<Arc<GreenNode>> {
        self.entries.get(&key).cloned()
    }

    pub(crate) fn insert(&mut self, key: LeafKey, node: Arc<GreenNode>) {
        if self.entries.len() < MAX_CACHED_LEAVES {
            self.entries.insert(key, node);
        }
    }
}
