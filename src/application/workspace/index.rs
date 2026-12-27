use std::collections::{BTreeMap, BTreeSet};

mod files;
mod incremental;
mod name_index;
mod query;
mod query_support;
mod storage;
mod symbolize;
mod symbols;

use crate::application::types::{
    AppSymbolKind, ByteRange, EvidenceLevel, language_id, truncate_utf8,
};
use crate::language::Language;

use super::types::{
    FileRevision, IndexLimits, IndexOutcome, IndexRejection, IndexStats, LookupCoverage,
    LookupResult, ScopeFrame, SymbolCandidate, UnindexedFile, WorkspaceContext, WorkspaceError,
    WorkspacePath, WorkspaceRevision, WorkspaceRoot,
};

use files::WorkspaceFiles;
use name_index::{NameIndex, bucket_bytes, hash_name};
use storage::{FileEntry, IndexRef, Symbols, file_logical_bytes, path_storage_bytes};
use symbolize::build_symbols;
use symbols::SymbolRef;

pub(super) struct ContentIdentity;

impl ContentIdentity {
    fn of(source: &str) -> u128 {
        let bytes = source.as_bytes();
        let mut hash = 0x9e37_79b9_7f4a_7c15_u64 ^ (bytes.len() as u64);
        let (chunks, remainder) = bytes.as_chunks::<8>();
        for chunk in chunks {
            hash ^= u64::from_le_bytes(*chunk);
            hash = hash.rotate_left(27).wrapping_mul(0x3c79_ac49_2ba7_b653);
        }
        for byte in remainder {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= hash >> 33;
        hash = hash.wrapping_mul(0xff51_afd7_ed55_8ccd);
        let hash = hash ^ (hash >> 33);
        let len = u32::try_from(source.len()).unwrap_or(u32::MAX);
        (u128::from(len) << 64) | u128::from(hash | u64::from(hash == 0))
    }
}

#[derive(Clone, Debug)]
pub(super) enum FileState {
    Indexed,
    Rejected(IndexRejection),
}

/// Request-driven declaration index. The source is borrowed only during update;
/// the index stores compact declaration data, not source contents, trees, or sessions.
pub struct WorkspaceIndex {
    root: WorkspaceRoot,
    limits: IndexLimits,
    files: WorkspaceFiles,
    names: NameIndex,
    next_file_id: u64,
    revision: WorkspaceRevision,
    rejected_at_file_limit: u64,
    rejected_files: usize,
    retained_bytes: usize,
    declarations: usize,
}

impl WorkspaceIndex {
    #[must_use]
    pub fn new(root: WorkspaceRoot, limits: IndexLimits) -> Self {
        Self {
            root,
            limits,
            files: WorkspaceFiles::new(),
            names: NameIndex::new(),
            next_file_id: 1,
            revision: WorkspaceRevision(0),
            rejected_at_file_limit: 0,
            rejected_files: 0,
            retained_bytes: 0,
            declarations: 0,
        }
    }

    #[must_use]
    pub fn with_defaults(root: WorkspaceRoot) -> Self {
        Self::new(root, IndexLimits::default())
    }

    #[must_use]
    pub fn root(&self) -> &WorkspaceRoot {
        &self.root
    }

    #[must_use]
    pub const fn revision(&self) -> WorkspaceRevision {
        self.revision
    }

    pub fn upsert_path(
        &mut self,
        path: &str,
        source: &str,
    ) -> Result<IndexOutcome, WorkspaceError> {
        let language = detect_language(path)?;
        self.upsert(path, language, source)
    }

    pub fn upsert(
        &mut self,
        path: &str,
        language: Language,
        source: &str,
    ) -> Result<IndexOutcome, WorkspaceError> {
        self.upsert_internal(path, language, source, None)
    }

    pub fn upsert_parsed(
        &mut self,
        path: &str,
        language: Language,
        source: &str,
        parsed: &crate::outline::ParseResult,
    ) -> Result<IndexOutcome, WorkspaceError> {
        self.upsert_internal(path, language, source, Some(parsed))
    }

    /// Conservative incremental update for local token/line edits. Returns
    /// `Ok(None)` when the shape is unsupported so callers use `upsert_parsed`.
    pub fn upsert_parsed_incremental(
        &mut self,
        path: &str,
        language: Language,
        source: &str,
        parsed: &crate::outline::ParseResult,
        before_source: &str,
        before_parsed: &crate::outline::ParseResult,
    ) -> Result<Option<IndexOutcome>, WorkspaceError> {
        incremental::try_upsert(
            self,
            path,
            language,
            source,
            parsed,
            before_source,
            before_parsed,
        )
    }

