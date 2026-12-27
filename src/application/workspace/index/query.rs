use super::storage::{IndexRef, SymbolRef, path_storage_bytes};
use super::*;
use crate::application::workspace::types::{
    QualifiedCandidate, QualifiedLookupResult, QualifiedMatchKind, QualifiedSyntaxIssue,
};

impl WorkspaceIndex {
    pub fn remove(&mut self, path: &str) -> Result<bool, WorkspaceError> {
        let path = WorkspacePath::new(path)?;
        if !self.files.contains_key(&path) {
            return Ok(false);
        }
        let next_revision = self.next_revision()?;
        let projected = self.projected_retained_bytes(&path, None, "");
        let removed_symbols = self.files.get(&path).map_or(0, |entry| entry.symbols.len());
        self.remove_name_refs(&path);
        let was_rejected = self
            .files
            .get(&path)
            .is_some_and(|entry| matches!(entry.state, FileState::Rejected(_)));
        if self.files.remove(&path).is_some() {
            if was_rejected {
                self.rejected_files = self.rejected_files.saturating_sub(1);
            }
            self.retained_bytes = projected
                .saturating_sub(path_storage_bytes(path.as_str()))
                .saturating_sub(std::mem::size_of::<FileEntry>());
            self.declarations = self.declarations.saturating_sub(removed_symbols);
        }
        self.revision = next_revision;
        Ok(true)
    }

    #[must_use]
    pub fn rejection_reason(&self, path: &str) -> Option<IndexRejection> {
        let path = WorkspacePath::new(path).ok()?;
        let entry = self.files.get(&path)?;
        match entry.state {
            FileState::Indexed => None,
            FileState::Rejected(reason) => Some(reason),
        }
    }

    #[must_use]
    pub fn file_revision(&self, path: &str) -> Option<FileRevision> {
        let path = WorkspacePath::new(path).ok()?;
        self.files.get(&path).map(|entry| entry.revision)
    }

    /// Explicit bounded view of known rejected paths/reasons for progressive
    /// coverage reporting; paths are sorted for deterministic output.
    #[must_use]
    pub fn unindexed_files(&self, limit: usize) -> (Vec<UnindexedFile>, bool) {
        let mut files = Vec::new();
        self.files.visit_entries(|path, entry| {
            if let FileState::Rejected(reason) = entry.state
                && let Ok(path) = WorkspacePath::new(path)
            {
                files.push(UnindexedFile { path, reason });
            }
        });
        files.sort_by(|left, right| left.path.cmp(&right.path));
        let truncated = files.len() > limit;
        files.truncate(limit);
        (files, truncated)
    }

    #[must_use]
    pub fn lookup(&self, name: &str) -> LookupResult {
        self.lookup_in_path(name, None)
    }

    /// Declaration lookup constrained before sorting/truncation. `path_filter`
    /// is an exact normalized workspace path; filtering at match time prevents
    /// valid in-path candidates being lost to an earlier global limit.
    #[must_use]
    pub fn lookup_in_path(&self, name: &str, path_filter: Option<&str>) -> LookupResult {
        let query_truncated = name.len() > self.limits.max_name_bytes;
        let query = if query_truncated {
            truncate_utf8(name, self.limits.max_name_bytes).0
        } else {
            name.to_owned()
        };
        let mut refs = if query_truncated {
            Vec::new()
        } else {
            self.refs_for_name(name, path_filter)
        };
        let compare = |left: &IndexRef, right: &IndexRef| {
            let left_path = self.files.path_of_id(u64::from(left.file_id));
            let right_path = self.files.path_of_id(u64::from(right.file_id));
            left_path
                .cmp(&right_path)
                .then_with(|| left.symbol_index.cmp(&right.symbol_index))
        };
        let truncated = refs.len() > self.limits.max_results;
        if self.limits.max_results == 0 {
            refs.clear();
        } else if truncated {
            let limit = self.limits.max_results;
            refs.select_nth_unstable_by(limit, compare);
            refs.truncate(limit);
            refs.sort_unstable_by(compare);
        } else {
            refs.sort_unstable_by(compare);
        }
        let candidates = refs
            .into_iter()
            .filter_map(|reference| self.candidate(reference))
            .collect();
        LookupResult {
            query,
            query_truncated,
            workspace_revision: self.revision,
            candidates,
            truncated,
            coverage: self.coverage(),
        }
    }

    /// Canonical declaration query. Unqualified names preserve the existing
    /// exact `lookup` behavior. Qualified names match the final segment against
    /// the index and use recorded enclosing declaration chains as candidate
    /// evidence; they never resolve modules, imports, or semantic symbols.
    #[must_use]
    pub fn lookup_query(&self, name: &str) -> QualifiedLookupResult {
        self.lookup_query_in_path(name, None)
    }

