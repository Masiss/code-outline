//! Source-backed lazy continuation of the bounded workspace declaration index.
//!
//! Cold files retain only sorted front-coded declaration names, compact name
//! references, and qualified-chain suffix hashes; declaration ranges and kinds
//! are recovered by parsing selected candidates through a caller-supplied
//! [`WorkspaceSourceProvider`]. A bounded source+parsed cache validates warm
//! hits by file stamp and checks full content identity on reads/misses.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use crate::application::source_identity::VerifiedSource;
use crate::language::Language;
use crate::outline::{ParseResult, SymbolKind, TextRange};

use super::types::{IndexLimits, IndexRejection, WorkspaceError, WorkspacePath, WorkspaceRoot};
use names::{FrontNames, chain_names, hash_name, hash_qualifier, path_hash};

mod api;
mod lookup;
mod names;
mod rename;
mod update;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WorkspaceSourceStamp {
    pub len: u64,
    pub modified: Option<SystemTime>,
}

pub trait WorkspaceSourceProvider {
    fn stamp(&self, relative_path: &str) -> Option<WorkspaceSourceStamp>;
    fn read(&self, relative_path: &str) -> Option<String>;
}

pub struct FileSystemSourceProvider {
    root: PathBuf,
}

impl FileSystemSourceProvider {
    pub fn new(root: &WorkspaceRoot) -> Self {
        Self {
            root: root.as_str().into(),
        }
    }
}

impl WorkspaceSourceProvider for FileSystemSourceProvider {
    fn stamp(&self, relative_path: &str) -> Option<WorkspaceSourceStamp> {
        let metadata = std::fs::metadata(self.root.join(relative_path)).ok()?;
        Some(WorkspaceSourceStamp {
            len: metadata.len(),
            modified: metadata.modified().ok(),
        })
    }
    fn read(&self, relative_path: &str) -> Option<String> {
        std::fs::read_to_string(self.root.join(relative_path)).ok()
    }
}

#[derive(Clone, Copy)]
struct HashRef {
    hash: u32,
    packed: u32,
}
#[derive(Clone, Copy)]
struct WideRef {
    hash: u32,
    file_id: u32,
    name_id: u32,
}
#[derive(Clone, Copy)]
struct QualRef {
    hash: u64,
    packed: u32,
}
#[derive(Clone, Copy)]
pub(super) struct LDeclaration {
    pub(super) kind: SymbolKind,
    pub(super) name_id: u32,
    pub(super) name: TextRange,
    pub(super) range: TextRange,
    pub(super) signature: TextRange,
    pub(super) parent_scope: Option<u32>,
    pub(super) own_scope: Option<u32>,
}

pub(super) struct LFile {
    pub(super) language: Language,
    pub(super) revision: u64,
    pub(super) identity: u128,
    names: FrontNames,
    declarations: Box<[LDeclaration]>,
    declaration_count: usize,
    coverage_uncertain: bool,
}

impl LFile {
    pub(super) fn bytes(&self) -> usize {
        self.names.bytes().saturating_add(
            self.declarations
                .len()
                .saturating_mul(std::mem::size_of::<LDeclaration>()),
        )
    }
}

fn declaration_metadata(
    parsed: &ParseResult,
    source: &str,
    sorted_names: &[&str],
) -> Result<Box<[LDeclaration]>, WorkspaceError> {
    let mut declarations = Vec::with_capacity(parsed.declarations.len());
    for declaration in &parsed.declarations {
        let Some(name) = declaration.name.text(source) else {
            return Err(WorkspaceError::SourceMismatch);
        };
        let Ok(name_id) = sorted_names.binary_search(&name) else {
            return Err(WorkspaceError::SourceMismatch);
        };
        declarations.push(LDeclaration {
            kind: declaration.kind,
            name_id: u32::try_from(name_id).unwrap_or(u32::MAX),
            name: declaration.name,
            range: declaration.range,
            signature: declaration.signature,
            parent_scope: declaration.parent_scope.map(|scope| scope.index()),
            own_scope: declaration.own_scope.map(|scope| scope.index()),
        });
    }
    Ok(declarations.into_boxed_slice())
}
pub(super) struct CachedParse {
    identity: u128,
    stamp: Option<WorkspaceSourceStamp>,
    parsed: Arc<ParseResult>,
    bytes: usize,
}

