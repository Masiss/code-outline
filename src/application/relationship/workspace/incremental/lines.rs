//! Line-level relationship snapshot patching for insertions and deletions.

use crate::application::relationship::extract;
use crate::engine::source::Edit;
use crate::language::Language;

use super::base_delta;
use super::helpers::{line_edit_preserves_tokens, overlaps, shift_range, shift_snapshot};
use crate::application::relationship::types::*;

pub(super) fn insert_line(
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
    if !line_edit_preserves_tokens(language, before_source, edit, after_source) {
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
    super::finalize_delta_changes(&mut delta, limits);
    Some((delta, true, Vec::new()))
}

pub(super) fn delete_line(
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
    if !line_edit_preserves_tokens(language, before_source, edit, after_source) {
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
    super::finalize_delta_changes(&mut delta, limits);
    Some((delta, true, Vec::new()))
}
