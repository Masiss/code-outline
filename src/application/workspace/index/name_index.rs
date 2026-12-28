//! Compact open-addressed name index. Each occupied slot stores one packed
//! declaration reference or a duplicate bucket reference; the hash is
//! resolved from the owning file entry, eliminating a parallel 32-bit key
//! array. Duplicate names share a bucket backed by compact 8-byte overflow
//! nodes. Double hashing keeps probe counts bounded at high load, and
//! tombstones preserve removal correctness without eager rehashing.

use super::storage::IndexRef;

const TOMBSTONE: u32 = u32::MAX;
const NONE: u32 = u32::MAX;
const DIRECT_MIN: u32 = 1 << 16;

#[derive(Clone, Copy, Debug)]
struct OverflowNode {
    /// Packed `file_id << 16 | symbol_index`; zero means a wide reference is
    /// stored in `wide` keyed by node index.
    value: u32,
    next: u32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Bucket {
    head: u32,
    count: u32,
}

pub(super) struct NameIndex {
    values: Vec<u32>,
    overflow_bits: Vec<u64>,
    occupied: usize,
    tombstones: usize,
    overflow: Vec<OverflowNode>,
    free_overflow: Vec<u32>,
    wide: std::collections::HashMap<u32, IndexRef>,
    buckets: Vec<Bucket>,
    free_buckets: Vec<u32>,
}

impl Default for NameIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for NameIndex {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NameIndex")
            .field("occupied", &self.occupied)
            .field("overflow", &self.overflow.len())
            .finish()
    }
}

fn is_prime(candidate: usize) -> bool {
    if candidate < 2 {
        return false;
    }
    if candidate.is_multiple_of(2) {
        return candidate == 2;
    }
    let mut divisor = 3usize;
    while divisor.saturating_mul(divisor) <= candidate {
        if candidate.is_multiple_of(divisor) {
            return false;
        }
        divisor += 2;
    }
    true
}

fn next_prime(value: usize) -> usize {
    let mut candidate = value.max(17) | 1;
    while !is_prime(candidate) {
        candidate += 2;
    }
    candidate
}

fn probe_start(hash: u32, capacity: usize) -> (usize, usize) {
    let home = (hash.wrapping_mul(0x9e37_79b9) as usize) % capacity;
    let step = 1 + (hash.rotate_left(11) as usize % capacity.saturating_sub(1).max(1));
    (home, step)
}

impl NameIndex {
    pub(super) fn new() -> Self {
        Self {
            values: Vec::new(),
            overflow_bits: Vec::new(),
            occupied: 0,
            tombstones: 0,
            overflow: Vec::new(),
            free_overflow: Vec::new(),
            wide: std::collections::HashMap::new(),
            buckets: Vec::new(),
            free_buckets: Vec::new(),
        }
    }

    pub(super) fn clear(&mut self) {
        self.values.clear();
        self.overflow_bits.clear();
        self.occupied = 0;
        self.tombstones = 0;
        self.overflow.clear();
        self.free_overflow.clear();
        self.wide.clear();
        self.buckets.clear();
        self.free_buckets.clear();
    }

    fn pack(reference: IndexRef) -> Option<u32> {
        if reference.file_id == 0
            || reference.file_id > u32::from(u16::MAX)
            || reference.symbol_index >= u32::from(u16::MAX)
        {
            return None;
        }
        let packed = (reference.file_id << 16) | reference.symbol_index;
        (packed >= DIRECT_MIN && packed != TOMBSTONE).then_some(packed)
    }

    fn unpack(packed: u32) -> IndexRef {
        IndexRef {
            file_id: packed >> 16,
            symbol_index: packed & u32::from(u16::MAX),
        }
    }

    fn overflow_bit(&self, slot: usize) -> bool {
        self.overflow_bits
            .get(slot / 64)
            .is_some_and(|word| word & (1u64 << (slot % 64)) != 0)
    }

    fn set_overflow(&mut self, slot: usize) {
        if let Some(word) = self.overflow_bits.get_mut(slot / 64) {
            *word |= 1u64 << (slot % 64);
        }
    }

    fn clear_overflow(&mut self, slot: usize) {
        if let Some(word) = self.overflow_bits.get_mut(slot / 64) {
            *word &= !(1u64 << (slot % 64));
        }
    }

    fn node_reference(&self, node_index: u32, node: OverflowNode) -> Option<IndexRef> {
        if node.value == 0 {
            self.wide.get(&node_index).copied()
        } else {
            Some(Self::unpack(node.value))
        }
    }

