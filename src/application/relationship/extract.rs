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

pub(super) fn snapshot(
    source: &str,
    language: Language,
    parsed: &ParseResult,
    limits: RelationshipLimits,
) -> RelationshipSnapshot {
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
        let (signature_fingerprint, signature_len) =
            signature_digest(source, signature_range, name_range);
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
    for (original, declaration) in parsed.declarations.iter().take(take).enumerate() {
        let Some(Some(public)) = original_to_public.get(original).copied() else {
            continue;
        };
        let Some(parent) = declaration.parent_scope else {
            continue;
        };
        let Some(Some(parent_public)) = original_to_public.get(parent.index() as usize).copied()
        else {
            continue;
        };
        if let Some(entry) = declarations.get_mut(public as usize) {
            entry.parent = Some(parent_public);
        }
    }

    let lexical_usages = lexical_supported(language);
    let mut usages = Vec::new();
    let mut usages_truncated = false;
    if lexical_usages {
        let mut state = ScanState::new();
        let mut by_name: HashMap<&str, Vec<usize>> = HashMap::new();
        for (index, declaration) in declarations.iter().enumerate() {
            by_name
                .entry(declaration.name.as_str())
                .or_default()
                .push(index);
        }
        let mut qualified: HashMap<String, Vec<usize>> = HashMap::new();
        for (index, declaration) in declarations.iter().enumerate() {
            let key = format!(
                "{}\u{1e}{}",
                declaration_chain(&declarations, index).join("\u{1f}"),
                declaration.name
            );
            qualified.entry(key).or_default().push(index);
        }
        let mut name_ranges: Vec<ByteRange> = declarations.iter().map(|d| d.name_range).collect();
        name_ranges.sort_by_key(|range| range.start);
        let mut declaration_order: Vec<usize> = (0..declarations.len()).collect();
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
        let mut declaration_cursor = 0usize;
        let mut active_declarations: Vec<usize> = Vec::new();
        let mut local_bindings: HashMap<Option<u32>, Vec<String>> = HashMap::new();
        let mut index = 0usize;
        while index < source.len() {
            if usages.len() >= limits.max_usages_per_file {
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
            let name_bound = u32::try_from(raw.end).unwrap_or(u32::MAX);
            let name_candidates = name_ranges.partition_point(|range| range.start < name_bound);
            if name_candidates > 0 {
                let range = name_ranges[name_candidates - 1];
                if raw.start < range.end as usize && raw.end > range.start as usize {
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
            let candidates = if raw.qualified {
                let key = format!("{}\u{1e}{}", raw.qualifier.join("\u{1f}"), raw.name);
                qualified.get(&key).map(Vec::as_slice).unwrap_or(&[])
            } else {
                by_name.get(raw.name).map(Vec::as_slice).unwrap_or(&[])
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
    }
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
