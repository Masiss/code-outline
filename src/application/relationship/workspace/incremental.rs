//! Incremental relationship snapshot patching for live edits.

use crate::engine::source::Edit;
use crate::language::Language;

use super::super::types::*;

mod helpers;
mod lines;
mod update;

pub(super) use update::try_upsert;
pub(in crate::application::relationship) use update::{isolated_digits, minimal_edit_pub};

use helpers::{contains, full_token, is_identifier_byte, overlaps};
use lines::{delete_line, insert_line};

pub(in crate::application::relationship) fn patch_snapshot(
    snapshot: &mut RelationshipSnapshot,
    language: Language,
    before_source: &str,
    edit: &Edit,
    after_source: &str,
    limits: RelationshipLimits,
    update_fingerprint: bool,
) -> Option<(RelationshipDelta, bool, Vec<String>)> {
    let outcome = if edit.start == edit.end {
        insert_line(
            limits,
            language,
            snapshot,
            before_source,
            edit,
            after_source,
        )
    } else if edit.replacement.is_empty() {
        delete_line(
            limits,
            language,
            snapshot,
            before_source,
            edit,
            after_source,
        )
    } else {
        token_edit(
            snapshot,
            language,
            before_source,
            edit,
            after_source,
            limits,
        )
    };
    let outcome = outcome?;
    snapshot.source_bytes = u32::try_from(after_source.len()).ok()?;
    if update_fingerprint {
        snapshot.source_fingerprint = fnv1a(after_source);
    }
    Some(outcome)
}

fn delta_flags(snapshot: &RelationshipSnapshot) -> bool {
    snapshot.coverage.truncated() || !snapshot.coverage.lexical_usages
}

fn base_delta(snapshot: &RelationshipSnapshot) -> RelationshipDelta {
    RelationshipDelta {
        changes: Vec::new(),
        affected_usages: Vec::new(),
        changes_truncated: false,
        affected_truncated: false,
        coverage_uncertain: delta_flags(snapshot),
    }
}