    fn upsert_internal(
        &mut self,
        path: &str,
        language: Language,
        source: &str,
        supplied_parse: Option<&crate::outline::ParseResult>,
    ) -> Result<IndexOutcome, WorkspaceError> {
        let path = WorkspacePath::new(path)?;
        let workspace_revision = self.next_revision()?;
        let revision = match self.files.get(&path) {
            Some(entry) => entry
                .revision
                .0
                .checked_add(1)
                .map(FileRevision)
                .ok_or(WorkspaceError::RevisionExhausted)?,
            None => FileRevision(1),
        };
        let new_id = if let Some(entry) = self.files.get(&path) {
            entry.id
        } else {
            if self.files.len() >= self.limits.max_files {
                self.rejected_at_file_limit = self.rejected_at_file_limit.saturating_add(1);
                self.revision = workspace_revision;
                return Ok(IndexOutcome::Rejected {
                    revision: None,
                    reason: IndexRejection::FileLimit,
                });
            }
            let id = self.next_file_id;
            self.next_file_id = self
                .next_file_id
                .checked_add(1)
                .ok_or(WorkspaceError::RevisionExhausted)?;
            id
        };

        if source.len() > self.limits.max_source_bytes_per_file {
            self.install_rejected(
                path,
                new_id,
                language,
                revision,
                workspace_revision,
                IndexRejection::SourceLimit,
            )?;
            return Ok(IndexOutcome::Rejected {
                revision: Some(revision),
                reason: IndexRejection::SourceLimit,
            });
        }
        let parsed_owned;
        let parsed = match supplied_parse {
            Some(parsed) => parsed,
            None => match crate::parse_outline(source, language) {
                Ok(parsed) => {
                    parsed_owned = parsed;
                    &parsed_owned
                }
                Err(_) => {
                    self.install_rejected(
                        path,
                        new_id,
                        language,
                        revision,
                        workspace_revision,
                        IndexRejection::ParseFailure,
                    )?;
                    return Ok(IndexOutcome::Rejected {
                        revision: Some(revision),
                        reason: IndexRejection::ParseFailure,
                    });
                }
            },
        };
        if parsed.declarations.len() > self.limits.max_declarations {
            self.install_rejected(
                path,
                new_id,
                language,
                revision,
                workspace_revision,
                IndexRejection::DeclarationLimit,
            )?;
            return Ok(IndexOutcome::Rejected {
                revision: Some(revision),
                reason: IndexRejection::DeclarationLimit,
            });
        }

        if let Some(entry) = self.files.get(&path) {
            let previous = entry.symbols.len();
            let within_total = self
                .declarations
                .saturating_sub(previous)
                .saturating_add(parsed.declarations.len())
                <= self.limits.max_declarations;
            if within_total
                && entry.language == language
                && matches!(entry.state, FileState::Indexed)
                && previous == parsed.declarations.len()
                && entry
                    .symbols
                    .iter()
                    .zip(&parsed.declarations)
                    .all(|(symbol, declaration)| {
                        let Some(name) = declaration.name.text(source) else {
                            return false;
                        };
                        symbol.kind() == AppSymbolKind::from(declaration.kind)
                            && symbol.declaration_range()
                                == ByteRange {
                                    start: declaration.range.start(),
                                    end: declaration.range.end(),
                                }
                            && symbol.signature_range()
                                == ByteRange {
                                    start: declaration.signature.start(),
                                    end: declaration.signature.end(),
                                }
                            && symbol.parent_scope_index()
                                == declaration.parent_scope.map(|scope| scope.index())
                            && symbol.own_scope_index()
                                == declaration.own_scope.map(|scope| scope.index())
                            && symbol.name(&entry.name_arena) == name
                    })
            {
                if let Some(entry) = self.files.get_mut(&path) {
                    entry.revision = revision;
                    entry.source_identity = ContentIdentity::of(source);
                    entry.state = FileState::Indexed;
                }
                self.revision = workspace_revision;
                return Ok(IndexOutcome::Indexed {
                    revision,
                    declarations: previous,
                });
            }
        }

        let (symbols, name_arena) = match build_symbols(source, parsed, self.limits) {
            Ok(built) => built,
            Err(reason) => {
                self.install_rejected(
                    path,
                    new_id,
                    language,
                    revision,
                    workspace_revision,
                    reason,
                )?;
                return Ok(IndexOutcome::Rejected {
                    revision: Some(revision),
                    reason,
                });
            }
        };

        let previous_symbols = self.files.get(&path).map_or(0, |entry| entry.symbols.len());
        let new_total = self
            .declarations
            .saturating_sub(previous_symbols)
            .saturating_add(symbols.len());
        if new_total > self.limits.max_declarations {
            self.install_rejected(
                path,
                new_id,
                language,
                revision,
                workspace_revision,
                IndexRejection::DeclarationLimit,
            )?;
            return Ok(IndexOutcome::Rejected {
                revision: Some(revision),
                reason: IndexRejection::DeclarationLimit,
            });
        }
        let projected = self.projected_retained_bytes(&path, Some(&symbols), &name_arena);
        if projected > self.limits.max_retained_logical_bytes {
            self.install_rejected(
                path,
                new_id,
                language,
                revision,
                workspace_revision,
                IndexRejection::RetainedBytesLimit,
            )?;
            return Ok(IndexOutcome::Rejected {
                revision: Some(revision),
                reason: IndexRejection::RetainedBytesLimit,
            });
        }

        let was_rejected = self
            .files
            .get(&path)
            .is_some_and(|entry| matches!(entry.state, FileState::Rejected(_)));
        self.remove_name_refs(&path);
        let entry = FileEntry {
            id: new_id,
            language,
            revision,
            source_identity: ContentIdentity::of(source),
            symbols,
            name_arena,
            state: FileState::Indexed,
        };
        let file_id = u32::try_from(entry.id).expect("file id fits u32");
        let references: Vec<(u32, IndexRef)> = entry
            .symbols
            .iter()
            .enumerate()
            .map(|(index, symbol)| {
                (
                    hash_name(symbol.name(&entry.name_arena)),
                    IndexRef {
                        file_id,
                        symbol_index: index as u32,
                    },
                )
            })
            .collect();
        let count = entry.symbols.len();
        self.files.insert(path, entry);
        for (hash, reference) in references {
            self.names
                .push(hash, reference, &|value| reference_hash(&self.files, value));
        }
        if was_rejected {
            self.rejected_files = self.rejected_files.saturating_sub(1);
        }
        self.retained_bytes = projected;
        self.declarations = new_total;
        self.revision = workspace_revision;
        Ok(IndexOutcome::Indexed {
            revision,
            declarations: count,
        })
    }

