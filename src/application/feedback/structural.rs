//! Structural declaration delta computation.

use std::collections::HashMap;

use super::{StructuralChange, StructuralChangeKind, StructuralDelta};
use crate::application::types::ByteRange;

#[derive(Default)]
struct FastHasher(u64);

impl std::hash::Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let mut hash = if self.0 == 0 {
            0xcbf2_9ce4_8422_2325
        } else {
            self.0
        };
        for &byte in bytes {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        self.0 = hash;
    }
}

type FastSet<'a> = std::collections::HashSet<&'a str, std::hash::BuildHasherDefault<FastHasher>>;

fn fast_set<'a>(capacity: usize) -> FastSet<'a> {
    FastSet::with_capacity_and_hasher(capacity, std::hash::BuildHasherDefault::default())
}

fn shifted_declaration_changes(
    before_source: &str,
    before: &crate::outline::ParseResult,
    after_source: &str,
    after: &crate::outline::ParseResult,
) -> Option<Vec<StructuralChange>> {
    let old = &before.declarations;
    let new = &after.declarations;
    let min = old.len().min(new.len());
    let same_decl = |a: &crate::outline::Declaration,
                     a_source: &str,
                     b: &crate::outline::Declaration,
                     b_source: &str|
     -> bool {
        a.kind == b.kind
            && a.range.start() == b.range.start()
            && a.range.end() == b.range.end()
            && a.name.start() == b.name.start()
            && a.name.end() == b.name.end()
            && a.signature.start() == b.signature.start()
            && a.signature.end() == b.signature.end()
            && a.parent_scope == b.parent_scope
            && a.own_scope == b.own_scope
            && a.name.text(a_source) == b.name.text(b_source)
            && a.signature.text(a_source) == b.signature.text(b_source)
    };
    let mut prefix = 0usize;
    while prefix < min && same_decl(&old[prefix], before_source, &new[prefix], after_source) {
        prefix += 1;
    }
    let mut suffix = 0usize;
    let mut delta: Option<i64> = None;
    while suffix < min - prefix {
        let old_decl = &old[old.len() - 1 - suffix];
        let new_decl = &new[new.len() - 1 - suffix];
        if old_decl.kind != new_decl.kind
            || old_decl.parent_scope != new_decl.parent_scope
            || old_decl.own_scope != new_decl.own_scope
            || old_decl.name.text(before_source) != new_decl.name.text(after_source)
            || old_decl.signature.text(before_source) != new_decl.signature.text(after_source)
        {
            break;
        }
        let pair_delta = i64::from(new_decl.range.start()) - i64::from(old_decl.range.start());
        if let Some(existing) = delta {
            if existing != pair_delta {
                break;
            }
        } else {
            delta = Some(pair_delta);
        }
        let shift = |value: u32| -> i64 { i64::from(value) + pair_delta };
        if shift(old_decl.range.end()) != i64::from(new_decl.range.end())
            || shift(old_decl.name.start()) != i64::from(new_decl.name.start())
            || shift(old_decl.name.end()) != i64::from(new_decl.name.end())
            || shift(old_decl.signature.start()) != i64::from(new_decl.signature.start())
            || shift(old_decl.signature.end()) != i64::from(new_decl.signature.end())
        {
            break;
        }
        suffix += 1;
    }
    if prefix + suffix > min {
        return None;
    }
    let old_middle = &old[prefix..old.len() - suffix];
    let new_middle = &new[prefix..new.len() - suffix];
    if !old_middle.is_empty() && !new_middle.is_empty() {
        return None;
    }
    if old_middle.is_empty() && new_middle.is_empty() {
        return None;
    }
    // If an unchanged declaration's scope points into a changed middle
    // declaration, its semantic container changed even when scope indices
    // still match; defer to the general fact matcher.
    let old_middle_range = prefix..old.len() - suffix;
    let new_middle_range = prefix..new.len() - suffix;
    let in_old_middle = |scope: Option<crate::outline::ScopeId>| {
        scope.is_some_and(|id| old_middle_range.contains(&(id.index() as usize)))
    };
    let in_new_middle = |scope: Option<crate::outline::ScopeId>| {
        scope.is_some_and(|id| new_middle_range.contains(&(id.index() as usize)))
    };
    for (index, declaration) in old.iter().enumerate() {
        if !old_middle_range.contains(&index)
            && (in_old_middle(declaration.parent_scope) || in_old_middle(declaration.own_scope))
        {
            return None;
        }
    }
    for (index, declaration) in new.iter().enumerate() {
        if !new_middle_range.contains(&index)
            && (in_new_middle(declaration.parent_scope) || in_new_middle(declaration.own_scope))
        {
            return None;
        }
    }
    // Ensure unique names within each side so key matching is unambiguous.
    let mut old_seen = fast_set(old.len());
    for declaration in old {
        if !old_seen.insert(declaration.name.text(before_source)?) {
            return None;
        }
    }
    let mut new_seen = fast_set(new.len());
    for declaration in new {
        if !new_seen.insert(declaration.name.text(after_source)?) {
            return None;
        }
    }
    let mut changes = Vec::new();
    for declaration in old_middle {
        changes.push(StructuralChange {
            kind: StructuralChangeKind::Removed,
            name: declaration.name.text(before_source)?.to_owned(),
            before: Some(ByteRange {
                start: declaration.range.start(),
                end: declaration.range.end(),
            }),
            after: None,
            evidence: crate::application::types::EvidenceLevel::Candidate,
        });
    }
    for declaration in new_middle {
        changes.push(StructuralChange {
            kind: StructuralChangeKind::Added,
            name: declaration.name.text(after_source)?.to_owned(),
            before: None,
            after: Some(ByteRange {
                start: declaration.range.start(),
                end: declaration.range.end(),
            }),
            evidence: crate::application::types::EvidenceLevel::Candidate,
        });
    }
    changes.sort_by(|left, right| {
        left.name
            .cmp(&right.name)
            .then_with(|| (left.kind as u8).cmp(&(right.kind as u8)))
    });
    Some(changes)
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
        let mut names = fast_set(before.declarations.len());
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

    if before.declarations == after.declarations {
        let mut unique = true;
        let mut old_names = fast_set(before.declarations.len());
        let mut new_names = fast_set(after.declarations.len());
        for declaration in &before.declarations {
            if let Some(name) = declaration.name.text(before_source) {
                if !old_names.insert(name) {
                    unique = false;
                    break;
                }
            } else {
                unique = false;
                break;
            }
        }
        if unique {
            for declaration in &after.declarations {
                if let Some(name) = declaration.name.text(after_source) {
                    if !new_names.insert(name) {
                        unique = false;
                        break;
                    }
                } else {
                    unique = false;
                    break;
                }
            }
        }
        if unique {
            let mut changes = Vec::new();
            let mut renamed_indices = Vec::new();
            for (index, (old, new)) in before
                .declarations
                .iter()
                .zip(&after.declarations)
                .enumerate()
            {
                let old_name = old.name.text(before_source).unwrap_or("");
                let new_name = new.name.text(after_source).unwrap_or("");
                let old_signature = old.signature.text(before_source).unwrap_or("");
                let new_signature = new.signature.text(after_source).unwrap_or("");
                if old_name == new_name {
                    if old_signature != new_signature {
                        changes.push(StructuralChange {
                            kind: StructuralChangeKind::SignatureChanged,
                            name: old_name.to_owned(),
                            before: Some(ByteRange {
                                start: old.range.start(),
                                end: old.range.end(),
                            }),
                            after: Some(ByteRange {
                                start: new.range.start(),
                                end: new.range.end(),
                            }),
                            evidence: crate::application::types::EvidenceLevel::Candidate,
                        });
                    }
                } else {
                    renamed_indices.push(index);
                    changes.push(StructuralChange {
                        kind: StructuralChangeKind::Removed,
                        name: old_name.to_owned(),
                        before: Some(ByteRange {
                            start: old.range.start(),
                            end: old.range.end(),
                        }),
                        after: None,
                        evidence: crate::application::types::EvidenceLevel::Candidate,
                    });
                    changes.push(StructuralChange {
                        kind: StructuralChangeKind::Added,
                        name: new_name.to_owned(),
                        before: None,
                        after: Some(ByteRange {
                            start: new.range.start(),
                            end: new.range.end(),
                        }),
                        evidence: crate::application::types::EvidenceLevel::Candidate,
                    });
                }
            }
            changes.sort_by(|left, right| {
                left.name
                    .cmp(&right.name)
                    .then_with(|| (left.kind as u8).cmp(&(right.kind as u8)))
            });
            let references_renamed = |declarations: &[crate::outline::Declaration]| {
                declarations.iter().enumerate().any(|(index, declaration)| {
                    if renamed_indices.contains(&index) {
                        return false;
                    }
                    [declaration.parent_scope, declaration.own_scope]
                        .into_iter()
                        .flatten()
                        .any(|scope| renamed_indices.contains(&(scope.index() as usize)))
                })
            };
            if !references_renamed(&before.declarations) && !references_renamed(&after.declarations)
            {
                return StructuralDelta {
                    changes,
                    coverage_uncertain: !before.diagnostics.is_empty()
                        || !after.diagnostics.is_empty(),
                };
            }
        }
    } else if let Some(changes) =
        shifted_declaration_changes(before_source, before, after_source, after)
    {
        return StructuralDelta {
            changes,
            coverage_uncertain: !before.diagnostics.is_empty() || !after.diagnostics.is_empty(),
        };
    }

    #[derive(Clone)]
    struct Fact<'a> {
        kind: crate::application::types::AppSymbolKind,
        name: &'a str,
        scope: Vec<(u8, &'a str)>,
        signature: &'a str,
        range: ByteRange,
    }

    fn facts<'a>(source: &'a str, parsed: &'a crate::outline::ParseResult) -> Vec<Fact<'a>> {
        parsed
            .declarations
            .iter()
            .filter_map(|declaration| {
                let name = declaration.name.text(source)?;
                let signature = declaration.signature.text(source)?;
                let mut scope = Vec::new();
                let mut parent = declaration.parent_scope;
                while let Some(scope_id) = parent {
                    let parent_decl = parsed.declarations.get(scope_id.index() as usize)?;
                    scope.push((
                        crate::application::types::AppSymbolKind::from(parent_decl.kind) as u8,
                        parent_decl.name.text(source)?,
                    ));
                    parent = parent_decl.parent_scope;
                }
                scope.reverse();
                Some(Fact {
                    kind: crate::application::types::AppSymbolKind::from(declaration.kind),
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

    type Key<'a> = (u8, &'a str, Vec<(u8, &'a str)>);

    let old_facts = facts(before_source, before);
    let new_facts = facts(after_source, after);
    let mut old_by_key = HashMap::<Key<'_>, Vec<usize>>::new();
    let mut new_by_key = HashMap::<Key<'_>, Vec<usize>>::new();
    for (index, fact) in old_facts.iter().enumerate() {
        old_by_key
            .entry((fact.kind as u8, fact.name, fact.scope.clone()))
            .or_default()
            .push(index);
    }
    for (index, fact) in new_facts.iter().enumerate() {
        new_by_key
            .entry((fact.kind as u8, fact.name, fact.scope.clone()))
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
                name: key.1.to_owned(),
                before: old_indices.first().map(|index| old_facts[*index].range),
                after: new_indices.first().map(|index| new_facts[*index].range),
                evidence: crate::application::types::EvidenceLevel::Candidate,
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
                    name: key.1.to_owned(),
                    before: Some(old_facts[old_index].range),
                    after: Some(new_facts[*new_index].range),
                    evidence: crate::application::types::EvidenceLevel::Candidate,
                });
            }
        }
    }

    // Match unique kind/name pairs whose scope changed as a container move.
    let mut old_counts = HashMap::<(u8, &str), usize>::new();
    for fact in &old_facts {
        *old_counts.entry((fact.kind as u8, fact.name)).or_default() += 1;
    }
    let mut new_by_name = HashMap::<(u8, &str), Vec<usize>>::new();
    for (index, fact) in new_facts.iter().enumerate() {
        new_by_name
            .entry((fact.kind as u8, fact.name))
            .or_default()
            .push(index);
    }
    for (old_index, old_fact) in old_facts.iter().enumerate() {
        if consumed_old[old_index] {
            continue;
        }
        let old_same_name = old_counts
            .get(&(old_fact.kind as u8, old_fact.name))
            .copied()
            .unwrap_or(0);
        let new_matches: Vec<usize> = new_by_name
            .get(&(old_fact.kind as u8, old_fact.name))
            .map(|indices| {
                indices
                    .iter()
                    .copied()
                    .filter(|index| !consumed_new[*index])
                    .collect()
            })
            .unwrap_or_default();
        if old_same_name == 1 && new_matches.len() == 1 {
            let new_index = new_matches[0];
            consumed_old[old_index] = true;
            consumed_new[new_index] = true;
            changes.push(StructuralChange {
                kind: StructuralChangeKind::ContainerChanged,
                name: old_fact.name.to_owned(),
                before: Some(old_fact.range),
                after: Some(new_facts[new_index].range),
                evidence: crate::application::types::EvidenceLevel::Candidate,
            });
        }
    }

    for (index, fact) in old_facts.iter().enumerate() {
        if !consumed_old[index] {
            changes.push(StructuralChange {
                kind: StructuralChangeKind::Removed,
                name: fact.name.to_owned(),
                before: Some(fact.range),
                after: None,
                evidence: crate::application::types::EvidenceLevel::Candidate,
            });
        }
    }
    for (index, fact) in new_facts.iter().enumerate() {
        if !consumed_new[index] {
            changes.push(StructuralChange {
                kind: StructuralChangeKind::Added,
                name: fact.name.to_owned(),
                before: None,
                after: Some(fact.range),
                evidence: crate::application::types::EvidenceLevel::Candidate,
            });
        }
    }
    changes.sort_by(|left, right| {
        left.name
            .cmp(&right.name)
            .then_with(|| (left.kind as u8).cmp(&(right.kind as u8)))
            .then_with(|| {
                left.before
                    .map(|range| range.start)
                    .cmp(&right.before.map(|range| range.start))
            })
            .then_with(|| {
                left.after
                    .map(|range| range.start)
                    .cmp(&right.after.map(|range| range.start))
            })
    });
    StructuralDelta {
        changes,
        coverage_uncertain: !before.diagnostics.is_empty() || !after.diagnostics.is_empty(),
    }
}
