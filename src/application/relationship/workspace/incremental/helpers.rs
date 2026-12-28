//! Shared edit and snapshot shift helpers for incremental relationship updates.

use crate::application::types::ByteRange;
use crate::engine::source::Edit;
use crate::language::Language;

use crate::application::relationship::types::RelationshipSnapshot;

pub(super) fn minimal_edit(before: &str, after: &str) -> Option<Edit> {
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
    let replacement = after[prefix..after.len() - suffix].to_owned();
    Some(Edit::new(prefix as u32, end as u32, replacement))
}

pub(in crate::application::relationship) fn is_identifier_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$')
}

pub(in crate::application::relationship) fn full_token(
    text: &str,
    start: usize,
    end: usize,
) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    if start > bytes.len() || end > bytes.len() {
        return None;
    }
    let mut left = start;
    while left > 0 && is_identifier_byte(bytes[left - 1]) {
        left -= 1;
    }
    let mut right = end;
    while right < bytes.len() && is_identifier_byte(bytes[right]) {
        right += 1;
    }
    Some((left, right))
}

pub(in crate::application::relationship) fn contains(range: ByteRange, edit: &Edit) -> bool {
    edit.start >= range.start && edit.end <= range.end
}

pub(in crate::application::relationship) fn overlaps(range: ByteRange, edit: &Edit) -> bool {
    range.start < edit.end && range.end > edit.start
}

pub(super) fn shift_range(range: &mut ByteRange, position: u32, delta: i64) -> Option<()> {
    if range.start >= position {
        let start = i64::from(range.start) + delta;
        let end = i64::from(range.end) + delta;
        if start < 0 || end < 0 || start > i64::from(u32::MAX) || end > i64::from(u32::MAX) {
            return None;
        }
        range.start = start as u32;
        range.end = end as u32;
        Some(())
    } else if range.end > position {
        None
    } else {
        Some(())
    }
}

pub(super) fn shift_option(range: &mut Option<ByteRange>, position: u32, delta: i64) -> Option<()> {
    if let Some(range) = range {
        shift_range(range, position, delta)?;
    }
    Some(())
}