fn token_edit(
    snapshot: &mut RelationshipSnapshot,
    language: Language,
    before_source: &str,
    edit: &Edit,
    after_source: &str,
    limits: RelationshipLimits,
) -> Option<(RelationshipDelta, bool, Vec<String>)> {
    let before_len = (edit.end - edit.start) as usize;
    if edit.replacement.len() != before_len {
        return None;
    }
    let start = edit.start as usize;
    let end = edit.end as usize;
    let old_part = before_source.get(start..end)?;
    let new_part = edit.replacement.as_str();
    if old_part.contains('\n') || new_part.contains('\n') {
        return None;
    }
    let mut declaration_hit = None;
    for (index, declaration) in snapshot.declarations.iter().enumerate() {
        if contains(declaration.name_range, edit) {
            if declaration_hit.is_some() {
                return None;
            }
            declaration_hit = Some(index);
        }
        if overlaps(declaration.name_range, edit) && !contains(declaration.name_range, edit) {
            return None;
        }
    }
    let mut usage_hit = None;
    for (index, usage) in snapshot.usages.iter().enumerate() {
        if contains(usage.range, edit) {
            if usage_hit.is_some() || declaration_hit.is_some() {
                return None;
            }
            usage_hit = Some(index);
        }
        if overlaps(usage.range, edit) && !contains(usage.range, edit) {
            return None;
        }
    }
    for binding in &snapshot.bindings {
        if overlaps(binding.range, edit) {
            return None;
        }
    }
    for import in &snapshot.imports {
        if overlaps(import.range, edit) {
            return None;
        }
    }
    for export in &snapshot.exports {
        if overlaps(export.range, edit) {
            return None;
        }
    }
    if let Some(index) = declaration_hit {
        let name_range = snapshot.declarations[index].name_range;
        let old_name = before_source.get(name_range.start as usize..name_range.end as usize)?;
        let new_name = after_source.get(name_range.start as usize..name_range.end as usize)?;
        if old_name.len() != new_name.len() || old_name == new_name {
            return None;
        }
        if !old_name.bytes().all(is_identifier_byte) || !new_name.bytes().all(is_identifier_byte) {
            return None;
        }
        for (other, declaration) in snapshot.declarations.iter().enumerate() {
            if other != index && (declaration.name == old_name || declaration.name == new_name) {
                return None;
            }
        }
        for binding in &snapshot.bindings {
            if binding.name == old_name || binding.name == new_name {
                return None;
            }
        }
        if !snapshot.imports.is_empty() || !snapshot.exports.is_empty() {
            return None;
        }
        if snapshot.usages.iter().any(|usage| {
            (usage.name == old_name || usage.name == new_name)
                && (!usage.qualifier.is_empty()
                    || !matches!(
                        usage.evidence,
                        RelationshipEvidence::LexicalCandidate
                            | RelationshipEvidence::Unresolved
                            | RelationshipEvidence::Ambiguous
                    ))
        }) {
            return None;
        }
        let mut affected = Vec::new();
        for usage in &snapshot.usages {
            if usage.name == old_name
                && usage.target == Some(index as u32)
                && usage.evidence != RelationshipEvidence::LocalBinding
                && affected.len() < limits.max_affected_usages
            {
                affected.push(AffectedUsage {
                    name: usage.name.clone(),
                    range: usage.range,
                    form: usage.form,
                    enclosing: usage.enclosing,
                    evidence: usage.evidence,
                    change_kind: RelationshipChangeKind::Renamed,
                });
            }
        }
        snapshot.declarations[index].name = new_name.to_owned();
        {
            let declaration = &mut snapshot.declarations[index];
            let top_level = declaration.parent.is_none() && !declaration.member;
            let exported = crate::application::relationship::extract::declaration_exported(
                after_source,
                language,
                new_name,
                declaration.range.start,
                declaration.name_range.start,
                top_level,
            );
            declaration.exported = exported;
            declaration.visibility =
                crate::application::relationship::extract::declaration_visibility(
                    after_source,
                    language,
                    new_name,
                    top_level,
                    exported,
                    declaration.name_range.start,
                );
        }
        for usage in &mut snapshot.usages {
            if usage.name == old_name {
                usage.target = None;
                usage.evidence = RelationshipEvidence::Unresolved;
            } else if usage.name == new_name {
                usage.target = Some(index as u32);
                usage.evidence = RelationshipEvidence::LexicalCandidate;
            }
        }
        let mut delta = base_delta(snapshot);
        delta.changes.push(RelationshipChange {
            kind: RelationshipChangeKind::Renamed,
            name: old_name.to_owned(),
            new_name: Some(new_name.to_owned()),
            before: Some(snapshot.declarations[index].range),
            after: Some(snapshot.declarations[index].range),
            evidence: RelationshipEvidence::SyntaxFact,
        });
        delta.affected_usages = affected;
        return Some((delta, true, vec![old_name.to_owned(), new_name.to_owned()]));
    }
    if let Some(index) = usage_hit {
        let range = snapshot.usages[index].range;
        let old_name = before_source.get(range.start as usize..range.end as usize)?;
        let new_name = after_source.get(range.start as usize..range.end as usize)?;
        if old_name.len() != new_name.len() || old_name == new_name {
            return None;
        }
        if !old_name.bytes().all(is_identifier_byte) || !new_name.bytes().all(is_identifier_byte) {
            return None;
        }
        if snapshot
            .declarations
            .iter()
            .any(|declaration| declaration.name == old_name || declaration.name == new_name)
        {
            return None;
        }
        if snapshot
            .bindings
            .iter()
            .any(|binding| binding.name == old_name || binding.name == new_name)
            || !snapshot.imports.is_empty()
            || !snapshot.exports.is_empty()
        {
            return None;
        }
        for (other, usage) in snapshot.usages.iter().enumerate() {
            if other != index
                && (usage.name == old_name || usage.name == new_name)
                && (usage.target.is_some() || usage.evidence != RelationshipEvidence::Unresolved)
            {
                return None;
            }
        }
        if snapshot.usages[index].target.is_some()
            || snapshot.usages[index].evidence != RelationshipEvidence::Unresolved
        {
            return None;
        }
        snapshot.usages[index].name = new_name.to_owned();
        return Some((
            base_delta(snapshot),
            true,
            vec![old_name.to_owned(), new_name.to_owned()],
        ));
    }
    // Pure numeric literal change: literal type and every range are unchanged.
    let old_digits = old_part.bytes().all(|byte| byte.is_ascii_digit()) && !old_part.is_empty();
    let new_digits = new_part.bytes().all(|byte| byte.is_ascii_digit());
    if !old_digits || !new_digits {
        return None;
    }
    let (token_start, token_end) = full_token(before_source, start, end)?;
    if token_start == start && token_end == end {
        // A standalone number token (not embedded in an identifier).
        let old_token = before_source.get(token_start..token_end)?;
        let new_token = after_source.get(token_start..token_end)?;
        if !old_token
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
            || !new_token
                .bytes()
                .all(|byte| byte.is_ascii_digit() || byte == b'.')
        {
            return None;
        }
        return Some((base_delta(snapshot), true, Vec::new()));
    }
    None
}
