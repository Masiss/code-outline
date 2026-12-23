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
        let name_ranges: Vec<ByteRange> = declarations.iter().map(|d| d.name_range).collect();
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
            if name_ranges
                .iter()
                .any(|range| raw.start < range.end as usize && raw.end > range.start as usize)
            {
                continue;
            }
            let candidates = if raw.qualified {
                let key = format!("{}\u{1e}{}", raw.qualifier.join("\u{1f}"), raw.name);
                qualified.get(&key).map(Vec::as_slice).unwrap_or(&[])
            } else {
                by_name.get(raw.name).map(Vec::as_slice).unwrap_or(&[])
            };
            let (evidence, target) = if candidates.len() == 1 {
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
                enclosing: enclosing_declaration(&declarations, raw.start, raw.end),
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

fn enclosing_declaration(
    declarations: &[RelationshipDeclaration],
    start: usize,
    end: usize,
) -> Option<u32> {
    let mut best: Option<(usize, u32)> = None;
    for (index, declaration) in declarations.iter().enumerate() {
        let range = declaration.range;
        if range.start as usize <= start && end <= range.end as usize {
            let len = (range.end - range.start) as usize;
            if best.is_none_or(|(best_len, _)| len < best_len) {
                best = Some((len, index as u32));
            }
        }
    }
    best.map(|(_, index)| index)
}
