//! Incremental relationship snapshot patching for live edits.

use crate::application::types::ByteRange;
use crate::engine::source::Edit;
use crate::language::Language;

use super::super::types::*;

mod helpers;
mod lines;
mod update;

pub(super) use update::try_upsert;
pub(in crate::application::relationship) use update::{isolated_digits, minimal_edit_pub};

pub(in crate::application::relationship) use helpers::{
    contains, full_token, is_identifier_byte, line_edit_preserves_tokens, overlaps,
};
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

fn base_delta(snapshot: &RelationshipSnapshot) -> RelationshipDelta {
    base_delta_coverage(snapshot.coverage)
}

pub(in crate::application::relationship) fn finalize_delta_changes(
    delta: &mut RelationshipDelta,
    limits: RelationshipLimits,
) {
    if delta.changes.len() > limits.max_changes {
        delta.changes_truncated = true;
        delta.changes.truncate(limits.max_changes);
    }
    if delta.affected_usages.len() > limits.max_affected_usages {
        delta.affected_truncated = true;
        delta.affected_usages.truncate(limits.max_affected_usages);
    }
}

fn base_delta_coverage(coverage: RelationshipCoverage) -> RelationshipDelta {
    RelationshipDelta {
        changes: Vec::new(),
        affected_usages: Vec::new(),
        changes_truncated: false,
        affected_truncated: false,
        coverage_uncertain: coverage.truncated() || !coverage.lexical_usages,
    }
}

/// Representation-neutral view used by the shared same-length token-edit
/// patcher. Full snapshots own fact names; the scale active snapshot derives
/// names from source spans instead of retaining repeated strings.
pub(in crate::application::relationship) trait TokenEditSnapshot {
    fn declarations_len(&self) -> usize;
    fn declaration_name<'a>(&'a self, index: usize, source: &'a str) -> Option<&'a str>;
    fn declaration_name_range(&self, index: usize) -> ByteRange;
    fn declaration_range(&self, index: usize) -> ByteRange;
    fn declaration_parent(&self, index: usize) -> Option<u32>;
    fn declaration_member(&self, index: usize) -> bool;
    fn set_declaration_name(&mut self, index: usize, name: &str);
    fn set_declaration_exported(&mut self, index: usize, exported: bool);
    fn set_declaration_visibility(&mut self, index: usize, visibility: SymbolVisibility);

    fn usages_len(&self) -> usize;
    fn usage_name<'a>(&'a self, index: usize, source: &'a str) -> Option<&'a str>;
    fn usage_range(&self, index: usize) -> ByteRange;
    fn usage_target(&self, index: usize) -> Option<u32>;
    fn usage_enclosing(&self, index: usize) -> Option<u32>;
    fn usage_form(&self, index: usize) -> UsageForm;
    fn usage_evidence(&self, index: usize) -> RelationshipEvidence;
    fn usage_has_qualifier(&self, index: usize) -> bool;
    fn set_usage_name(&mut self, index: usize, name: &str);
    fn set_usage_target(&mut self, index: usize, target: Option<u32>);
    fn set_usage_evidence(&mut self, index: usize, evidence: RelationshipEvidence);

    fn bindings_len(&self) -> usize;
    fn binding_name<'a>(&'a self, index: usize, source: &'a str) -> Option<&'a str>;
    fn binding_range(&self, index: usize) -> ByteRange;

    fn imports_len(&self) -> usize;
    fn import_range(&self, index: usize) -> ByteRange;
    fn exports_len(&self) -> usize;
    fn export_range(&self, index: usize) -> ByteRange;

    fn coverage(&self) -> RelationshipCoverage;
}

impl TokenEditSnapshot for RelationshipSnapshot {
    fn declarations_len(&self) -> usize {
        self.declarations.len()
    }
    fn declaration_name<'a>(&'a self, index: usize, _source: &'a str) -> Option<&'a str> {
        self.declarations
            .get(index)
            .map(|declaration| declaration.name.as_str())
    }
    fn declaration_name_range(&self, index: usize) -> ByteRange {
        self.declarations[index].name_range
    }
    fn declaration_range(&self, index: usize) -> ByteRange {
        self.declarations[index].range
    }
    fn declaration_parent(&self, index: usize) -> Option<u32> {
        self.declarations[index].parent
    }
    fn declaration_member(&self, index: usize) -> bool {
        self.declarations[index].member
    }
    fn set_declaration_name(&mut self, index: usize, name: &str) {
        self.declarations[index].name = name.to_owned();
    }
    fn set_declaration_exported(&mut self, index: usize, exported: bool) {
        self.declarations[index].exported = exported;
    }
    fn set_declaration_visibility(&mut self, index: usize, visibility: SymbolVisibility) {
        self.declarations[index].visibility = visibility;
    }

