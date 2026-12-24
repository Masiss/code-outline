//! Compact storage for the workspace declaration index.
//!
//! Symbols keep their names in one per-file arena and index references use
//! 32-bit file/symbol coordinates with inline single-reference buckets. The
//! public query results and accounting remain unchanged; this representation
//! removes per-declaration String/Vec allocations that dominate large
//! workspaces.

use std::collections::HashMap;

use crate::application::types::{AppSymbolKind, ByteRange};
use crate::application::workspace::types::FileRevision;
use crate::outline::Declaration;

use super::{FileState, WorkspacePath};

const RANGE_LIMIT: u32 = 1 << 23;
const SCOPE_LIMIT: u32 = 1 << 18;
const SCOPE_NONE: u32 = SCOPE_LIMIT - 1;
const DECL_WORDS: usize = 6;

const OFF_DECL_START: u32 = 0;
const OFF_DECL_END: u32 = 23;
const OFF_SIG_START: u32 = 46;
const OFF_SIG_END: u32 = 69;
const OFF_NAME: u32 = 92;
const OFF_NAME_LEN: u32 = 115;
const OFF_KIND: u32 = 131;
const OFF_PARENT: u32 = 134;
const OFF_OWN: u32 = 152;

fn put_bits(words: &mut [u32; DECL_WORDS], offset: u32, width: u32, value: u32) {
    let mut offset = offset;
    let mut width = width;
    let mut value = u64::from(value);
    while width > 0 {
        let word = (offset / 32) as usize;
        let shift = offset % 32;
        let take = width.min(32 - shift);
        let mask = (1u64 << take) - 1;
        words[word] |= ((value & mask) as u32) << shift;
        value >>= take;
        offset += take;
        width -= take;
    }
}

fn get_bits(words: &[u32; DECL_WORDS], offset: u32, width: u32) -> u32 {
    let mut offset = offset;
    let mut width = width;
    let mut value = 0u64;
    let mut written = 0u32;
    while width > 0 {
        let word = (offset / 32) as usize;
        let shift = offset % 32;
        let take = width.min(32 - shift);
        let mask = (1u64 << take) - 1;
        value |= u64::from((words[word] >> shift) & (mask as u32)) << written;
        written += take;
        offset += take;
        width -= take;
    }
    value as u32
}

fn encode_kind(kind: AppSymbolKind) -> u32 {
    match kind {
        AppSymbolKind::Module => 0,
        AppSymbolKind::Class => 1,
        AppSymbolKind::Interface => 2,
        AppSymbolKind::Enum => 3,
        AppSymbolKind::Function => 4,
        AppSymbolKind::Value => 5,
        AppSymbolKind::Alias => 6,
    }
}

fn decode_kind(value: u32) -> AppSymbolKind {
    match value {
        0 => AppSymbolKind::Module,
        1 => AppSymbolKind::Class,
        2 => AppSymbolKind::Interface,
        3 => AppSymbolKind::Enum,
        4 => AppSymbolKind::Function,
        5 => AppSymbolKind::Value,
        _ => AppSymbolKind::Alias,
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct IndexedDeclaration {
    words: [u32; DECL_WORDS],
}

impl IndexedDeclaration {
    pub(super) fn new(declaration: Declaration, name: &str, name_offset: u32) -> Option<Self> {
        let decl_start = declaration.range.start();
        let decl_end = declaration.range.end();
        let sig_start = declaration.signature.start();
        let sig_end = declaration.signature.end();
        if [decl_start, decl_end, sig_start, sig_end, name_offset]
            .into_iter()
            .any(|value| value >= RANGE_LIMIT)
        {
            return None;
        }
        let name_len = u32::try_from(name.len()).ok()?;
        if name_len > u32::from(u16::MAX) {
            return None;
        }
        let parent = declaration
            .parent_scope
            .map_or(Ok(SCOPE_NONE), |scope| {
                let index = scope.index();
                (index < SCOPE_NONE).then_some(index).ok_or(())
            })
            .ok()?;
        let own = declaration
            .own_scope
            .map_or(Ok(SCOPE_NONE), |scope| {
                let index = scope.index();
                (index < SCOPE_NONE).then_some(index).ok_or(())
            })
            .ok()?;
        let mut words = [0u32; DECL_WORDS];
        put_bits(&mut words, OFF_DECL_START, 23, decl_start);
        put_bits(&mut words, OFF_DECL_END, 23, decl_end);
        put_bits(&mut words, OFF_SIG_START, 23, sig_start);
        put_bits(&mut words, OFF_SIG_END, 23, sig_end);
        put_bits(&mut words, OFF_NAME, 23, name_offset);
        put_bits(&mut words, OFF_NAME_LEN, 16, name_len);
        put_bits(
            &mut words,
            OFF_KIND,
            3,
            encode_kind(declaration.kind.into()),
        );
        put_bits(&mut words, OFF_PARENT, 18, parent);
        put_bits(&mut words, OFF_OWN, 18, own);
        Some(Self { words })
    }

    pub(super) fn declaration_range(&self) -> ByteRange {
        ByteRange {
            start: get_bits(&self.words, OFF_DECL_START, 23),
            end: get_bits(&self.words, OFF_DECL_END, 23),
        }
    }

    pub(super) fn signature_range(&self) -> ByteRange {
        ByteRange {
            start: get_bits(&self.words, OFF_SIG_START, 23),
            end: get_bits(&self.words, OFF_SIG_END, 23),
        }
    }

    pub(super) fn parent_scope_index(&self) -> Option<u32> {
        let value = get_bits(&self.words, OFF_PARENT, 18);
        (value != SCOPE_NONE).then_some(value)
    }

    pub(super) fn own_scope_index(&self) -> Option<u32> {
        let value = get_bits(&self.words, OFF_OWN, 18);
        (value != SCOPE_NONE).then_some(value)
    }

    pub(super) fn name_offset(&self) -> u32 {
        get_bits(&self.words, OFF_NAME, 23)
    }

    pub(super) fn name_len(&self) -> u16 {
        get_bits(&self.words, OFF_NAME_LEN, 16) as u16
    }

    pub(super) fn kind(&self) -> AppSymbolKind {
        decode_kind(get_bits(&self.words, OFF_KIND, 3))
    }

    pub(super) fn name<'a>(&self, entry: &'a FileEntry) -> &'a str {
        let start = self.name_offset() as usize;
        let end = start.saturating_add(self.name_len() as usize);
        entry.name_arena.get(start..end).unwrap_or("")
    }
}

