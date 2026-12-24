//! Bounded relationship snapshot extraction from existing outline declarations
//! and a conservative lexical token scan. No syntax tree or source is retained.

use std::collections::HashMap;

use crate::language::Language;
use crate::outline::ParseResult;

use super::super::types::{AppSymbolKind, ByteRange};
use super::lexical::{ScanState, scan_next};
use super::types::{
    RelationshipCoverage, RelationshipDeclaration, RelationshipEvidence, RelationshipLimits,
    RelationshipSnapshot, RelationshipUsage, UsageForm, fnv1a, language_id,
};

pub(super) fn lexical_supported(language: Language) -> bool {
    matches!(
        language,
        Language::Rust
            | Language::JavaScript
            | Language::TypeScript
            | Language::Python
            | Language::Go
    )
}

#[derive(Clone, Debug)]
enum Candidates {
    One(usize),
    Many(Vec<usize>),
}

impl Candidates {
    fn push(&mut self, index: usize) {
        match self {
            Self::One(existing) => {
                let existing = *existing;
                *self = Self::Many(vec![existing, index]);
            }
            Self::Many(indices) => indices.push(index),
        }
    }

    fn as_slice(&self) -> &[usize] {
        match self {
            Self::One(index) => std::slice::from_ref(index),
            Self::Many(indices) => indices,
        }
    }
}

fn chain_key(declarations: &[RelationshipDeclaration], index: usize) -> String {
    format!(
        "{}\u{1e}{}",
        declaration_chain(declarations, index).join("\u{1f}"),
        declarations[index].name
    )
}

pub(super) fn snapshot(
    source: &str,
    language: Language,
    parsed: &ParseResult,
    limits: RelationshipLimits,
) -> RelationshipSnapshot {
    snapshot_impl(source, language, parsed, limits, false, false).0
}

pub(super) fn remote_snapshot(
    source: &str,
    language: Language,
    parsed: &ParseResult,
    limits: RelationshipLimits,
) -> RelationshipSnapshot {
    snapshot_impl(source, language, parsed, limits, true, false).0
}

/// Extract only distinct cross-file usage names and the total lexical usage
/// count for passive/live index maintenance. Full ranges/forms are recovered
/// lazily from source for bounded cross-file queries.
pub(super) fn remote_name_index(
    source: &str,
    language: Language,
    parsed: &ParseResult,
    limits: RelationshipLimits,
) -> (RelationshipSnapshot, usize) {
    snapshot_impl(source, language, parsed, limits, true, true)
}

