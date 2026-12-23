use std::collections::{BTreeMap, BTreeSet};

mod query;

use crate::language::Language;
use crate::outline::Declaration;

use crate::application::types::{
    AppSymbolKind, ByteRange, EvidenceLevel, language_id, truncate_utf8,
};

use super::types::{
    FileRevision, IndexLimits, IndexOutcome, IndexRejection, IndexStats, LookupCoverage,
    LookupResult, ScopeFrame, SymbolCandidate, WorkspaceContext, WorkspaceError, WorkspacePath,
    WorkspaceRevision, WorkspaceRoot,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ContentIdentity {
    len: usize,
    fnv1a_64: u64,
}

impl ContentIdentity {
    fn of(source: &str) -> Self {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        for byte in source.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        Self {
            len: source.len(),
            fnv1a_64: hash,
        }
    }
}

#[derive(Clone, Debug)]
struct IndexedDeclaration {
    kind: AppSymbolKind,
    name: String,
    declaration_range: ByteRange,
    signature_range: ByteRange,
    parent_scope_index: Option<u32>,
    own_scope_index: Option<u32>,
}

#[derive(Clone, Debug)]
enum FileState {
    Indexed,
    Rejected(IndexRejection),
}

#[derive(Clone, Debug)]
struct FileEntry {
    id: u64,
    language: Language,
    revision: FileRevision,
    source_identity: Option<ContentIdentity>,
    symbols: Vec<IndexedDeclaration>,
    state: FileState,
}

#[derive(Clone, Copy, Debug)]
struct IndexRef {
    file_id: u64,
    revision: FileRevision,
    symbol_index: usize,
}

/// Request-driven declaration index. The source is borrowed only during update;
/// the index stores declaration data, not source contents, trees, or sessions.
pub struct WorkspaceIndex {
    root: WorkspaceRoot,
    limits: IndexLimits,
    files: BTreeMap<WorkspacePath, FileEntry>,
    paths_by_id: BTreeMap<u64, WorkspacePath>,
    names: BTreeMap<String, Vec<IndexRef>>,
    next_file_id: u64,
    revision: WorkspaceRevision,
    rejected_at_file_limit: u64,
}

impl WorkspaceIndex {
    #[must_use]
    pub fn new(root: WorkspaceRoot, limits: IndexLimits) -> Self {
        Self {
            root,
            limits,
            files: BTreeMap::new(),
            paths_by_id: BTreeMap::new(),
            names: BTreeMap::new(),
            next_file_id: 1,
            revision: WorkspaceRevision(0),
            rejected_at_file_limit: 0,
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

    /// Detect a language from a normalized path extension, then register source.
    pub fn upsert_path(
        &mut self,
        path: &str,
        source: &str,
    ) -> Result<IndexOutcome, WorkspaceError> {
        let language = detect_language(path)?;
        self.upsert(path, language, source)
    }

    /// Explicitly register/update one source. Rejected updates remove prior facts
    /// for that path and remain visible in workspace coverage.
    pub fn upsert(
        &mut self,
        path: &str,
        language: Language,
        source: &str,
    ) -> Result<IndexOutcome, WorkspaceError> {
        self.upsert_internal(path, language, source, None)
    }

    /// Register/update one source using an already parsed outline.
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
        let file_id = self.files.get(&path).map(|entry| entry.id);
        let revision = match self.files.get(&path) {
            Some(entry) => entry
                .revision
                .0
                .checked_add(1)
                .map(FileRevision)
                .ok_or(WorkspaceError::RevisionExhausted)?,
            None => FileRevision(1),
        };
        let new_id = if let Some(id) = file_id {
            id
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

        let mut symbols = Vec::with_capacity(parsed.declarations.len());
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
            symbols.push(index_declaration(*declaration, name));
        }

        let previous_symbols = self.files.get(&path).map_or(0, |entry| entry.symbols.len());
        let new_total = self
            .declaration_count()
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
        let projected = self.projected_retained_bytes(&path, &symbols);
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
            state: FileState::Indexed,
        };
        for (symbol_index, symbol) in entry.symbols.iter().enumerate() {
            self.names
                .entry(symbol.name.clone())
                .or_default()
                .push(IndexRef {
                    file_id: new_id,
                    revision,
                    symbol_index,
                });
        }
        let count = entry.symbols.len();
        self.files.insert(path, entry);
        self.revision = workspace_revision;
        Ok(IndexOutcome::Indexed {
            revision,
            declarations: count,
        })
    }

    /// Drop every indexed declaration/path and reset incomplete-registration
    /// accounting. The workspace revision still advances monotonically.
    pub fn clear(&mut self) -> Result<(), WorkspaceError> {
        let next_revision = self.next_revision()?;
        self.files.clear();
        self.paths_by_id.clear();
        self.names.clear();
        self.rejected_at_file_limit = 0;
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
        self.remove_name_refs(&path);
        let entry = FileEntry {
            id,
            language,
            revision,
            source_identity: None,
            symbols: Vec::new(),
            state: FileState::Rejected(reason),
        };
        self.paths_by_id.insert(id, path.clone());
        self.files.insert(path, entry);
        self.revision = workspace_revision;
        Ok(())
    }

    fn remove_name_refs(&mut self, path: &WorkspacePath) {
        let Some(entry) = self.files.get(path) else {
            return;
        };
        let file_id = entry.id;
        let names: BTreeSet<&str> = entry
            .symbols
            .iter()
            .map(|symbol| symbol.name.as_str())
            .collect();
        for name in names {
            if let Some(refs) = self.names.get_mut(name) {
                refs.retain(|reference| reference.file_id != file_id);
                if refs.is_empty() {
                    self.names.remove(name);
                }
            }
        }
    }

    fn declaration_count(&self) -> usize {
        self.files.values().map(|entry| entry.symbols.len()).sum()
    }

    fn projected_retained_bytes(
        &self,
        replaced_path: &WorkspacePath,
        new_symbols: &[IndexedDeclaration],
    ) -> usize {
        let replaced_id = self.files.get(replaced_path).map(|entry| entry.id);
        let file_bytes = self
            .files
            .iter()
            .filter(|(path, _)| *path != replaced_path)
            .fold(0usize, |total, (path, entry)| {
                total
                    .saturating_add(file_logical_bytes(path.as_str(), &entry.symbols))
                    .saturating_add(std::mem::size_of::<FileEntry>())
                    .saturating_add(
                        entry
                            .symbols
                            .len()
                            .saturating_mul(std::mem::size_of::<IndexRef>()),
                    )
            })
            .saturating_add(file_logical_bytes(replaced_path.as_str(), new_symbols))
            .saturating_add(std::mem::size_of::<FileEntry>())
            .saturating_add(
                new_symbols
                    .len()
                    .saturating_mul(std::mem::size_of::<IndexRef>()),
            );

        let mut name_counts = BTreeMap::<&str, usize>::new();
        for (name, references) in &self.names {
            let retained = references
                .iter()
                .filter(|reference| Some(reference.file_id) != replaced_id)
                .count();
            if retained > 0 {
                name_counts.insert(name.as_str(), retained);
            }
        }
        for symbol in new_symbols {
            *name_counts.entry(symbol.name.as_str()).or_default() += 1;
        }
        name_counts
            .into_iter()
            .fold(file_bytes, |total, (name, count)| {
                total
                    .saturating_add(name.len())
                    .saturating_add(count.saturating_mul(std::mem::size_of::<IndexRef>()))
            })
    }

    fn retained_logical_bytes(&self) -> usize {
        self.files
            .iter()
            .fold(0usize, |total, (path, entry)| {
                total
                    .saturating_add(file_logical_bytes(path.as_str(), &entry.symbols))
                    .saturating_add(std::mem::size_of::<FileEntry>())
                    .saturating_add(
                        entry
                            .symbols
                            .len()
                            .saturating_mul(std::mem::size_of::<IndexRef>()),
                    )
            })
            .saturating_add(self.names.iter().fold(0usize, |total, (name, refs)| {
                total
                    .saturating_add(name.len())
                    .saturating_add(refs.len().saturating_mul(std::mem::size_of::<IndexRef>()))
            }))
    }

    fn next_revision(&self) -> Result<WorkspaceRevision, WorkspaceError> {
        self.revision
            .0
            .checked_add(1)
            .map(WorkspaceRevision)
            .ok_or(WorkspaceError::RevisionExhausted)
    }
}

fn file_logical_bytes(path: &str, symbols: &[IndexedDeclaration]) -> usize {
    let names = symbols.iter().fold(0usize, |total, symbol| {
        total
            .saturating_add(symbol.name.len())
            .saturating_add(std::mem::size_of::<IndexedDeclaration>())
    });
    path.len().saturating_mul(2).saturating_add(names)
}

fn index_declaration(declaration: Declaration, name: &str) -> IndexedDeclaration {
    IndexedDeclaration {
        kind: AppSymbolKind::from(declaration.kind),
        name: name.to_owned(),
        declaration_range: ByteRange {
            start: declaration.range.start(),
            end: declaration.range.end(),
        },
        signature_range: ByteRange {
            start: declaration.signature.start(),
            end: declaration.signature.end(),
        },
        parent_scope_index: declaration.parent_scope.map(|scope| scope.index()),
        own_scope_index: declaration.own_scope.map(|scope| scope.index()),
    }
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
