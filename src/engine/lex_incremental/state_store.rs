//! Interned normalized lexical-state storage.
//!
//! A dense per-token checkpoint stream mostly repeats a small set of normalized
//! lexer states. Storing one refcounted byte sequence per distinct state and a
//! compact state id in each checkpoint removes O(tokens) duplicate state bytes
//! while preserving the same token-boundary checkpoint contract.

const EMPTY: u32 = u32::MAX;
const TOMBSTONE: u32 = u32::MAX - 1;

#[derive(Clone, Debug, Default)]
struct StateSlot {
    bytes: Box<[u8]>,
    refs: u32,
}

const HOT_SLOTS: usize = 32;

#[derive(Clone, Debug)]
pub(super) struct StateStore {
    slots: Vec<StateSlot>,
    free: Vec<u32>,
    hashes: Vec<u64>,
    ids: Vec<u32>,
    hot: [u32; HOT_SLOTS],
    occupied: usize,
    tombstones: usize,
    live_bytes: usize,
}

impl Default for StateStore {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
            hashes: Vec::new(),
            ids: Vec::new(),
            hot: [EMPTY; HOT_SLOTS],
            occupied: 0,
            tombstones: 0,
            live_bytes: 0,
        }
    }
}

fn hot_slot(bytes: &[u8]) -> usize {
    let first = bytes.first().copied().unwrap_or(0) as usize;
    let last = bytes.last().copied().unwrap_or(0) as usize;
    (bytes.len().wrapping_mul(13) ^ first.wrapping_mul(7) ^ last) & (HOT_SLOTS - 1)
}

