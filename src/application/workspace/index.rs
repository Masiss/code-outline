use std::collections::{BTreeMap, BTreeSet};

mod query;
mod storage;

use crate::application::types::{
    AppSymbolKind, ByteRange, EvidenceLevel, language_id, truncate_utf8,
};
use crate::language::Language;

use super::types::{
    FileRevision, IndexLimits, IndexOutcome, IndexRejection, IndexStats, LookupCoverage,
    LookupResult, ScopeFrame, SymbolCandidate, WorkspaceContext, WorkspaceError, WorkspacePath,
    WorkspaceRevision, WorkspaceRoot,
};

use storage::{
    FileEntry, IndexRef, IndexedDeclaration, NameIndex, bucket_bytes, file_logical_bytes, hash_name,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ContentIdentity {
    len: usize,
    content_hash: u64,
}

impl ContentIdentity {
    fn of(source: &str) -> Self {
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
        Self {
            len: source.len(),
            content_hash: hash ^ (hash >> 33),
        }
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
    files: BTreeMap<WorkspacePath, FileEntry>,
    paths_by_id: BTreeMap<u64, WorkspacePath>,
    names: NameIndex,
    next_file_id: u64,
    revision: WorkspaceRevision,
    rejected_at_file_limit: u64,
    retained_bytes: usize,
    declarations: usize,
}

impl WorkspaceIndex {
    #[must_use]
    pub fn new(root: WorkspaceRoot, limits: IndexLimits) -> Self {
        Self {
            root,
            limits,
            files: BTreeMap::new(),
            paths_by_id: BTreeMap::new(),
            names: NameIndex::new(),
            next_file_id: 1,
            revision: WorkspaceRevision(0),
            rejected_at_file_limit: 0,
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
                            && symbol.name(entry) == name
                    })
            {
                if let Some(entry) = self.files.get_mut(&path) {
                    entry.revision = revision;
                    entry.source_identity = Some(ContentIdentity::of(source));
                    entry.state = FileState::Indexed;
                }
                self.revision = workspace_revision;
                return Ok(IndexOutcome::Indexed {
                    revision,
                    declarations: previous,
                });
            }
        }

        let mut symbols = Vec::with_capacity(parsed.declarations.len());
        let arena_capacity: usize = parsed
            .declarations
            .iter()
            .filter_map(|declaration| declaration.name.text(source))
            .map(str::len)
            .sum();
        let mut name_arena = String::with_capacity(arena_capacity);
        for declaration in &parsed.declarations {
            let Some(name) = declaration.name.text(source) else {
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
            };
            if name.len() > self.limits.max_name_bytes {
                self.install_rejected(
                    path,
                    new_id,
                    language,
                    revision,
                    workspace_revision,
                    IndexRejection::NameLimit,
                )?;
                return Ok(IndexOutcome::Rejected {
                    revision: Some(revision),
                    reason: IndexRejection::NameLimit,
                });
            }
            let Ok(name_offset) = u32::try_from(name_arena.len()) else {
                self.install_rejected(
                    path,
                    new_id,
                    language,
                    revision,
                    workspace_revision,
                    IndexRejection::NameLimit,
                )?;
                return Ok(IndexOutcome::Rejected {
                    revision: Some(revision),
                    reason: IndexRejection::NameLimit,
                });
            };
            let Some(symbol) = IndexedDeclaration::new(*declaration, name, name_offset) else {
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
            };
            name_arena.push_str(name);
            symbols.push(symbol);
        }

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
        let projected = self.projected_retained_bytes(&path, &symbols, &name_arena);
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

        self.remove_name_refs(&path);
        self.paths_by_id.insert(new_id, path.clone());
        let entry = FileEntry {
            id: new_id,
            language,
            revision,
            source_identity: Some(ContentIdentity::of(source)),
            symbols,
            name_arena,
            state: FileState::Indexed,
        };
        let references: Vec<(u32, IndexRef)> = entry
            .symbols
            .iter()
            .enumerate()
            .map(|(index, symbol)| {
                let file_id = u32::try_from(entry.id).expect("file id fits u32");
                (
                    hash_name(symbol.name(&entry)),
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
            self.names.push(hash, reference);
        }
        self.retained_bytes = projected;
        self.declarations = new_total;
        self.revision = workspace_revision;
        Ok(IndexOutcome::Indexed {
            revision,
            declarations: count,
        })
    }

    pub fn clear(&mut self) -> Result<(), WorkspaceError> {
        let next_revision = self.next_revision()?;
        self.files.clear();
        self.paths_by_id.clear();
        self.names.clear();
        self.rejected_at_file_limit = 0;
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
        let projected = self.projected_retained_bytes(&path, &[], "");
        let previous_symbols = self.files.get(&path).map_or(0, |entry| entry.symbols.len());
        self.remove_name_refs(&path);
        let entry = FileEntry {
            id,
            language,
            revision,
            source_identity: None,
            symbols: Vec::new(),
            name_arena: String::new(),
            state: FileState::Rejected(reason),
        };
        self.paths_by_id.insert(id, path.clone());
        self.files.insert(path, entry);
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
            hashes.insert(hash_name(symbol.name(entry)));
        }
        for hash in hashes {
            self.names.remove_file(hash, file_id);
        }
    }

    fn name_refs(&self, name: &str) -> Vec<IndexRef> {
        let mut refs = Vec::new();
        self.names.copy_refs(hash_name(name), &mut refs);
        refs.retain(|reference| self.reference_name(*reference) == Some(name));
        refs
    }

    fn reference_name(&self, reference: IndexRef) -> Option<&str> {
        let path = self.paths_by_id.get(&u64::from(reference.file_id))?;
        let entry = self.files.get(path)?;
        entry.symbol_name(reference.symbol_index as usize)
    }

    fn projected_retained_bytes(
        &self,
        replaced_path: &WorkspacePath,
        new_symbols: &[IndexedDeclaration],
        new_name_arena: &str,
    ) -> usize {
        let old_entry = self.files.get(replaced_path);
        let old_file_bytes = old_entry.map_or(0, |entry| {
            file_logical_bytes(replaced_path, entry).saturating_add(
                entry
                    .symbols
                    .len()
                    .saturating_mul(std::mem::size_of::<IndexRef>()),
            )
        });
        let new_file_bytes = replaced_path
            .as_str()
            .len()
            .saturating_mul(2)
            .saturating_add(std::mem::size_of::<FileEntry>())
            .saturating_add(
                new_symbols
                    .len()
                    .saturating_mul(std::mem::size_of::<IndexedDeclaration>()),
            )
            .saturating_add(
                new_symbols
                    .len()
                    .saturating_mul(std::mem::size_of::<IndexRef>()),
            )
            .saturating_add(new_name_arena.len().saturating_mul(2));
        let mut old_counts = BTreeMap::<u32, usize>::new();
        if let Some(entry) = old_entry {
            for symbol in &entry.symbols {
                *old_counts.entry(hash_name(symbol.name(entry))).or_default() += 1;
            }
        }
        let mut new_counts = BTreeMap::<u32, usize>::new();
        for symbol in new_symbols {
            let name = new_symbol_name(symbol, new_name_arena);
            *new_counts.entry(hash_name(name)).or_default() += 1;
        }
        let mut hashes = BTreeSet::new();
        hashes.extend(old_counts.keys().copied());
        hashes.extend(new_counts.keys().copied());
        let mut bucket_delta = 0isize;
        for hash in hashes {
            let old_total = self.names.len(hash);
            let old_count = old_counts.get(&hash).copied().unwrap_or(0);
            let new_count = new_counts.get(&hash).copied().unwrap_or(0);
            let new_total = old_total
                .saturating_sub(old_count)
                .saturating_add(new_count);
            let old_multi = self.names.is_multi(hash);
            let new_multi = if old_total == 0 {
                new_total > 1
            } else {
                old_multi || new_total > 1
            };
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

fn new_symbol_name<'a>(symbol: &IndexedDeclaration, arena: &'a str) -> &'a str {
    let start = symbol.name_offset() as usize;
    let end = start.saturating_add(symbol.name_len() as usize);
    arena.get(start..end).unwrap_or("")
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
