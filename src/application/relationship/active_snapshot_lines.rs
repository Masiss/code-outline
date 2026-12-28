//! Line insertion/deletion patching for compact active relationship snapshots.

use crate::application::relationship::extract;
use crate::application::relationship::types::{
    RelationshipChange, RelationshipChangeKind, RelationshipDelta, RelationshipEvidence,
    RelationshipLimits,
};
use crate::application::types::ByteRange;
use crate::engine::source::Edit;
use crate::language::Language;

use super::active_snapshot::{ActiveDeclaration, ActiveSnapshot};
use super::workspace::incremental::line_edit_preserves_tokens;

const NONE: u32 = u32::MAX;

fn source_text(source: &str, range: ByteRange) -> Option<&str> {
    source.get(range.start as usize..range.end as usize)
}

fn shift_range(range: ByteRange, delta: i64) -> Option<ByteRange> {
    let start = i64::from(range.start) + delta;
    let end = i64::from(range.end) + delta;
    if start < 0 || end < 0 || start > i64::from(u32::MAX) || end > i64::from(u32::MAX) {
        return None;
    }
    Some(ByteRange {
        start: start as u32,
        end: end as u32,
    })
}

fn shift_after(range: &mut ByteRange, position: u32, delta: i64) -> Option<()> {
    if range.start >= position {
        *range = shift_range(*range, delta)?;
    }
    Some(())
}

fn adjust_after(index: &mut u32, position: u32, delta: i64) -> Option<()> {
    if *index == NONE || *index < position {
        return Some(());
    }
    let mapped = i64::from(*index) + delta;
    if mapped < 0 || mapped > i64::from(u32::MAX) {
        return None;
    }
    *index = mapped as u32;
    Some(())
}

fn contains_point(range: ByteRange, point: u32) -> bool {
    range.start < point && point < range.end
}

fn overlaps(range: ByteRange, edit: &Edit) -> bool {
    range.start < edit.end && range.end > edit.start
}

fn base_delta(snapshot: &ActiveSnapshot) -> RelationshipDelta {
    RelationshipDelta {
        changes: Vec::new(),
        affected_usages: Vec::new(),
        changes_truncated: false,
        affected_truncated: false,
        coverage_uncertain: snapshot.coverage.truncated() || !snapshot.coverage.lexical_usages,
    }
}

fn validate_standalone(
    language: Language,
    line: &str,
    limits: RelationshipLimits,
) -> Option<crate::application::relationship::RelationshipSnapshot> {
    let parsed_line = crate::parse_outline(line, language).ok()?;
    if !parsed_line.diagnostics.is_empty()
        || !parsed_line.documentation_fragments.is_empty()
        || parsed_line.declarations.is_empty()
    {
        return None;
    }
    let standalone = extract::snapshot(line, language, &parsed_line, limits);
    if standalone.coverage.declarations_truncated
        || !standalone.usages.is_empty()
        || !standalone.bindings.is_empty()
        || !standalone.imports.is_empty()
        || !standalone.exports.is_empty()
    {
        return None;
    }
    Some(standalone)
}

pub(super) fn patch_line_edit(
    snapshot: &mut ActiveSnapshot,
    language: Language,
    before_source: &str,
    edit: &Edit,
    after_source: &str,
    limits: RelationshipLimits,
) -> Option<(RelationshipDelta, bool, Vec<String>)> {
    if edit.start == edit.end {
        insert_line(
            snapshot,
            language,
            before_source,
            edit,
            after_source,
            limits,
        )
    } else if edit.replacement.is_empty() {
        delete_line(
            snapshot,
            language,
            before_source,
            edit,
            after_source,
            limits,
        )
    } else {
        let _ = after_source;
        None
    }
}