fn state_hash(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

impl StateStore {
    pub(super) fn state_bytes(&self, id: u32) -> Option<&[u8]> {
        let slot = self.slots.get(id as usize)?;
        (slot.refs > 0).then_some(slot.bytes.as_ref())
    }

    fn probe(&self, hash: u64, bytes: &[u8]) -> Option<u32> {
        if self.ids.is_empty() {
            return None;
        }
        let mask = self.ids.len() - 1;
        let mut index = (hash as usize) & mask;
        loop {
            let id = self.ids[index];
            if id == EMPTY {
                return None;
            }
            if id != TOMBSTONE
                && self.hashes[index] == hash
                && let Some(slot) = self.slots.get(id as usize)
                && slot.refs > 0
                && slot.bytes.as_ref() == bytes
            {
                return Some(id);
            }
            index = (index + 1) & mask;
        }
    }

    fn insertion_slot(&self, hash: u64) -> usize {
        let mask = self.ids.len() - 1;
        let mut index = (hash as usize) & mask;
        let mut first_tombstone = None;
        loop {
            let id = self.ids[index];
            if id == EMPTY {
                return first_tombstone.unwrap_or(index);
            }
            if id == TOMBSTONE && first_tombstone.is_none() {
                first_tombstone = Some(index);
            }
            index = (index + 1) & mask;
        }
    }

    fn rehash(&mut self, capacity: usize) {
        let capacity = capacity.max(16).next_power_of_two();
        self.hashes = vec![0; capacity];
        self.ids = vec![EMPTY; capacity];
        self.occupied = 0;
        self.tombstones = 0;
        for (slot_id, slot) in self.slots.iter().enumerate() {
            if slot.refs == 0 {
                continue;
            }
            let hash = state_hash(&slot.bytes);
            let index = self.insertion_slot(hash);
            self.hashes[index] = hash;
            self.ids[index] = slot_id as u32;
            self.occupied += 1;
        }
    }

    fn ensure_insert_capacity(&mut self) {
        if self.ids.is_empty() {
            self.rehash(16);
            return;
        }
        let next = self
            .occupied
            .saturating_add(self.tombstones)
            .saturating_add(1);
        if next.saturating_mul(10) > self.ids.len().saturating_mul(7) {
            let capacity = if self.occupied.saturating_add(1).saturating_mul(10)
                > self.ids.len().saturating_mul(5)
            {
                self.ids.len().saturating_mul(2)
            } else {
                self.ids.len()
            };
            self.rehash(capacity);
        }
    }

    fn remove_bucket(&mut self, hash: u64, id: u32) {
        if self.ids.is_empty() {
            return;
        }
        let mask = self.ids.len() - 1;
        let mut index = (hash as usize) & mask;
        loop {
            let current = self.ids[index];
            if current == EMPTY {
                return;
            }
            if current == id && self.hashes[index] == hash {
                self.ids[index] = TOMBSTONE;
                self.occupied = self.occupied.saturating_sub(1);
                self.tombstones = self.tombstones.saturating_add(1);
                if self.tombstones > 16 && self.tombstones.saturating_mul(4) > self.ids.len() {
                    self.rehash(self.ids.len());
                }
                return;
            }
            index = (index + 1) & mask;
        }
    }

    pub(super) fn intern_acquire(&mut self, bytes: &[u8]) -> Result<u32, &'static str> {
        let hot = hot_slot(bytes);
        let cached = self.hot[hot];
        if cached != EMPTY
            && let Some(slot) = self.slots.get(cached as usize)
            && slot.refs > 0
            && slot.bytes.as_ref() == bytes
        {
            let slot = &mut self.slots[cached as usize];
            slot.refs = slot.refs.checked_add(1).ok_or("state_ref_overflow")?;
            return Ok(cached);
        }
        let hash = state_hash(bytes);
        if let Some(id) = self.probe(hash, bytes) {
            let slot = &mut self.slots[id as usize];
            slot.refs = slot.refs.checked_add(1).ok_or("state_ref_overflow")?;
            self.hot[hot] = id;
            return Ok(id);
        }
        self.ensure_insert_capacity();
        let slot = StateSlot {
            bytes: bytes.to_vec().into_boxed_slice(),
            refs: 1,
        };
        let id = if let Some(id) = self.free.pop() {
            self.slots[id as usize] = slot;
            id
        } else {
            let id = u32::try_from(self.slots.len()).map_err(|_| "state_id_overflow")?;
            self.slots.push(slot);
            id
        };
        self.live_bytes = self.live_bytes.saturating_add(bytes.len());
        let index = self.insertion_slot(hash);
        if self.ids[index] == TOMBSTONE {
            self.tombstones = self.tombstones.saturating_sub(1);
        }
        self.hashes[index] = hash;
        self.ids[index] = id;
        self.occupied = self.occupied.saturating_add(1);
        self.hot[hot] = id;
        Ok(id)
    }

    pub(super) fn release(&mut self, id: u32) -> Result<(), &'static str> {
        let Some(slot) = self.slots.get_mut(id as usize) else {
            return Err("state_id_out_of_bounds");
        };
        if slot.refs == 0 {
            return Err("state_ref_underflow");
        }
        slot.refs -= 1;
        if slot.refs > 0 {
            return Ok(());
        }
        let len = slot.bytes.len();
        let hash = state_hash(&slot.bytes);
        slot.bytes = Box::new([]);
        self.live_bytes = self.live_bytes.saturating_sub(len);
        self.remove_bucket(hash, id);
        self.free.push(id);
        Ok(())
    }

    /// Deterministic logical bytes for the interned state table: unique state
    /// payload bytes, slot metadata, free-id capacity and open-addressed buckets.
    pub(super) fn retained_bytes(&self) -> usize {
        self.live_bytes
            .saturating_add(
                self.slots
                    .capacity()
                    .saturating_mul(std::mem::size_of::<StateSlot>()),
            )
            .saturating_add(
                self.free
                    .capacity()
                    .saturating_mul(std::mem::size_of::<u32>()),
            )
            .saturating_add(
                self.hashes
                    .capacity()
                    .saturating_mul(std::mem::size_of::<u64>()),
            )
            .saturating_add(
                self.ids
                    .capacity()
                    .saturating_mul(std::mem::size_of::<u32>()),
            )
            .saturating_add(HOT_SLOTS * std::mem::size_of::<u32>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intern_reuses_and_release_reclaims_state_payloads() {
        let mut store = StateStore::default();
        let first = store.intern_acquire(b"state-a").unwrap();
        let same = store.intern_acquire(b"state-a").unwrap();
        let second = store.intern_acquire(b"state-b").unwrap();
        assert_eq!(first, same);
        assert_ne!(first, second);
        assert_eq!(store.state_bytes(first), Some(b"state-a".as_slice()));
        store.release(first).unwrap();
        assert_eq!(store.state_bytes(first), Some(b"state-a".as_slice()));
        assert_eq!(store.live_bytes, b"state-a".len() + b"state-b".len());
        store.release(same).unwrap();
        assert_eq!(store.state_bytes(first), None);
        assert_eq!(store.live_bytes, b"state-b".len());
        let reused = store.intern_acquire(b"state-a").unwrap();
        assert_eq!(store.state_bytes(reused), Some(b"state-a".as_slice()));
        store.release(reused).unwrap();
        assert_eq!(store.state_bytes(second), Some(b"state-b".as_slice()));

        let slot_count = store.slots.len();
        for index in 0..128 {
            let bytes = format!("ephemeral-{index}");
            let id = store.intern_acquire(bytes.as_bytes()).unwrap();
            store.release(id).unwrap();
        }
        assert_eq!(store.live_bytes, b"state-b".len());
        assert_eq!(store.slots.len(), slot_count);
        assert_eq!(store.state_bytes(second), Some(b"state-b".as_slice()));
    }
}