    /// Whether the path currently holds an accepted index whose source
    /// identity matches `source`. Used by adapters to avoid a second path map.
    /// Stable source-content fingerprint used as source-integrity evidence
    /// independent of parser-cache retention.
    #[must_use]
    pub fn source_identity(source: &str) -> u128 {
        ContentIdentity::of(source)
    }

    #[must_use]
    pub fn source_matches(&self, path: &str, source: &str) -> bool {
        let Ok(path) = WorkspacePath::new(path) else {
            return false;
        };
        self.files.get(&path).is_some_and(|entry| {
            matches!(entry.state, FileState::Indexed)
                && entry.source_identity == ContentIdentity::of(source)
        })
    }

    pub fn clear(&mut self) -> Result<(), WorkspaceError> {
        let next_revision = self.next_revision()?;
        self.files.clear();
        self.names.clear();
        self.rejected_at_file_limit = 0;
        self.rejected_files = 0;
        self.retained_bytes = 0;
        self.declarations = 0;
        self.revision = next_revision;
        Ok(())
    }

    fn install_rejected(
        &mut self,
        path: WorkspacePath,
        id: u64,
        language: Language,
        revision: FileRevision,
        workspace_revision: WorkspaceRevision,
        reason: IndexRejection,
    ) -> Result<(), WorkspaceError> {
        let projected = self.projected_retained_bytes(&path, None, "");
        let previous_symbols = self.files.get(&path).map_or(0, |entry| entry.symbols.len());
        let was_rejected = self
            .files
            .get(&path)
            .is_some_and(|entry| matches!(entry.state, FileState::Rejected(_)));
        self.remove_name_refs(&path);
        let entry = FileEntry {
            id,
            language,
            revision,
            source_identity: 0,
            symbols: Symbols::empty(),
            name_arena: Box::from(""),
            state: FileState::Rejected(reason),
        };
        self.files.insert(path, entry);
        if !was_rejected {
            self.rejected_files = self.rejected_files.saturating_add(1);
        }
        self.retained_bytes = projected;
        self.declarations = self.declarations.saturating_sub(previous_symbols);
        self.revision = workspace_revision;
        Ok(())
    }

    fn remove_name_refs(&mut self, path: &WorkspacePath) {
        let Some(entry) = self.files.get(path) else {
            return;
        };
        let file_id = u32::try_from(entry.id).expect("file id fits u32");
        let mut hashes = BTreeSet::new();
        for symbol in &entry.symbols {
            hashes.insert(hash_name(symbol.name(&entry.name_arena)));
        }
        for hash in hashes {
            self.names
                .remove_file(hash, file_id, &|value| reference_hash(&self.files, value));
        }
    }