pub(super) fn shift_snapshot(
    snapshot: &mut RelationshipSnapshot,
    position: u32,
    delta: i64,
    insert_index: Option<(u32, u32)>,
    delete_index: Option<(u32, u32)>,
) -> Option<()> {
    for declaration in &mut snapshot.declarations {
        for range in [
            &mut declaration.name_range,
            &mut declaration.range,
            &mut declaration.signature_range,
        ] {
            shift_range(range, position, delta)?;
        }
        if let Some(parent) = &mut declaration.parent {
            if let Some((removed_start, removed_count)) = delete_index {
                if *parent >= removed_start && *parent < removed_start + removed_count {
                    return None;
                }
                if *parent >= removed_start + removed_count {
                    *parent -= removed_count;
                }
            }
            if let Some((insert_at, inserted_count)) = insert_index
                && *parent >= insert_at
            {
                *parent += inserted_count;
            }
        }
    }
    for usage in &mut snapshot.usages {
        shift_range(&mut usage.range, position, delta)?;
        if let Some((removed_start, removed_count)) = delete_index {
            if usage.enclosing.is_some_and(|value| {
                value >= removed_start && value < removed_start + removed_count
            }) || usage.target.is_some_and(|value| {
                value >= removed_start && value < removed_start + removed_count
            }) {
                return None;
            }
            if let Some(value) = &mut usage.enclosing
                && *value >= removed_start + removed_count
            {
                *value -= removed_count;
            }
            if let Some(value) = &mut usage.target
                && *value >= removed_start + removed_count
            {
                *value -= removed_count;
            }
        }
        if let Some((insert_at, inserted_count)) = insert_index {
            if let Some(value) = &mut usage.enclosing
                && *value >= insert_at
            {
                *value += inserted_count;
            }
            if let Some(value) = &mut usage.target
                && *value >= insert_at
            {
                *value += inserted_count;
            }
        }
    }
    for binding in &mut snapshot.bindings {
        shift_range(&mut binding.range, position, delta)?;
        shift_range(&mut binding.scope_range, position, delta)?;
    }
    for import in &mut snapshot.imports {
        shift_range(&mut import.range, position, delta)?;
        shift_option(&mut import.name_range, position, delta)?;
        shift_option(&mut import.local_range, position, delta)?;
    }
    for export in &mut snapshot.exports {
        shift_range(&mut export.range, position, delta)?;
        shift_option(&mut export.name_range, position, delta)?;
    }
    if let Some(semantics) = snapshot.semantics.as_mut() {
        for contract in &mut semantics.contracts {
            adjust_index(&mut contract.declaration, insert_index, delete_index)?;
        }
        for fact in &mut semantics.returns {
            adjust_index(&mut fact.declaration, insert_index, delete_index)?;
            shift_range(&mut fact.range, position, delta)?;
        }
        for fact in &mut semantics.declaration_types {
            adjust_index(&mut fact.declaration, insert_index, delete_index)?;
        }
        for fact in &mut semantics.variables {
            adjust_option_index(&mut fact.declaration, insert_index, delete_index)?;
            shift_option(&mut fact.initializer_range, position, delta)?;
        }
        for fact in &mut semantics.flow {
            adjust_index(&mut fact.declaration, insert_index, delete_index)?;
        }
        for fact in &mut semantics.unreachable {
            adjust_option_index(&mut fact.declaration, insert_index, delete_index)?;
            shift_range(&mut fact.range, position, delta)?;
        }
        for fact in &mut semantics.assignments {
            adjust_option_index(&mut fact.declaration, insert_index, delete_index)?;
            shift_range(&mut fact.target_range, position, delta)?;
            shift_range(&mut fact.value_range, position, delta)?;
        }
        for fact in &mut semantics.return_expressions {
            adjust_index(&mut fact.declaration, insert_index, delete_index)?;
            shift_range(&mut fact.range, position, delta)?;
            shift_range(&mut fact.expression_range, position, delta)?;
        }
        for fact in &mut semantics.heritage {
            adjust_index(&mut fact.declaration, insert_index, delete_index)?;
        }
        for fact in &mut semantics.nullable_accesses {
            shift_range(&mut fact.range, position, delta)?;
        }
    }
    Some(())
}

pub(super) fn adjust_index(
    value: &mut u32,
    insert_index: Option<(u32, u32)>,
    delete_index: Option<(u32, u32)>,
) -> Option<()> {
    if let Some((removed_start, removed_count)) = delete_index {
        if *value >= removed_start && *value < removed_start + removed_count {
            return None;
        }
        if *value >= removed_start + removed_count {
            *value -= removed_count;
        }
    }
    if let Some((insert_at, inserted_count)) = insert_index
        && *value >= insert_at
    {
        *value += inserted_count;
    }
    Some(())
}

pub(super) fn adjust_option_index(
    value: &mut Option<u32>,
    insert_index: Option<(u32, u32)>,
    delete_index: Option<(u32, u32)>,
) -> Option<()> {
    if let Some(value) = value {
        adjust_index(value, insert_index, delete_index)?;
    }
    Some(())
}

