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

/// Certify that a line insertion/deletion is lexically self-contained for the
/// relationship scanner. The shared line certificate rejects comments,
/// strings/templates, directives, region markup, escapes and unbalanced
/// delimiters; the line must also tokenize to at least one scanner token.
/// All other shapes fall back to full extraction.
pub(in crate::application::relationship) fn line_edit_preserves_tokens(
    language: Language,
    before: &str,
    edit: &Edit,
    after: &str,
) -> bool {
    use crate::application::edit_certificate::line_is_self_contained;
    use crate::application::relationship::lexical::tokenize;

    let line = if edit.start == edit.end {
        edit.replacement.as_str()
    } else {
        let Some(line) = before.get(edit.start as usize..edit.end as usize) else {
            return false;
        };
        line
    };
    if !line_is_self_contained(language, line) {
        return false;
    }
    let _ = after;
    !tokenize(line, language).view().is_empty()
}
