//! Interned name arena and compact inverted membership tables.
//! Unique names occupy one 16-byte record plus one 8-byte hash-table slot;
//! multi-file membership and hash collisions allocate nodes only when needed.

use std::collections::BTreeMap;

use super::names_hash::{NameRecord, hash_bytes, home, name_hash};

const HASH_FLAG: u32 = 0x8000_0000;
const NONE: u32 = u32::MAX;
const FREE_LEN: u32 = u32::MAX;
const FILE_FLAG: u32 = 0x8000_0000;

#[derive(Clone, Copy)]
struct HashNode {
    id: u32,
    next: u32,
}

#[derive(Clone, Copy)]
struct FileNode {
    file_id: u32,
    next: u32,
}

pub(crate) struct NameTable {
    records: Vec<NameRecord>,
    free_ids: Vec<u32>,
    arena: Vec<u8>,
    free_ranges: BTreeMap<u32, Vec<(u32, u32)>>,
    free_bytes: usize,
    free_count: usize,
    hash_keys: Vec<u32>,
    hash_values: Vec<u32>,
    occupied_hashes: usize,
    hash_nodes: Vec<HashNode>,
    free_hash_nodes: Vec<u32>,
    file_nodes: Vec<FileNode>,
    free_file_nodes: Vec<u32>,
    live: usize,
}

impl NameTable {
    pub(super) fn new() -> Self {
        Self {
            records: Vec::new(),
            free_ids: Vec::new(),
            arena: Vec::new(),
            free_ranges: BTreeMap::new(),
            free_bytes: 0,
            free_count: 0,
            hash_keys: Vec::new(),
            hash_values: Vec::new(),
            occupied_hashes: 0,
            hash_nodes: Vec::new(),
            free_hash_nodes: Vec::new(),
            file_nodes: Vec::new(),
            free_file_nodes: Vec::new(),
            live: 0,
        }
    }

    pub(super) fn clear(&mut self) {
        self.records.clear();
        self.free_ids.clear();
        self.arena.clear();
        self.free_ranges.clear();
        self.free_bytes = 0;
        self.free_count = 0;
        self.hash_keys.clear();
        self.hash_values.clear();
        self.occupied_hashes = 0;
        self.hash_nodes.clear();
        self.free_hash_nodes.clear();
        self.file_nodes.clear();
        self.free_file_nodes.clear();
        self.live = 0;
    }

    pub(super) fn len(&self) -> usize {
        self.live
    }

    fn record_str(&self, record: &NameRecord) -> &str {
        let start = record.offset as usize;
        let end = start.saturating_add(record.len as usize);
        self.arena
            .get(start..end)
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .unwrap_or("")
    }

    pub(super) fn name(&self, id: u32) -> &str {
        self.records
            .get(id as usize)
            .filter(|record| record.len != FREE_LEN)
            .map(|record| self.record_str(record))
            .unwrap_or("")
    }

    pub(super) fn name_len(&self, id: u32) -> usize {
        self.records
            .get(id as usize)
            .filter(|record| record.len != FREE_LEN)
            .map_or(0, |record| record.len as usize)
    }

    fn find_slot(&self, hash: u32) -> (usize, bool) {
        if self.hash_values.is_empty() {
            return (0, false);
        }
        let capacity = self.hash_values.len();
        let mut index = home(hash, capacity);
        loop {
            if self.hash_values[index] == 0 {
                return (index, false);
            }
            if self.hash_keys[index] == hash {
                return (index, true);
            }
            index += 1;
            if index == capacity {
                index = 0;
            }
        }
    }

    fn ensure_capacity(&mut self) {
        if self.hash_values.is_empty() {
            self.hash_keys = vec![0; 16];
            self.hash_values = vec![0; 16];
            return;
        }
        let next = self.occupied_hashes.saturating_add(1);
        if next.saturating_mul(100) <= self.hash_values.len().saturating_mul(85) {
            return;
        }
        let new_capacity = (self.hash_values.len().saturating_mul(3) / 2)
            .max(next.saturating_add(1))
            .max(16);
        let old_keys = std::mem::replace(&mut self.hash_keys, vec![0; new_capacity]);
        let old_values = std::mem::replace(&mut self.hash_values, vec![0; new_capacity]);
        for (key, value) in old_keys.into_iter().zip(old_values) {
            if value == 0 {
                continue;
            }
            let mut index = home(key, new_capacity);
            loop {
                if self.hash_values[index] == 0 {
                    self.hash_keys[index] = key;
                    self.hash_values[index] = value;
                    break;
                }
                index += 1;
                if index == new_capacity {
                    index = 0;
                }
            }
        }
    }

