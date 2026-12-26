//! Incremental relationship snapshot patching for live edits.

use crate::application::relationship::extract;
use crate::engine::source::Edit;
use crate::language::Language;

use super::super::types::*;

mod helpers;
mod update;

pub(super) use update::try_upsert;
pub(in crate::application::relationship) use update::{isolated_digits, minimal_edit_pub};

use helpers::{contains, full_token, is_identifier_byte, overlaps, shift_range, shift_snapshot};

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
        token_edit(snapshot, before_source, edit, after_source, limits)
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

fn insert_line(
    limits: RelationshipLimits,
    language: Language,
    snapshot: &mut RelationshipSnapshot,
    before_source: &str,
    edit: &Edit,
    after_source: &str,
) -> Option<(RelationshipDelta, bool, Vec<String>)> {
    let pos = edit.start;
    if pos > 0 && before_source.as_bytes().get(pos as usize - 1) != Some(&b'\n') {
        return None;
    }
    let line = edit.replacement.as_str();
    if !line.ends_with('\n') || line[..line.len() - 1].contains('\n') {
        return None;
    }
    let parsed_line = crate::parse_outline(line, language).ok()?;
    if !parsed_line.diagnostics.is_empty()
        || !parsed_line.documentation_fragments.is_empty()
        || parsed_line.declarations.is_empty()
    {
        return None;
    }
    let standalone = extract::snapshot(line, language, &parsed_line, limits);
    if !standalone.usages.is_empty()
        || !standalone.bindings.is_empty()
        || !standalone.imports.is_empty()
        || !standalone.exports.is_empty()
    {
        return None;
    }
    let inserted_len = standalone.declarations.len() as u32;
    let insert_index = snapshot
        .declarations
        .iter()
        .take_while(|declaration| declaration.range.start < pos)
        .count() as u32;
    if snapshot.declarations[insert_index as usize..]
        .iter()
        .any(|declaration| declaration.range.start < pos)
    {
        return None;
    }
    let inserted_names: Vec<String> = standalone
        .declarations
        .iter()
        .map(|declaration| declaration.name.clone())
        .collect();
    if snapshot
        .declarations
        .iter()
        .any(|declaration| inserted_names.iter().any(|name| name == &declaration.name))
        || snapshot
            .usages
            .iter()
            .any(|usage| inserted_names.iter().any(|name| name == &usage.name))
    {
        return None;
    }
    if standalone.coverage.declarations_truncated {
        return None;
    }
    // Shift all pre-existing facts after the inserted line.
    shift_snapshot(
        snapshot,
        pos,
        edit.replacement.len() as i64,
        Some((insert_index, inserted_len)),
        None,
    )?;
    // Insert declarations with shifted ranges and remapped parent indices.
    let mut inserted_declarations = Vec::with_capacity(standalone.declarations.len());
    for mut declaration in standalone.declarations {
        for range in [
            &mut declaration.name_range,
            &mut declaration.range,
            &mut declaration.signature_range,
        ] {
            shift_range(range, 0, i64::from(pos))?;
        }
        if let Some(parent) = &mut declaration.parent {
            *parent += insert_index;
        }
        inserted_declarations.push(declaration);
    }
    let standalone_semantics = standalone.semantics;
    let mut inserted_variables = Vec::new();
    let mut inserted_types = Vec::new();
    if let Some(semantics) = standalone_semantics {
        if !semantics.contracts.is_empty()
            || !semantics.returns.is_empty()
            || !semantics.flow.is_empty()
            || !semantics.unreachable.is_empty()
            || !semantics.assignments.is_empty()
            || !semantics.return_expressions.is_empty()
            || !semantics.heritage.is_empty()
            || !semantics.nullable_accesses.is_empty()
        {
            return None;
        }
        for mut fact in semantics.variables {
            if fact.declaration.is_none() || fact.binding.is_some() {
                return None;
            }
            fact.declaration = fact.declaration.map(|index| index + insert_index);
            if let Some(range) = &mut fact.initializer_range {
                shift_range(range, 0, i64::from(pos))?;
            }
            inserted_variables.push(fact);
        }
        for mut fact in semantics.declaration_types {
            fact.declaration += insert_index;
            inserted_types.push(fact);
        }
    }
    snapshot.declarations.splice(
        insert_index as usize..insert_index as usize,
        inserted_declarations,
    );
    if let Some(semantics) = snapshot.semantics.as_mut() {
        for fact in inserted_variables {
            let position = semantics
                .variables
                .iter()
                .position(|existing| {
                    existing
                        .declaration
                        .is_some_and(|index| index >= fact.declaration.unwrap_or(0))
                })
                .unwrap_or(semantics.variables.len());
            semantics.variables.insert(position, fact);
        }
        for fact in inserted_types {
            let position = semantics
                .declaration_types
                .iter()
                .position(|existing| existing.declaration >= fact.declaration)
                .unwrap_or(semantics.declaration_types.len());
            semantics.declaration_types.insert(position, fact);
        }
    } else if !inserted_variables.is_empty() || !inserted_types.is_empty() {
        return None;
    }
    let mut delta = base_delta(snapshot);
    for offset in 0..inserted_len as usize {
        let declaration = &snapshot.declarations[insert_index as usize + offset];
        delta.changes.push(RelationshipChange {
            kind: RelationshipChangeKind::Added,
            name: declaration.name.clone(),
            new_name: None,
            before: None,
            after: Some(declaration.range),
            evidence: RelationshipEvidence::SyntaxFact,
        });
    }
    let _ = after_source;
    Some((delta, true, Vec::new()))
}

