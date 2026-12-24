//! Bounded relationship snapshot extraction from existing outline declarations
//! and the scope-aware lexical analyzer. No syntax tree or source is retained.

use std::collections::HashMap;

use crate::language::Language;
use crate::outline::ParseResult;

use super::super::types::{AppSymbolKind, ByteRange};
use super::lexical::{RawHint, analyze};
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
            | Language::Java
            | Language::CSharp
            | Language::C
            | Language::Cpp
            | Language::Vue
            | Language::Svelte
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

fn declaration_exported(
    source: &str,
    language: Language,
    name: &str,
    range_start: u32,
    name_start: u32,
    top_level: bool,
) -> bool {
    let prefix_start = source[..name_start as usize]
        .rfind(['\n', '\r'])
        .map_or(0, |index| index + 1);
    let line_prefix = &source[prefix_start..name_start as usize];
    let segment_start = line_prefix
        .rfind([';', '{', '}'])
        .map_or(0, |index| index + 1);
    let prefix = line_prefix[segment_start..].trim_end();
    let contains = |word: &str| {
        prefix
            .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '$'))
            .any(|part| part == word)
    };
    let _ = range_start;
    match language {
        Language::Python => top_level,
        Language::Go => name.chars().next().is_some_and(|ch| ch.is_uppercase()),
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte => {
            contains("export")
        }
        Language::Rust => contains("pub"),
        Language::Java | Language::CSharp => contains("public"),
        Language::C | Language::Cpp => {
            top_level && contains("public")
                || top_level && !contains("static") && !contains("private")
        }
    }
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
        let exported = declaration_exported(
            source,
            language,
            name,
            range.start,
            name_range.start,
            declaration.parent_scope.is_none(),
        );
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
            exported,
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
    let mut unique_remote: HashMap<String, ()> = HashMap::new();
    let mut usages_truncated = false;
    let mut total_usages = 0usize;
    let (mut imports, mut exports, imports_truncated, exports_truncated) = if lexical_usages {
        let analysis = analyze(source, language, &declarations, limits);
        let imports_truncated = analysis.imports_truncated;
        let exports_truncated = analysis.exports_truncated;
        let mut by_name: HashMap<&str, Candidates> = HashMap::new();
        for (index, declaration) in declarations.iter().enumerate() {
            by_name
                .entry(declaration.name.as_str())
                .and_modify(|candidates| candidates.push(index))
                .or_insert(Candidates::One(index));
        }
        let mut qualified: Option<HashMap<String, Vec<usize>>> = None;
        let mut name_ranges: Vec<ByteRange> = declarations
            .iter()
            .map(|declaration| declaration.name_range)
            .collect();
        if !name_ranges.is_sorted_by_key(|range| range.start) {
            name_ranges.sort_by_key(|range| range.start);
        }
        let mut declaration_order: Vec<usize> = Vec::new();
        if !names_only {
            declaration_order.extend(0..declarations.len());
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
        }
        let mut declaration_cursor = 0usize;
        let mut name_range_cursor = 0usize;
        let mut active_declarations: Vec<usize> = Vec::new();
        for raw in &analysis.usages {
            if total_usages >= limits.max_usages_per_file {
                usages_truncated = true;
                break;
            }
            if raw.name.len() > limits.max_name_bytes {
                continue;
            }
            let raw_start = raw.start;
            while name_range_cursor < name_ranges.len()
                && name_ranges[name_range_cursor].end <= raw_start
            {
                name_range_cursor += 1;
            }
            if let Some(range) = name_ranges.get(name_range_cursor)
                && raw_start < range.end
                && raw.end > range.start
            {
                continue;
            }
            let enclosing = if names_only {
                None
            } else {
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
                        declarations[active].range.end
                            <= declarations[declaration_index].range.start
                    }) {
                        active_declarations.pop();
                    }
                    active_declarations.push(declaration_index);
                }
                active_declarations
                    .iter()
                    .rev()
                    .find(|&&declaration| {
                        declarations[declaration].range.start <= raw_start
                            && raw.end <= declarations[declaration].range.end
                    })
                    .map(|&declaration| declaration as u32)
            };
            match raw.hint {
                RawHint::LocalBinding => {
                    let form = match (raw.call, raw.qualified) {
                        (true, true) => UsageForm::QualifiedCall,
                        (true, false) => UsageForm::Call,
                        (false, true) => UsageForm::Qualified,
                        (false, false) => UsageForm::Identifier,
                    };
                    total_usages = total_usages.saturating_add(1);
                    if !names_only && !remote_only {
                        usages.push(RelationshipUsage {
                            name: raw.name.to_owned(),
                            range: ByteRange {
                                start: raw.start,
                                end: raw.end,
                            },
                            form,
                            enclosing,
                            target: None,
                            evidence: RelationshipEvidence::LocalBinding,
                        });
                    }
                    continue;
                }
                RawHint::MemberOfLocal => {
                    let form = match (raw.call, raw.qualified) {
                        (true, true) => UsageForm::QualifiedCall,
                        (true, false) => UsageForm::Call,
                        (false, true) => UsageForm::Qualified,
                        (false, false) => UsageForm::Identifier,
                    };
                    total_usages = total_usages.saturating_add(1);
                    if !names_only && !remote_only {
                        usages.push(RelationshipUsage {
                            name: raw.name.to_owned(),
                            range: ByteRange {
                                start: raw.start,
                                end: raw.end,
                            },
                            form,
                            enclosing,
                            target: None,
                            evidence: RelationshipEvidence::Unresolved,
                        });
                    }
                    continue;
                }
                RawHint::ImportedCandidate | RawHint::None => {}
            }
            if names_only && raw.qualified && raw.hint != RawHint::ImportedCandidate {
                total_usages = total_usages.saturating_add(1);
                continue;
            }
            if names_only {
                total_usages = total_usages.saturating_add(1);
                let remote_eligible = if raw.hint == RawHint::ImportedCandidate {
                    true
                } else {
                    by_name
                        .get(raw.name)
                        .is_none_or(|candidates| candidates.as_slice().len() != 1)
                };
                if remote_eligible {
                    unique_remote.insert(raw.name.to_owned(), ());
                }
                continue;
            }
            let candidates = if raw.qualified {
                let map = qualified.get_or_insert_with(|| {
                    let mut built: HashMap<String, Vec<usize>> = HashMap::new();
                    for declaration_index in 0..declarations.len() {
                        built
                            .entry(chain_key(&declarations, declaration_index))
                            .or_default()
                            .push(declaration_index);
                    }
                    built
                });
                let key = format!("{}\u{1e}{}", raw.qualifier.join("\u{1f}"), raw.name);
                let mut found = map.get(&key).map(Vec::as_slice).unwrap_or(&[]);
                if found.is_empty() && raw.qualifier.len() > 1 {
                    let root = raw.qualifier[0];
                    if matches!(root, "crate" | "self" | "super" | "Self") {
                        let stripped =
                            format!("{}\u{1e}{}", raw.qualifier[1..].join("\u{1f}"), raw.name);
                        found = map.get(&stripped).map(Vec::as_slice).unwrap_or(&[]);
                    }
                }
                found
            } else {
                by_name
                    .get(raw.name)
                    .map(Candidates::as_slice)
                    .unwrap_or(&[])
            };
            let (evidence, target) = if raw.hint == RawHint::ImportedCandidate {
                (RelationshipEvidence::ImportedCandidate, None)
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
                && (!form.is_qualified()
                    || matches!(evidence, RelationshipEvidence::ImportedCandidate))
                && !matches!(
                    evidence,
                    RelationshipEvidence::SyntaxFact
                        | RelationshipEvidence::QualifiedCandidate
                        | RelationshipEvidence::LocalBinding
                );
            if names_only {
                if remote_eligible {
                    unique_remote.insert(raw.name.to_owned(), ());
                }
            } else if !remote_only || remote_eligible {
                usages.push(RelationshipUsage {
                    name: raw.name.to_owned(),
                    range: ByteRange {
                        start: raw.start,
                        end: raw.end,
                    },
                    form,
                    enclosing,
                    target,
                    evidence,
                });
            }
        }
        if names_only {
            let mut names: Vec<String> = unique_remote.into_keys().collect();
            names.sort_unstable();
            usages = names
                .into_iter()
                .map(|name| RelationshipUsage {
                    name,
                    range: ByteRange { start: 0, end: 0 },
                    form: UsageForm::Identifier,
                    enclosing: None,
                    target: None,
                    evidence: RelationshipEvidence::Unresolved,
                })
                .collect();
            declarations.clear();
        }
        (
            analysis.imports,
            analysis.exports,
            imports_truncated,
            exports_truncated,
        )
    } else {
        (Vec::new(), Vec::new(), false, false)
    };
    if names_only {
        imports.clear();
        exports.clear();
    }
    let _ = &mut imports;
    let _ = &mut exports;
    (
        RelationshipSnapshot {
            language_id: language_id(language),
            source_bytes: u32::try_from(source.len()).unwrap_or(u32::MAX),
            source_fingerprint: fnv1a(source),
            declarations,
            usages,
            imports,
            exports,
            coverage: RelationshipCoverage {
                lexical_usages,
                declarations_truncated,
                usages_truncated,
                imports_truncated,
                exports_truncated,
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
