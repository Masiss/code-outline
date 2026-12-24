//! Hash helpers for the compact relationship name table.

pub(super) fn home(hash: u32, capacity: usize) -> usize {
    (hash.wrapping_mul(0x9e37_79b9) as usize) % capacity
}

pub(super) fn hash_bytes(bytes: &[u8]) -> u32 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    ((hash ^ (hash >> 32)) & u64::from(u32::MAX)) as u32
}

pub(super) fn name_hash(name: &str) -> u32 {
    hash_bytes(name.as_bytes())
}

#[derive(Clone, Copy, Debug)]
pub(super) struct NameRecord {
    pub(super) offset: u32,
    pub(super) len: u32,
    pub(super) refs: u32,
    pub(super) by_file: u32,
}

impl NameRecord {
    pub(super) fn free() -> Self {
        Self {
            offset: 0,
            len: u32::MAX,
            refs: 0,
            by_file: 0,
        }
    }
}