    fn slot_hash(&self, slot: usize, hash_of: &dyn Fn(IndexRef) -> u32) -> Option<u32> {
        let value = self.values[slot];
        if value == 0 || value == TOMBSTONE {
            return None;
        }
        if self.overflow_bit(slot) {
            let bucket_index = value.checked_sub(1)? as usize;
            let head = self.buckets.get(bucket_index)?.head;
            if head == NONE {
                return None;
            }
            let node = *self.overflow.get(head as usize)?;
            self.node_reference(head, node).map(hash_of)
        } else if value >= DIRECT_MIN {
            Some(hash_of(Self::unpack(value)))
        } else {
            None
        }
    }

    fn locate(&self, hash: u32, hash_of: &dyn Fn(IndexRef) -> u32) -> (usize, bool) {
        if self.values.is_empty() {
            return (0, false);
        }
        let capacity = self.values.len();
        let (mut index, step) = probe_start(hash, capacity);
        let mut first_tombstone = None;
        loop {
            let value = self.values[index];
            if value == 0 {
                return (first_tombstone.unwrap_or(index), false);
            }
            if value == TOMBSTONE {
                if first_tombstone.is_none() {
                    first_tombstone = Some(index);
                }
            } else if self.slot_hash(index, hash_of) == Some(hash) {
                return (index, true);
            }
            index += step;
            if index >= capacity {
                index -= capacity;
            }
        }
    }

    fn rehash(&mut self, new_capacity: usize, hash_of: &dyn Fn(IndexRef) -> u32) {
        let old_values = std::mem::replace(&mut self.values, vec![0; new_capacity]);
        let old_bits = std::mem::replace(
            &mut self.overflow_bits,
            vec![0u64; new_capacity.div_ceil(64)],
        );
        self.tombstones = 0;
        for (old_slot, value) in old_values.into_iter().enumerate() {
            if value == 0 || value == TOMBSTONE {
                continue;
            }
            let is_overflow = old_bits
                .get(old_slot / 64)
                .is_some_and(|word| word & (1u64 << (old_slot % 64)) != 0);
            let reference = if is_overflow {
                let bucket_index = value.saturating_sub(1) as usize;
                let Some(bucket) = self.buckets.get(bucket_index) else {
                    continue;
                };
                if bucket.head == NONE {
                    continue;
                }
                let Some(node) = self.overflow.get(bucket.head as usize).copied() else {
                    continue;
                };
                self.node_reference(bucket.head, node)
            } else if value >= DIRECT_MIN {
                Some(Self::unpack(value))
            } else {
                None
            };
            let Some(reference) = reference else {
                continue;
            };
            let hash = hash_of(reference);
            let (mut index, step) = probe_start(hash, new_capacity);
            loop {
                if self.values[index] == 0 {
                    self.values[index] = value;
                    if is_overflow {
                        self.set_overflow(index);
                    }
                    break;
                }
                index += step;
                if index >= new_capacity {
                    index -= new_capacity;
                }
            }
        }
    }

    fn ensure_capacity(&mut self, hash_of: &dyn Fn(IndexRef) -> u32) {
        if self.values.is_empty() {
            let capacity = next_prime(17);
            self.values = vec![0; capacity];
            self.overflow_bits = vec![0u64; capacity.div_ceil(64)];
            return;
        }
        let capacity = self.values.len();
        let total = self
            .occupied
            .saturating_add(self.tombstones)
            .saturating_add(1);
        if total.saturating_mul(100) <= capacity.saturating_mul(86) {
            return;
        }
        let grow =
            self.occupied.saturating_add(1).saturating_mul(100) > capacity.saturating_mul(70);
        let new_capacity = if grow {
            next_prime(capacity.saturating_mul(3) / 2)
        } else {
            capacity
        };
        self.rehash(new_capacity, hash_of);
    }

    fn allocate_bucket(&mut self, head: u32, count: u32) -> u32 {
        let bucket = Bucket { head, count };
        if let Some(index) = self.free_buckets.pop() {
            self.buckets[index as usize] = bucket;
            index
        } else {
            let index = self.buckets.len() as u32;
            self.buckets.push(bucket);
            index
        }
    }

    fn free_bucket(&mut self, index: u32) {
        self.free_buckets.push(index);
    }

    fn allocate_node(&mut self, reference: IndexRef, next: u32) -> u32 {
        let (value, wide) = match Self::pack(reference) {
            Some(value) => (value, false),
            None => (0, true),
        };
        let node = OverflowNode { value, next };
        let index = if let Some(index) = self.free_overflow.pop() {
            self.overflow[index as usize] = node;
            index
        } else {
            let index = self.overflow.len() as u32;
            self.overflow.push(node);
            index
        };
        if wide {
            self.wide.insert(index, reference);
        } else {
            self.wide.remove(&index);
        }
        index
    }

