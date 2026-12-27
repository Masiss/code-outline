//! Conservative incremental workspace-index updates for local line/token edits.

use crate::application::workspace::types::{
    FileRevision, IndexOutcome, WorkspaceError, WorkspacePath,
};
use crate::engine::source::Edit;
use crate::language::Language;
use crate::outline::ParseResult;

use super::name_index::{NameIndex, bucket_bytes, hash_name};
use super::storage::{FileEntry, IndexRef, Symbols, file_logical_bytes, path_storage_bytes};
use super::symbolize::build_symbols;
use super::{FileState, WorkspaceIndex};

fn minimal_edit(before: &str, after: &str) -> Option<Edit> {
    if before == after || before.len() > u32::MAX as usize || after.len() > u32::MAX as usize {
        return None;
    }
    let left = before.as_bytes();
    let right = after.as_bytes();
    let common = left.len().min(right.len());
    let mut prefix = 0usize;
    while prefix + 8 <= common && left[prefix..prefix + 8] == right[prefix..prefix + 8] {
        prefix += 8;
    }
    while prefix < common && left[prefix] == right[prefix] {
        prefix += 1;
    }
    while prefix > 0 && (!before.is_char_boundary(prefix) || !after.is_char_boundary(prefix)) {
        prefix -= 1;
    }
    let max_suffix = common.saturating_sub(prefix);
    let mut suffix = 0usize;
    while suffix + 8 <= max_suffix
        && left[left.len() - suffix - 8..left.len() - suffix]
            == right[right.len() - suffix - 8..right.len() - suffix]
    {
        suffix += 8;
    }
    while suffix < max_suffix && left[left.len() - suffix - 1] == right[right.len() - suffix - 1] {
        suffix += 1;
    }
    while suffix > 0
        && (!before.is_char_boundary(before.len() - suffix)
            || !after.is_char_boundary(after.len() - suffix))
    {
        suffix -= 1;
    }
    let end = before.len() - suffix;
    debug_assert!(prefix <= end && before.is_char_boundary(prefix) && before.is_char_boundary(end));
    debug_assert!(after.is_char_boundary(prefix) && after.is_char_boundary(after.len() - suffix));
    Some(Edit::new(
        prefix as u32,
        end as u32,
        after[prefix..after.len() - suffix].to_owned(),
    ))
}

fn hash_total(index: &NameIndex, files: &super::files::WorkspaceFiles, hash: u32) -> usize {
    index.len(hash, &|reference| super::reference_hash(files, reference))
}

fn bucket_delta_for_hashes(
    index: &NameIndex,
    files: &super::files::WorkspaceFiles,
    entries: &[(u32, usize, usize)],
) -> isize {
    let mut delta = 0isize;
    for &(hash, old_file_count, new_file_count) in entries {
        let old_total = hash_total(index, files, hash);
        let new_total = old_total
            .saturating_sub(old_file_count)
            .saturating_add(new_file_count);
        let old_bytes = bucket_bytes(hash, old_total, old_total > 1, index);
        let new_bytes = bucket_bytes(hash, new_total, new_total > 1, index);
        delta += new_bytes as isize - old_bytes as isize;
    }
    delta
}

fn declaration_name_count(source: &str, parsed: &ParseResult, name: &str) -> usize {
    parsed
        .declarations
        .iter()
        .filter(|declaration| declaration.name.text(source) == Some(name))
        .count()
}

fn declarations_eq_except_name(
    before: &crate::outline::Declaration,
    after: &crate::outline::Declaration,
) -> bool {
    before == after
}

fn validate_same_length_edit(
    before_source: &str,
    before_parsed: &ParseResult,
    source: &str,
    parsed: &ParseResult,
    changed: Option<usize>,
) -> bool {
    if before_parsed.declarations.len() != parsed.declarations.len() {
        return false;
    }
    for (index, (old, new)) in before_parsed
        .declarations
        .iter()
        .zip(&parsed.declarations)
        .enumerate()
    {
        if !declarations_eq_except_name(old, new) {
            return false;
        }
        let old_name = old.name.text(before_source);
        let new_name = new.name.text(source);
        if index == changed.unwrap_or(usize::MAX) {
            if old_name == new_name {
                return false;
            }
        } else if old_name != new_name {
            return false;
        }
    }
    true
}