    fn remove_slot(&mut self, index: usize) {
        let capacity = self.hash_values.len();
        self.occupied_hashes = self.occupied_hashes.saturating_sub(1);
        let mut hole = index;
        let mut next = (hole + 1) % capacity;
        while self.hash_values[next] != 0 {
            let home_index = home(self.hash_keys[next], capacity);
            let probe_next = (next + capacity - home_index) % capacity;
            let probe_hole = (hole + capacity - home_index) % capacity;
            if probe_hole < probe_next {
                self.hash_keys[hole] = self.hash_keys[next];
                self.hash_values[hole] = self.hash_values[next];
                hole = next;
            }
            next += 1;
            if next == capacity {
                next = 0;
            }
        }
        self.hash_keys[hole] = 0;
        self.hash_values[hole] = 0;
    }

    fn allocate_hash_node(&mut self, id: u32, next: u32) -> u32 {
        let node = HashNode { id, next };
        if let Some(index) = self.free_hash_nodes.pop() {
            self.hash_nodes[index as usize] = node;
            index
        } else {
            let index = self.hash_nodes.len() as u32;
            self.hash_nodes.push(node);
            index
        }
    }

    fn free_hash_node(&mut self, index: u32) {
        if let Some(node) = self.hash_nodes.get_mut(index as usize) {
            node.next = NONE;
            self.free_hash_nodes.push(index);
        }
    }

    fn remove_hash_value(&mut self, hash: u32, id: u32) {
        let (slot, found) = self.find_slot(hash);
        if !found {
            return;
        }
        let value = self.hash_values[slot];
        if value & HASH_FLAG == 0 {
            if value == id.saturating_add(1) {
                self.remove_slot(slot);
            }
            return;
        }
        let mut remaining = Vec::new();
        let mut next = value & !HASH_FLAG;
        while next != NONE {
            let Some(node) = self.hash_nodes.get(next as usize).copied() else {
                break;
            };
            if node.id != id {
                remaining.push(node.id);
            }
            next = node.next;
        }
        let mut cursor = value & !HASH_FLAG;
        while cursor != NONE {
            let Some(node) = self.hash_nodes.get(cursor as usize).copied() else {
                break;
            };
            self.free_hash_node(cursor);
            cursor = node.next;
        }
        if remaining.is_empty() {
            self.remove_slot(slot);
        } else if remaining.len() == 1 && remaining[0].saturating_add(1) < HASH_FLAG {
            self.hash_values[slot] = remaining[0] + 1;
        } else {
            let mut head = NONE;
            for value in remaining {
                head = self.allocate_hash_node(value, head);
            }
            self.hash_values[slot] = HASH_FLAG | head;
        }
    }

    fn insert_hash(&mut self, hash: u32, id: u32) {
        let (slot, found) = self.find_slot(hash);
        if !found {
            self.ensure_capacity();
            let (slot, _) = self.find_slot(hash);
            if id.saturating_add(1) < HASH_FLAG {
                self.hash_keys[slot] = hash;
                self.hash_values[slot] = id + 1;
                self.occupied_hashes += 1;
            } else {
                let head = self.allocate_hash_node(id, NONE);
                self.hash_keys[slot] = hash;
                self.hash_values[slot] = HASH_FLAG | head;
                self.occupied_hashes += 1;
            }
            return;
        }
        let value = self.hash_values[slot];
        let head = if value & HASH_FLAG != 0 {
            value & !HASH_FLAG
        } else {
            self.allocate_hash_node(value.saturating_sub(1), NONE)
        };
        let new_head = self.allocate_hash_node(id, head);
        self.hash_values[slot] = HASH_FLAG | new_head;
    }