    fn usages_len(&self) -> usize {
        self.usages.len()
    }
    fn usage_name<'a>(&'a self, index: usize, _source: &'a str) -> Option<&'a str> {
        self.usages.get(index).map(|usage| usage.name.as_str())
    }
    fn usage_range(&self, index: usize) -> ByteRange {
        self.usages[index].range
    }
    fn usage_target(&self, index: usize) -> Option<u32> {
        self.usages[index].target
    }
    fn usage_enclosing(&self, index: usize) -> Option<u32> {
        self.usages[index].enclosing
    }
    fn usage_form(&self, index: usize) -> UsageForm {
        self.usages[index].form
    }
    fn usage_evidence(&self, index: usize) -> RelationshipEvidence {
        self.usages[index].evidence
    }
    fn usage_has_qualifier(&self, index: usize) -> bool {
        !self.usages[index].qualifier.is_empty()
    }
    fn set_usage_name(&mut self, index: usize, name: &str) {
        self.usages[index].name = name.to_owned();
    }
    fn set_usage_target(&mut self, index: usize, target: Option<u32>) {
        self.usages[index].target = target;
    }
    fn set_usage_evidence(&mut self, index: usize, evidence: RelationshipEvidence) {
        self.usages[index].evidence = evidence;
    }

    fn bindings_len(&self) -> usize {
        self.bindings.len()
    }
    fn binding_name<'a>(&'a self, index: usize, _source: &'a str) -> Option<&'a str> {
        self.bindings
            .get(index)
            .map(|binding| binding.name.as_str())
    }
    fn binding_range(&self, index: usize) -> ByteRange {
        self.bindings[index].range
    }
    fn imports_len(&self) -> usize {
        self.imports.len()
    }
    fn import_range(&self, index: usize) -> ByteRange {
        self.imports[index].range
    }
    fn exports_len(&self) -> usize {
        self.exports.len()
    }
    fn export_range(&self, index: usize) -> ByteRange {
        self.exports[index].range
    }
    fn coverage(&self) -> RelationshipCoverage {
        self.coverage
    }
}

