//! Incremental relationship update apply/rollback and exported edit helpers.

use crate::application::relationship::extract;
use crate::application::relationship::types::*;
use crate::engine::source::Edit;
use crate::language::Language;
use crate::outline::ParseResult;

use super::super::{Cached, RelationshipWorkspace};
use super::helpers::{full_token, minimal_edit};
use super::patch_snapshot;

#[allow(clippy::too_many_arguments)]
pub(in crate::application::relationship) fn try_upsert(
    workspace: &mut RelationshipWorkspace,
    path: &str,
    language: Language,
    revision: u64,
    before_source: &str,
    before_parsed: &ParseResult,
    after_source: &str,
    after_parsed: &ParseResult,
    source_fingerprint: u64,
) -> Option<RelationshipUpdate> {
    if workspace.snapshots.len() != 1 {
        return None;
    }
    let cached = workspace.snapshots.get(path)?;
    if cached.language != language {
        return None;
    }
    if before_source.len() > workspace.limits.max_source_bytes
        || after_source.len() > workspace.limits.max_source_bytes
    {
        return None;
    }
    let edit = minimal_edit(before_source, after_source)?;
    let previous_revision = cached.revision;
    let previous_bytes = cached.snapshot.retained_bytes();
    let cached = workspace
        .snapshots
        .remove(path)
        .expect("cached snapshot checked");
    let mut snapshot = cached.snapshot;
    let restore_old = |workspace: &mut RelationshipWorkspace| {
        let restored = extract::snapshot(before_source, language, before_parsed, workspace.limits);
        workspace.snapshots.insert(
            path.to_owned(),
            Cached {
                language,
                revision: previous_revision,
                snapshot: restored,
            },
        );
    };
    let outcome = patch_snapshot(
        &mut snapshot,
        language,
        before_source,
        &edit,
        after_source,
        workspace.limits,
        false,
    );
    let Some((delta, recomputed, changed_names)) = outcome else {
        drop(snapshot);
        restore_old(workspace);
        return None;
    };
    if !extract::declarations_match_parsed(&snapshot, after_source, language, after_parsed) {
        drop(snapshot);
        restore_old(workspace);
        return None;
    }
    snapshot.source_fingerprint = source_fingerprint;
    let after_bytes = snapshot.retained_bytes();
    let projected = workspace
        .retained_bytes
        .saturating_sub(previous_bytes)
        .saturating_add(after_bytes);
    if projected > workspace.limits.max_retained_bytes {
        drop(snapshot);
        restore_old(workspace);
        return None;
    }
    let cached_other_files = workspace.snapshots.len().saturating_sub(1);
    workspace.retained_bytes = projected;
    if !changed_names.is_empty() {
        workspace.knowledge.refresh_file_names(
            path,
            &snapshot,
            &changed_names.iter().map(String::as_str).collect::<Vec<_>>(),
        );
    }
    workspace.knowledge.refresh_exports(path, &snapshot);
    workspace.snapshots.insert(
        path.to_owned(),
        Cached {
            language,
            revision,
            snapshot,
        },
    );
    Some(RelationshipUpdate {
        path: path.to_owned(),
        revision,
        changed: true,
        recomputed,
        delta,
        cross_file_affected: Vec::<CrossFileAffectedUsage>::new(),
        cross_file_truncated: false,
        cached_other_files,
    })
}

pub(in crate::application::relationship) fn minimal_edit_pub(
    before: &str,
    after: &str,
) -> Option<Edit> {
    minimal_edit(before, after)
}

pub(in crate::application::relationship) fn isolated_digits(
    source: &str,
    start: u32,
    end: u32,
) -> bool {
    let Some((token_start, token_end)) = full_token(source, start as usize, end as usize) else {
        return false;
    };
    token_start == start as usize && token_end == end as usize
}