    #[must_use]
    pub fn lookup_query_in_path(
        &self,
        name: &str,
        path_filter: Option<&str>,
    ) -> QualifiedLookupResult {
        let parsed = ParsedQuery::parse(name);
        if !parsed.qualified {
            let lookup = self.lookup_in_path(name, path_filter);
            return QualifiedLookupResult {
                query: lookup.query,
                query_truncated: lookup.query_truncated,
                workspace_revision: lookup.workspace_revision,
                qualified: false,
                syntax_issue: None,
                candidates: lookup
                    .candidates
                    .into_iter()
                    .map(|candidate| QualifiedCandidate {
                        candidate,
                        match_kind: None,
                    })
                    .collect(),
                truncated: lookup.truncated,
                coverage: lookup.coverage,
            };
        }
        let query_truncated = name.len() > self.limits.max_name_bytes;
        let query = if query_truncated {
            truncate_utf8(name, self.limits.max_name_bytes).0
        } else {
            name.to_owned()
        };
        if query_truncated {
            return QualifiedLookupResult {
                query,
                query_truncated,
                workspace_revision: self.revision,
                qualified: true,
                syntax_issue: None,
                candidates: Vec::new(),
                truncated: false,
                coverage: self.coverage(),
            };
        }
        if parsed.issue.is_some() {
            return QualifiedLookupResult {
                query,
                query_truncated,
                workspace_revision: self.revision,
                qualified: true,
                syntax_issue: parsed.issue,
                candidates: Vec::new(),
                truncated: false,
                coverage: self.coverage(),
            };
        }
        let Some(separator) = parsed.separator else {
            return QualifiedLookupResult {
                query,
                query_truncated,
                workspace_revision: self.revision,
                qualified: true,
                syntax_issue: Some(QualifiedSyntaxIssue::MixedSeparators),
                candidates: Vec::new(),
                truncated: false,
                coverage: self.coverage(),
            };
        };
        let Some(last) = parsed.segments.last() else {
            return QualifiedLookupResult {
                query,
                query_truncated,
                workspace_revision: self.revision,
                qualified: true,
                syntax_issue: Some(QualifiedSyntaxIssue::EmptySegment),
                candidates: Vec::new(),
                truncated: false,
                coverage: self.coverage(),
            };
        };
        let qualifier = &parsed.segments[..parsed.segments.len() - 1];
        let refs = self.refs_for_name(last, path_filter);
        let limit = self.limits.max_results;
        let mut matched: Vec<(IndexRef, QualifiedMatchKind)> = Vec::new();
        let mut fallback: Vec<(IndexRef, QualifiedMatchKind)> = Vec::new();
        let mut matched_count = 0usize;
        let mut fallback_count = 0usize;
        for reference in refs {
            let Some(entry) = self.files.entry_by_id(u64::from(reference.file_id)) else {
                continue;
            };
            let Some(symbol) = entry.symbols.get(reference.symbol_index as usize) else {
                continue;
            };
            if !supports_qualified_separator(entry.language, separator) {
                fallback_count += 1;
                if matched_count == 0 {
                    push_bounded_ref(
                        &mut fallback,
                        reference,
                        QualifiedMatchKind::BareFallback,
                        limit,
                        self,
                    );
                }
                continue;
            }
            let (chain, chain_truncated) = if symbol.parent_scope_index().is_some() {
                enclosing_chain_names(entry, symbol, self.limits.max_scope_depth)
            } else {
                (Vec::new(), false)
            };
            let match_kind =
                if !chain_truncated && chain.len() == qualifier.len() && chain == qualifier {
                    Some(QualifiedMatchKind::Exact)
                } else if chain.len() >= qualifier.len()
                    && chain[chain.len() - qualifier.len()..] == *qualifier
                {
                    Some(QualifiedMatchKind::Suffix)
                } else {
                    None
                };
            match match_kind {
                Some(match_kind) => {
                    matched_count += 1;
                    push_bounded_ref(&mut matched, reference, match_kind, limit, self);
                }
                None => {
                    fallback_count += 1;
                    if matched_count == 0 {
                        push_bounded_ref(
                            &mut fallback,
                            reference,
                            QualifiedMatchKind::BareFallback,
                            limit,
                            self,
                        );
                    }
                }
            }
        }
        let (selected, truncated) = if matched_count > 0 {
            let truncated = matched_count > matched.len();
            (matched, truncated)
        } else {
            let truncated = fallback_count > fallback.len();
            (fallback, truncated)
        };
        let candidates: Vec<QualifiedCandidate> = selected
            .into_iter()
            .filter_map(|(reference, match_kind)| {
                Some(QualifiedCandidate {
                    candidate: self.candidate(reference)?,
                    match_kind: Some(match_kind),
                })
            })
            .collect();
        let truncated = truncated && candidates.len() == limit;
        QualifiedLookupResult {
            query,
            query_truncated,
            workspace_revision: self.revision,
            qualified: true,
            syntax_issue: None,
            candidates,
            truncated,
            coverage: self.coverage(),
        }
    }