    fn free_node(&mut self, index: u32) {
        if let Some(node) = self.overflow.get_mut(index as usize) {
            node.value = 0;
            node.next = NONE;
            self.wide.remove(&index);
            self.free_overflow.push(index);
        }
    }

    pub(super) fn push(
        &mut self,
        hash: u32,
        reference: IndexRef,
        hash_of: &dyn Fn(IndexRef) -> u32,
    ) {
        self.ensure_capacity(hash_of);
        let (slot, found) = self.locate(hash, hash_of);
        if !found {
            if self.values[slot] == TOMBSTONE {
                self.tombstones = self.tombstones.saturating_sub(1);
            }
            if let Some(packed) = Self::pack(reference) {
                self.values[slot] = packed;
                self.clear_overflow(slot);
            } else {
                let head = self.allocate_node(reference, NONE);
                let bucket = self.allocate_bucket(head, 1);
                self.values[slot] = bucket.saturating_add(1);
                self.set_overflow(slot);
            }
            self.occupied += 1;
            return;
        }
        if self.overflow_bit(slot) {
            let bucket_index = self.values[slot].saturating_sub(1);
            let head = self
                .buckets
                .get(bucket_index as usize)
                .map_or(NONE, |bucket| bucket.head);
            let new_head = self.allocate_node(reference, head);
            if let Some(bucket) = self.buckets.get_mut(bucket_index as usize) {
                bucket.head = new_head;
                bucket.count = bucket.count.saturating_add(1);
            }
            return;
        }
        let existing = Self::unpack(self.values[slot]);
        let old_head = self.allocate_node(existing, NONE);
        let new_head = self.allocate_node(reference, old_head);
        let bucket = self.allocate_bucket(new_head, 2);
        self.values[slot] = bucket.saturating_add(1);
        self.set_overflow(slot);
    }

    pub(super) fn len(&self, hash: u32, hash_of: &dyn Fn(IndexRef) -> u32) -> usize {
        if self.values.is_empty() {
            return 0;
        }
        let (slot, found) = self.locate(hash, hash_of);
        if !found {
            return 0;
        }
        if !self.overflow_bit(slot) {
            return 1;
        }
        let bucket_index = self.values[slot].saturating_sub(1);
        self.buckets
            .get(bucket_index as usize)
            .map_or(0, |bucket| bucket.count as usize)
    }

    pub(super) fn remove_file(
        &mut self,
        hash: u32,
        file_id: u32,
        hash_of: &dyn Fn(IndexRef) -> u32,
    ) -> bool {
        let (slot, found) = self.locate(hash, hash_of);
        if !found {
            return true;
        }
        if !self.overflow_bit(slot) {
            let reference = Self::unpack(self.values[slot]);
            if reference.file_id == file_id {
                self.values[slot] = TOMBSTONE;
                self.clear_overflow(slot);
                self.occupied = self.occupied.saturating_sub(1);
                self.tombstones = self.tombstones.saturating_add(1);
                return true;
            }
            return false;
        }
        let bucket_index = self.values[slot].saturating_sub(1);
        let mut remaining: Vec<IndexRef> = Vec::new();
        let mut next = self
            .buckets
            .get(bucket_index as usize)
            .map_or(NONE, |bucket| bucket.head);
        while next != NONE {
            let Some(node) = self.overflow.get(next as usize).copied() else {
                break;
            };
            if let Some(reference) = self.node_reference(next, node)
                && reference.file_id != file_id
            {
                remaining.push(reference);
            }
            next = node.next;
        }
        let mut cursor = self
            .buckets
            .get(bucket_index as usize)
            .map_or(NONE, |bucket| bucket.head);
        while cursor != NONE {
            let Some(node) = self.overflow.get(cursor as usize).copied() else {
                break;
            };
            self.free_node(cursor);
            cursor = node.next;
        }
        if remaining.is_empty() {
            self.free_bucket(bucket_index);
            self.values[slot] = TOMBSTONE;
            self.clear_overflow(slot);
            self.occupied = self.occupied.saturating_sub(1);
            self.tombstones = self.tombstones.saturating_add(1);
            return true;
        }
        if remaining.len() == 1
            && let Some(packed) = Self::pack(remaining[0])
        {
            self.free_bucket(bucket_index);
            self.values[slot] = packed;
            self.clear_overflow(slot);
            return true;
        }
        let total = remaining.len() as u32;
        let mut head = NONE;
        for reference in remaining {
            head = self.allocate_node(reference, head);
        }
        if let Some(bucket) = self.buckets.get_mut(bucket_index as usize) {
            bucket.head = head;
            bucket.count = total;
        }
        true
    }