fn delete_line(
    limits: RelationshipLimits,
    language: Language,
    snapshot: &mut RelationshipSnapshot,
    before_source: &str,
    edit: &Edit,
    after_source: &str,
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
    let parsed_line = crate::parse_outline(removed, language).ok()?;
    if !parsed_line.diagnostics.is_empty()
        || !parsed_line.documentation_fragments.is_empty()
        || parsed_line.declarations.is_empty()
    {
        return None;
    }
    let standalone = extract::snapshot(removed, language, &parsed_line, limits);
    if !standalone.usages.is_empty()
        || !standalone.bindings.is_empty()
        || !standalone.imports.is_empty()
        || !standalone.exports.is_empty()
    {
        return None;
    }
    if let Some(semantics) = &standalone.semantics
        && (!semantics.contracts.is_empty()
            || !semantics.returns.is_empty()
            || !semantics.flow.is_empty()
            || !semantics.unreachable.is_empty()
            || !semantics.assignments.is_empty()
            || !semantics.return_expressions.is_empty()
            || !semantics.heritage.is_empty()
            || !semantics.nullable_accesses.is_empty()
            || semantics
                .variables
                .iter()
                .any(|fact| fact.binding.is_some()))
    {
        return None;
    }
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
    for other in &snapshot.declarations {
        if overlaps(other.range, edit)
            && !(other.range.start >= edit.start && other.range.end <= edit.end)
        {
            return None;
        }
    }
    if snapshot.usages.iter().any(|usage| {
        overlaps(usage.range, edit)
            || usage.target.is_some_and(|index| {
                index >= first as u32 && index < (first + removed_count) as u32
            })
            || usage.enclosing.is_some_and(|index| {
                index >= first as u32 && index < (first + removed_count) as u32
            })
    }) {
        return None;
    }
    if snapshot
        .bindings
        .iter()
        .any(|binding| overlaps(binding.range, edit) || overlaps(binding.scope_range, edit))
    {
        return None;
    }
    if snapshot
        .imports
        .iter()
        .any(|import| overlaps(import.range, edit))
        || snapshot
            .exports
            .iter()
            .any(|export| overlaps(export.range, edit))
    {
        return None;
    }
    let removed_start = first as u32;
    let removed_end = (first + removed_count) as u32;
    if let Some(semantics) = &snapshot.semantics {
        let bad = semantics
            .contracts
            .iter()
            .map(|fact| fact.declaration)
            .chain(semantics.returns.iter().map(|fact| fact.declaration))
            .chain(semantics.flow.iter().map(|fact| fact.declaration))
            .chain(
                semantics
                    .unreachable
                    .iter()
                    .filter_map(|fact| fact.declaration),
            )
            .chain(
                semantics
                    .assignments
                    .iter()
                    .filter_map(|fact| fact.declaration),
            )
            .chain(
                semantics
                    .return_expressions
                    .iter()
                    .map(|fact| fact.declaration),
            )
            .chain(semantics.heritage.iter().map(|fact| fact.declaration))
            .any(|index| index >= removed_start && index < removed_end);
        if bad {
            return None;
        }
    }
    let delta_removed: Vec<RelationshipChange> = snapshot.declarations
        [first..first + removed_count]
        .iter()
        .map(|declaration| RelationshipChange {
            kind: RelationshipChangeKind::Removed,
            name: declaration.name.clone(),
            new_name: None,
            before: Some(declaration.range),
            after: None,
            evidence: RelationshipEvidence::SyntaxFact,
        })
        .collect();
    if let Some(semantics) = snapshot.semantics.as_mut() {
        semantics.variables.retain(|fact| {
            !fact
                .declaration
                .is_some_and(|index| index >= removed_start && index < removed_end)
        });
        semantics
            .declaration_types
            .retain(|fact| !(fact.declaration >= removed_start && fact.declaration < removed_end));
    }
    shift_snapshot(
        snapshot,
        edit.end,
        -((end - start) as i64),
        None,
        Some((removed_start, removed_count as u32)),
    )?;
    snapshot.declarations.drain(first..first + removed_count);
    let mut delta = base_delta(snapshot);
    delta.changes = delta_removed;
    let _ = after_source;
    Some((delta, true, Vec::new()))
}
