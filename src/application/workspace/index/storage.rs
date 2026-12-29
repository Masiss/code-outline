//! Compact file storage and flat name index bindings for the workspace index.

use crate::application::workspace::types::FileRevision;

use super::{FileState, WorkspacePath};

pub(super) use super::symbols::{SymbolRef, Symbols};

#[derive(Clone, Debug)]
pub(super) struct FileEntry {
    pub(super) id: u64,
    pub(super) language: crate::language::Language,
    pub(super) revision: FileRevision,
    pub(super) source_identity: u128,
    pub(super) symbols: Symbols,
    pub(super) name_arena: Box<str>,
    pub(super) state: FileState,
    pub(super) coverage_uncertain: bool,
}

impl FileEntry {
    pub(super) fn symbol_name(&self, index: usize) -> Option<&str> {
        self.symbols
            .get(index)
            .map(|symbol| symbol.name(&self.name_arena))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct IndexRef {
    pub(super) file_id: u32,
    pub(super) symbol_index: u32,
}

pub(super) fn path_storage_bytes(path: &str) -> usize {
    path.len().saturating_add(20)
}

pub(super) fn file_logical_bytes(path: &WorkspacePath, entry: &FileEntry) -> usize {
    path_storage_bytes(path.as_str())
        .saturating_add(std::mem::size_of::<FileEntry>())
        .saturating_add(entry.symbols.byte_capacity())
        .saturating_add(entry.name_arena.len().saturating_mul(2))
}
