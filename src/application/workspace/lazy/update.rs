//! Updates, removals and bounded pending-ref compaction for the lazy index.

use crate::application::source_identity::VerifiedSource;
use crate::language::Language;
use crate::outline::ParseResult;

use super::super::types::{
    FileRevision, IndexOutcome, IndexRejection, WorkspaceError, WorkspacePath,
};
use super::SourceBackedWorkspaceIndex;
use super::WideRef;
use super::names::{FrontNames, hash_name, path_hash};
use super::rename::{NameDelta, classify_name_delta};
use super::{LDeclaration, LFile, declaration_metadata};

impl SourceBackedWorkspaceIndex {
    pub(super) fn purge_pending(&mut self, id: u32) {
        self.pending_refs.retain(|item| (item.packed >> 16) != id);
        self.pending_wide_refs.retain(|item| item.file_id != id);
        self.pending_qual_refs
            .retain(|item| (item.packed >> 16) != id);
    }

    fn compact_pending(&mut self) {
        if !self.dirty_files.is_empty() {
            let dirty = &self.dirty_files;
            self.refs
                .retain(|item| !dirty.contains(&(item.packed >> 16)));
            self.wide_refs.retain(|item| !dirty.contains(&item.file_id));
            self.qual_refs
                .retain(|item| !dirty.contains(&(item.packed >> 16)));
        }
        if !self.pending_refs.is_empty() {
            self.pending_refs.sort_unstable_by_key(|item| item.hash);
            let pending = std::mem::take(&mut self.pending_refs);
            let base = std::mem::take(&mut self.refs);
            self.refs = Self::merge_refs(base, pending);
            self.refs.shrink_to_fit();
        }
        if !self.pending_wide_refs.is_empty() {
            self.pending_wide_refs
                .sort_unstable_by_key(|item| item.hash);
            let pending = std::mem::take(&mut self.pending_wide_refs);
            self.wide_refs.extend(pending);
            self.wide_refs.sort_unstable_by_key(|item| item.hash);
            self.wide_refs.shrink_to_fit();
        }
        if !self.pending_qual_refs.is_empty() {
            self.pending_qual_refs
                .sort_unstable_by_key(|item| item.hash);
            let pending = std::mem::take(&mut self.pending_qual_refs);
            let base = std::mem::take(&mut self.qual_refs);
            self.qual_refs = Self::merge_qual(base, pending);
            self.qual_refs.shrink_to_fit();
        }
        self.dirty_files.clear();
    }

    pub(super) fn prepare_lookup(&mut self) {
        if !self.finalized {
            self.finalize();
        }
        if self.pending_refs.len() > 4096
            || self.pending_wide_refs.len() > 1024
            || self.pending_qual_refs.len() > 4096
            || self.dirty_files.len() > 512
        {
            self.compact_pending();
        }
    }

    pub(super) fn remove_file_refs(&mut self, id: u32) {
        self.refs.retain(|item| (item.packed >> 16) != id);
        self.wide_refs.retain(|item| item.file_id != id);
        self.qual_refs.retain(|item| (item.packed >> 16) != id);
        self.cache_order.retain(|item| *item != id);
        if let Some(entry) = self.cache.remove(&id) {
            self.cache_bytes = self.cache_bytes.saturating_sub(entry.bytes);
        }
    }

    pub(super) fn install_rejected(
        &mut self,
        path: &str,
        reason: IndexRejection,
    ) -> Result<IndexOutcome, WorkspaceError> {
        let workspace_path = WorkspacePath::new(path)?;
        let existing = self.find_path(workspace_path.as_str());
        if existing.is_none() && self.registered_count() >= self.limits.max_files {
            self.rejected_at_file_limit = self.rejected_at_file_limit.saturating_add(1);
            self.revision = self.revision.saturating_add(1);
            return Ok(IndexOutcome::Rejected {
                revision: None,
                reason: IndexRejection::FileLimit,
            });
        }
        let id = existing.unwrap_or_else(|| self.intern_path(workspace_path.as_str()));
        let old_revision = self
            .files
            .get(id as usize)
            .and_then(Option::as_ref)
            .map(|file| file.revision)
            .or_else(|| self.rejected.get(&id).map(|(revision, _)| *revision))
            .unwrap_or(0);
        let previous_uncertain = self
            .files
            .get(id as usize)
            .and_then(Option::as_ref)
            .is_some_and(|file| file.coverage_uncertain);
        if let Some(Some(old)) = self.files.get(id as usize) {
            self.declarations = self.declarations.saturating_sub(old.declaration_count);
        }
        if previous_uncertain {
            self.uncertain_files = self.uncertain_files.saturating_sub(1);
        }
        self.cache_order.retain(|item| *item != id);
        if let Some(entry) = self.cache.remove(&id) {
            self.cache_bytes = self.cache_bytes.saturating_sub(entry.bytes);
        }
        if self.finalized {
            self.dirty_files.insert(id);
            self.purge_pending(id);
        } else {
            self.remove_file_refs(id);
        }
        self.files[id as usize] = None;
        if self
            .rejected
            .insert(id, (old_revision + 1, reason))
            .is_none()
        {
            self.rejected_files = self.rejected_files.saturating_add(1);
        }
        self.revision = self.revision.saturating_add(1);
        Ok(IndexOutcome::Rejected {
            revision: Some(FileRevision(old_revision + 1)),
            reason,
        })
    }