#[derive(Clone, Debug)]
pub(super) struct FileEntry {
    pub(super) id: u64,
    pub(super) language: crate::language::Language,
    pub(super) revision: FileRevision,
    pub(super) source_identity: Option<super::ContentIdentity>,
    pub(super) symbols: Vec<IndexedDeclaration>,
    pub(super) name_arena: String,
    pub(super) state: FileState,
}

impl FileEntry {
    pub(super) fn symbol_name(&self, index: usize) -> Option<&str> {
        self.symbols.get(index).map(|symbol| symbol.name(self))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct IndexRef {
    pub(super) file_id: u32,
    pub(super) symbol_index: u32,
}

#[derive(Clone, Debug, Default)]
pub(super) struct NameIndex {
    single: HashMap<u32, u32>,
    overflow: HashMap<u32, Vec<IndexRef>>,
}

impl NameIndex {
    pub(super) fn new() -> Self {
        Self::default()
    }

    pub(super) fn clear(&mut self) {
        self.single.clear();
        self.overflow.clear();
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

    pub(super) fn len(&self, hash: u32) -> usize {
        usize::from(self.single.contains_key(&hash)) + self.overflow.get(&hash).map_or(0, Vec::len)
    }

    pub(super) fn is_multi(&self, hash: u32) -> bool {
        self.len(hash) > 1
    }

    pub(super) fn push(&mut self, hash: u32, reference: IndexRef) {
        if let Some(packed) = Self::pack(reference)
            && let std::collections::hash_map::Entry::Vacant(slot) = self.single.entry(hash)
        {
            slot.insert(packed);
            return;
        }
        self.overflow.entry(hash).or_default().push(reference);
    }

    pub(super) fn remove_file(&mut self, hash: u32, file_id: u32) -> bool {
        if self
            .single
            .get(&hash)
            .is_some_and(|packed| Self::unpack(*packed).file_id == file_id)
        {
            self.single.remove(&hash);
        }
        if let Some(references) = self.overflow.get_mut(&hash) {
            references.retain(|reference| reference.file_id != file_id);
            if references.is_empty() {
                self.overflow.remove(&hash);
            }
        }
        !self.single.contains_key(&hash) && !self.overflow.contains_key(&hash)
    }

    pub(super) fn copy_refs(&self, hash: u32, output: &mut Vec<IndexRef>) {
        if let Some(packed) = self.single.get(&hash) {
            output.push(Self::unpack(*packed));
        }
        if let Some(references) = self.overflow.get(&hash) {
            output.extend(references.iter().copied());
        }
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

pub(super) fn file_logical_bytes(path: &WorkspacePath, entry: &FileEntry) -> usize {
    path.as_str()
        .len()
        .saturating_mul(2)
        .saturating_add(std::mem::size_of::<FileEntry>())
        .saturating_add(
            entry
                .symbols
                .capacity()
                .saturating_mul(std::mem::size_of::<IndexedDeclaration>()),
        )
        .saturating_add(entry.name_arena.len().saturating_mul(2))
}

pub(super) fn bucket_bytes(hash: u32, count: usize, multi: bool, index: &NameIndex) -> usize {
    if count == 0 {
        return 0;
    }
    let _ = (hash, index);
    let key_and_table = std::mem::size_of::<u32>().saturating_add(16);
    if count == 1 && !multi {
        key_and_table.saturating_add(std::mem::size_of::<u32>())
    } else {
        key_and_table
            .saturating_add(std::mem::size_of::<Vec<IndexRef>>())
            .saturating_add(count.saturating_mul(std::mem::size_of::<IndexRef>()))
    }
}