fn insert_line(
    snapshot: &mut ActiveSnapshot,
    language: Language,
    before_source: &str,
    edit: &Edit,
    after_source: &str,
    limits: RelationshipLimits,
) -> Option<(RelationshipDelta, bool, Vec<String>)> {
    let pos = edit.start;
    if pos > 0 && before_source.as_bytes().get(pos as usize - 1) != Some(&b'\n') {
        return None;
    }
    let line = edit.replacement.as_str();
    if !line.ends_with('\n') || line[..line.len() - 1].contains('\n') {
        return None;
    }
    if !line_edit_preserves_tokens(language, before_source, edit, after_source) {
        return None;
    }
    let standalone = validate_standalone(language, line, limits)?;
    let inserted_len = u32::try_from(standalone.declarations.len()).ok()?;
    if snapshot
        .declarations
        .len()
        .saturating_add(standalone.declarations.len())
        > limits.max_declarations_per_file
    {
        return None;
    }
    let insert_index = snapshot
        .declarations
        .iter()
        .take_while(|declaration| declaration.range.start < pos)
        .count();
    if snapshot.declarations[insert_index..]
        .iter()
        .any(|declaration| declaration.range.start < pos)
    {
        return None;
    }
    // Reject insertion inside any existing declaration/usage/binding/import/export.
    if snapshot.declarations.iter().any(|d| {
        contains_point(d.range, pos)
            || contains_point(d.name_range, pos)
            || contains_point(d.signature_range, pos)
    }) || snapshot.usages.iter().any(|u| contains_point(u.range, pos))
        || snapshot
            .bindings
            .iter()
            .any(|b| contains_point(b.range, pos))
        || snapshot.imports.iter().any(|r| contains_point(*r, pos))
        || snapshot.exports.iter().any(|r| contains_point(*r, pos))
    {
        return None;
    }
    let inserted_names: Vec<&str> = standalone
        .declarations
        .iter()
        .map(|declaration| declaration.name.as_str())
        .collect();
    if snapshot.declarations.iter().any(|declaration| {
        source_text(before_source, declaration.name_range)
            .is_some_and(|name| inserted_names.contains(&name))
    }) || snapshot.usages.iter().any(|usage| {
        source_text(before_source, usage.range).is_some_and(|name| inserted_names.contains(&name))
    }) {
        return None;
    }

    let delta_len =
        i64::from(pos.checked_add(edit.replacement.len() as u32)?).checked_sub(i64::from(pos))?;
    let _ = delta_len;
    let shift = i64::try_from(edit.replacement.len()).ok()?;
    for declaration in &mut snapshot.declarations {
        shift_after(&mut declaration.name_range, pos, shift)?;
        shift_after(&mut declaration.range, pos, shift)?;
        shift_after(&mut declaration.signature_range, pos, shift)?;
        adjust_after(
            &mut declaration.parent,
            insert_index as u32,
            i64::from(inserted_len),
        )?;
    }
    for usage in &mut snapshot.usages {
        shift_after(&mut usage.range, pos, shift)?;
        adjust_after(
            &mut usage.target,
            insert_index as u32,
            i64::from(inserted_len),
        )?;
        adjust_after(
            &mut usage.enclosing,
            insert_index as u32,
            i64::from(inserted_len),
        )?;
    }
    for binding in &mut snapshot.bindings {
        shift_after(&mut binding.range, pos, shift)?;
    }
    for range in &mut snapshot.imports {
        shift_after(range, pos, shift)?;
    }
    for range in &mut snapshot.exports {
        shift_after(range, pos, shift)?;
    }

    let mut inserted = Vec::with_capacity(standalone.declarations.len());
    for declaration in &standalone.declarations {
        let mut name_range = declaration.name_range;
        let mut range = declaration.range;
        let mut signature_range = declaration.signature_range;
        shift_after(&mut name_range, 0, i64::from(pos))?;
        shift_after(&mut range, 0, i64::from(pos))?;
        shift_after(&mut signature_range, 0, i64::from(pos))?;
        if range.end > pos + edit.replacement.len() as u32 {
            return None;
        }
        inserted.push(ActiveDeclaration {
            kind: declaration.kind,
            name_range,
            range,
            signature_range,
            parent: declaration
                .parent
                .map(|parent| parent + insert_index as u32)
                .unwrap_or(NONE),
            member: declaration.member,
            exported: declaration.exported,
            visibility: declaration.visibility,
        });
    }
    snapshot
        .declarations
        .splice(insert_index..insert_index, inserted);
    // Validate compact declaration metadata against the parsed result later via
    // the caller's declarations_match_parsed check; refresh exported/visibility
    // flags are also validated there.
    snapshot.source_bytes = u32::try_from(after_len(before_source, edit)).ok()?;
    let delta = base_delta(snapshot);
    let mut added = Vec::new();
    for index in insert_index..insert_index + inserted_len as usize {
        let declaration = &snapshot.declarations[index];
        added.push(RelationshipChange {
            kind: RelationshipChangeKind::Added,
            name: source_text(after_source, declaration.name_range)
                .unwrap_or("")
                .to_owned(),
            new_name: None,
            before: None,
            after: Some(declaration.range),
            evidence: RelationshipEvidence::SyntaxFact,
        });
    }
    let mut delta = delta;
    delta.changes = added;
    super::workspace::incremental::finalize_delta_changes(&mut delta, limits);
    Some((delta, true, Vec::new()))
}

fn after_len(before: &str, edit: &Edit) -> usize {
    before.len() - (edit.end - edit.start) as usize + edit.replacement.len()
}