    pub fn upsert_parsed(
        &mut self,
        path: &str,
        language: Language,
        source: &str,
        parsed: &ParseResult,
    ) -> Result<IndexOutcome, WorkspaceError> {
        self.upsert_parsed_verified(path, language, VerifiedSource::new(source), parsed)
    }

    fn advance_metadata_only(
        &mut self,
        id: u32,
        language: Language,
        identity: u128,
        revision: u64,
        declarations: Box<[LDeclaration]>,
        coverage_uncertain: bool,
    ) -> IndexOutcome {
        self.cache_order.retain(|item| *item != id);
        if let Some(entry) = self.cache.remove(&id) {
            self.cache_bytes = self.cache_bytes.saturating_sub(entry.bytes);
        }
        let previous_uncertain = self
            .files
            .get(id as usize)
            .and_then(Option::as_ref)
            .is_some_and(|file| file.coverage_uncertain);
        let declaration_count = declarations.len();
        if let Some(Some(file)) = self.files.get_mut(id as usize) {
            file.language = language;
            file.identity = identity;
            file.revision = revision;
            file.declarations = declarations;
            file.declaration_count = declaration_count;
            file.coverage_uncertain = coverage_uncertain;
        }
        self.uncertain_files = self
            .uncertain_files
            .saturating_sub(usize::from(previous_uncertain))
            .saturating_add(usize::from(coverage_uncertain));
        self.revision = self.revision.saturating_add(1);
        IndexOutcome::Indexed {
            revision: FileRevision(revision),
            declarations: declaration_count,
        }
    }

    fn copy_declaration_metadata(
        old: &[LDeclaration],
        parsed: &ParseResult,
    ) -> Option<Box<[LDeclaration]>> {
        if old.len() != parsed.declarations.len() {
            return None;
        }
        let mut declarations = Vec::with_capacity(parsed.declarations.len());
        for (old, declaration) in old.iter().zip(&parsed.declarations) {
            declarations.push(LDeclaration {
                kind: declaration.kind,
                name_id: old.name_id,
                name: declaration.name,
                range: declaration.range,
                signature: declaration.signature,
                parent_scope: declaration.parent_scope.map(|scope| scope.index()),
                own_scope: declaration.own_scope.map(|scope| scope.index()),
            });
        }
        Some(declarations.into_boxed_slice())
    }

