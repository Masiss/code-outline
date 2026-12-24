//! Single-ownership file/path table for the compact relationship index.
//! Paths live once in a shared arena; file lookups verify hashed candidates
//! against that arena and per-id spans.

use super::storage::CompactFile;

fn path_hash(path: &str) -> u32 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in path.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let folded = ((hash ^ (hash >> 32)) & u64::from(u32::MAX)) as u32;
    if folded == 0 { 1 } else { folded }
}

#[derive(Clone, Copy, Debug)]
struct PathSpan {
    start: u32,
    len: u32,
}

pub(crate) struct FileTable {
    files: Vec<Option<CompactFile>>,
    paths: Vec<Option<PathSpan>>,
    arena: String,
    path_hashes: Vec<u32>,
    path_ids: Vec<u32>,
    path_occupied: usize,
    name_refs: Vec<u32>,
    free_name_ranges: Vec<(u32, u32)>,
    count: usize,
}

impl FileTable {
    pub(super) fn new() -> Self {
        Self {
            files: Vec::new(),
            paths: Vec::new(),
            arena: String::new(),
            path_hashes: Vec::new(),
            path_ids: Vec::new(),
            path_occupied: 0,
            name_refs: Vec::new(),
            free_name_ranges: Vec::new(),
            count: 0,
        }
    }

    pub(super) fn len(&self) -> usize {
        self.count
    }

    pub(super) fn clear(&mut self) {
        self.files.clear();
        self.paths.clear();
        self.arena.clear();
        self.path_hashes.clear();
        self.path_ids.clear();
        self.path_occupied = 0;
        self.name_refs.clear();
        self.free_name_ranges.clear();
        self.count = 0;
    }

    fn path_of_id(&self, id: u32) -> Option<&str> {
        let span = self.paths.get(id as usize)?.as_ref()?;
        let start = span.start as usize;
        let end = start.saturating_add(span.len as usize);
        self.arena.get(start..end)
    }

    fn find_id(&self, path: &str) -> Option<u32> {
        let capacity = self.path_hashes.len();
        if capacity == 0 {
            return None;
        }
        let hash = path_hash(path);
        let mut index = hash as usize % capacity;
        loop {
            let stored = self.path_hashes[index];
            if stored == 0 {
                return None;
            }
            if stored == hash {
                let id = self.path_ids[index];
                if self.files.get(id as usize).is_some_and(Option::is_some)
                    && self.path_of_id(id) == Some(path)
                {
                    return Some(id);
                }
            }
            index += 1;
            if index == capacity {
                index = 0;
            }
        }
    }

    fn ensure_path_capacity(&mut self) {
        if self.path_hashes.is_empty() {
            self.path_hashes = vec![0; 16];
            self.path_ids = vec![0; 16];
            return;
        }
        let next = self.path_occupied.saturating_add(1);
        if next.saturating_mul(100) <= self.path_hashes.len().saturating_mul(85) {
            return;
        }
        let new_capacity = (self.path_hashes.len().saturating_mul(3) / 2)
            .max(next.saturating_add(1))
            .max(16);
        let old_hashes = std::mem::replace(&mut self.path_hashes, vec![0; new_capacity]);
        let old_ids = std::mem::replace(&mut self.path_ids, vec![0; new_capacity]);
        for (hash, id) in old_hashes.into_iter().zip(old_ids) {
            if hash == 0 {
                continue;
            }
            let mut index = hash as usize % new_capacity;
            loop {
                if self.path_hashes[index] == 0 {
                    self.path_hashes[index] = hash;
                    self.path_ids[index] = id;
                    break;
                }
                index += 1;
                if index == new_capacity {
                    index = 0;
                }
            }
        }
    }

    fn insert_path_mapping(&mut self, hash: u32, id: u32) {
        self.ensure_path_capacity();
        let capacity = self.path_hashes.len();
        let mut index = hash as usize % capacity;
        loop {
            if self.path_hashes[index] == 0 {
                self.path_hashes[index] = hash;
                self.path_ids[index] = id;
                self.path_occupied += 1;
                return;
            }
            index += 1;
            if index == capacity {
                index = 0;
            }
        }
    }

    fn remove_path_mapping(&mut self, hash: u32, id: u32) {
        let capacity = self.path_hashes.len();
        if capacity == 0 {
            return;
        }
        let mut index = hash as usize % capacity;
        let mut hole = None;
        loop {
            let stored = self.path_hashes[index];
            if stored == 0 {
                break;
            }
            if stored == hash && self.path_ids[index] == id {
                hole = Some(index);
                break;
            }
            index += 1;
            if index == capacity {
                index = 0;
            }
        }
        let Some(mut hole) = hole else {
            return;
        };
        self.path_occupied = self.path_occupied.saturating_sub(1);
        let mut next = (hole + 1) % capacity;
        while self.path_hashes[next] != 0 {
            let home = self.path_hashes[next] as usize % capacity;
            let probe_next = (next + capacity - home) % capacity;
            let probe_hole = (hole + capacity - home) % capacity;
            if probe_hole < probe_next {
                self.path_hashes[hole] = self.path_hashes[next];
                self.path_ids[hole] = self.path_ids[next];
                hole = next;
            }
            next += 1;
            if next == capacity {
                next = 0;
            }
        }
        self.path_hashes[hole] = 0;
        self.path_ids[hole] = 0;
    }

