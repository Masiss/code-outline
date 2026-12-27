//! Bounded relationship snapshot extraction from existing outline declarations
//! and the scope-aware lexical analyzer. No syntax tree or source is retained.
use super::super::types::ByteRange;
use super::lexical::{RawHint, TokenStream, analyze, tokenize};
use super::types::{
    RelationshipCoverage, RelationshipEvidence, RelationshipLimits, RelationshipSnapshot,
    RelationshipUsage, UsageForm, fnv1a, language_id,
};
use crate::engine::cancel::CancelToken;
use crate::language::Language;
use crate::outline::ParseResult;
use std::collections::HashMap;
mod declarations;
mod helpers;
pub(in crate::application::relationship) use declarations::declarations_match_parsed;
pub(super) use helpers::lexical_supported;
use helpers::{Candidates, chain_key};
pub(in crate::application::relationship) use helpers::{
    declaration_exported, declaration_member, declaration_visibility,
};
mod api;
mod finish;
mod semantics;
pub(super) use api::{
    lexical_snapshot, remote_name_index, remote_snapshot, snapshot, snapshot_cancellable,
};
#[allow(clippy::too_many_arguments)]
pub(super) fn snapshot_impl(
    source: &str,
    language: Language,
    parsed: &ParseResult,
    limits: RelationshipLimits,
    remote_only: bool,
    names_only: bool,
    annotate_semantics: bool,
    cancel: Option<&CancelToken>,
) -> Result<(RelationshipSnapshot, usize), super::types::RelationshipError> {
    let lexical_usages = lexical_supported(language);
    let stream: Option<TokenStream> = lexical_usages.then(|| tokenize(source, language));
    let (mut declarations, declarations_truncated) = declarations::build_declarations(
        source,
        language,
        parsed,
        limits,
        remote_only,
        names_only,
        stream.as_ref().map(|stream| stream.tokens.as_slice()),
        cancel,
    )?;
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
        mut nullable_accesses,
        semantics_truncated,
    ) = if lexical_usages {
        let stream = stream
            .as_ref()
            .expect("lexical_usages implies token stream");
        let analysis = analyze(
            source,
            language,
            stream,
            &declarations,
            limits,
            annotate_semantics,
            names_only,
            cancel,
        )?;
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
        let (bindings, bindings_truncated) = finish::finalize_bindings(
            analysis.bindings,
            analysis.bindings_truncated,
            remote_only,
            names_only,
            limits,
        );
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
            analysis.nullable_accesses,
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
            Vec::new(),
            false,
        )
    };
    if names_only {
        finish::clear_name_only(
            &mut imports,
            &mut exports,
            &mut bindings,
            &mut bindings_truncated,
            &mut returns,
            &mut return_expressions,
            &mut declaration_types,
            &mut variables,
            &mut flow,
            &mut unreachable,
            &mut assignments,
            &mut heritage,
            &mut nullable_accesses,
        );
    }
    if cancel.is_some_and(CancelToken::is_cancelled) {
        return Err(super::types::RelationshipError::Cancelled);
    }
    let semantics = if !remote_only && !names_only {
        finish::apply_binding_evidence(&bindings, &mut usages);
        if annotate_semantics {
            semantics::build_semantics(
                source,
                language,
                &declarations,
                semantics::SemanticFacts {
                    returns,
                    declaration_types,
                    variables,
                    flow,
                    unreachable,
                    assignments,
                    return_expressions,
                    heritage,
                    nullable_accesses,
                },
            )
        } else {
            None
        }
    } else {
        None
    };
    Ok((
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
    ))
}

#[cfg(test)]
mod lexical_tier_tests {
    use super::api::lexical_snapshot;
    use super::api::snapshot;
    use crate::application::relationship::delta::delta_between;
    use crate::application::relationship::types::RelationshipLimits;
    use crate::language::Language;
    use crate::outline::ParseResult;
    use crate::parse_outline;

    fn parsed(source: &str) -> ParseResult {
        parse_outline(source, Language::JavaScript).expect("outline")
    }

    #[test]
    fn lexical_snapshot_matches_full_snapshot_without_semantic_tables() {
        let before = "import { helper } from './helper.js';\nexport function add(a, b) {\n  const total = a + b;\n  return helper(total);\n}\nexport const value = add(1, 2);\n";
        let after = "import { helper } from './helper.js';\nexport function sum(a, b) {\n  const total = a + b;\n  return helper(total);\n}\nexport const value = add(1, 2);\n";
        let before_parsed = parsed(before);
        let after_parsed = parsed(after);
        let limits = RelationshipLimits::default();
        let full_before = snapshot(before, Language::JavaScript, &before_parsed, limits);
        let full_after = snapshot(after, Language::JavaScript, &after_parsed, limits);
        let lexical_before = lexical_snapshot(before, Language::JavaScript, &before_parsed, limits);
        let lexical_after = lexical_snapshot(after, Language::JavaScript, &after_parsed, limits);
        for (full, lexical) in [
            (&full_before, &lexical_before),
            (&full_after, &lexical_after),
        ] {
            assert_eq!(lexical.language_id, full.language_id);
            assert_eq!(lexical.source_bytes, full.source_bytes);
            assert_eq!(lexical.source_fingerprint, full.source_fingerprint);
            assert_eq!(lexical.declarations, full.declarations);
            assert_eq!(lexical.imports, full.imports);
            assert_eq!(lexical.exports, full.exports);
            assert_eq!(lexical.coverage, full.coverage);
            assert_eq!(lexical.usages.len(), full.usages.len());
            for (lexical_usage, full_usage) in lexical.usages.iter().zip(&full.usages) {
                assert_eq!(lexical_usage.name, full_usage.name);
                assert_eq!(lexical_usage.range, full_usage.range);
                assert_eq!(lexical_usage.form, full_usage.form);
                assert_eq!(lexical_usage.enclosing, full_usage.enclosing);
                assert_eq!(lexical_usage.target, full_usage.target);
                assert_eq!(lexical_usage.qualifier, full_usage.qualifier);
                assert_eq!(lexical_usage.evidence, full_usage.evidence);
                assert_eq!(lexical_usage.argument_count, full_usage.argument_count);
            }
            assert!(lexical.semantics.is_none());
        }
        let full_delta = delta_between(&full_before, &full_after, limits);
        let lexical_delta = delta_between(&lexical_before, &lexical_after, limits);
        assert_eq!(lexical_delta, full_delta);
    }
}
