//! Compact open-addressed name index. Each occupied slot stores one 32-bit
//! name hash and its packed declaration reference; duplicate hashes allocate
//! 12-byte overflow nodes. Double hashing keeps probe counts bounded at high
//! load, a small Bloom filter makes absent-name accounting lookups O(1), and
//! tombstones preserve removal correctness without eager rehashing.

use super::storage::IndexRef;

const OVERFLOW_FLAG: u32 = 0x8000_0000;
const TOMBSTONE: u32 = u32::MAX;
const NONE: u32 = u32::MAX;
const BLOOM_BITS_PER_SLOT: usize = 4;

#[derive(Clone, Copy, Debug)]
struct OverflowNode {
    reference: IndexRef,
    next: u32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Bucket {
    head: u32,
    count: u32,
}

pub(super) struct NameIndex {
    keys: Vec<u32>,
    values: Vec<u32>,
    occupied: usize,
    tombstones: usize,
    bloom: Vec<u64>,
    bloom_bits: usize,
    overflow: Vec<OverflowNode>,
    free_overflow: Vec<u32>,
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
    (home, 1)
}

fn bloom_positions(hash: u32, bits: usize) -> (usize, usize) {
    let first = hash.wrapping_mul(0x9e37_79b9) as usize % bits;
    let second = hash.rotate_left(16).wrapping_mul(0x85eb_ca6b) as usize % bits;
    (first, second)
}

impl NameIndex {
    pub(super) fn new() -> Self {
        Self {
            keys: Vec::new(),
            values: Vec::new(),
            occupied: 0,
            tombstones: 0,
            bloom: Vec::new(),
            bloom_bits: 0,
            overflow: Vec::new(),
            free_overflow: Vec::new(),
            buckets: Vec::new(),
            free_buckets: Vec::new(),
        }
    }

    pub(super) fn clear(&mut self) {
        self.keys.clear();
        self.values.clear();
        self.occupied = 0;
        self.tombstones = 0;
        self.bloom.clear();
        self.bloom_bits = 0;
        self.overflow.clear();
        self.free_overflow.clear();
        self.buckets.clear();
        self.free_buckets.clear();
    }

    fn pack(reference: IndexRef) -> Option<u32> {
        if reference.file_id <= u32::from(u16::MAX) && reference.symbol_index < u32::from(u16::MAX)
        {
            Some((reference.file_id << 16) | reference.symbol_index)
        } else {
            None
        }
    }

    fn unpack(packed: u32) -> IndexRef {
        IndexRef {
            file_id: packed >> 16,
            symbol_index: packed & u32::from(u16::MAX),
        }
    }

    fn bloom_maybe(&self, hash: u32) -> bool {
        if self.bloom_bits == 0 {
            return false;
        }
        let (first, second) = bloom_positions(hash, self.bloom_bits);
        let first_set = self.bloom[first / 64] & (1u64 << (first % 64)) != 0;
        let second_set = self.bloom[second / 64] & (1u64 << (second % 64)) != 0;
        first_set && second_set
    }

    fn bloom_set(&mut self, hash: u32) {
        if self.bloom_bits == 0 {
            return;
        }
        let (first, second) = bloom_positions(hash, self.bloom_bits);
        self.bloom[first / 64] |= 1u64 << (first % 64);
        self.bloom[second / 64] |= 1u64 << (second % 64);
    }

    fn rebuild_bloom(&mut self) {
        let bits = self
            .values
            .len()
            .saturating_mul(BLOOM_BITS_PER_SLOT)
            .max(64);
        let words = bits.div_ceil(64);
        self.bloom = vec![0u64; words];
        self.bloom_bits = words * 64;
        let hashes: Vec<u32> = self
            .keys
            .iter()
            .zip(&self.values)
            .filter_map(|(hash, value)| (*value != 0 && *value != TOMBSTONE).then_some(*hash))
            .collect();
        for hash in hashes {
            self.bloom_set(hash);
        }
    }

