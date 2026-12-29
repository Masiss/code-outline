#![cfg_attr(not(feature = "grammar-dev"), allow(dead_code))]

//! Bounded session-local cache of transformed structural blocks.

use super::ParseBudget;
use crate::engine::tree::GreenChild;
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

/// Content key for one raw block token sequence. Two independent mixing hashes
/// plus token count provide a fast non-cryptographic identity consistent with
/// the engine's existing content-identity usage; the cache lives only inside
/// one session/frontend so schema/language identity is implicit.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(crate) struct StructuralBlockKey {
    pub(crate) tokens: u32,
    pub(crate) first: u64,
    pub(crate) second: u64,
}

#[derive(Debug)]
struct CachedBlock {
    children: Arc<[GreenChild]>,
    width: u64,
}

#[derive(Debug, Default)]
pub(crate) struct StructuralBlockCache {
    entries: HashMap<StructuralBlockKey, CachedBlock>,
    order: VecDeque<StructuralBlockKey>,
    total_width: u64,
}

const MAX_CACHED_BLOCKS: usize = 512;
const MAX_CACHED_WIDTH: u64 = 512 * 1024;

fn children_width(children: &[GreenChild]) -> u64 {
    children
        .iter()
        .map(|child| match child {
            GreenChild::Token(token) => u64::from(token.width),
            GreenChild::Node { node, .. } => u64::from(node.width),
        })
        .sum()
}

impl StructuralBlockCache {
    pub(crate) fn get(&self, key: &StructuralBlockKey) -> Option<Vec<GreenChild>> {
        self.entries.get(key).map(|cached| cached.children.to_vec())
    }

    pub(crate) fn insert(&mut self, key: StructuralBlockKey, children: Vec<GreenChild>) {
        let width = children_width(&children);
        if width > MAX_CACHED_WIDTH {
            return;
        }
        if let Some(existing) = self.entries.get_mut(&key) {
            self.total_width = self
                .total_width
                .saturating_sub(existing.width)
                .saturating_add(width);
            existing.children = children.into();
            existing.width = width;
            return;
        }
        while self.entries.len() >= MAX_CACHED_BLOCKS
            || self.total_width.saturating_add(width) > MAX_CACHED_WIDTH
        {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(removed) = self.entries.remove(&oldest) {
                self.total_width = self.total_width.saturating_sub(removed.width);
            }
        }
        self.entries.insert(
            key,
            CachedBlock {
                children: children.into(),
                width,
            },
        );
        self.order.push_back(key);
        self.total_width = self.total_width.saturating_add(width);
    }
}

impl ParseBudget {
    pub(crate) fn set_structural_block_cache(&mut self, cache: Arc<Mutex<StructuralBlockCache>>) {
        self.structural_block_cache = Some(cache);
    }

    pub(crate) fn structural_block_cache_get(
        &self,
        key: &StructuralBlockKey,
    ) -> Option<Vec<GreenChild>> {
        let cache = self.structural_block_cache.as_ref()?;
        let guard = cache.lock().ok()?;
        guard.get(key)
    }

    pub(crate) fn structural_block_cache_insert(
        &self,
        key: StructuralBlockKey,
        children: Vec<GreenChild>,
    ) {
        let Some(cache) = self.structural_block_cache.as_ref() else {
            return;
        };
        if let Ok(mut guard) = cache.lock() {
            guard.insert(key, children);
        }
    }
}
