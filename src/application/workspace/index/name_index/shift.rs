//! Atomic symbol-index shifting for one workspace file.

use super::{DIRECT_MIN, IndexRef, NONE, NameIndex, TOMBSTONE};

impl NameIndex {
    /// Shift symbol indices of one file without disturbing slot hashes, used
    /// by conservative line-insertion/deletion index updates.
    pub(in crate::application::workspace::index) fn shift_indices(
        &mut self,
        file_id: u32,
        at: u32,
        delta: i64,
    ) -> bool {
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
}