pub(super) fn try_upsert(
    workspace: &mut WorkspaceIndex,
    path_str: &str,
    language: Language,
    source: &str,
    parsed: &ParseResult,
    before_source: &str,
    before_parsed: &ParseResult,
) -> Result<Option<IndexOutcome>, WorkspaceError> {
    let path = WorkspacePath::new(path_str)?;
    let Some(entry) = workspace.files.get(&path) else {
        return Ok(None);
    };
    if !matches!(entry.state, FileState::Indexed)
        || entry.language != language
        || entry.source_identity
            != crate::application::types::source_content_identity(before_source)
        || entry.symbols.len() != before_parsed.declarations.len()
        || parsed.declarations.len() > workspace.limits.max_declarations
    {
        return Ok(None);
    }
    let Some(edit) = minimal_edit(before_source, source) else {
        return Ok(None);
    };
    let file_id = u32::try_from(entry.id).map_err(|_| WorkspaceError::RevisionExhausted)?;
    let old_logical = file_logical_bytes(&path, entry);
    let workspace_revision = workspace.next_revision()?;
    let revision = FileRevision(
        entry
            .revision
            .0
            .checked_add(1)
            .ok_or(WorkspaceError::RevisionExhausted)?,
    );

    let same_length = edit.end - edit.start == edit.replacement.len() as u32;

    if same_length && !edit.replacement.is_empty() {
        let containing = before_parsed.declarations.iter().position(|declaration| {
            declaration.name.start() <= edit.start && declaration.name.end() >= edit.end
        });
        if !validate_same_length_edit(before_source, before_parsed, source, parsed, containing) {
            return Ok(None);
        }
        let Some(symbol_index) = containing else {
            let entry = workspace.files.get_mut(&path).expect("entry checked");
            entry.revision = revision;
            entry.source_identity = crate::application::types::source_content_identity(source);
            workspace.revision = workspace_revision;
            return Ok(Some(IndexOutcome::Indexed {
                revision,
                declarations: entry.symbols.len(),
            }));
        };
        let name_range = before_parsed.declarations[symbol_index].name;
        let old_name = before_source
            .get(name_range.start() as usize..name_range.end() as usize)
            .unwrap_or("");
        let new_name = source
            .get(name_range.start() as usize..name_range.end() as usize)
            .unwrap_or("");
        if old_name.len() != new_name.len() || old_name == new_name {
            return Ok(None);
        }
        if declaration_name_count(before_source, before_parsed, old_name) != 1
            || declaration_name_count(before_source, before_parsed, new_name) != 0
        {
            return Ok(None);
        }
        let Some(old_symbol) = entry.symbols.get(symbol_index) else {
            return Ok(None);
        };
        let name_offset = old_symbol.name_offset() as usize;
        let name_len = old_symbol.name_len() as usize;
        if entry.name_arena.get(name_offset..name_offset + name_len) != Some(old_name) {
            return Ok(None);
        }
        let mut arena = entry.name_arena.to_string();
        arena.replace_range(name_offset..name_offset + name_len, new_name);
        let old_hash = hash_name(old_name);
        let new_hash = hash_name(new_name);
        let bucket_delta = bucket_delta_for_hashes(
            &workspace.names,
            &workspace.files,
            &[(old_hash, 1, 0), (new_hash, 0, 1)],
        );
        let new_logical = path_storage_bytes(path.as_str())
            .saturating_add(std::mem::size_of::<FileEntry>())
            .saturating_add(entry.symbols.byte_capacity())
            .saturating_add(arena.len().saturating_mul(2));
        let projected = (workspace.retained_bytes as isize - old_logical as isize
            + new_logical as isize
            + bucket_delta)
            .max(0) as usize;
        if projected > workspace.limits.max_retained_logical_bytes {
            return Ok(None);
        }
        if !workspace.names.remove_file(old_hash, file_id, &|value| {
            super::reference_hash(&workspace.files, value)
        }) {
            return Ok(None);
        }
        {
            let entry = workspace.files.get_mut(&path).expect("entry checked");
            entry.name_arena = arena.into_boxed_str();
            entry.revision = revision;
            entry.source_identity = crate::application::types::source_content_identity(source);
        }
        workspace.names.push(
            new_hash,
            IndexRef {
                file_id,
                symbol_index: symbol_index as u32,
            },
            &|value| super::reference_hash(&workspace.files, value),
        );
        workspace.retained_bytes = projected;
        workspace.revision = workspace_revision;
        return Ok(Some(IndexOutcome::Indexed {
            revision,
            declarations: before_parsed.declarations.len(),
        }));
    }

    // Line insertion/deletion of complete declarations (Wide fallback only).
    if !matches!(entry.symbols, Symbols::Wide(_)) {
        return Ok(None);
    }
    let old_len = before_parsed.declarations.len();
    let new_len = parsed.declarations.len();
    if edit.start == edit.end && new_len > old_len {
        let inserted_count = new_len - old_len;
        let pos = edit.start;
        let insert_index = before_parsed
            .declarations
            .iter()
            .take_while(|declaration| declaration.range.start() < pos)
            .count();
        if parsed.declarations.len() < insert_index + inserted_count {
            return Ok(None);
        }
        let inserted_end = edit
            .start
            .saturating_add(u32::try_from(edit.replacement.len()).unwrap_or(u32::MAX));
        if parsed.declarations[insert_index..insert_index + inserted_count]
            .iter()
            .any(|declaration| {
                declaration.range.start() < edit.start || declaration.range.end() > inserted_end
            })
        {
            return Ok(None);
        }
        let inserted_names: Vec<String> = parsed.declarations
            [insert_index..insert_index + inserted_count]
            .iter()
            .map(|declaration| declaration.name.text(source).unwrap_or("").to_owned())
            .collect();
        if inserted_names.iter().any(|name| name.is_empty())
            || inserted_names
                .iter()
                .any(|name| declaration_name_count(before_source, before_parsed, name) != 0)
        {
            return Ok(None);
        }
        let mut refs = Vec::new();
        for name in &inserted_names {
            refs.clear();
            workspace
                .names
                .copy_refs(hash_name(name), &mut refs, &|value| {
                    super::reference_hash(&workspace.files, value)
                });
            if refs.iter().any(|reference| reference.file_id == file_id) {
                return Ok(None);
            }
        }
        let Ok((symbols, arena)) = build_symbols(source, parsed, workspace.limits) else {
            return Ok(None);
        };
        let new_logical = try_new_logical(&path, &symbols, &arena)?;
        let mut counts = std::collections::BTreeMap::<u32, usize>::new();
        for name in &inserted_names {
            *counts.entry(hash_name(name)).or_default() += 1;
        }
        let bucket_entries: Vec<(u32, usize, usize)> = counts
            .iter()
            .map(|(&hash, &count)| (hash, 0, count))
            .collect();
        let bucket_delta =
            bucket_delta_for_hashes(&workspace.names, &workspace.files, &bucket_entries);
        let projected = (workspace.retained_bytes as isize - old_logical as isize
            + new_logical as isize
            + bucket_delta)
            .max(0) as usize;
        if projected > workspace.limits.max_retained_logical_bytes {
            return Ok(None);
        }
        if !workspace
            .names
            .shift_indices(file_id, insert_index as u32, inserted_count as i64)
        {
            return Ok(None);
        }
        {
            let entry = workspace.files.get_mut(&path).expect("entry checked");
            entry.symbols = symbols;
            entry.name_arena = arena;
            entry.revision = revision;
            entry.source_identity = crate::application::types::source_content_identity(source);
        }
        for (offset, name) in inserted_names.iter().enumerate() {
            workspace.names.push(
                hash_name(name),
                IndexRef {
                    file_id,
                    symbol_index: (insert_index + offset) as u32,
                },
                &|value| super::reference_hash(&workspace.files, value),
            );
        }
        workspace.retained_bytes = projected;
        workspace.declarations = workspace.declarations.saturating_add(inserted_count);
        workspace.revision = workspace_revision;
        return Ok(Some(IndexOutcome::Indexed {
            revision,
            declarations: new_len,
        }));
    }
    if edit.replacement.is_empty() && new_len < old_len {
        let removed_count = old_len - new_len;
        let Some(first) = before_parsed.declarations.iter().position(|declaration| {
            declaration.range.start() >= edit.start && declaration.range.end() <= edit.end
        }) else {
            return Ok(None);
        };
        if !before_parsed.declarations[first..first + removed_count]
            .iter()
            .all(|declaration| {
                declaration.range.start() >= edit.start && declaration.range.end() <= edit.end
            })
        {
            return Ok(None);
        }
        let removed_names: Vec<String> = before_parsed.declarations[first..first + removed_count]
            .iter()
            .map(|declaration| {
                declaration
                    .name
                    .text(before_source)
                    .unwrap_or("")
                    .to_owned()
            })
            .collect();
        for name in &removed_names {
            if declaration_name_count(before_source, before_parsed, name) != 1 {
                return Ok(None);
            }
        }
        let removed_hashes: Vec<u32> = removed_names.iter().map(|name| hash_name(name)).collect();
        let mut refs = Vec::new();
        for hash in &removed_hashes {
            refs.clear();
            workspace.names.copy_refs(*hash, &mut refs, &|value| {
                super::reference_hash(&workspace.files, value)
            });
            if refs.iter().any(|reference| {
                reference.file_id == file_id
                    && !((reference.symbol_index as usize) >= first
                        && (reference.symbol_index as usize) < first + removed_count)
            }) {
                return Ok(None);
            }
        }
        let Ok((symbols, arena)) = build_symbols(source, parsed, workspace.limits) else {
            return Ok(None);
        };
        let new_logical = try_new_logical(&path, &symbols, &arena)?;
        let bucket_entries: Vec<(u32, usize, usize)> =
            removed_hashes.iter().map(|&hash| (hash, 1, 0)).collect();
        let bucket_delta =
            bucket_delta_for_hashes(&workspace.names, &workspace.files, &bucket_entries);
        let projected = (workspace.retained_bytes as isize - old_logical as isize
            + new_logical as isize
            + bucket_delta)
            .max(0) as usize;
        if projected > workspace.limits.max_retained_logical_bytes {
            return Ok(None);
        }
        for hash in &removed_hashes {
            if !workspace.names.remove_file(*hash, file_id, &|value| {
                super::reference_hash(&workspace.files, value)
            }) {
                return Ok(None);
            }
        }
        if !workspace.names.shift_indices(
            file_id,
            (first + removed_count) as u32,
            -(removed_count as i64),
        ) {
            return Ok(None);
        }
        {
            let entry = workspace.files.get_mut(&path).expect("entry checked");
            entry.symbols = symbols;
            entry.name_arena = arena;
            entry.revision = revision;
            entry.source_identity = crate::application::types::source_content_identity(source);
        }
        workspace.retained_bytes = projected;
        workspace.declarations = workspace.declarations.saturating_sub(removed_count);
        workspace.revision = workspace_revision;
        return Ok(Some(IndexOutcome::Indexed {
            revision,
            declarations: new_len,
        }));
    }
    Ok(None)
}

fn try_new_logical(
    path: &WorkspacePath,
    symbols: &Symbols,
    arena: &str,
) -> Result<usize, WorkspaceError> {
    Ok(path_storage_bytes(path.as_str())
        .saturating_add(std::mem::size_of::<FileEntry>())
        .saturating_add(symbols.byte_capacity())
        .saturating_add(arena.len().saturating_mul(2)))
}