pub struct SourceBackedWorkspaceIndex {
    provider: Box<dyn WorkspaceSourceProvider>,
    limits: IndexLimits,
    files: Vec<Option<LFile>>,
    path_arena: String,
    path_spans: Vec<Option<(u32, u32)>>,
    path_hashes: Vec<u32>,
    path_ids: Vec<u32>,
    path_occupied: usize,
    refs: Vec<HashRef>,
    wide_refs: Vec<WideRef>,
    qual_refs: Vec<QualRef>,
    pending_refs: Vec<HashRef>,
    pending_wide_refs: Vec<WideRef>,
    pending_qual_refs: Vec<QualRef>,
    dirty_files: HashSet<u32>,
    finalized: bool,
    next_id: u32,
    revision: u64,
    rejected: HashMap<u32, (u64, IndexRejection)>,
    rejected_files: usize,
    rejected_at_file_limit: u64,
    declarations: usize,
    uncertain_files: usize,
    cache: HashMap<u32, CachedParse>,
    cache_order: VecDeque<u32>,
    cache_bytes: usize,
    cache_limit: usize,
}

impl SourceBackedWorkspaceIndex {
    pub fn new(
        provider: Box<dyn WorkspaceSourceProvider>,
        limits: IndexLimits,
        cache_limit: usize,
    ) -> Self {
        Self {
            provider,
            limits,
            files: Vec::new(),
            path_arena: String::new(),
            path_spans: Vec::new(),
            path_hashes: Vec::new(),
            path_ids: Vec::new(),
            path_occupied: 0,
            refs: Vec::new(),
            wide_refs: Vec::new(),
            qual_refs: Vec::new(),
            pending_refs: Vec::new(),
            pending_wide_refs: Vec::new(),
            pending_qual_refs: Vec::new(),
            dirty_files: HashSet::new(),
            finalized: false,
            next_id: 1,
            revision: 0,
            rejected: HashMap::new(),
            rejected_files: 0,
            rejected_at_file_limit: 0,
            declarations: 0,
            uncertain_files: 0,
            cache: HashMap::new(),
            cache_order: VecDeque::new(),
            cache_bytes: 0,
            cache_limit,
        }
    }

    pub fn new_filesystem(root: &WorkspaceRoot, limits: IndexLimits, cache_limit: usize) -> Self {
        Self::new(
            Box::new(FileSystemSourceProvider::new(root)),
            limits,
            cache_limit,
        )
    }

    pub fn file_count(&self) -> usize {
        self.files.iter().filter(|entry| entry.is_some()).count()
    }

    pub fn retained_bytes(&self) -> usize {
        let names: usize = self.files.iter().flatten().map(LFile::bytes).sum();
        let other = self.path_arena.capacity()
            + self.path_spans.capacity() * std::mem::size_of::<Option<(u32, u32)>>()
            + self.path_hashes.capacity() * 4
            + self.path_ids.capacity() * 4
            + self.files.capacity() * std::mem::size_of::<Option<LFile>>()
            + self.refs.capacity() * std::mem::size_of::<HashRef>()
            + self.wide_refs.capacity() * std::mem::size_of::<WideRef>()
            + self.qual_refs.capacity() * std::mem::size_of::<QualRef>()
            + self.pending_refs.capacity() * std::mem::size_of::<HashRef>()
            + self.pending_wide_refs.capacity() * std::mem::size_of::<WideRef>()
            + self.pending_qual_refs.capacity() * std::mem::size_of::<QualRef>()
            + self.dirty_files.capacity() * 4
            + self.cache_bytes;
        names.saturating_add(other)
    }

    pub fn cache_bytes(&self) -> usize {
        self.cache_bytes
    }

    pub fn source_matches(&self, path: &str, source: &str) -> bool {
        self.source_matches_verified(path, VerifiedSource::new(source))
    }