    fn name_refs(&self, name: &str) -> Vec<IndexRef> {
        let mut refs = Vec::new();
        self.names.copy_refs(hash_name(name), &mut refs, &|value| {
            reference_hash(&self.files, value)
        });
        refs.retain(|reference| self.reference_name(*reference) == Some(name));
        refs
    }

    fn reference_name(&self, reference: IndexRef) -> Option<&str> {
        let entry = self.files.entry_by_id(u64::from(reference.file_id))?;
        entry.symbol_name(reference.symbol_index as usize)
    }

    fn projected_retained_bytes(
        &self,
        replaced_path: &WorkspacePath,
        new_symbols: Option<&Symbols>,
        new_name_arena: &str,
    ) -> usize {
        let old_entry = self.files.get(replaced_path);
        let old_file_bytes = old_entry.map_or(0, |entry| file_logical_bytes(replaced_path, entry));
        let new_file_bytes = path_storage_bytes(replaced_path.as_str())
            .saturating_add(std::mem::size_of::<FileEntry>())
            .saturating_add(new_symbols.map_or(0, |symbols| symbols.byte_capacity()))
            .saturating_add(new_name_arena.len().saturating_mul(2));
        let mut old_counts = BTreeMap::<u32, usize>::new();
        if let Some(entry) = old_entry {
            for symbol in &entry.symbols {
                let key = hash_name(symbol.name(&entry.name_arena));
                *old_counts.entry(key).or_default() += 1;
            }
        }
        let mut new_counts = BTreeMap::<u32, usize>::new();
        if let Some(new_symbols) = new_symbols {
            for symbol in new_symbols {
                let name = new_symbol_name(symbol, new_name_arena);
                let key = hash_name(name);
                *new_counts.entry(key).or_default() += 1;
            }
        }
        let mut hashes = BTreeSet::new();
        hashes.extend(old_counts.keys().copied());
        hashes.extend(new_counts.keys().copied());
        let mut bucket_delta = 0isize;
        for hash in hashes {
            let old_total = self
                .names
                .len(hash, &|value| reference_hash(&self.files, value));
            let old_count = old_counts.get(&hash).copied().unwrap_or(0);
            let new_count = new_counts.get(&hash).copied().unwrap_or(0);
            let new_total = old_total
                .saturating_sub(old_count)
                .saturating_add(new_count);
            let old_multi = old_total > 1;
            let new_multi = new_total > 1;
            let old_bytes = bucket_bytes(hash, old_total, old_multi, &self.names);
            let new_bytes = bucket_bytes(hash, new_total, new_multi, &self.names);
            bucket_delta += new_bytes as isize - old_bytes as isize;
        }
        let projected = self.retained_bytes as i128 - old_file_bytes as i128
            + new_file_bytes as i128
            + bucket_delta as i128;
        usize::try_from(projected.max(0)).unwrap_or(usize::MAX)
    }

    fn declaration_count(&self) -> usize {
        self.declarations
    }

    fn retained_logical_bytes(&self) -> usize {
        self.retained_bytes
    }

    fn next_revision(&self) -> Result<WorkspaceRevision, WorkspaceError> {
        self.revision
            .0
            .checked_add(1)
            .map(WorkspaceRevision)
            .ok_or(WorkspaceError::RevisionExhausted)
    }
}

fn reference_hash(files: &WorkspaceFiles, reference: IndexRef) -> u32 {
    files
        .entry_by_id(u64::from(reference.file_id))
        .and_then(|entry| entry.symbol_name(reference.symbol_index as usize))
        .map(hash_name)
        .unwrap_or(0)
}

fn new_symbol_name<'a>(symbol: SymbolRef<'_>, arena: &'a str) -> &'a str {
    symbol.name(arena)
}

pub fn detect_language(path: &str) -> Result<Language, WorkspaceError> {
    let path = WorkspacePath::new(path)?;
    let extension = path
        .as_str()
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .ok_or_else(|| WorkspaceError::UnknownExtension(path.as_str().to_owned()))?;
    match extension.as_str() {
        "c" => Ok(Language::C),
        "cc" | "cpp" | "cxx" => Ok(Language::Cpp),
        "cs" => Ok(Language::CSharp),
        "go" => Ok(Language::Go),
        "java" => Ok(Language::Java),
        "js" | "jsx" | "mjs" | "cjs" => Ok(Language::JavaScript),
        "py" => Ok(Language::Python),
        "rs" => Ok(Language::Rust),
        "ts" | "tsx" | "mts" | "cts" => Ok(Language::TypeScript),
        "vue" => Ok(Language::Vue),
        "svelte" => Ok(Language::Svelte),
        "h" => Err(WorkspaceError::AmbiguousHeader(path.as_str().to_owned())),
        _ => Err(WorkspaceError::UnknownExtension(path.as_str().to_owned())),
    }
}
