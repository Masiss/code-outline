//! Source-backed lookup paths for the lazy workspace index.

use super::super::types::{
    FileRevision, QualifiedCandidate, QualifiedLookupResult, QualifiedMatchKind,
    QualifiedSyntaxIssue, SymbolCandidate, WorkspaceError, WorkspaceRevision,
};
use super::names::{candidate_path, hash_name, hash_qualifier, supports_separator};
use super::{LDeclaration, LFile, SourceBackedWorkspaceIndex};
use crate::application::types::{ByteRange, EvidenceLevel, language_id};
use std::collections::BTreeSet;

impl SourceBackedWorkspaceIndex {
    fn matching_files(&self, name: &str, path_filter: Option<&str>) -> Vec<(u32, usize)> {
        let hash = hash_name(name);
        let start = self.refs.partition_point(|item| item.hash < hash);
        let end = self.refs.partition_point(|item| item.hash <= hash);
        let mut scratch = Vec::new();
        let mut ids: Vec<(u32, usize)> = Vec::new();
        let wide_start = self.wide_refs.partition_point(|item| item.hash < hash);
        let wide_end = self.wide_refs.partition_point(|item| item.hash <= hash);
        let mut push_ref =
            |id: usize, nid: usize, skip_dirty: bool, ids: &mut Vec<(u32, usize)>| {
                if skip_dirty && self.dirty_files.contains(&(id as u32)) {
                    return;
                }
                let Some(Some(file)) = self.files.get(id) else {
                    return;
                };
                if nid >= file.names.count() {
                    return;
                }
                file.names.decode(nid, &mut scratch);
                if scratch.as_slice() != name.as_bytes() {
                    return;
                }
                let Some(path) = self.stored_path(id) else {
                    return;
                };
                if path_filter.is_some_and(|filter| path != filter) {
                    return;
                }
                ids.push((id as u32, nid));
            };
        for item in &self.refs[start..end] {
            push_ref(
                (item.packed >> 16) as usize,
                (item.packed & 0xffff) as usize,
                true,
                &mut ids,
            );
        }
        for item in &self.wide_refs[wide_start..wide_end] {
            push_ref(item.file_id as usize, item.name_id as usize, true, &mut ids);
        }
        for item in &self.pending_refs {
            if item.hash != hash {
                continue;
            }
            push_ref(
                (item.packed >> 16) as usize,
                (item.packed & 0xffff) as usize,
                false,
                &mut ids,
            );
        }
        for item in &self.pending_wide_refs {
            if item.hash != hash {
                continue;
            }
            push_ref(
                item.file_id as usize,
                item.name_id as usize,
                false,
                &mut ids,
            );
        }
        ids.sort_unstable_by(|(left_id, _), (right_id, _)| {
            self.stored_path(*left_id as usize)
                .cmp(&self.stored_path(*right_id as usize))
        });
        ids.dedup();
        ids
    }

    fn candidate_for(
        &self,
        id: u32,
        path: &str,
        file: &LFile,
        declaration: &LDeclaration,
        name: &str,
        symbol_index: usize,
    ) -> SymbolCandidate {
        SymbolCandidate {
            path: candidate_path(path).expect("stored path was validated"),
            file_revision: FileRevision(file.revision),
            language_id: language_id(file.language),
            evidence: EvidenceLevel::Candidate,
            kind: crate::application::types::AppSymbolKind::from(declaration.kind),
            name: name.to_owned(),
            declaration_range: ByteRange {
                start: declaration.range.start(),
                end: declaration.range.end(),
            },
            signature_range: ByteRange {
                start: declaration.signature.start(),
                end: declaration.signature.end(),
            },
            parent_scope_index: declaration.parent_scope,
            own_scope_index: declaration.own_scope,
            coverage_uncertain: file.coverage_uncertain,
            file_id: u64::from(id),
            symbol_index,
        }
    }