    /// Incrementally advance a file when declaration names/parent scopes are
    /// unchanged, or when a single top-level declaration rename changes the
    /// sorted name set without requiring a full declaration re-sort.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn upsert_parsed_incremental_verified(
        &mut self,
        path: &str,
        language: Language,
        source: VerifiedSource<'_>,
        parsed: &ParseResult,
        before_source: &str,
        before_parsed: &ParseResult,
    ) -> Result<Option<IndexOutcome>, WorkspaceError> {
        let source_text = source.as_str();
        if source_text.len() > self.limits.max_source_bytes_per_file
            || parsed.declarations.len() > self.limits.max_declarations
            || parsed.declarations.len() != before_parsed.declarations.len()
        {
            return Ok(None);
        }
        let workspace_path = WorkspacePath::new(path)?;
        let Some(id) = self.find_path(workspace_path.as_str()) else {
            return Ok(None);
        };
        let Some(Some(file)) = self.files.get(id as usize) else {
            return Ok(None);
        };
        let before_identity = VerifiedSource::new(before_source).identity().as_u128();
        if file.language != language
            || file.identity != before_identity
            || file.declaration_count != before_parsed.declarations.len()
        {
            return Ok(None);
        }
        let delta = match classify_name_delta(before_source, before_parsed, source_text, parsed) {
            Some(delta) => delta,
            None => return Ok(None),
        };
        let new_revision = file
            .revision
            .checked_add(1)
            .ok_or(WorkspaceError::RevisionExhausted)?;
        let identity = source.identity().as_u128();
        let coverage_uncertain = parsed.is_coverage_uncertain();
        let old_declarations = self
            .files
            .get(id as usize)
            .and_then(Option::as_ref)
            .map(|file| file.declarations.clone());
        let Some(old_declarations) = old_declarations else {
            return Ok(None);
        };
        let NameDelta::Rename {
            old_name,
            new_name,
            remove_old,
            insert_new,
        } = delta
        else {
            let Some(declarations) = Self::copy_declaration_metadata(&old_declarations, parsed)
            else {
                return Ok(None);
            };
            return Ok(Some(self.advance_metadata_only(
                id,
                language,
                identity,
                new_revision,
                declarations,
                coverage_uncertain,
            )));
        };
        self.apply_single_rename(
            id,
            language,
            identity,
            new_revision,
            parsed,
            source_text,
            &old_name,
            &new_name,
            remove_old,
            insert_new,
            coverage_uncertain,
        )
    }

    pub fn upsert_parsed_verified(
        &mut self,
        path: &str,
        language: Language,
        source: VerifiedSource<'_>,
        parsed: &ParseResult,
    ) -> Result<IndexOutcome, WorkspaceError> {
        let source_text = source.as_str();
        let workspace_path = WorkspacePath::new(path)?;
        let existing = self.find_path(workspace_path.as_str());
        if existing.is_none() && self.registered_count() >= self.limits.max_files {
            self.rejected_at_file_limit = self.rejected_at_file_limit.saturating_add(1);
            self.revision = self.revision.saturating_add(1);
            return Ok(IndexOutcome::Rejected {
                revision: None,
                reason: IndexRejection::FileLimit,
            });
        }
        if source_text.len() > self.limits.max_source_bytes_per_file {
            return self.install_rejected(path, IndexRejection::SourceLimit);
        }
        if parsed.declarations.len() > self.limits.max_declarations {
            return self.install_rejected(path, IndexRejection::DeclarationLimit);
        }
        let mut sorted: Vec<&str> = Vec::with_capacity(parsed.declarations.len());
        for declaration in &parsed.declarations {
            let Some(name) = declaration.name.text(source_text) else {
                return Err(WorkspaceError::SourceMismatch);
            };
            if name.len() > self.limits.max_name_bytes {
                return self.install_rejected(path, IndexRejection::NameLimit);
            }
            sorted.push(name);
        }
        sorted.sort_unstable();
        sorted.dedup();
        let Some(front) = FrontNames::build(&sorted) else {
            return Err(WorkspaceError::SourceMismatch);
        };
        let id = self.intern_path(workspace_path.as_str());
        let old_revision = self
            .files
            .get(id as usize)
            .and_then(Option::as_ref)
            .map(|file| file.revision)
            .or_else(|| self.rejected.get(&id).map(|(revision, _)| *revision))
            .unwrap_or(0);
        let old_declarations = self
            .files
            .get(id as usize)
            .and_then(Option::as_ref)
            .map_or(0, |file| file.declaration_count);
        if self
            .declarations
            .saturating_sub(old_declarations)
            .saturating_add(parsed.declarations.len())
            > self.limits.max_declarations
        {
            return self.install_rejected(path, IndexRejection::DeclarationLimit);
        }
        let old_file_bytes = self
            .files
            .get(id as usize)
            .and_then(Option::as_ref)
            .map_or(0, LFile::bytes);
        let declarations = declaration_metadata(parsed, source_text, &sorted)?;
        let new_file_bytes = front.bytes().saturating_add(
            declarations
                .len()
                .saturating_mul(std::mem::size_of::<LDeclaration>()),
        );
        let projected = self
            .retained_bytes()
            .saturating_sub(old_file_bytes)
            .saturating_add(new_file_bytes);
        if projected > self.limits.max_retained_logical_bytes {
            return self.install_rejected(path, IndexRejection::RetainedBytesLimit);
        }
        let identity = source.identity().as_u128();
        let wide = sorted.len() > usize::from(u16::MAX);
        let new_refs = if wide {
            Vec::new()
        } else {
            Self::refs_for_names(id, &sorted)
        };
        let new_wide: Vec<WideRef> = if wide {
            sorted
                .iter()
                .enumerate()
                .map(|(nid, name)| WideRef {
                    hash: hash_name(name),
                    file_id: id,
                    name_id: nid as u32,
                })
                .collect()
        } else {
            Vec::new()
        };
        let new_qual = Self::qual_refs_for_file(id, &sorted, parsed, source_text);
        self.cache_order.retain(|item| *item != id);
        if let Some(entry) = self.cache.remove(&id) {
            self.cache_bytes = self.cache_bytes.saturating_sub(entry.bytes);
        }
        let had_record = self.files.get(id as usize).is_some_and(Option::is_some)
            || self.rejected.contains_key(&id);
        if self.finalized {
            if had_record {
                self.dirty_files.insert(id);
            }
            self.purge_pending(id);
            self.pending_refs.extend(new_refs);
            self.pending_wide_refs.extend(new_wide);
            self.pending_qual_refs.extend(new_qual);
        } else {
            if had_record {
                self.remove_file_refs(id);
            }
            self.refs.extend(new_refs);
            self.wide_refs.extend(new_wide);
            self.qual_refs.extend(new_qual);
        }
        if self.rejected.remove(&id).is_some() {
            self.rejected_files = self.rejected_files.saturating_sub(1);
        }
        self.declarations = self
            .declarations
            .saturating_sub(old_declarations)
            .saturating_add(parsed.declarations.len());
        let previous_uncertain = self
            .files
            .get(id as usize)
            .and_then(Option::as_ref)
            .is_some_and(|file| file.coverage_uncertain);
        let coverage_uncertain = parsed.is_coverage_uncertain();
        self.files[id as usize] = Some(LFile {
            language,
            revision: old_revision + 1,
            identity,
            names: front,
            declarations,
            declaration_count: parsed.declarations.len(),
            coverage_uncertain,
        });
        self.uncertain_files = self
            .uncertain_files
            .saturating_sub(usize::from(previous_uncertain))
            .saturating_add(usize::from(coverage_uncertain));
        self.revision = self.revision.saturating_add(1);
        Ok(IndexOutcome::Indexed {
            revision: FileRevision(old_revision + 1),
            declarations: parsed.declarations.len(),
        })
    }

    pub fn finalize(&mut self) {
        if !self.finalized {
            self.refs.sort_unstable_by_key(|item| item.hash);
            self.refs.shrink_to_fit();
            self.wide_refs.sort_unstable_by_key(|item| item.hash);
            self.wide_refs.shrink_to_fit();
            self.qual_refs.sort_unstable_by_key(|item| item.hash);
            self.qual_refs.shrink_to_fit();
            self.finalized = true;
        }
    }

    pub fn remove(&mut self, path: &str) -> bool {
        let Ok(path) = WorkspacePath::new(path) else {
            return false;
        };
        let Some(id) = self.find_path(path.as_str()) else {
            return false;
        };
        let had_rejected = self.rejected.remove(&id).is_some();
        let previous_uncertain = self
            .files
            .get(id as usize)
            .and_then(Option::as_ref)
            .is_some_and(|file| file.coverage_uncertain);
        if let Some(Some(old)) = self.files.get(id as usize) {
            self.declarations = self.declarations.saturating_sub(old.declaration_count);
        }
        if previous_uncertain {
            self.uncertain_files = self.uncertain_files.saturating_sub(1);
        }
        self.cache_order.retain(|item| *item != id);
        if let Some(entry) = self.cache.remove(&id) {
            self.cache_bytes = self.cache_bytes.saturating_sub(entry.bytes);
        }
        if self.finalized {
            self.dirty_files.insert(id);
            self.purge_pending(id);
        } else {
            self.remove_file_refs(id);
        }
        self.files[id as usize] = None;
        if had_rejected {
            self.rejected_files = self.rejected_files.saturating_sub(1);
        }
        self.path_spans[id as usize] = None;
        let hash = path_hash(path.as_str());
        let capacity = self.path_hashes.len();
        if capacity >= 1 {
            let mut index = hash as usize % capacity;
            loop {
                if self.path_hashes[index] == 0 {
                    break;
                }
                if self.path_hashes[index] == hash && self.path_ids[index] == id {
                    self.path_hashes[index] = 0;
                    self.path_ids[index] = 0;
                    self.path_occupied = self.path_occupied.saturating_sub(1);
                    break;
                }
                index += 1;
                if index == capacity {
                    index = 0;
                }
            }
        }
        self.revision = self.revision.saturating_add(1);
        true
    }
}