    pub(super) fn get(&self, path: &str) -> Option<&CompactFile> {
        let id = self.find_id(path)?;
        self.files.get(id as usize).and_then(Option::as_ref)
    }

    pub(super) fn get_mut(&mut self, path: &str) -> Option<&mut CompactFile> {
        let id = self.find_id(path)?;
        self.files.get_mut(id as usize).and_then(Option::as_mut)
    }

    pub(super) fn get_by_id(&self, id: u32) -> Option<&CompactFile> {
        self.files.get(id as usize).and_then(Option::as_ref)
    }

    pub(super) fn path_of(&self, id: u32) -> Option<&str> {
        self.path_of_id(id)
    }

    pub(super) fn contains_key(&self, path: &str) -> bool {
        self.find_id(path).is_some()
    }

    pub(super) fn values(&self) -> impl Iterator<Item = &CompactFile> {
        self.files.iter().filter_map(Option::as_ref)
    }

    pub(super) fn entries(&self) -> impl Iterator<Item = (&str, &CompactFile)> + '_ {
        self.files.iter().enumerate().filter_map(|(id, file)| {
            file.as_ref()
                .map(|file| (self.path_of_id(id as u32).unwrap_or(""), file))
        })
    }

    pub(super) fn insert(&mut self, path: &str, file: CompactFile) {
        let id = file.id;
        let index = id as usize;
        if self.files.len() <= index {
            self.files.resize_with(index + 1, || None);
            self.paths.resize_with(index + 1, || None);
        }
        if let Some(existing) = self.find_id(path)
            && existing != id
        {
            self.detach(existing);
        }
        let has_path = self
            .paths
            .get(index)
            .and_then(Option::as_ref)
            .is_some_and(|_| self.path_of_id(id) == Some(path));
        if !has_path {
            if let Some(previous_span) = self.paths.get(index).and_then(Option::as_ref).copied() {
                let start = previous_span.start as usize;
                let end = start.saturating_add(previous_span.len as usize);
                if let Some(previous) = self.arena.get(start..end).map(str::to_owned) {
                    self.remove_path_mapping(path_hash(&previous), id);
                }
            }
            let start = u32::try_from(self.arena.len()).unwrap_or(u32::MAX);
            self.arena.push_str(path);
            let len = u32::try_from(path.len()).unwrap_or(u32::MAX);
            self.paths[index] = Some(PathSpan { start, len });
            self.insert_path_mapping(path_hash(path), id);
        }
        if self.files.get(index).and_then(Option::as_ref).is_none() {
            self.count = self.count.saturating_add(1);
        }
        self.files[index] = Some(file);
    }

    fn detach(&mut self, id: u32) {
        let index = id as usize;
        if self.files.get(index).and_then(Option::as_ref).is_some() {
            self.count = self.count.saturating_sub(1);
        }
        self.files[index] = None;
        if let Some(span) = self.paths.get(index).and_then(Option::as_ref).copied() {
            let start = span.start as usize;
            let end = start.saturating_add(span.len as usize);
            if let Some(path) = self.arena.get(start..end).map(str::to_owned) {
                self.remove_path_mapping(path_hash(&path), id);
            }
        }
        self.paths[index] = None;
    }

    pub(super) fn remove(&mut self, path: &str) -> Option<CompactFile> {
        let id = self.find_id(path)?;
        let file = self
            .files
            .get(id as usize)
            .and_then(Option::as_ref)
            .copied()?;
        self.detach(id);
        Some(file)
    }

    pub(super) fn name_refs(&self, file: &CompactFile) -> &[u32] {
        let start = file.name_start as usize;
        let end = start.saturating_add(file.name_len as usize);
        self.name_refs.get(start..end).unwrap_or(&[])
    }

    pub(super) fn alloc_name_refs(&mut self, values: &[u32]) -> (u32, u32) {
        let len = u32::try_from(values.len()).unwrap_or(u32::MAX);
        if let Some(position) = self
            .free_name_ranges
            .iter()
            .position(|(_, available)| *available >= len)
        {
            let (start, available) = self.free_name_ranges.swap_remove(position);
            let begin = start as usize;
            self.name_refs[begin..begin + values.len()].copy_from_slice(values);
            if available > len {
                self.free_name_ranges.push((start + len, available - len));
            }
            return (start, len);
        }
        let start = u32::try_from(self.name_refs.len()).unwrap_or(u32::MAX);
        self.name_refs.extend_from_slice(values);
        (start, len)
    }

    pub(super) fn free_name_refs(&mut self, start: u32, len: u32) {
        if len == 0 {
            return;
        }
        let begin = start as usize;
        let end = begin.saturating_add(len as usize);
        if end == self.name_refs.len() {
            self.name_refs.truncate(begin);
        } else {
            self.free_name_ranges.push((start, len));
        }
    }
}