    pub fn context(
        &self,
        candidate: &SymbolCandidate,
        source: &str,
    ) -> Result<WorkspaceContext, WorkspaceError> {
        if source.len() > self.limits.max_source_bytes_per_file {
            return Err(WorkspaceError::SourceTooLarge {
                actual: source.len(),
                max: self.limits.max_source_bytes_per_file,
            });
        }
        let path = WorkspacePath::new(candidate.path.as_str())?;
        let entry = self
            .files
            .get(&path)
            .ok_or(WorkspaceError::StaleCandidate)?;
        if entry.id != candidate.file_id
            || entry.revision != candidate.file_revision
            || candidate.symbol_index >= entry.symbols.len()
            || !matches!(entry.state, FileState::Indexed)
        {
            return Err(WorkspaceError::StaleCandidate);
        }
        let reference = IndexRef {
            file_id: u32::try_from(candidate.file_id)
                .map_err(|_| WorkspaceError::StaleCandidate)?,
            symbol_index: u32::try_from(candidate.symbol_index)
                .map_err(|_| WorkspaceError::StaleCandidate)?,
        };
        let canonical = self
            .candidate(reference)
            .ok_or(WorkspaceError::StaleCandidate)?;
        if canonical != *candidate {
            return Err(WorkspaceError::StaleCandidate);
        }
        if entry.source_identity != ContentIdentity::of(source) {
            return Err(WorkspaceError::SourceMismatch);
        }
        let symbol = entry
            .symbols
            .get(candidate.symbol_index)
            .ok_or(WorkspaceError::StaleCandidate)?;
        let signature = symbol
            .signature_range()
            .span()
            .end
            .try_into()
            .ok()
            .and_then(|end: usize| {
                let start: usize = symbol.signature_range().start.try_into().ok()?;
                source.get(start..end)
            })
            .ok_or(WorkspaceError::SourceMismatch)?;
        let (signature_excerpt, signature_truncated) =
            truncate_utf8(signature, self.limits.max_context_bytes);
        let mut scopes = Vec::new();
        let mut scope_index = symbol.parent_scope_index();
        let mut scope_path_truncated = false;
        while let Some(index) = scope_index {
            if scopes.len() >= self.limits.max_scope_depth {
                scope_path_truncated = true;
                break;
            }
            let Some(parent) = entry.symbols.get(index as usize) else {
                break;
            };
            scopes.push(ScopeFrame {
                kind: parent.kind(),
                name: parent.name(&entry.name_arena).to_owned(),
                range: parent.declaration_range(),
            });
            scope_index = parent.parent_scope_index();
        }
        scopes.reverse();
        Ok(WorkspaceContext {
            candidate: canonical,
            signature_excerpt,
            signature_truncated,
            enclosing_scopes: scopes,
            scope_path_truncated,
        })
    }

    fn refs_for_name(&self, name: &str, path_filter: Option<&str>) -> Vec<IndexRef> {
        let Some(filter) = path_filter else {
            return self.name_refs(name);
        };
        let Ok(path) = WorkspacePath::new(filter) else {
            return Vec::new();
        };
        let Some(entry) = self.files.get(&path) else {
            return Vec::new();
        };
        let Ok(file_id) = u32::try_from(entry.id) else {
            return Vec::new();
        };
        entry
            .symbols
            .iter()
            .enumerate()
            .filter(|(_, symbol)| symbol.name(&entry.name_arena) == name)
            .filter_map(|(symbol_index, _)| {
                u32::try_from(symbol_index)
                    .ok()
                    .map(|symbol_index| IndexRef {
                        file_id,
                        symbol_index,
                    })
            })
            .collect()
    }

    #[must_use]
    pub fn stats(&self) -> IndexStats {
        let rejected_files = self.rejected_files;
        IndexStats {
            workspace_revision: self.revision,
            registered_files: self.files.len(),
            indexed_files: self.files.len().saturating_sub(rejected_files),
            rejected_files,
            declarations: self.declaration_count(),
            retained_logical_bytes: self.retained_logical_bytes(),
            rejected_registrations_at_file_limit: self.rejected_at_file_limit,
        }
    }

