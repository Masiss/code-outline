//! Bounded relationship snapshot extraction from existing outline declarations
//! and the scope-aware lexical analyzer. No syntax tree or source is retained.

use std::collections::HashMap;

use crate::language::Language;
use crate::outline::ParseResult;

use super::super::types::{AppSymbolKind, ByteRange};
use super::lexical::{RawHint, analyze, parameter_shape};
use super::types::{
    RelationshipBinding, RelationshipCoverage, RelationshipDeclaration, RelationshipEvidence,
    RelationshipLimits, RelationshipSnapshot, RelationshipUsage, UsageForm, fnv1a, language_id,
};

mod helpers;

use helpers::{
    Candidates, chain_key, declaration_exported, declaration_member, declaration_visibility,
    line_start, python_class_line_start, signature_digest,
};

pub(super) use helpers::lexical_supported;

mod api;
mod semantics;

pub(super) use api::{remote_name_index, remote_snapshot, snapshot};

pub(super) fn snapshot_impl(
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
        let member = declaration_member(source, language, declaration, parsed, name_range.start);
        let top_level = declaration.parent_scope.is_none() && !member;
        let exported = declaration_exported(
            source,
            language,
            name,
            range.start,
            name_range.start,
            top_level,
        );
        let visibility = declaration_visibility(
            source,
            language,
            name,
            top_level,
            exported,
            name_range.start,
        );
        let kind = AppSymbolKind::from(declaration.kind);
        let method_like = declaration.parent_scope.is_some_and(|parent| {
            parsed
                .declarations
                .get(parent.index() as usize)
                .is_some_and(|parent| {
                    matches!(
                        AppSymbolKind::from(parent.kind),
                        AppSymbolKind::Class | AppSymbolKind::Interface | AppSymbolKind::Enum
                    )
                })
        });
        let signature = if remote_only || names_only {
            None
        } else {
            parameter_shape(
                source,
                language,
                kind,
                name_range,
                signature_range,
                method_like,
            )
        };
        let (signature_fingerprint, signature_len) = if remote_only || names_only {
            (0, 0)
        } else {
            signature_digest(source, signature_range, name_range)
        };
        declarations.push(RelationshipDeclaration {
            name: name.to_owned(),
            kind,
            name_range,
            range,
            signature_range,
            signature_fingerprint,
            signature_len,
            parent: None,
            member,
            exported,
            visibility,
            signature,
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
        if language == Language::Python {
            for (original, declaration) in parsed.declarations.iter().take(take).enumerate() {
                let Some(Some(public)) = original_to_public.get(original).copied() else {
                    continue;
                };
                let Some(entry) = declarations.get_mut(public as usize) else {
                    continue;
                };
                if entry.parent.is_some() || !entry.member {
                    continue;
                }
                let Some(class_line) = python_class_line_start(source, declaration.name.start())
                else {
                    continue;
                };
                if let Some(class_original) = parsed.declarations.iter().position(|candidate| {
                    matches!(
                        AppSymbolKind::from(candidate.kind),
                        AppSymbolKind::Class | AppSymbolKind::Interface | AppSymbolKind::Enum
                    ) && line_start(source, candidate.name.start()) == class_line
                }) && let Some(Some(class_public)) =
                    original_to_public.get(class_original).copied()
                {
                    entry.parent = Some(class_public);
                }
            }
        }
    }

    let lexical_usages = lexical_supported(language);
    let mut usages = Vec::new();
    let mut unique_remote: HashMap<String, ()> = HashMap::new();
    let mut usages_truncated = false;
    let mut total_usages = 0usize;
    let (
        mut imports,
        mut exports,
        mut bindings,
        imports_truncated,
        exports_truncated,
        mut bindings_truncated,
        mut returns,
        mut return_expressions,
        mut declaration_types,
        mut variables,
        mut flow,
        mut unreachable,
        mut assignments,
        mut heritage,
        semantics_truncated,
    ) = if lexical_usages {
        let analysis = analyze(
            source,
            language,
            &declarations,
            limits,
            !remote_only && !names_only,
        );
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
                            qualifier: raw
                                .qualifier
                                .iter()
                                .map(|part| (*part).to_owned())
                                .collect(),
                            evidence: RelationshipEvidence::LocalBinding,
                            argument_count: raw.argument_count,
                            argument_literals: raw.argument_literals,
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
                            qualifier: raw
                                .qualifier
                                .iter()
                                .map(|part| (*part).to_owned())
                                .collect(),
                            evidence: RelationshipEvidence::Unresolved,
                            argument_count: raw.argument_count,
                            argument_literals: raw.argument_literals,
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
                    qualifier: raw
                        .qualifier
                        .iter()
                        .map(|part| (*part).to_owned())
                        .collect(),
                    evidence,
                    argument_count: raw.argument_count,
                    argument_literals: raw.argument_literals,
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
                    qualifier: Vec::new(),
                    evidence: RelationshipEvidence::Unresolved,
                    argument_count: None,
                    argument_literals:
                        crate::application::relationship::types::ArgumentLiterals::empty(),
                })
                .collect();
            declarations.clear();
        }
        let mut bindings = Vec::new();
        let mut bindings_truncated = analysis.bindings_truncated;
        if remote_only || names_only {
            bindings_truncated = false;
        } else {
            for raw in analysis.bindings {
                if bindings.len() >= limits.max_bindings_per_file {
                    bindings_truncated = true;
                    break;
                }
                if raw.name.len() > limits.max_name_bytes {
                    bindings_truncated = true;
                    continue;
                }
                bindings.push(RelationshipBinding {
                    name: raw.name,
                    kind: raw.kind,
                    range: raw.range,
                    scope_range: raw.scope_range,
                    type_name: raw.type_name,
                    callable: raw.callable,
                });
            }
        }
        let returns = analysis.returns;
        let return_expressions = analysis.return_expressions;
        let declaration_types = analysis.declaration_types;
        let variables = analysis.variables;
        let flow = analysis.flow;
        let unreachable = analysis.unreachable;
        let assignments = analysis.assignments;
        let heritage = analysis.heritage;
        let semantics_truncated = analysis.semantics_truncated;
        (
            analysis.imports,
            analysis.exports,
            bindings,
            imports_truncated,
            exports_truncated,
            bindings_truncated,
            returns,
            return_expressions,
            declaration_types,
            variables,
            flow,
            unreachable,
            assignments,
            heritage,
            semantics_truncated,
        )
    } else {
        (
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
            false,
            false,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        )
    };
    if names_only {
        imports.clear();
        exports.clear();
        bindings.clear();
        bindings_truncated = false;
        returns.clear();
        return_expressions.clear();
        declaration_types.clear();
        variables.clear();
        flow.clear();
        unreachable.clear();
        assignments.clear();
        heritage.clear();
    }
    if !remote_only && !names_only && !bindings.is_empty() {
        semantics::apply_binding_evidence(&bindings, &mut usages);
    }
    let _ = &mut imports;
    let _ = &mut exports;
    let semantics = if !remote_only && !names_only {
        semantics::build_semantics(
            source,
            language,
            &declarations,
            returns,
            declaration_types,
            variables,
            flow,
            unreachable,
            assignments,
            return_expressions,
            heritage,
        )
    } else {
        None
    };
    (
        RelationshipSnapshot {
            language_id: language_id(language),
            source_bytes: u32::try_from(source.len()).unwrap_or(u32::MAX),
            source_fingerprint: fnv1a(source),
            declarations,
            usages,
            imports,
            exports,
            bindings,
            semantics,
            coverage: RelationshipCoverage {
                lexical_usages,
                declarations_truncated,
                usages_truncated,
                imports_truncated,
                exports_truncated,
                bindings_truncated,
                semantics_truncated,
                parse_uncertain: !parsed.diagnostics.is_empty(),
            },
        },
        total_usages,
    )
}
