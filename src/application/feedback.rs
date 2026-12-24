//! Conservative edit feedback and mixed-source diagnostic translation.

use crate::engine::mixed::{MixedDocument, map_selected_span};
use crate::engine::source::Edit;
use crate::span::Span;

use super::types::{AppDiagnostic, AppDiagnosticKind, AppParseStatus, ByteRange};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum DiagnosticDeltaKind {
    Existing,
    Introduced,
    Resolved,
    Shifted,
    Uncertain,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct DiagnosticDeltaItem {
    pub kind: DiagnosticDeltaKind,
    pub before: Option<AppDiagnostic>,
    pub after: Option<AppDiagnostic>,
    /// True when parsing or source overlap means this is a parser observation,
    /// not a reliable claim about the author's intended syntax.
    pub uncertain: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct DiagnosticDelta {
    pub items: Vec<DiagnosticDeltaItem>,
    pub coverage_uncertain: bool,
}

/// Match exact diagnostic kinds/spans after mapping old offsets through the edit.
/// Diagnostics intersecting the replacement are not compared by raw offsets.
#[must_use]
pub fn diagnostic_delta(
    before: &[AppDiagnostic],
    after: &[AppDiagnostic],
    edit: &Edit,
    before_status: AppParseStatus,
    after_status: AppParseStatus,
) -> DiagnosticDelta {
    let mut matched_after = vec![false; after.len()];
    let mut items = Vec::new();
    let mut unmappable_before = Vec::new();

    for old in before {
        let old_span = old.range.span();
        let Some(mapped) = map_span(edit, old_span) else {
            unmappable_before.push(*old);
            continue;
        };
        let expected = AppDiagnostic {
            kind: old.kind,
            range: mapped.into(),
        };
        if let Some((index, current)) = after
            .iter()
            .enumerate()
            .find(|(index, item)| !matched_after[*index] && **item == expected)
        {
            matched_after[index] = true;
            let shifted = current.range != old.range;
            items.push(DiagnosticDeltaItem {
                kind: if shifted {
                    DiagnosticDeltaKind::Shifted
                } else {
                    DiagnosticDeltaKind::Existing
                },
                before: Some(*old),
                after: Some(*current),
                uncertain: before_status != AppParseStatus::Complete
                    || after_status != AppParseStatus::Complete,
            });
        } else {
            items.push(DiagnosticDeltaItem {
                kind: DiagnosticDeltaKind::Resolved,
                before: Some(*old),
                after: None,
                uncertain: before_status != AppParseStatus::Complete
                    || after_status != AppParseStatus::Complete,
            });
        }
    }

    for (index, current) in after.iter().enumerate() {
        if matched_after[index] {
            continue;
        }
        let changed_old = unmappable_before
            .iter()
            .position(|old| old.kind == current.kind)
            .map(|position| unmappable_before.remove(position));
        if let Some(old) = changed_old {
            items.push(DiagnosticDeltaItem {
                kind: DiagnosticDeltaKind::Uncertain,
                before: Some(old),
                after: Some(*current),
                uncertain: true,
            });
        } else {
            items.push(DiagnosticDeltaItem {
                kind: DiagnosticDeltaKind::Introduced,
                before: None,
                after: Some(*current),
                uncertain: after_status != AppParseStatus::Complete
                    || intersects_edit(current.range.span(), edit),
            });
        }
    }
    for old in unmappable_before {
        items.push(DiagnosticDeltaItem {
            kind: DiagnosticDeltaKind::Uncertain,
            before: Some(old),
            after: None,
            uncertain: true,
        });
    }
    items.sort_by_key(|item| {
        item.after
            .or(item.before)
            .map_or((u32::MAX, u32::MAX, 9), |diag| {
                (diag.range.start, diag.range.end, diag.kind as u8)
            })
    });
    DiagnosticDelta {
        items,
        coverage_uncertain: before_status != AppParseStatus::Complete
            || after_status != AppParseStatus::Complete,
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum StructuralChangeKind {
    Added,
    Removed,
    SignatureChanged,
    ContainerChanged,
    Ambiguous,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct StructuralChange {
    pub kind: StructuralChangeKind,
    pub name: String,
    pub before: Option<ByteRange>,
    pub after: Option<ByteRange>,
    pub evidence: super::types::EvidenceLevel,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct StructuralDelta {
    pub changes: Vec<StructuralChange>,
    pub coverage_uncertain: bool,
}

/// Compare declaration candidates by kind/name/scope; no structural change is
/// characterized as an error. Duplicate keys are reported as ambiguous.
#[must_use]
pub fn structural_delta(
    before_source: &str,
    before: &crate::outline::ParseResult,
    after_source: &str,
    after: &crate::outline::ParseResult,
) -> StructuralDelta {
    use std::collections::BTreeMap;

    if before.declarations == after.declarations
        && before
            .declarations
            .iter()
            .zip(&after.declarations)
            .all(|(old, new)| {
                old.name.text(before_source) == new.name.text(after_source)
                    && old.signature.text(before_source) == new.signature.text(after_source)
            })
    {
        let mut unique = true;
        let mut names = std::collections::HashSet::with_capacity(before.declarations.len());
        for declaration in &before.declarations {
            let Some(name) = declaration.name.text(before_source) else {
                unique = false;
                break;
            };
            if !names.insert(name) {
                unique = false;
                break;
            }
        }
        if unique {
            return StructuralDelta {
                changes: Vec::new(),
                coverage_uncertain: !before.diagnostics.is_empty() || !after.diagnostics.is_empty(),
            };
        }
    }

    #[derive(Clone)]
    struct Fact {
        kind: super::types::AppSymbolKind,
        name: String,
        scope: Vec<(super::types::AppSymbolKind, String)>,
        signature: String,
        range: ByteRange,
    }

    fn facts(source: &str, parsed: &crate::outline::ParseResult) -> Vec<Fact> {
        parsed
            .declarations
            .iter()
            .filter_map(|declaration| {
                let name = declaration.name.text(source)?.to_owned();
                let signature = declaration.signature.text(source)?.to_owned();
                let mut scope = Vec::new();
                let mut parent = declaration.parent_scope;
                while let Some(scope_id) = parent {
                    let parent_decl = parsed.declarations.get(scope_id.index() as usize)?;
                    scope.push((
                        super::types::AppSymbolKind::from(parent_decl.kind),
                        parent_decl.name.text(source)?.to_owned(),
                    ));
                    parent = parent_decl.parent_scope;
                }
                scope.reverse();
                Some(Fact {
                    kind: super::types::AppSymbolKind::from(declaration.kind),
                    name,
                    scope,
                    signature,
                    range: ByteRange {
                        start: declaration.range.start(),
                        end: declaration.range.end(),
                    },
                })
            })
            .collect()
    }

    let old_facts = facts(before_source, before);
    let new_facts = facts(after_source, after);
    let mut old_by_key = BTreeMap::<
        (
            super::types::AppSymbolKind,
            String,
            Vec<(super::types::AppSymbolKind, String)>,
        ),
        Vec<usize>,
    >::new();
    let mut new_by_key = BTreeMap::<
        (
            super::types::AppSymbolKind,
            String,
            Vec<(super::types::AppSymbolKind, String)>,
        ),
        Vec<usize>,
    >::new();
    for (index, fact) in old_facts.iter().enumerate() {
        old_by_key
            .entry((fact.kind, fact.name.clone(), fact.scope.clone()))
            .or_default()
            .push(index);
    }
    for (index, fact) in new_facts.iter().enumerate() {
        new_by_key
            .entry((fact.kind, fact.name.clone(), fact.scope.clone()))
            .or_default()
            .push(index);
    }

    let mut changes = Vec::new();
    let mut consumed_old = vec![false; old_facts.len()];
    let mut consumed_new = vec![false; new_facts.len()];
    for (key, old_indices) in &old_by_key {
        let new_indices = new_by_key.get(key).map(Vec::as_slice).unwrap_or_default();
        if old_indices.len() > 1 || new_indices.len() > 1 {
            changes.push(StructuralChange {
                kind: StructuralChangeKind::Ambiguous,
                name: key.1.clone(),
                before: old_indices.first().map(|index| old_facts[*index].range),
                after: new_indices.first().map(|index| new_facts[*index].range),
                evidence: super::types::EvidenceLevel::Candidate,
            });
            for index in old_indices {
                consumed_old[*index] = true;
            }
            for index in new_indices {
                consumed_new[*index] = true;
            }
        } else if let Some(new_index) = new_indices.first() {
            let old_index = old_indices[0];
            consumed_old[old_index] = true;
            consumed_new[*new_index] = true;
            if old_facts[old_index].signature != new_facts[*new_index].signature {
                changes.push(StructuralChange {
                    kind: StructuralChangeKind::SignatureChanged,
                    name: key.1.clone(),
                    before: Some(old_facts[old_index].range),
                    after: Some(new_facts[*new_index].range),
                    evidence: super::types::EvidenceLevel::Candidate,
                });
            }
        }
    }

    // Match unique kind/name pairs whose scope changed as a container move.
    for (old_index, old_fact) in old_facts.iter().enumerate() {
        if consumed_old[old_index] {
            continue;
        }
        let old_same_name = old_facts
            .iter()
            .enumerate()
            .filter(|(_, item)| item.kind == old_fact.kind && item.name == old_fact.name)
            .count();
        let new_matches: Vec<_> = new_facts
            .iter()
            .enumerate()
            .filter(|(index, item)| {
                !consumed_new[*index] && item.kind == old_fact.kind && item.name == old_fact.name
            })
            .collect();
        if old_same_name == 1 && new_matches.len() == 1 {
            let (new_index, new_fact) = new_matches[0];
            consumed_old[old_index] = true;
            consumed_new[new_index] = true;
            changes.push(StructuralChange {
                kind: StructuralChangeKind::ContainerChanged,
                name: old_fact.name.clone(),
                before: Some(old_fact.range),
                after: Some(new_fact.range),
                evidence: super::types::EvidenceLevel::Candidate,
            });
        }
    }

    for (index, fact) in old_facts.iter().enumerate() {
        if !consumed_old[index] {
            changes.push(StructuralChange {
                kind: StructuralChangeKind::Removed,
                name: fact.name.clone(),
                before: Some(fact.range),
                after: None,
                evidence: super::types::EvidenceLevel::Candidate,
            });
        }
    }
    for (index, fact) in new_facts.iter().enumerate() {
        if !consumed_new[index] {
            changes.push(StructuralChange {
                kind: StructuralChangeKind::Added,
                name: fact.name.clone(),
                before: None,
                after: Some(fact.range),
                evidence: super::types::EvidenceLevel::Candidate,
            });
        }
    }
    changes.sort_by(|left, right| {
        left.name
            .cmp(&right.name)
            .then_with(|| (left.kind as u8).cmp(&(right.kind as u8)))
    });
    StructuralDelta {
        changes,
        coverage_uncertain: !before.diagnostics.is_empty() || !after.diagnostics.is_empty(),
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MappedEmbeddedDiagnostic {
    pub region_index: usize,
    pub language_id: Option<&'static str>,
    pub kind: AppDiagnosticKind,
    pub embedded_range: ByteRange,
    pub original_range: Option<ByteRange>,
    pub unsupported: Option<&'static str>,
}

/// Collect embedded parser diagnostics and map to original document offsets.
/// Opaque/unsupported regions are descriptors, never synthesized syntax errors.
#[must_use]
pub fn mixed_diagnostics(document: &MixedDocument) -> Vec<MappedEmbeddedDiagnostic> {
    let mut output = Vec::new();
    for (region_index, embedded) in document.regions.iter().enumerate() {
        let Some(result) = &embedded.result else {
            if let Some(reason) = embedded.unsupported {
                output.push(MappedEmbeddedDiagnostic {
                    region_index,
                    language_id: embedded.region.language_id,
                    kind: AppDiagnosticKind::Unsupported,
                    embedded_range: embedded.region.content_span.into(),
                    original_range: Some(embedded.region.content_span.into()),
                    unsupported: Some(reason),
                });
            }
            continue;
        };
        for diagnostic in &result.diagnostics {
            output.push(MappedEmbeddedDiagnostic {
                region_index,
                language_id: embedded.region.language_id,
                kind: diagnostic.kind.into(),
                embedded_range: diagnostic.span.into(),
                original_range: map_selected_span(&result.source_map, diagnostic.span)
                    .map(Into::into),
                unsupported: embedded.unsupported,
            });
        }
    }
    output
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct MappedEmbeddedCapture {
    pub region_index: usize,
    pub language_id: &'static str,
    pub name: String,
    pub embedded_range: ByteRange,
    pub original_range: Option<ByteRange>,
}

/// Return embedded query matches with explicit original-coordinate mapping.
#[must_use]
pub fn mixed_queries(
    document: &MixedDocument,
    syntax: &crate::engine::query::SyntaxQuery,
    language_id: &str,
) -> Vec<MappedEmbeddedCapture> {
    document
        .query_embedded(syntax, language_id)
        .into_iter()
        .map(|capture| MappedEmbeddedCapture {
            region_index: capture.region_index,
            language_id: capture.language_id,
            name: capture.name,
            embedded_range: capture.span.into(),
            original_range: capture.original_span.map(Into::into),
        })
        .collect()
}

fn map_span(edit: &Edit, span: Span) -> Option<Span> {
    if edit.start == edit.end {
        if span.is_empty() && span.start == edit.start {
            return None;
        }
        if span.end <= edit.start {
            return Some(span);
        }
        if span.start >= edit.start {
            let delta = i64::try_from(edit.replacement.len()).ok()?;
            let start = u32::try_from(i64::from(span.start).checked_add(delta)?).ok()?;
            let end = u32::try_from(i64::from(span.end).checked_add(delta)?).ok()?;
            return Some(Span::new(start, end));
        }
        return None;
    }
    if span.is_empty() && span.start >= edit.start && span.start <= edit.end {
        return None;
    }
    if span.end <= edit.start {
        return Some(span);
    }
    if span.start >= edit.end {
        let delta = i64::try_from(edit.replacement.len()).ok()? - i64::from(edit.end - edit.start);
        let start = u32::try_from(i64::from(span.start).checked_add(delta)?).ok()?;
        let end = u32::try_from(i64::from(span.end).checked_add(delta)?).ok()?;
        return Some(Span::new(start, end));
    }
    None
}

fn intersects_edit(span: Span, edit: &Edit) -> bool {
    if edit.start == edit.end {
        (span.start == edit.start && span.end == edit.start)
            || (span.start < edit.start && span.end > edit.start)
    } else if span.is_empty() {
        span.start >= edit.start && span.start <= edit.end
    } else {
        span.start < edit.end && span.end > edit.start
    }
}
