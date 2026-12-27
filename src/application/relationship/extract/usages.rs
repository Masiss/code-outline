//! Shared raw-usage resolution loop for full and compact relationship
//! snapshots. Language-owned lexical analysis supplies raw usages; this module
//! owns candidate/target/evidence classification exactly once.

use std::collections::HashMap;

use super::super::lexical::{RawHint, RawUsage};
use super::super::types::{RelationshipEvidence, RelationshipLimits, RelationshipUsage, UsageForm};
use super::helpers::{Candidates, chain_key};
use crate::application::types::ByteRange;

pub(super) trait UsageSink {
    fn push_usage(
        &mut self,
        raw: &RawUsage<'_>,
        form: UsageForm,
        enclosing: Option<u32>,
        target: Option<u32>,
        evidence: RelationshipEvidence,
        remote_eligible: bool,
    );
    fn push_remote_name(&mut self, name: &str);
}

pub(super) struct FullUsageSink {
    pub(super) usages: Vec<RelationshipUsage>,
    pub(super) unique_remote: HashMap<String, ()>,
}

impl FullUsageSink {
    pub(super) fn new() -> Self {
        Self {
            usages: Vec::new(),
            unique_remote: HashMap::new(),
        }
    }
}

impl UsageSink for FullUsageSink {
    fn push_usage(
        &mut self,
        raw: &RawUsage<'_>,
        form: UsageForm,
        enclosing: Option<u32>,
        target: Option<u32>,
        evidence: RelationshipEvidence,
        _remote_eligible: bool,
    ) {
        self.usages.push(RelationshipUsage {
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

    fn push_remote_name(&mut self, name: &str) {
        self.unique_remote.insert(name.to_owned(), ());
    }
}

pub(super) fn extract_usages<S: UsageSink>(
    declarations: &[super::super::types::RelationshipDeclaration],
    analysis_usages: &[RawUsage<'_>],
    limits: RelationshipLimits,
    names_only: bool,
    remote_only: bool,
    sink: &mut S,
) -> (bool, usize) {
    let mut usages_truncated = false;
    let mut total_usages = 0usize;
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
    for raw in analysis_usages {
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
                    declarations[active].range.end <= declarations[declaration_index].range.start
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
                let form = form_of(raw);
                total_usages = total_usages.saturating_add(1);
                if !names_only && !remote_only {
                    sink.push_usage(
                        raw,
                        form,
                        enclosing,
                        None,
                        RelationshipEvidence::LocalBinding,
                        false,
                    );
                }
                continue;
            }
            RawHint::MemberOfLocal => {
                let form = form_of(raw);
                total_usages = total_usages.saturating_add(1);
                if !names_only && !remote_only {
                    sink.push_usage(
                        raw,
                        form,
                        enclosing,
                        None,
                        RelationshipEvidence::Unresolved,
                        false,
                    );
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
                sink.push_remote_name(raw.name);
            }
            continue;
        }
        let candidates = if raw.qualified {
            let map = qualified.get_or_insert_with(|| {
                let mut built: HashMap<String, Vec<usize>> = HashMap::new();
                for declaration_index in 0..declarations.len() {
                    built
                        .entry(chain_key(declarations, declaration_index))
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
        let form = form_of(raw);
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
                sink.push_remote_name(raw.name);
            }
        } else if !remote_only || remote_eligible {
            sink.push_usage(raw, form, enclosing, target, evidence, remote_eligible);
        }
    }
    (usages_truncated, total_usages)
}

fn form_of(raw: &RawUsage<'_>) -> UsageForm {
    match (raw.call, raw.qualified) {
        (true, true) => UsageForm::QualifiedCall,
        (true, false) => UsageForm::Call,
        (false, true) => UsageForm::Qualified,
        (false, false) => UsageForm::Identifier,
    }
}