    fn candidate(&self, reference: IndexRef) -> Option<SymbolCandidate> {
        let path = WorkspacePath::new(self.files.path_of_id(u64::from(reference.file_id))?).ok()?;
        let entry = self.files.entry_by_id(u64::from(reference.file_id))?;
        if !matches!(entry.state, FileState::Indexed) {
            return None;
        }
        let symbol = entry.symbols.get(reference.symbol_index as usize)?;
        Some(SymbolCandidate {
            path,
            file_revision: entry.revision,
            language_id: language_id(entry.language),
            evidence: EvidenceLevel::Candidate,
            kind: symbol.kind(),
            name: symbol.name(&entry.name_arena).to_owned(),
            declaration_range: symbol.declaration_range(),
            signature_range: symbol.signature_range(),
            parent_scope_index: symbol.parent_scope_index(),
            own_scope_index: symbol.own_scope_index(),
            file_id: entry.id,
            symbol_index: reference.symbol_index as usize,
        })
    }

    fn coverage(&self) -> LookupCoverage {
        let rejected_files = self.rejected_files;
        LookupCoverage {
            registered_files: self.files.len(),
            rejected_files,
            rejected_registrations_at_file_limit: self.rejected_at_file_limit,
            complete_for_registered_inputs: rejected_files == 0 && self.rejected_at_file_limit == 0,
        }
    }
}

fn push_bounded_ref(
    candidates: &mut Vec<(IndexRef, QualifiedMatchKind)>,
    reference: IndexRef,
    match_kind: QualifiedMatchKind,
    limit: usize,
    index: &WorkspaceIndex,
) {
    if limit == 0 {
        return;
    }
    let key = |reference: IndexRef| {
        (
            index.files.path_of_id(u64::from(reference.file_id)),
            reference.symbol_index,
        )
    };
    let new_key = key(reference);
    if candidates.len() == limit
        && candidates
            .last()
            .is_some_and(|(last, _)| key(*last) <= new_key)
    {
        return;
    }
    let position = candidates
        .binary_search_by(|(existing, _)| key(*existing).cmp(&new_key))
        .unwrap_or_else(|position| position);
    if position < limit {
        candidates.insert(position, (reference, match_kind));
        if candidates.len() > limit {
            candidates.pop();
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum QualifiedSeparator {
    DoubleColon,
    Dot,
}

struct ParsedQuery<'a> {
    qualified: bool,
    separator: Option<QualifiedSeparator>,
    segments: Vec<&'a str>,
    issue: Option<QualifiedSyntaxIssue>,
}

impl<'a> ParsedQuery<'a> {
    fn parse(name: &'a str) -> Self {
        let has_double_colon = name.contains("::");
        let has_dot = name.contains('.');
        if !has_double_colon && !has_dot {
            return Self {
                qualified: false,
                separator: None,
                segments: vec![name],
                issue: None,
            };
        }
        if has_double_colon && has_dot {
            return Self {
                qualified: true,
                separator: None,
                segments: Vec::new(),
                issue: Some(QualifiedSyntaxIssue::MixedSeparators),
            };
        }
        let (separator, segments): (QualifiedSeparator, Vec<&str>) = if has_double_colon {
            (
                QualifiedSeparator::DoubleColon,
                name.split("::").collect::<Vec<_>>(),
            )
        } else {
            (QualifiedSeparator::Dot, name.split('.').collect::<Vec<_>>())
        };
        let issue = if segments.iter().any(|segment| segment.is_empty()) {
            Some(QualifiedSyntaxIssue::EmptySegment)
        } else if segments.len() > 32 {
            Some(QualifiedSyntaxIssue::TooManySegments)
        } else {
            None
        };
        Self {
            qualified: true,
            separator: Some(separator),
            segments,
            issue,
        }
    }
}

fn supports_qualified_separator(
    language: crate::language::Language,
    separator: QualifiedSeparator,
) -> bool {
    use crate::language::Language;
    matches!(
        (language, separator),
        (
            Language::Rust | Language::Cpp,
            QualifiedSeparator::DoubleColon
        ) | (
            Language::Python
                | Language::JavaScript
                | Language::TypeScript
                | Language::Java
                | Language::CSharp,
            QualifiedSeparator::Dot
        )
    )
}

fn enclosing_chain_names(
    entry: &FileEntry,
    symbol: SymbolRef<'_>,
    max_depth: usize,
) -> (Vec<String>, bool) {
    let mut chain = Vec::new();
    let mut scope_index = symbol.parent_scope_index();
    let mut truncated = false;
    while let Some(index) = scope_index {
        if chain.len() >= max_depth {
            truncated = true;
            break;
        }
        let Some(parent) = entry.symbols.get(index as usize) else {
            break;
        };
        chain.push(parent.name(&entry.name_arena).to_owned());
        scope_index = parent.parent_scope_index();
    }
    chain.reverse();
    (chain, truncated)
}
