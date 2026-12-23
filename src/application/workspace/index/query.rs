use super::*;

impl WorkspaceIndex {
    pub fn remove(&mut self, path: &str) -> Result<bool, WorkspaceError> {
        let path = WorkspacePath::new(path)?;
        if !self.files.contains_key(&path) {
            return Ok(false);
        }
        let next_revision = self.next_revision()?;
        self.remove_name_refs(&path);
        if let Some(entry) = self.files.remove(&path) {
            self.paths_by_id.remove(&entry.id);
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

    #[must_use]
    pub fn lookup(&self, name: &str) -> LookupResult {
        let query_truncated = name.len() > self.limits.max_name_bytes;
        let query = if query_truncated {
            truncate_utf8(name, self.limits.max_name_bytes).0
        } else {
            name.to_owned()
        };
        let mut refs = if query_truncated {
            Vec::new()
        } else {
            self.names.get(name).cloned().unwrap_or_default()
        };
        refs.sort_by(|left, right| {
            let left_path = self.paths_by_id.get(&left.file_id);
            let right_path = self.paths_by_id.get(&right.file_id);
            left_path
                .cmp(&right_path)
                .then_with(|| left.symbol_index.cmp(&right.symbol_index))
        });
        let truncated = refs.len() > self.limits.max_results;
        refs.truncate(self.limits.max_results);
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
        let canonical = self
            .candidate(IndexRef {
                file_id: candidate.file_id,
                revision: candidate.file_revision,
                symbol_index: candidate.symbol_index,
            })
            .ok_or(WorkspaceError::StaleCandidate)?;
        if canonical != *candidate {
            return Err(WorkspaceError::StaleCandidate);
        }
        if entry.source_identity != Some(ContentIdentity::of(source)) {
            return Err(WorkspaceError::SourceMismatch);
        }
        let symbol = &entry.symbols[candidate.symbol_index];
        let signature = symbol
            .signature_range
            .span()
            .end
            .try_into()
            .ok()
            .and_then(|end: usize| {
                let start: usize = symbol.signature_range.start.try_into().ok()?;
                source.get(start..end)
            })
            .ok_or(WorkspaceError::SourceMismatch)?;
        let (signature_excerpt, signature_truncated) =
            truncate_utf8(signature, self.limits.max_context_bytes);
        let mut scopes = Vec::new();
        let mut scope_index = symbol.parent_scope_index;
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
                kind: parent.kind,
                name: parent.name.clone(),
                range: parent.declaration_range,
            });
            scope_index = parent.parent_scope_index;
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

    #[must_use]
    pub fn stats(&self) -> IndexStats {
        let rejected_files = self
            .files
            .values()
            .filter(|entry| matches!(entry.state, FileState::Rejected(_)))
            .count();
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
        let path = self.paths_by_id.get(&reference.file_id)?.clone();
        let entry = self.files.get(&path)?;
        if entry.revision != reference.revision || !matches!(entry.state, FileState::Indexed) {
            return None;
        }
        let symbol = entry.symbols.get(reference.symbol_index)?;
        Some(SymbolCandidate {
            path,
            file_revision: entry.revision,
            language_id: language_id(entry.language),
            evidence: EvidenceLevel::Candidate,
            kind: symbol.kind,
            name: symbol.name.clone(),
            declaration_range: symbol.declaration_range,
            signature_range: symbol.signature_range,
            parent_scope_index: symbol.parent_scope_index,
            own_scope_index: symbol.own_scope_index,
            file_id: entry.id,
            symbol_index: reference.symbol_index,
        })
    }

    fn coverage(&self) -> LookupCoverage {
        let rejected_files = self
            .files
            .values()
            .filter(|entry| matches!(entry.state, FileState::Rejected(_)))
            .count();
        LookupCoverage {
            registered_files: self.files.len(),
            rejected_files,
            rejected_registrations_at_file_limit: self.rejected_at_file_limit,
            complete_for_registered_inputs: rejected_files == 0 && self.rejected_at_file_limit == 0,
        }
    }
}
