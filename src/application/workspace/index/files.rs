//! Single-ownership workspace file table: each path is stored once in an
//! arena, file entries are addressed by monotonically assigned ids, and path
//! lookup uses a compact open-addressed table of hashes and ids.

use super::super::types::WorkspacePath;
use super::storage::FileEntry;

const HASH_EMPTY: u32 = 0;

#[derive(Clone, Copy, Debug)]
struct PathSpan {
    start: u32,
    len: u32,
}

pub(super) struct WorkspaceFiles {
    files: Vec<Option<FileEntry>>,
    paths: Vec<Option<PathSpan>>,
    arena: String,
    hashes: Vec<u32>,
    ids: Vec<u32>,
    occupied: usize,
    count: usize,
}

fn path_hash(path: &str) -> u32 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in path.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let folded = ((hash ^ (hash >> 32)) & u64::from(u32::MAX)) as u32;
    if folded == HASH_EMPTY { 1 } else { folded }
}

impl WorkspaceFiles {
    pub(super) fn new() -> Self {
        Self {
            files: Vec::new(),
            paths: Vec::new(),
            arena: String::new(),
            hashes: Vec::new(),
            ids: Vec::new(),
            occupied: 0,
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
        self.hashes.clear();
        self.ids.clear();
        self.occupied = 0;
        self.count = 0;
    }

    fn stored_path(&self, id: usize) -> Option<&str> {
        let span = self.paths.get(id)?.as_ref()?;
        let start = span.start as usize;
        let end = start.saturating_add(span.len as usize);
        self.arena.get(start..end)
    }

    pub(super) fn visit_entries(&self, mut visitor: impl FnMut(&str, &FileEntry)) {
        for (id, entry) in self.files.iter().enumerate() {
            let Some(entry) = entry.as_ref() else {
                continue;
            };
            let Some(path) = self.stored_path(id) else {
                continue;
            };
            visitor(path, entry);
        }
    }

    pub(super) fn path_of_id(&self, id: u64) -> Option<&str> {
        let id = usize::try_from(id).ok()?;
        self.files.get(id)?.as_ref()?;
        self.stored_path(id)
    }

    fn find_id(&self, path: &WorkspacePath) -> Option<usize> {
        let capacity = self.hashes.len();
        if capacity == 0 {
            return None;
        }
        let hash = path_hash(path.as_str());
        let mut index = hash as usize % capacity;
        loop {
            let stored = self.hashes[index];
            if stored == HASH_EMPTY {
                return None;
            }
            if stored == hash {
                let id = self.ids[index] as usize;
                if self.files.get(id).is_some_and(Option::is_some)
                    && self.stored_path(id) == Some(path.as_str())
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

    fn ensure_capacity(&mut self) {
        if self.hashes.is_empty() {
            self.hashes = vec![HASH_EMPTY; 16];
            self.ids = vec![0; 16];
            return;
        }
        let next = self.occupied.saturating_add(1);
        if next.saturating_mul(100) <= self.hashes.len().saturating_mul(82) {
            return;
        }
        let new_capacity = (self.hashes.len().saturating_mul(3) / 2)
            .max(next.saturating_mul(2))
            .max(16);
        let old_hashes = std::mem::replace(&mut self.hashes, vec![HASH_EMPTY; new_capacity]);
        let old_ids = std::mem::replace(&mut self.ids, vec![0; new_capacity]);
        for (hash, id) in old_hashes.into_iter().zip(old_ids) {
            if hash == HASH_EMPTY {
                continue;
            }
            let mut index = hash as usize % new_capacity;
            loop {
                if self.hashes[index] == HASH_EMPTY {
                    self.hashes[index] = hash;
                    self.ids[index] = id;
                    break;
                }
                index += 1;
                if index == new_capacity {
                    index = 0;
                }
            }
        }
    }

    fn insert_mapping(&mut self, hash: u32, id: u32) {
        self.ensure_capacity();
        let capacity = self.hashes.len();
        let mut index = hash as usize % capacity;
        loop {
            if self.hashes[index] == HASH_EMPTY {
                self.hashes[index] = hash;
                self.ids[index] = id;
                self.occupied += 1;
                return;
            }
            index += 1;
            if index == capacity {
                index = 0;
            }
        }
    }

    fn remove_mapping(&mut self, hash: u32, id: u32) {
        let capacity = self.hashes.len();
        if capacity == 0 {
            return;
        }
        let mut index = hash as usize % capacity;
        let mut hole = None;
        loop {
            let current = self.hashes[index];
            if current == HASH_EMPTY {
                break;
            }
            if current == hash && self.ids[index] == id {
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
        self.occupied = self.occupied.saturating_sub(1);
        let mut next = (hole + 1) % capacity;
        while self.hashes[next] != HASH_EMPTY {
            let home = self.hashes[next] as usize % capacity;
            let probe_next = (next + capacity - home) % capacity;
            let probe_hole = (hole + capacity - home) % capacity;
            if probe_hole < probe_next {
                self.hashes[hole] = self.hashes[next];
                self.ids[hole] = self.ids[next];
                hole = next;
            }
            next += 1;
            if next == capacity {
                next = 0;
            }
        }
        self.hashes[hole] = HASH_EMPTY;
        self.ids[hole] = 0;
    }

    pub(super) fn get(&self, path: &WorkspacePath) -> Option<&FileEntry> {
        let id = self.find_id(path)?;
        self.files.get(id).and_then(Option::as_ref)
    }

    pub(super) fn get_mut(&mut self, path: &WorkspacePath) -> Option<&mut FileEntry> {
        let id = self.find_id(path)?;
        self.files.get_mut(id).and_then(Option::as_mut)
    }

    pub(super) fn contains_key(&self, path: &WorkspacePath) -> bool {
        self.find_id(path).is_some()
    }

    pub(super) fn entry_by_id(&self, id: u64) -> Option<&FileEntry> {
        let id = usize::try_from(id).ok()?;
        self.files.get(id).and_then(Option::as_ref)
    }

    pub(super) fn insert(&mut self, path: WorkspacePath, entry: FileEntry) {
        let id = usize::try_from(entry.id).expect("workspace file id fits usize");
        if self.files.len() <= id {
            self.files.resize_with(id + 1, || None);
            self.paths.resize_with(id + 1, || None);
        }
        if let Some(existing) = self.find_id(&path)
            && existing != id
        {
            self.detach(existing);
        }
        let same_path = self
            .stored_path(id)
            .is_some_and(|stored| stored == path.as_str());
        if !same_path {
            if let Some(previous) = self.stored_path(id).map(str::to_owned) {
                let previous_hash = path_hash(&previous);
                self.remove_mapping(previous_hash, entry.id as u32);
            }
            let start = u32::try_from(self.arena.len()).unwrap_or(u32::MAX);
            self.arena.push_str(path.as_str());
            let len = u32::try_from(path.as_str().len()).unwrap_or(u32::MAX);
            self.paths[id] = Some(PathSpan { start, len });
            self.insert_mapping(path_hash(path.as_str()), entry.id as u32);
        }
        if self.files[id].is_none() {
            self.count = self.count.saturating_add(1);
        }
        self.files[id] = Some(entry);
    }

    fn detach(&mut self, id: usize) {
        if let Some(entry) = self.files[id].take() {
            self.count = self.count.saturating_sub(1);
            if let Some(path) = self.stored_path(id).map(str::to_owned) {
                self.remove_mapping(path_hash(&path), entry.id as u32);
            }
        }
        self.paths[id] = None;
    }

    pub(super) fn remove(&mut self, path: &WorkspacePath) -> Option<FileEntry> {
        let id = self.find_id(path)?;
        let entry = self.files.get(id).and_then(Option::as_ref).cloned();
        self.detach(id);
        entry
    }
}