    fn allocate_arena(&mut self, bytes: &[u8]) -> u32 {
        let len = u32::try_from(bytes.len()).unwrap_or(u32::MAX);
        let mut block = None;
        if let Some(blocks) = self.free_ranges.get_mut(&len) {
            block = blocks.pop();
            if blocks.is_empty() {
                self.free_ranges.remove(&len);
            }
        }
        if block.is_none() {
            let larger = self
                .free_ranges
                .range(len.saturating_add(1)..)
                .next()
                .map(|(&key, _)| key);
            if let Some(key) = larger {
                let chosen = self.free_ranges.get_mut(&key).and_then(Vec::pop);
                if self.free_ranges.get(&key).is_some_and(Vec::is_empty) {
                    self.free_ranges.remove(&key);
                }
                if let Some((start, available)) = chosen {
                    self.free_bytes = self.free_bytes.saturating_sub(available as usize);
                    if available > len {
                        let remainder = available - len;
                        self.free_ranges
                            .entry(remainder)
                            .or_default()
                            .push((start.saturating_add(len), remainder));
                        self.free_bytes = self.free_bytes.saturating_add(remainder as usize);
                    } else {
                        self.free_count = self.free_count.saturating_sub(1);
                    }
                    block = Some((start, available));
                }
            }
        } else {
            self.free_bytes = self.free_bytes.saturating_sub(len as usize);
            self.free_count = self.free_count.saturating_sub(1);
        }
        if let Some((start, _)) = block {
            let begin = start as usize;
            self.arena[begin..begin + bytes.len()].copy_from_slice(bytes);
            return start;
        }
        let start = u32::try_from(self.arena.len()).unwrap_or(u32::MAX);
        self.arena.extend_from_slice(bytes);
        start
    }

    pub(super) fn find(&self, name: &str) -> Option<u32> {
        let hash = name_hash(name);
        let (slot, found) = self.find_slot(hash);
        if !found {
            return None;
        }
        let value = self.hash_values[slot];
        if value & HASH_FLAG == 0 {
            let id = value.checked_sub(1)?;
            return (self.name(id) == name).then_some(id);
        }
        let mut next = value & !HASH_FLAG;
        while next != NONE {
            let node = self.hash_nodes.get(next as usize)?;
            if self.name(node.id) == name {
                return Some(node.id);
            }
            next = node.next;
        }
        None
    }

    pub(super) fn intern(&mut self, name: &str) -> u32 {
        if let Some(id) = self.find(name) {
            return id;
        }
        let len = u32::try_from(name.len()).unwrap_or(u32::MAX);
        let offset = self.allocate_arena(name.as_bytes());
        let id = if let Some(id) = self.free_ids.pop() {
            self.records[id as usize] = NameRecord {
                offset,
                len,
                refs: 0,
                by_file: 0,
            };
            id
        } else {
            let id = self.records.len() as u32;
            self.records.push(NameRecord {
                offset,
                len,
                refs: 0,
                by_file: 0,
            });
            id
        };
        self.insert_hash(name_hash(name), id);
        self.live += 1;
        id
    }

    pub(super) fn refs(&self, id: u32) -> u32 {
        self.records
            .get(id as usize)
            .filter(|record| record.len != FREE_LEN)
            .map_or(0, |record| record.refs)
    }

    pub(super) fn inc_ref(&mut self, id: u32) {
        if let Some(record) = self.records.get_mut(id as usize)
            && record.len != FREE_LEN
        {
            record.refs = record.refs.saturating_add(1);
        }
    }

    pub(super) fn dec_ref(&mut self, id: u32) -> u32 {
        let Some(record) = self.records.get_mut(id as usize) else {
            return 0;
        };
        if record.len == FREE_LEN {
            return 0;
        }
        record.refs = record.refs.saturating_sub(1);
        record.refs
    }

    fn maybe_compact(&mut self) {
        if self.arena.is_empty() {
            return;
        }
        if self.free_bytes >= self.arena.len() {
            self.arena.clear();
            self.free_ranges.clear();
            self.free_bytes = 0;
            self.free_count = 0;
            return;
        }
        if self.free_count <= 256 || self.free_bytes.saturating_mul(2) < self.arena.len() {
            return;
        }
        let old = std::mem::take(&mut self.arena);
        let mut compacted = Vec::with_capacity(old.len().saturating_sub(self.free_bytes));
        for record in &mut self.records {
            if record.len == FREE_LEN {
                continue;
            }
            let start = record.offset as usize;
            let end = start.saturating_add(record.len as usize);
            let bytes = old.get(start..end).unwrap_or(&[]);
            record.offset = compacted.len() as u32;
            compacted.extend_from_slice(bytes);
        }
        self.arena = compacted;
        self.free_ranges.clear();
        self.free_bytes = 0;
        self.free_count = 0;
    }