fn snapshot_impl(
    source: &str,
    language: Language,
    parsed: &ParseResult,
    limits: RelationshipLimits,
    remote_only: bool,
    names_only: bool,
) -> (RelationshipSnapshot, usize) {
    let mut declarations_truncated = parsed.declarations.len() > limits.max_declarations_per_file;
    let mut original_to_public = vec![None; parsed.declarations.len()];
    let mut declarations = Vec::new();
    let take = parsed
        .declarations
        .len()
        .min(limits.max_declarations_per_file);
    for (original, declaration) in parsed.declarations.iter().take(take).enumerate() {
        let Some(name) = declaration.name.text(source) else {
            declarations_truncated = true;
            continue;
        };
        if name.len() > limits.max_name_bytes {
            declarations_truncated = true;
            continue;
        }
        let public = u32::try_from(declarations.len()).unwrap_or(u32::MAX);
        original_to_public[original] = Some(public);
        let name_range = ByteRange {
            start: declaration.name.start(),
            end: declaration.name.end(),
        };
        let range = ByteRange {
            start: declaration.range.start(),
            end: declaration.range.end(),
        };
        let signature_range = ByteRange {
            start: declaration.signature.start(),
            end: declaration.signature.end(),
        };
        let (signature_fingerprint, signature_len) = if remote_only || names_only {
            (0, 0)
        } else {
            signature_digest(source, signature_range, name_range)
        };
        declarations.push(RelationshipDeclaration {
            name: name.to_owned(),
            kind: AppSymbolKind::from(declaration.kind),
            name_range,
            range,
            signature_range,
            signature_fingerprint,
            signature_len,
            parent: None,
            evidence: RelationshipEvidence::SyntaxFact,
        });
    }
    // Parent/contains edges are remapped to public declaration indices.
    if !remote_only {
        for (original, declaration) in parsed.declarations.iter().take(take).enumerate() {
            let Some(Some(public)) = original_to_public.get(original).copied() else {
                continue;
            };
            let Some(parent) = declaration.parent_scope else {
                continue;
            };
            let Some(Some(parent_public)) =
                original_to_public.get(parent.index() as usize).copied()
            else {
                continue;
            };
            if let Some(entry) = declarations.get_mut(public as usize) {
                entry.parent = Some(parent_public);
            }
        }
    }

    let lexical_usages = lexical_supported(language);
    let mut usages = Vec::new();
    let mut unique_remote: HashMap<&str, ()> = HashMap::new();
    let mut usages_truncated = false;
    let mut total_usages = 0usize;
    if lexical_usages {
        let mut state = ScanState::new();
        let mut by_name: HashMap<&str, Candidates> = HashMap::new();
        for (index, declaration) in declarations.iter().enumerate() {
            by_name
                .entry(declaration.name.as_str())
                .and_modify(|candidates| candidates.push(index))
                .or_insert(Candidates::One(index));
        }
        let mut qualified: Option<HashMap<String, Vec<usize>>> = None;
        let mut name_ranges: Vec<ByteRange> = declarations.iter().map(|d| d.name_range).collect();
        if !name_ranges.is_sorted_by_key(|range| range.start) {
            name_ranges.sort_by_key(|range| range.start);
        }
        let mut declaration_order: Vec<usize> = (0..declarations.len()).collect();
        let ordered = declaration_order.is_sorted_by(|&left, &right| {
            let left = &declarations[left];
            let right = &declarations[right];
            left.range.start < right.range.start
                || (left.range.start == right.range.start && left.range.end >= right.range.end)
        });
        if !ordered {
            declaration_order.sort_by(|&left, &right| {
                declarations[left]
                    .range
                    .start
                    .cmp(&declarations[right].range.start)
                    .then_with(|| {
                        declarations[right]
                            .range
                            .end
                            .cmp(&declarations[left].range.end)
                    })
            });
        }
        let mut declaration_cursor = 0usize;
        let mut name_range_cursor = 0usize;
        let mut active_declarations: Vec<usize> = Vec::new();
        let mut local_bindings: HashMap<Option<u32>, Vec<String>> = HashMap::new();
        let mut index = 0usize;
        while index < source.len() {
            if total_usages >= limits.max_usages_per_file {
                usages_truncated = true;
                break;
            }
            let Some((next, raw)) = scan_next(source, language, index, &mut state) else {
                break;
            };
            index = next;
            let Some(raw) = raw else { continue };
            if raw.name.len() > limits.max_name_bytes {
                continue;
            }
            let raw_u32 = u32::try_from(raw.start).unwrap_or(u32::MAX);
            while name_range_cursor < name_ranges.len()
                && name_ranges[name_range_cursor].end <= raw_u32
            {
                name_range_cursor += 1;
            }
            if let Some(range) = name_ranges.get(name_range_cursor) {
                let raw_end = u32::try_from(raw.end).unwrap_or(u32::MAX);
                if raw_u32 < range.end && raw_end > range.start {
                    continue;
                }
            }
            let raw_start = raw.start as u32;
            while active_declarations
                .last()
                .is_some_and(|&declaration| declarations[declaration].range.end <= raw_start)
            {
                active_declarations.pop();
            }
            while declaration_cursor < declaration_order.len()
                && declarations[declaration_order[declaration_cursor]]
                    .range
                    .start
                    <= raw_start
            {
                let declaration_index = declaration_order[declaration_cursor];
                declaration_cursor += 1;
                if declarations[declaration_index].range.end <= raw_start {
                    continue;
                }
                while active_declarations.last().is_some_and(|&active| {
                    declarations[active].range.end <= declarations[declaration_index].range.start
                }) {
                    active_declarations.pop();
                }
                active_declarations.push(declaration_index);
            }
            let enclosing = active_declarations
                .iter()
                .rev()
                .find(|&&declaration| {
                    declarations[declaration].range.start as usize <= raw.start
                        && raw.end <= declarations[declaration].range.end as usize
                })
                .map(|&declaration| declaration as u32);
            if raw.binding
                && let Some(enclosing) = enclosing
            {
                let bindings = local_bindings.entry(Some(enclosing)).or_default();
                if bindings.len() < 64 && !bindings.iter().any(|name| name == raw.name) {
                    bindings.push(raw.name.to_owned());
                }
                continue;
            }
            let shadowed = enclosing.is_some_and(|enclosing| {
                local_bindings
                    .get(&Some(enclosing))
                    .is_some_and(|names| names.iter().any(|name| name == raw.name))
            });
            if names_only && raw.qualified {
                total_usages = total_usages.saturating_add(1);
                continue;
            }
            let candidates = if raw.qualified {
                let map = qualified.get_or_insert_with(|| {
                    let mut built: HashMap<String, Vec<usize>> = HashMap::new();
                    for (declaration_index, _declaration) in declarations.iter().enumerate() {
                        built
                            .entry(chain_key(&declarations, declaration_index))
                            .or_default()
                            .push(declaration_index);
                    }
                    built
                });
                let key = format!("{}\u{1e}{}", raw.qualifier.join("\u{1f}"), raw.name);
                map.get(&key).map(Vec::as_slice).unwrap_or(&[])
            } else {
                by_name
                    .get(raw.name)
                    .map(Candidates::as_slice)
                    .unwrap_or(&[])
            };
            let (evidence, target) = if shadowed {
                (RelationshipEvidence::LocalBinding, None)
            } else if candidates.len() == 1 {
                let evidence = if raw.qualified {
                    RelationshipEvidence::QualifiedCandidate
                } else {
                    RelationshipEvidence::LexicalCandidate
                };
                (evidence, Some(candidates[0] as u32))
            } else if candidates.len() > 1 {
                (RelationshipEvidence::Ambiguous, None)
            } else {
                (RelationshipEvidence::Unresolved, None)
            };
            let form = match (raw.call, raw.qualified) {
                (true, true) => UsageForm::QualifiedCall,
                (true, false) => UsageForm::Call,
                (false, true) => UsageForm::Qualified,
                (false, false) => UsageForm::Identifier,
            };
            total_usages = total_usages.saturating_add(1);
            let remote_eligible = target.is_none()
                && !form.is_qualified()
                && !matches!(
                    evidence,
                    RelationshipEvidence::SyntaxFact
                        | RelationshipEvidence::QualifiedCandidate
                        | RelationshipEvidence::LocalBinding
                );
            if names_only {
                if remote_eligible {
                    unique_remote.insert(raw.name, ());
                }
            } else if !remote_only || remote_eligible {
                usages.push(RelationshipUsage {
                    name: raw.name.to_owned(),
                    range: ByteRange {
                        start: raw.start as u32,
                        end: raw.end as u32,
                    },
                    form,
                    enclosing,
                    target,
                    evidence,
                });
            }
        }
        if names_only {
            let mut names: Vec<&str> = unique_remote.into_keys().collect();
            names.sort_unstable();
            usages = names
                .into_iter()
                .map(|name| RelationshipUsage {
                    name: name.to_owned(),
                    range: ByteRange { start: 0, end: 0 },
                    form: UsageForm::Identifier,
                    enclosing: None,
                    target: None,
                    evidence: RelationshipEvidence::Unresolved,
                })
                .collect();
            declarations.clear();
        }
    }
    (
        RelationshipSnapshot {
            language_id: language_id(language),
            source_bytes: u32::try_from(source.len()).unwrap_or(u32::MAX),
            source_fingerprint: fnv1a(source),
            declarations,
            usages,
            coverage: RelationshipCoverage {
                lexical_usages,
                declarations_truncated,
                usages_truncated,
                parse_uncertain: !parsed.diagnostics.is_empty(),
            },
        },
        total_usages,
    )
}