/// Certify that a line insertion/deletion does not change the relationship
/// scanner's token sequence before or after the edited line. Tokens are
/// compared by kind, line-break flag and source text; tokens inside the
/// inserted/removed line must also match the standalone line tokenization.
/// This rejects edits inside comments/strings or unterminated constructs that
/// would swallow or alter following tokens.
pub(in crate::application::relationship) fn line_edit_preserves_tokens(
    language: Language,
    before: &str,
    edit: &Edit,
    after: &str,
) -> bool {
    use crate::application::relationship::lexical::tokenize;

    let before_stream = tokenize(before, language);
    let after_stream = tokenize(after, language);
    let old_tokens = before_stream.view();
    let new_tokens = after_stream.view();
    let old_tokens: Vec<_> = old_tokens.iter().collect();
    let new_tokens: Vec<_> = new_tokens.iter().collect();
    let start = edit.start as usize;
    let end = edit.end as usize;
    let inserted_end = start + edit.replacement.len();
    if !before.is_char_boundary(start)
        || !before.is_char_boundary(end)
        || !after.is_char_boundary(start)
        || !after.is_char_boundary(inserted_end)
    {
        return false;
    }
    // No token may straddle the edit boundaries.
    if old_tokens
        .iter()
        .any(|token| (token.start as usize) < start && (token.end as usize) > start)
        || old_tokens
            .iter()
            .any(|token| (token.start as usize) < end && (token.end as usize) > end)
    {
        return false;
    }
    // Prefix before the edit must be identical.
    let prefix_old: Vec<_> = old_tokens
        .iter()
        .copied()
        .filter(|token| (token.end as usize) <= start)
        .collect();
    let prefix_new: Vec<_> = new_tokens
        .iter()
        .copied()
        .filter(|token| (token.end as usize) <= start)
        .collect();
    if prefix_old.len() != prefix_new.len() {
        return false;
    }
    for (old, new) in prefix_old.iter().zip(&prefix_new) {
        if old.kind != new.kind
            || old.flags != new.flags
            || old.start != new.start
            || old.end != new.end
            || old.text(before) != new.text(after)
        {
            return false;
        }
    }
    let old_suffix: Vec<_> = old_tokens
        .iter()
        .copied()
        .filter(|token| token.start as usize >= end)
        .collect();
    let new_suffix: Vec<_> = new_tokens
        .iter()
        .copied()
        .filter(|token| token.start as usize >= inserted_end)
        .collect();
    if old_suffix.len() != new_suffix.len() {
        return false;
    }
    let delta = i64::from(edit.replacement.len() as u32) - i64::from(edit.end - edit.start);
    for (old, new) in old_suffix.iter().zip(&new_suffix) {
        let shifted_start = i64::from(old.start) + delta;
        let shifted_end = i64::from(old.end) + delta;
        if old.kind != new.kind
            || old.flags != new.flags
            || i64::from(new.start) != shifted_start
            || i64::from(new.end) != shifted_end
            || old.text(before) != new.text(after)
        {
            return false;
        }
    }
    // The edited line itself must tokenize as a self-contained statement in
    // the new source (and have the same tokens it did when removed).
    let line_source = if edit.start == edit.end {
        edit.replacement.as_str()
    } else {
        before.get(start..end).unwrap_or("")
    };
    let line_stream = tokenize(line_source, language);
    let line_tokens: Vec<_> = line_stream.view().iter().collect();
    if line_tokens.is_empty() {
        return false;
    }
    let edited_tokens: Vec<_> = if edit.start == edit.end {
        new_tokens
            .iter()
            .copied()
            .filter(|token| token.start as usize >= start && (token.end as usize) <= inserted_end)
            .collect()
    } else {
        old_tokens
            .iter()
            .copied()
            .filter(|token| token.start as usize >= start && (token.end as usize) <= end)
            .collect()
    };
    if edited_tokens.len() != line_tokens.len() {
        return false;
    }
    if let Some((first, last)) = edited_tokens.first().zip(edited_tokens.last()) {
        let range_end = if edit.start == edit.end {
            inserted_end
        } else {
            end
        };
        if (first.start as usize) < start
            || (last.end as usize) > range_end
            || edited_tokens
                .iter()
                .any(|token| (token.start as usize) < start || (token.end as usize) > range_end)
        {
            return false;
        }
    }
    for (line_token, token) in line_tokens.iter().zip(&edited_tokens) {
        if line_token.kind != token.kind
            || line_token.flags != token.flags
            || line_token.text(line_source)
                != token.text(if edit.start == edit.end {
                    after
                } else {
                    before
                })
        {
            return false;
        }
    }
    true
}