    fn lookup_exact(
        &mut self,
        name: &str,
        path_filter: Option<&str>,
        limit: usize,
    ) -> Result<(Vec<SymbolCandidate>, bool), WorkspaceError> {
        let ids = self.matching_files(name, path_filter);
        let mut out = Vec::new();
        let mut truncated = false;
        for (index, &(id, nid)) in ids.iter().enumerate() {
            self.ensure_file_fresh(id)?;
            {
                let file = self.files[id as usize].as_ref().expect("file exists");
                let path = self
                    .stored_path(id as usize)
                    .expect("path exists")
                    .to_owned();
                for (di, declaration) in file.declarations.iter().enumerate() {
                    if declaration.name_id as usize != nid {
                        continue;
                    }
                    if out.len() >= limit {
                        truncated = true;
                        break;
                    }
                    out.push(self.candidate_for(id, &path, file, declaration, name, di));
                }
            }
            if truncated {
                break;
            }
            if index + 1 < ids.len() && out.len() >= limit {
                truncated = true;
                break;
            }
        }
        Ok((out, truncated))
    }

    pub fn lookup_query_in_path(
        &mut self,
        query_name: &str,
        path_filter: Option<&str>,
    ) -> Result<QualifiedLookupResult, WorkspaceError> {
        self.prepare_lookup();
        let query_truncated = query_name.len() > self.limits.max_name_bytes;
        let query = if query_truncated {
            crate::application::types::truncate_utf8(query_name, self.limits.max_name_bytes)
                .0
                .to_owned()
        } else {
            query_name.to_owned()
        };
        let coverage = super::super::types::LookupCoverage {
            registered_files: self.registered_count(),
            rejected_files: self.rejected_files,
            rejected_registrations_at_file_limit: self.rejected_at_file_limit,
            complete_for_registered_inputs: true,
            uncertain_files: self.uncertain_files,
        };
        let empty = |qualified: bool, syntax_issue: Option<QualifiedSyntaxIssue>, query: String| {
            QualifiedLookupResult {
                query,
                query_truncated,
                workspace_revision: WorkspaceRevision(self.revision),
                qualified,
                syntax_issue,
                candidates: Vec::new(),
                truncated: false,
                coverage: coverage.clone(),
            }
        };
        if query_truncated {
            return Ok(empty(true, None, query));
        }
        let has_dot = query_name.contains('.');
        let has_colons = query_name.contains("::");
        if !has_dot && !has_colons {
            let (candidates, truncated) =
                self.lookup_exact(query_name, path_filter, self.limits.max_results)?;
            return Ok(QualifiedLookupResult {
                query,
                query_truncated,
                workspace_revision: WorkspaceRevision(self.revision),
                qualified: false,
                syntax_issue: None,
                candidates: candidates
                    .into_iter()
                    .map(|candidate| QualifiedCandidate {
                        candidate,
                        match_kind: None,
                    })
                    .collect(),
                truncated,
                coverage,
            });
        }
        if has_dot && has_colons {
            return Ok(empty(
                true,
                Some(QualifiedSyntaxIssue::MixedSeparators),
                query,
            ));
        }
        let separator = if has_colons { "::" } else { "." };
        let segments: Vec<&str> = query_name.split(separator).collect();
        if segments.iter().any(|segment| segment.is_empty()) {
            return Ok(empty(true, Some(QualifiedSyntaxIssue::EmptySegment), query));
        }
        if segments.len() > 32 {
            return Ok(empty(
                true,
                Some(QualifiedSyntaxIssue::TooManySegments),
                query,
            ));
        }
        let last = *segments.last().expect("segments nonempty");
        let qualifier: Vec<String> = segments[..segments.len() - 1]
            .iter()
            .map(|segment| (*segment).to_owned())
            .collect();
        let hash = hash_qualifier(last, &qualifier);
        let start = self.qual_refs.partition_point(|item| item.hash < hash);
        let end = self.qual_refs.partition_point(|item| item.hash <= hash);
        let mut file_ids = Vec::new();
        let mut seen_files = BTreeSet::new();
        for item in &self.qual_refs[start..end] {
            let id = item.packed >> 16;
            if self.dirty_files.contains(&id) {
                continue;
            }
            if path_filter.is_some_and(|filter| self.stored_path(id as usize) != Some(filter)) {
                continue;
            }
            if seen_files.insert(id) {
                file_ids.push(id);
            }
        }
        for item in &self.pending_qual_refs {
            if item.hash != hash {
                continue;
            }
            let id = item.packed >> 16;
            if path_filter.is_some_and(|filter| self.stored_path(id as usize) != Some(filter)) {
                continue;
            }
            if seen_files.insert(id) {
                file_ids.push(id);
            }
        }
        file_ids.sort_unstable_by(|a, b| {
            self.stored_path(*a as usize)
                .cmp(&self.stored_path(*b as usize))
        });
        let mut matched: Vec<(String, usize, SymbolCandidate, QualifiedMatchKind)> = Vec::new();
        let mut seen_decls = BTreeSet::new();
        for id in file_ids {
            let (nid, path) = {
                let file = self.files[id as usize].as_ref().expect("file exists");
                if !supports_separator(file.language, separator) {
                    continue;
                }
                let Some(nid) = file.names.find_name(last) else {
                    continue;
                };
                (
                    nid,
                    self.stored_path(id as usize)
                        .expect("path exists")
                        .to_owned(),
                )
            };
            self.ensure_file_fresh(id)?;
            let file = self.files[id as usize].as_ref().expect("file exists");
            for (di, declaration) in file.declarations.iter().enumerate() {
                if declaration.name_id as usize != nid {
                    continue;
                }
                let chain = chain_names_from_file(file, di);
                if chain.len() < qualifier.len() {
                    continue;
                }
                if chain[chain.len() - qualifier.len()..] != qualifier[..] {
                    continue;
                }
                if !seen_decls.insert((id, di)) {
                    continue;
                }
                let kind = if chain.len() == qualifier.len() {
                    QualifiedMatchKind::Exact
                } else {
                    QualifiedMatchKind::Suffix
                };
                matched.push((
                    path.clone(),
                    di,
                    self.candidate_for(id, &path, file, declaration, last, di),
                    kind,
                ));
            }
        }
        if matched.is_empty() {
            let (fallback, truncated) =
                self.lookup_exact(last, path_filter, self.limits.max_results)?;
            return Ok(QualifiedLookupResult {
                query,
                query_truncated,
                workspace_revision: WorkspaceRevision(self.revision),
                qualified: true,
                syntax_issue: None,
                candidates: fallback
                    .into_iter()
                    .map(|candidate| QualifiedCandidate {
                        candidate,
                        match_kind: Some(QualifiedMatchKind::BareFallback),
                    })
                    .collect(),
                truncated,
                coverage,
            });
        }
        matched.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let truncated = matched.len() > self.limits.max_results;
        matched.truncate(self.limits.max_results);
        Ok(QualifiedLookupResult {
            query,
            query_truncated,
            workspace_revision: WorkspaceRevision(self.revision),
            qualified: true,
            syntax_issue: None,
            candidates: matched
                .into_iter()
                .map(|(_, _, candidate, kind)| QualifiedCandidate {
                    candidate,
                    match_kind: Some(kind),
                })
                .collect(),
            truncated,
            coverage,
        })
    }
}

fn chain_names_from_file(file: &LFile, index: usize) -> Vec<String> {
    let mut chain = Vec::new();
    let mut parent = file
        .declarations
        .get(index)
        .and_then(|item| item.parent_scope);
    let mut scratch = Vec::new();
    while let Some(scope) = parent {
        let Some(declaration) = file.declarations.get(scope as usize) else {
            break;
        };
        let Some(name_id) = usize::try_from(declaration.name_id).ok() else {
            break;
        };
        file.names.decode(name_id, &mut scratch);
        let Ok(name) = std::str::from_utf8(&scratch) else {
            break;
        };
        chain.push(name.to_owned());
        parent = declaration.parent_scope;
    }
    chain.reverse();
    chain
}