    /// Shift symbol indices of one file without disturbing slot hashes, used
    /// by conservative line-insertion/deletion index updates.
    pub(super) fn shift_indices(&mut self, file_id: u32, at: u32, delta: i64) -> bool {
        let adjust = |mut reference: IndexRef| -> Option<(IndexRef, bool)> {
            if reference.file_id != file_id || reference.symbol_index < at {
                return Some((reference, false));
            }
            let mapped = i64::from(reference.symbol_index) + delta;
            if mapped < 0 || mapped > i64::from(u32::MAX) {
                return None;
            }
            let changed = mapped as u32 != reference.symbol_index;
            reference.symbol_index = mapped as u32;
            Some((reference, changed))
        };
        // Validate every affected reference before mutating so a failure leaves
        // the index byte-for-byte unchanged for caller fallback/retry.
        let can_adjust = |reference: IndexRef| {
            reference.file_id != file_id || reference.symbol_index < at || {
                let mapped = i64::from(reference.symbol_index) + delta;
                (0..=i64::from(u32::MAX)).contains(&mapped)
            }
        };
        for slot in 0..self.values.len() {
            let value = self.values[slot];
            if value == 0 || value == TOMBSTONE || self.overflow_bit(slot) || value < DIRECT_MIN {
                continue;
            }
            if !can_adjust(Self::unpack(value)) {
                return false;
            }
        }
        for index in 0..self.overflow.len() {
            let node = self.overflow[index];
            if node.value == 0 {
                if let Some(reference) = self.wide.get(&(index as u32))
                    && !can_adjust(*reference)
                {
                    return false;
                }
                continue;
            }
            let Some(reference) = self.node_reference(index as u32, node) else {
                continue;
            };
            if !can_adjust(reference) {
                return false;
            }
        }
        for slot in 0..self.values.len() {
            let value = self.values[slot];
            if value == 0 || value == TOMBSTONE || self.overflow_bit(slot) || value < DIRECT_MIN {
                continue;
            }
            let Some((reference, changed)) = adjust(Self::unpack(value)) else {
                return false;
            };
            if !changed {
                continue;
            }
            if let Some(packed) = Self::pack(reference) {
                self.values[slot] = packed;
            } else {
                let head = self.allocate_node(reference, NONE);
                let bucket = self.allocate_bucket(head, 1);
                self.values[slot] = bucket.saturating_add(1);
                self.set_overflow(slot);
            }
        }
        for index in 0..self.overflow.len() {
            let node = self.overflow[index];
            if node.value == 0 {
                if let Some(reference) = self.wide.get_mut(&(index as u32)) {
                    let Some((mapped, changed)) = adjust(*reference) else {
                        return false;
                    };
                    if changed {
                        *reference = mapped;
                    }
                }
                continue;
            }
            let Some((reference, changed)) = adjust(Self::unpack(node.value)) else {
                return false;
            };
            if !changed {
                continue;
            }
            if let Some(packed) = Self::pack(reference) {
                self.overflow[index].value = packed;
            } else {
                self.overflow[index].value = 0;
                self.wide.insert(index as u32, reference);
            }
        }
        true
    }

    pub(super) fn copy_refs(
        &self,
        hash: u32,
        output: &mut Vec<IndexRef>,
        hash_of: &dyn Fn(IndexRef) -> u32,
    ) {
        if self.values.is_empty() {
            return;
        }
        let (slot, found) = self.locate(hash, hash_of);
        if !found {
            return;
        }
        let value = self.values[slot];
        if !self.overflow_bit(slot) {
            if value >= DIRECT_MIN {
                output.push(Self::unpack(value));
            }
            return;
        }
        let bucket_index = value.saturating_sub(1);
        let mut next = self
            .buckets
            .get(bucket_index as usize)
            .map_or(NONE, |bucket| bucket.head);
        while next != NONE {
            let Some(node) = self.overflow.get(next as usize) else {
                break;
            };
            if let Some(reference) = self.node_reference(next, *node) {
                output.push(reference);
            }
            next = node.next;
        }
    }
}

pub(super) fn bucket_bytes(_hash: u32, count: usize, multi: bool, _index: &NameIndex) -> usize {
    if count == 0 {
        return 0;
    }
    if count == 1 && !multi {
        12
    } else {
        12usize.saturating_add(count.saturating_mul(12))
    }
}

pub(super) fn hash_name(name: &str) -> u32 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in name.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    ((hash ^ (hash >> 32)) & u64::from(u32::MAX)) as u32
}

#[cfg(test)]
mod tests;