pub(in crate::application::relationship) fn token_edit<S: TokenEditSnapshot + ?Sized>(
    snapshot: &mut S,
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
    for index in 0..snapshot.declarations_len() {
        let name_range = snapshot.declaration_name_range(index);
        if contains(name_range, edit) {
            if declaration_hit.is_some() {
                return None;
            }
            declaration_hit = Some(index);
        }
        if overlaps(name_range, edit) && !contains(name_range, edit) {
            return None;
        }
    }
    let mut usage_hit = None;
    for index in 0..snapshot.usages_len() {
        let range = snapshot.usage_range(index);
        if contains(range, edit) {
            if usage_hit.is_some() || declaration_hit.is_some() {
                return None;
            }
            usage_hit = Some(index);
        }
        if overlaps(range, edit) && !contains(range, edit) {
            return None;
        }
    }
    for index in 0..snapshot.bindings_len() {
        if overlaps(snapshot.binding_range(index), edit) {
            return None;
        }
    }
    for index in 0..snapshot.imports_len() {
        if overlaps(snapshot.import_range(index), edit) {
            return None;
        }
    }
    for index in 0..snapshot.exports_len() {
        if overlaps(snapshot.export_range(index), edit) {
            return None;
        }
    }
    if let Some(index) = declaration_hit {
        let name_range = snapshot.declaration_name_range(index);
        let old_name = before_source.get(name_range.start as usize..name_range.end as usize)?;
        let new_name = after_source.get(name_range.start as usize..name_range.end as usize)?;
        if old_name.len() != new_name.len() || old_name == new_name {
            return None;
        }
        if !old_name.bytes().all(is_identifier_byte) || !new_name.bytes().all(is_identifier_byte) {
            return None;
        }
        if crate::application::relationship::lexical::is_keyword(language, old_name)
            || crate::application::relationship::lexical::is_keyword(language, new_name)
        {
            return None;
        }
        for other in 0..snapshot.declarations_len() {
            if other != index
                && let Some(name) = snapshot.declaration_name(other, before_source)
                && (name == old_name || name == new_name)
            {
                return None;
            }
        }
        for binding in 0..snapshot.bindings_len() {
            if let Some(name) = snapshot.binding_name(binding, before_source)
                && (name == old_name || name == new_name)
            {
                return None;
            }
        }
        if snapshot.imports_len() != 0 || snapshot.exports_len() != 0 {
            return None;
        }
        for usage in 0..snapshot.usages_len() {
            let name = snapshot.usage_name(usage, before_source)?;
            // Qualified usages anywhere in the document can carry the
            // renamed identifier as a receiver/qualifier text; reject the
            // whole fast path rather than synchronize hidden qualifier state.
            if snapshot.usage_has_qualifier(usage) || snapshot.usage_form(usage).is_qualified() {
                return None;
            }
            if (name == old_name || name == new_name)
                && !matches!(
                    snapshot.usage_evidence(usage),
                    RelationshipEvidence::LexicalCandidate | RelationshipEvidence::Unresolved
                )
            {
                return None;
            }
        }
        let mut affected = Vec::new();
        let mut affected_truncated = false;
        for usage in 0..snapshot.usages_len() {
            let name = snapshot.usage_name(usage, before_source)?;
            if name == old_name
                && snapshot.usage_target(usage) == Some(index as u32)
                && snapshot.usage_evidence(usage) != RelationshipEvidence::LocalBinding
            {
                if affected.len() >= limits.max_affected_usages {
                    affected_truncated = true;
                    continue;
                }
                affected.push(AffectedUsage {
                    name: name.to_owned(),
                    range: snapshot.usage_range(usage),
                    form: snapshot.usage_form(usage),
                    enclosing: snapshot.usage_enclosing(usage),
                    evidence: snapshot.usage_evidence(usage),
                    change_kind: RelationshipChangeKind::Renamed,
                });
            }
        }
        snapshot.set_declaration_name(index, new_name);
        let declaration_range = snapshot.declaration_range(index);
        let declaration_name_range = snapshot.declaration_name_range(index);
        let top_level =
            snapshot.declaration_parent(index).is_none() && !snapshot.declaration_member(index);
        let exported = crate::application::relationship::extract::declaration_exported(
            after_source,
            language,
            new_name,
            declaration_range.start,
            declaration_name_range.start,
            top_level,
        );
        snapshot.set_declaration_exported(index, exported);
        snapshot.set_declaration_visibility(
            index,
            crate::application::relationship::extract::declaration_visibility(
                after_source,
                language,
                new_name,
                top_level,
                exported,
                declaration_name_range.start,
            ),
        );
        for usage in 0..snapshot.usages_len() {
            let name = snapshot.usage_name(usage, before_source)?;
            if name == old_name {
                snapshot.set_usage_target(usage, None);
                snapshot.set_usage_evidence(usage, RelationshipEvidence::Unresolved);
            } else if name == new_name {
                snapshot.set_usage_target(usage, Some(index as u32));
                snapshot.set_usage_evidence(usage, RelationshipEvidence::LexicalCandidate);
            }
        }
        let mut delta = base_delta_coverage(snapshot.coverage());
        delta.changes.push(RelationshipChange {
            kind: RelationshipChangeKind::Renamed,
            name: old_name.to_owned(),
            new_name: Some(new_name.to_owned()),
            before: Some(declaration_range),
            after: Some(declaration_range),
            evidence: RelationshipEvidence::SyntaxFact,
        });
        delta.affected_usages = affected;
        delta.affected_truncated = affected_truncated;
        return Some((delta, true, vec![old_name.to_owned(), new_name.to_owned()]));
    }
    if let Some(index) = usage_hit {
        let range = snapshot.usage_range(index);
        let old_name = before_source.get(range.start as usize..range.end as usize)?;
        let new_name = after_source.get(range.start as usize..range.end as usize)?;
        if old_name.len() != new_name.len() || old_name == new_name {
            return None;
        }
        if !old_name.bytes().all(is_identifier_byte) || !new_name.bytes().all(is_identifier_byte) {
            return None;
        }
        if crate::application::relationship::lexical::is_keyword(language, old_name)
            || crate::application::relationship::lexical::is_keyword(language, new_name)
        {
            return None;
        }
        for declaration in 0..snapshot.declarations_len() {
            if let Some(name) = snapshot.declaration_name(declaration, before_source)
                && (name == old_name || name == new_name)
            {
                return None;
            }
        }
        for binding in 0..snapshot.bindings_len() {
            if let Some(name) = snapshot.binding_name(binding, before_source)
                && (name == old_name || name == new_name)
            {
                return None;
            }
        }
        if snapshot.imports_len() != 0 || snapshot.exports_len() != 0 {
            return None;
        }
        if snapshot.usage_target(index).is_some()
            || snapshot.usage_evidence(index) != RelationshipEvidence::Unresolved
        {
            return None;
        }
        for usage in 0..snapshot.usages_len() {
            if snapshot.usage_has_qualifier(usage) || snapshot.usage_form(usage).is_qualified() {
                return None;
            }
            let name = snapshot.usage_name(usage, before_source)?;
            if name == new_name
                && (snapshot.usage_target(usage).is_some()
                    || snapshot.usage_evidence(usage) != RelationshipEvidence::Unresolved)
            {
                return None;
            }
            if usage != index
                && name == old_name
                && (snapshot.usage_target(usage).is_some()
                    || snapshot.usage_evidence(usage) != RelationshipEvidence::Unresolved)
            {
                return None;
            }
        }
        snapshot.set_usage_name(index, new_name);
        snapshot.set_usage_target(index, None);
        snapshot.set_usage_evidence(index, RelationshipEvidence::Unresolved);
        return Some((
            base_delta_coverage(snapshot.coverage()),
            true,
            vec![old_name.to_owned(), new_name.to_owned()],
        ));
    }
    // Pure numeric literal change: literal type and every range are unchanged,
    // even when a minimal edit covers only part of a multi-digit literal.
    let old_digits = old_part.bytes().all(|byte| byte.is_ascii_digit()) && !old_part.is_empty();
    let new_digits = new_part.bytes().all(|byte| byte.is_ascii_digit());
    if !old_digits || !new_digits || !isolated_digits(before_source, edit.start, edit.end) {
        return None;
    }
    let (token_start, token_end) = full_token(before_source, start, end)?;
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
    Some((base_delta_coverage(snapshot.coverage()), true, Vec::new()))
}