fn delete_line(
    snapshot: &mut ActiveSnapshot,
    language: Language,
    before_source: &str,
    edit: &Edit,
    after_source: &str,
    limits: RelationshipLimits,
) -> Option<(RelationshipDelta, bool, Vec<String>)> {
    let start = edit.start as usize;
    let end = edit.end as usize;
    if start > 0 && before_source.as_bytes().get(start - 1) != Some(&b'\n') {
        return None;
    }
    let removed = before_source.get(start..end)?;
    if !removed.ends_with('\n') || removed[..removed.len() - 1].contains('\n') {
        return None;
    }
    if !line_edit_preserves_tokens(language, before_source, edit, after_source) {
        return None;
    }
    let standalone = validate_standalone(language, removed, limits)?;
    let first = snapshot
        .declarations
        .iter()
        .position(|declaration| declaration.range.start >= edit.start)?;
    let mut removed_count = 0usize;
    while first + removed_count < snapshot.declarations.len()
        && snapshot.declarations[first + removed_count].range.start >= edit.start
        && snapshot.declarations[first + removed_count].range.end <= edit.end
    {
        removed_count += 1;
    }
    if removed_count == 0 || removed_count != standalone.declarations.len() {
        return None;
    }
    if snapshot.declarations.iter().any(|other| {
        overlaps(other.range, edit)
            && !(other.range.start >= edit.start && other.range.end <= edit.end)
    }) || snapshot.usages.iter().any(|usage| {
        overlaps(usage.range, edit)
            || usage.target != NONE
                && usage.target >= first as u32
                && usage.target < (first + removed_count) as u32
            || usage.enclosing != NONE
                && usage.enclosing >= first as u32
                && usage.enclosing < (first + removed_count) as u32
    }) || snapshot.bindings.iter().any(|b| overlaps(b.range, edit))
        || snapshot.imports.iter().any(|r| overlaps(*r, edit))
        || snapshot.exports.iter().any(|r| overlaps(*r, edit))
    {
        return None;
    }
    if snapshot.declarations.iter().any(|declaration| {
        declaration.parent != NONE
            && declaration.parent >= first as u32
            && declaration.parent < (first + removed_count) as u32
    }) {
        return None;
    }
    let removed_start = first as u32;
    let removed_end = (first + removed_count) as u32;
    let delta_range = -i64::try_from(end - start).ok()?;
    let removed_changes: Vec<RelationshipChange> = snapshot.declarations
        [first..first + removed_count]
        .iter()
        .map(|declaration| RelationshipChange {
            kind: RelationshipChangeKind::Removed,
            name: source_text(before_source, declaration.name_range)
                .unwrap_or("")
                .to_owned(),
            new_name: None,
            before: Some(declaration.range),
            after: None,
            evidence: RelationshipEvidence::SyntaxFact,
        })
        .collect();
    snapshot.declarations.drain(first..first + removed_count);
    for declaration in &mut snapshot.declarations {
        shift_after(&mut declaration.name_range, edit.end, delta_range)?;
        shift_after(&mut declaration.range, edit.end, delta_range)?;
        shift_after(&mut declaration.signature_range, edit.end, delta_range)?;
        if declaration.parent != NONE {
            if declaration.parent >= removed_start && declaration.parent < removed_end {
                return None;
            }
            if declaration.parent >= removed_end {
                declaration.parent -= removed_count as u32;
            }
        }
    }
    for usage in &mut snapshot.usages {
        shift_after(&mut usage.range, edit.end, delta_range)?;
        if usage.target != NONE {
            if usage.target >= removed_start && usage.target < removed_end {
                return None;
            }
            if usage.target >= removed_end {
                usage.target -= removed_count as u32;
            }
        }
        if usage.enclosing != NONE {
            if usage.enclosing >= removed_start && usage.enclosing < removed_end {
                return None;
            }
            if usage.enclosing >= removed_end {
                usage.enclosing -= removed_count as u32;
            }
        }
    }
    for binding in &mut snapshot.bindings {
        shift_after(&mut binding.range, edit.end, delta_range)?;
    }
    for range in &mut snapshot.imports {
        shift_after(range, edit.end, delta_range)?;
    }
    for range in &mut snapshot.exports {
        shift_after(range, edit.end, delta_range)?;
    }
    snapshot.source_bytes = u32::try_from(after_len(before_source, edit)).ok()?;
    let mut delta = base_delta(snapshot);
    delta.changes = removed_changes;
    super::workspace::incremental::finalize_delta_changes(&mut delta, limits);
    Some((delta, true, Vec::new()))
}