    pub fn source_matches_verified(&self, path: &str, source: VerifiedSource<'_>) -> bool {
        let Ok(path) = WorkspacePath::new(path) else {
            return false;
        };
        let Some(id) = self.find_path(path.as_str()) else {
            return false;
        };
        let Some(Some(file)) = self.files.get(id as usize) else {
            return false;
        };
        file.identity == source.identity().as_u128()
    }

    pub(super) fn stored_path(&self, id: usize) -> Option<&str> {
        let (start, len) = self.path_spans.get(id)?.as_ref()?;
        let start = *start as usize;
        self.path_arena.get(start..start + *len as usize)
    }

    fn find_path(&self, path: &str) -> Option<u32> {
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
                if self.stored_path(id as usize) == Some(path) {
                    return Some(id);
                }
            }
            index += 1;
            if index == capacity {
                index = 0;
            }
        }
    }

    fn grow_paths(&mut self) {
        let capacity = if self.path_hashes.is_empty() {
            16
        } else {
            self.path_hashes.len() * 2
        };
        let mut hashes = vec![0u32; capacity];
        let mut ids = vec![0u32; capacity];
        for (&hash, &id) in self.path_hashes.iter().zip(&self.path_ids) {
            if hash == 0 {
                continue;
            }
            let mut index = hash as usize % capacity;
            while hashes[index] != 0 {
                index += 1;
                if index == capacity {
                    index = 0;
                }
            }
            hashes[index] = hash;
            ids[index] = id;
        }
        self.path_hashes = hashes;
        self.path_ids = ids;
    }

    fn intern_path(&mut self, path: &str) -> u32 {
        if let Some(id) = self.find_path(path) {
            return id;
        }
        let id = self.next_id;
        self.next_id += 1;
        if self.files.len() <= id as usize {
            self.files.resize_with(id as usize + 1, || None);
            self.path_spans.resize_with(id as usize + 1, || None);
        }
        let start = self.path_arena.len() as u32;
        self.path_arena.push_str(path);
        self.path_spans[id as usize] = Some((start, path.len() as u32));
        if self.path_hashes.is_empty() || (self.path_occupied + 1) * 10 > self.path_hashes.len() * 7
        {
            self.grow_paths();
        }
        let hash = path_hash(path);
        let capacity = self.path_hashes.len();
        let mut index = hash as usize % capacity;
        while self.path_hashes[index] != 0 {
            index += 1;
            if index == capacity {
                index = 0;
            }
        }
        self.path_hashes[index] = hash;
        self.path_ids[index] = id;
        self.path_occupied += 1;
        id
    }

    fn refs_for_names(id: u32, sorted: &[&str]) -> Vec<HashRef> {
        sorted
            .iter()
            .enumerate()
            .map(|(nid, name)| HashRef {
                hash: hash_name(name),
                packed: (id << 16) | nid as u32,
            })
            .collect()
    }

    fn qual_refs_for_file(
        id: u32,
        sorted: &[&str],
        parsed: &ParseResult,
        source: &str,
    ) -> Vec<QualRef> {
        let mut out = Vec::new();
        for (index, declaration) in parsed.declarations.iter().enumerate() {
            let Some(name) = declaration.name.text(source) else {
                continue;
            };
            let chain = chain_names(parsed, source, index);
            if chain.is_empty() {
                continue;
            }
            let Some(nid) = sorted
                .binary_search_by(|candidate| (*candidate).cmp(name))
                .ok()
            else {
                continue;
            };
            let packed = (id << 16) | nid as u32;
            for len in 1..=chain.len() {
                out.push(QualRef {
                    hash: hash_qualifier(name, &chain[chain.len() - len..]),
                    packed,
                });
            }
        }
        out
    }

    fn merge_refs(mut old: Vec<HashRef>, mut new: Vec<HashRef>) -> Vec<HashRef> {
        old.sort_unstable_by_key(|item| item.hash);
        new.sort_unstable_by_key(|item| item.hash);
        let mut out = Vec::with_capacity(old.len() + new.len());
        let (mut i, mut j) = (0, 0);
        while i < old.len() && j < new.len() {
            if old[i].hash <= new[j].hash {
                out.push(old[i]);
                i += 1;
            } else {
                out.push(new[j]);
                j += 1;
            }
        }
        out.extend_from_slice(&old[i..]);
        out.extend_from_slice(&new[j..]);
        out.shrink_to_fit();
        out
    }

    fn merge_qual(mut old: Vec<QualRef>, mut new: Vec<QualRef>) -> Vec<QualRef> {
        old.sort_unstable_by_key(|item| item.hash);
        new.sort_unstable_by_key(|item| item.hash);
        let mut out = Vec::with_capacity(old.len() + new.len());
        let (mut i, mut j) = (0, 0);
        while i < old.len() && j < new.len() {
            if old[i].hash <= new[j].hash {
                out.push(old[i]);
                i += 1;
            } else {
                out.push(new[j]);
                j += 1;
            }
        }
        out.extend_from_slice(&old[i..]);
        out.extend_from_slice(&new[j..]);
        out.shrink_to_fit();
        out
    }

    pub(super) fn registered_count(&self) -> usize {
        self.files.iter().filter(|entry| entry.is_some()).count() + self.rejected.len()
    }

    pub(super) fn ensure_file_fresh(&mut self, id: u32) -> Result<(), WorkspaceError> {
        let (path, language, identity) = {
            let Some(file) = self.files.get(id as usize).and_then(Option::as_ref) else {
                return Err(WorkspaceError::StaleCandidate);
            };
            let Some(path) = self.stored_path(id as usize) else {
                return Err(WorkspaceError::StaleCandidate);
            };
            (path.to_owned(), file.language, file.identity)
        };
        let stamp = self.provider.stamp(&path);
        if let Some(hit) = self.cache.get(&id)
            && hit.identity == identity
            && hit.stamp.is_some()
            && hit.stamp == stamp
        {
            return Ok(());
        }
        let source = self
            .provider
            .read(&path)
            .ok_or(WorkspaceError::SourceMismatch)?;
        if VerifiedSource::new(&source).identity().as_u128() != identity {
            return Err(WorkspaceError::SourceMismatch);
        }
        if self.cache_limit > 0
            && stamp.is_none_or(|stamp| stamp.len <= self.cache_limit as u64)
            && let Ok(parsed) = crate::application::source_outline_artifact(language, &source)
        {
            self.insert_cache(id, identity, stamp, parsed);
        }
        Ok(())
    }

    pub(super) fn insert_cache(
        &mut self,
        id: u32,
        identity: u128,
        stamp: Option<WorkspaceSourceStamp>,
        parsed: Arc<ParseResult>,
    ) {
        let bytes = std::mem::size_of::<ParseResult>()
            .saturating_add(
                parsed
                    .declarations
                    .capacity()
                    .saturating_mul(std::mem::size_of::<crate::outline::Declaration>()),
            )
            .saturating_add(
                parsed
                    .documentation_fragments
                    .capacity()
                    .saturating_mul(std::mem::size_of::<TextRange>()),
            )
            .saturating_add(256);
        if self.cache_limit == 0 || bytes > self.cache_limit {
            return;
        }
        if let Some(old) = self.cache.remove(&id) {
            self.cache_bytes = self.cache_bytes.saturating_sub(old.bytes);
            self.cache_order.retain(|item| *item != id);
        }
        while self.cache_bytes.saturating_add(bytes) > self.cache_limit {
            let Some(oldest) = self.cache_order.pop_front() else {
                break;
            };
            if let Some(entry) = self.cache.remove(&oldest) {
                self.cache_bytes = self.cache_bytes.saturating_sub(entry.bytes);
            }
        }
        self.cache_order.push_back(id);
        self.cache.insert(
            id,
            CachedParse {
                identity,
                stamp,
                parsed,
                bytes,
            },
        );
        self.cache_bytes = self.cache_bytes.saturating_add(bytes);
    }
}