fn signature_digest(source: &str, signature: ByteRange, name: ByteRange) -> (u64, u32) {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let start = signature.start as usize;
    let end = signature.end as usize;
    let name_start = name.start as usize;
    let name_end = name.end as usize;
    let mut len = 0usize;
    let update = |part: &str, hash: &mut u64, len: &mut usize| {
        for byte in part.as_bytes() {
            if byte.is_ascii_whitespace() {
                continue;
            }
            *hash ^= u64::from(*byte);
            *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            *len = len.saturating_add(1);
        }
    };
    if name_start >= start && name_end <= end {
        if let (Some(left), Some(right)) =
            (source.get(start..name_start), source.get(name_end..end))
        {
            update(left, &mut hash, &mut len);
            update(right, &mut hash, &mut len);
        }
    } else if let Some(text) = source.get(start..end) {
        update(text, &mut hash, &mut len);
    }
    (hash, u32::try_from(len).unwrap_or(u32::MAX))
}

fn declaration_chain(declarations: &[RelationshipDeclaration], index: usize) -> Vec<String> {
    let mut chain = Vec::new();
    let mut current = declarations
        .get(index)
        .and_then(|declaration| declaration.parent);
    while let Some(parent) = current {
        let Some(declaration) = declarations.get(parent as usize) else {
            break;
        };
        chain.push(declaration.name.clone());
        current = declaration.parent;
    }
    chain.reverse();
    chain
}