    fn locate(&self, hash: u32) -> (usize, bool) {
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
            } else if self.keys[index] == hash {
                return (index, true);
            }
            index += step;
            if index >= capacity {
                index -= capacity;
            }
        }
    }

    fn rehash(&mut self, new_capacity: usize) {
        let old_keys = std::mem::replace(&mut self.keys, vec![0; new_capacity]);
        let old_values = std::mem::replace(&mut self.values, vec![0; new_capacity]);
        self.tombstones = 0;
        for (hash, value) in old_keys.into_iter().zip(old_values) {
            if value == 0 || value == TOMBSTONE {
                continue;
            }
            let (mut index, step) = probe_start(hash, new_capacity);
            loop {
                if self.values[index] == 0 {
                    self.keys[index] = hash;
                    self.values[index] = value;
                    break;
                }
                index += step;
                if index >= new_capacity {
                    index -= new_capacity;
                }
            }
        }
        self.rebuild_bloom();
    }

    fn ensure_capacity(&mut self) {
        if self.values.is_empty() {
            let capacity = next_prime(17);
            self.keys = vec![0; capacity];
            self.values = vec![0; capacity];
            self.rebuild_bloom();
            return;
        }
        let capacity = self.values.len();
        let total = self
            .occupied
            .saturating_add(self.tombstones)
            .saturating_add(1);
        if total.saturating_mul(100) <= capacity.saturating_mul(85) {
            return;
        }
        let grow =
            self.occupied.saturating_add(1).saturating_mul(100) > capacity.saturating_mul(70);
        let new_capacity = if grow {
            next_prime(capacity.saturating_mul(3) / 2)
        } else {
            capacity
        };
        self.rehash(new_capacity);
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
        let node = OverflowNode { reference, next };
        if let Some(index) = self.free_overflow.pop() {
            self.overflow[index as usize] = node;
            index
        } else {
            let index = self.overflow.len() as u32;
            self.overflow.push(node);
            index
        }
    }

    fn free_node(&mut self, index: u32) {
        if let Some(node) = self.overflow.get_mut(index as usize) {
            node.next = NONE;
            self.free_overflow.push(index);
        }
    }

    pub(super) fn push(&mut self, hash: u32, reference: IndexRef) {
        self.ensure_capacity();
        let (slot, found) = self.locate(hash);
        if !found {
            if self.values[slot] == TOMBSTONE {
                self.tombstones = self.tombstones.saturating_sub(1);
            }
            if let Some(packed) = Self::pack(reference) {
                self.keys[slot] = hash;
                self.values[slot] = packed;
            } else {
                let head = self.allocate_node(reference, NONE);
                let bucket = self.allocate_bucket(head, 1);
                self.keys[slot] = hash;
                self.values[slot] = OVERFLOW_FLAG | bucket;
            }
            self.occupied += 1;
            self.bloom_set(hash);
            return;
        }
        let value = self.values[slot];
        if value & OVERFLOW_FLAG != 0 {
            let bucket_index = value & !OVERFLOW_FLAG;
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
        let existing = Self::unpack(value);
        let old_head = self.allocate_node(existing, NONE);
        let new_head = self.allocate_node(reference, old_head);
        let bucket = self.allocate_bucket(new_head, 2);
        self.values[slot] = OVERFLOW_FLAG | bucket;
    }

    pub(super) fn len(&self, hash: u32) -> usize {
        if self.values.is_empty() || !self.bloom_maybe(hash) {
            return 0;
        }
        let (slot, found) = self.locate(hash);
        if !found {
            return 0;
        }
        let value = self.values[slot];
        if value & OVERFLOW_FLAG == 0 {
            return 1;
        }
        let bucket = value & !OVERFLOW_FLAG;
        self.buckets
            .get(bucket as usize)
            .map_or(0, |bucket| bucket.count as usize)
    }

    pub(super) fn remove_file(&mut self, hash: u32, file_id: u32) -> bool {
        let (slot, found) = self.locate(hash);
        if !found {
            return true;
        }
        let value = self.values[slot];
        if value & OVERFLOW_FLAG == 0 {
            let reference = Self::unpack(value);
            if reference.file_id == file_id {
                self.values[slot] = TOMBSTONE;
                self.occupied = self.occupied.saturating_sub(1);
                self.tombstones = self.tombstones.saturating_add(1);
                return true;
            }
            return false;
        }
        let bucket_index = value & !OVERFLOW_FLAG;
        let mut remaining: Vec<IndexRef> = Vec::new();
        let mut next = self
            .buckets
            .get(bucket_index as usize)
            .map_or(NONE, |bucket| bucket.head);
        while next != NONE {
            let Some(node) = self.overflow.get(next as usize).copied() else {
                break;
            };
            if node.reference.file_id != file_id {
                remaining.push(node.reference);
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
            self.occupied = self.occupied.saturating_sub(1);
            self.tombstones = self.tombstones.saturating_add(1);
            return true;
        }
        if remaining.len() == 1
            && let Some(packed) = Self::pack(remaining[0])
        {
            self.free_bucket(bucket_index);
            self.values[slot] = packed;
            return false;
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
        false
    }

    pub(super) fn copy_refs(&self, hash: u32, output: &mut Vec<IndexRef>) {
        if self.values.is_empty() || !self.bloom_maybe(hash) {
            return;
        }
        let (slot, found) = self.locate(hash);
        if !found {
            return;
        }
        let value = self.values[slot];
        if value & OVERFLOW_FLAG == 0 {
            output.push(Self::unpack(value));
            return;
        }
        let bucket = value & !OVERFLOW_FLAG;
        let mut next = self
            .buckets
            .get(bucket as usize)
            .map_or(NONE, |bucket| bucket.head);
        while next != NONE {
            let Some(node) = self.overflow.get(next as usize) else {
                break;
            };
            output.push(node.reference);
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