    pub(super) fn take(&mut self, id: u32) -> Option<usize> {
        let hash = {
            let record = self.records.get(id as usize)?;
            if record.len == FREE_LEN {
                return None;
            }
            let start = record.offset as usize;
            let end = start.saturating_add(record.len as usize);
            hash_bytes(self.arena.get(start..end).unwrap_or(&[]))
        };
        let (start, len) = {
            let record = self.records.get(id as usize)?;
            (record.offset as usize, record.len as usize)
        };
        self.remove_hash_value(hash, id);
        if let Some(record) = self.records.get_mut(id as usize) {
            *record = NameRecord::free();
        }
        self.free_ranges
            .entry(len as u32)
            .or_default()
            .push((start as u32, len as u32));
        self.free_bytes = self.free_bytes.saturating_add(len);
        self.free_count = self.free_count.saturating_add(1);
        self.live = self.live.saturating_sub(1);
        self.free_ids.push(id);
        self.maybe_compact();
        Some(len)
    }

    fn allocate_file_node(&mut self, file_id: u32, next: u32) -> u32 {
        let node = FileNode { file_id, next };
        if let Some(index) = self.free_file_nodes.pop() {
            self.file_nodes[index as usize] = node;
            index
        } else {
            let index = self.file_nodes.len() as u32;
            self.file_nodes.push(node);
            index
        }
    }

    fn free_file_node(&mut self, index: u32) {
        if let Some(node) = self.file_nodes.get_mut(index as usize) {
            node.next = NONE;
            self.free_file_nodes.push(index);
        }
    }

    pub(super) fn add_file(&mut self, id: u32, file_id: u32) {
        let Some(record) = self.records.get_mut(id as usize) else {
            return;
        };
        if record.len == FREE_LEN {
            return;
        }
        let value = record.by_file;
        if value == 0 {
            if file_id < FILE_FLAG {
                record.by_file = file_id;
            } else {
                let head = self.allocate_file_node(file_id, NONE);
                if let Some(record) = self.records.get_mut(id as usize) {
                    record.by_file = FILE_FLAG | head;
                }
            }
            return;
        }
        let head = if value & FILE_FLAG != 0 {
            value & !FILE_FLAG
        } else {
            self.allocate_file_node(value, NONE)
        };
        let new_head = self.allocate_file_node(file_id, head);
        if let Some(record) = self.records.get_mut(id as usize) {
            record.by_file = FILE_FLAG | new_head;
        }
    }

    pub(super) fn remove_file(&mut self, id: u32, file_id: u32) {
        let Some(record) = self.records.get(id as usize) else {
            return;
        };
        if record.len == FREE_LEN {
            return;
        }
        let value = record.by_file;
        if value & FILE_FLAG == 0 {
            if value == file_id
                && let Some(record) = self.records.get_mut(id as usize)
            {
                record.by_file = 0;
            }
            return;
        }
        let mut remaining = Vec::new();
        let mut next = value & !FILE_FLAG;
        while next != NONE {
            let Some(node) = self.file_nodes.get(next as usize).copied() else {
                break;
            };
            if node.file_id != file_id {
                remaining.push(node.file_id);
            }
            next = node.next;
        }
        let mut cursor = value & !FILE_FLAG;
        while cursor != NONE {
            let Some(node) = self.file_nodes.get(cursor as usize).copied() else {
                break;
            };
            self.free_file_node(cursor);
            cursor = node.next;
        }
        let new_value = match remaining.len() {
            0 => 0,
            1 if remaining[0] < FILE_FLAG => remaining[0],
            _ => {
                let mut head = NONE;
                for value in remaining {
                    head = self.allocate_file_node(value, head);
                }
                FILE_FLAG | head
            }
        };
        if let Some(record) = self.records.get_mut(id as usize) {
            record.by_file = new_value;
        }
    }

    pub(super) fn copy_files(&self, id: u32, output: &mut Vec<u32>) {
        let Some(record) = self.records.get(id as usize) else {
            return;
        };
        if record.len == FREE_LEN {
            return;
        }
        let value = record.by_file;
        if value == 0 {
            return;
        }
        if value & FILE_FLAG == 0 {
            output.push(value);
            return;
        }
        let mut next = value & !FILE_FLAG;
        while next != NONE {
            let Some(node) = self.file_nodes.get(next as usize) else {
                break;
            };
            output.push(node.file_id);
            next = node.next;
        }
    }
}
