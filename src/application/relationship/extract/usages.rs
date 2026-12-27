//! Shared raw-usage resolution loop for full and compact relationship
//! snapshots. Language-owned lexical analysis supplies raw usages; this module
//! owns candidate/target/evidence classification exactly once.

use std::collections::HashMap;

use super::super::decl_ref::DeclarationRef;
use super::super::lexical::{RawHint, RawUsage};
use super::super::types::{RelationshipEvidence, RelationshipLimits, RelationshipUsage, UsageForm};
use super::helpers::chain_key;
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

const MULTIPLE_CANDIDATES: u32 = u32::MAX;

pub(super) struct UsageResolver<'d, D: DeclarationRef> {
    source: &'d str,
    declarations: &'d [D],
    by_name: HashMap<&'d str, u32>,
    qualified: Option<HashMap<String, Vec<u32>>>,
    name_ranges: Vec<ByteRange>,
    declaration_order: Vec<u32>,
    declaration_cursor: usize,
    name_range_cursor: usize,
    active_declarations: Vec<u32>,
    total_usages: usize,
    usages_truncated: bool,
    names_only: bool,
    remote_only: bool,
}

impl<'d, D: DeclarationRef> UsageResolver<'d, D> {
    pub(super) fn new(
        source: &'d str,
        declarations: &'d [D],
        names_only: bool,
        remote_only: bool,
    ) -> Self {
        let mut by_name: HashMap<&'d str, u32> = HashMap::new();
        for (index, declaration) in declarations.iter().enumerate() {
            let name = declaration.name(source);
            let encoded = u32::try_from(index).unwrap_or(MULTIPLE_CANDIDATES);
            by_name
                .entry(name)
                .and_modify(|candidate| *candidate = MULTIPLE_CANDIDATES)
                .or_insert(encoded);
        }
        let mut name_ranges: Vec<ByteRange> = declarations
            .iter()
            .map(DeclarationRef::name_range)
            .collect();
        if !name_ranges.is_sorted_by_key(|range| range.start) {
            name_ranges.sort_by_key(|range| range.start);
        }
        let mut declaration_order: Vec<u32> = Vec::new();
        if !names_only {
            declaration_order.extend((0..declarations.len()).map(|index| index as u32));
            let ordered = declaration_order.iter().is_sorted_by(|&&left, &&right| {
                let left = &declarations[left as usize];
                let right = &declarations[right as usize];
                let left_range = left.range();
                let right_range = right.range();
                left_range.start < right_range.start
                    || (left_range.start == right_range.start && left_range.end >= right_range.end)
            });
            if !ordered {
                declaration_order.sort_by(|&left, &right| {
                    let left_range = declarations[left as usize].range();
                    let right_range = declarations[right as usize].range();
                    left_range
                        .start
                        .cmp(&right_range.start)
                        .then_with(|| right_range.end.cmp(&left_range.end))
                });
            }
        }
        Self {
            source,
            declarations,
            by_name,
            qualified: None,
            name_ranges,
            declaration_order,
            declaration_cursor: 0,
            name_range_cursor: 0,
            active_declarations: Vec::new(),
            total_usages: 0,
            usages_truncated: false,
            names_only,
            remote_only,
        }
    }

    pub(super) fn usages_truncated(&self) -> bool {
        self.usages_truncated
    }

    pub(super) fn total_usages(&self) -> usize {
        self.total_usages
    }

    /// Resolve one raw usage in source order. Returns false after the benefit
    /// of further usages is exhausted by `max_usages_per_file`.
    pub(super) fn resolve<S: UsageSink>(
        &mut self,
        raw: &RawUsage<'_>,
        limits: RelationshipLimits,
        sink: &mut S,
    ) -> bool {
        if self.total_usages >= limits.max_usages_per_file {
            self.usages_truncated = true;
            return false;
        }
        if raw.name.len() > limits.max_name_bytes {
            return true;
        }
        let source = self.source;
        let declarations = self.declarations;
        let names_only = self.names_only;
        let remote_only = self.remote_only;
        let raw_start = raw.start;
        while self.name_range_cursor < self.name_ranges.len()
            && self.name_ranges[self.name_range_cursor].end <= raw_start
        {
            self.name_range_cursor += 1;
        }
        if let Some(range) = self.name_ranges.get(self.name_range_cursor)
            && raw_start < range.end
            && raw.end > range.start
        {
            return true;
        }
        let enclosing = if names_only {
            None
        } else {
            while self.active_declarations.last().is_some_and(|&declaration| {
                declarations[declaration as usize].range().end <= raw_start
            }) {
                self.active_declarations.pop();
            }
            while self.declaration_cursor < self.declaration_order.len()
                && declarations[self.declaration_order[self.declaration_cursor] as usize]
                    .range()
                    .start
                    <= raw_start
            {
                let declaration_index = self.declaration_order[self.declaration_cursor];
                self.declaration_cursor += 1;
                if declarations[declaration_index as usize].range().end <= raw_start {
                    continue;
                }
                while self.active_declarations.last().is_some_and(|&active| {
                    declarations[active as usize].range().end
                        <= declarations[declaration_index as usize].range().start
                }) {
                    self.active_declarations.pop();
                }
                self.active_declarations.push(declaration_index);
            }
            self.active_declarations
                .iter()
                .rev()
                .find(|&&declaration| {
                    let range = declarations[declaration as usize].range();
                    range.start <= raw_start && raw.end <= range.end
                })
                .copied()
        };
        match raw.hint {
            RawHint::LocalBinding => {
                let form = form_of(raw);
                self.total_usages = self.total_usages.saturating_add(1);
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
                return true;
            }
            RawHint::MemberOfLocal => {
                let form = form_of(raw);
                self.total_usages = self.total_usages.saturating_add(1);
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
                return true;
            }
            RawHint::ImportedCandidate | RawHint::None => {}
        }
        if names_only && raw.qualified && raw.hint != RawHint::ImportedCandidate {
            self.total_usages = self.total_usages.saturating_add(1);
            return true;
        }
        if names_only {
            self.total_usages = self.total_usages.saturating_add(1);
            let remote_eligible = if raw.hint == RawHint::ImportedCandidate {
                true
            } else {
                self.by_name
                    .get(raw.name)
                    .is_none_or(|&candidate| candidate == MULTIPLE_CANDIDATES)
            };
            if remote_eligible {
                sink.push_remote_name(raw.name);
            }
            return true;
        }
        let (evidence, target) = if raw.hint == RawHint::ImportedCandidate {
            (RelationshipEvidence::ImportedCandidate, None)
        } else if raw.qualified {
            let map = self.qualified.get_or_insert_with(|| {
                let mut built: HashMap<String, Vec<u32>> = HashMap::new();
                for declaration_index in 0..declarations.len() {
                    built
                        .entry(chain_key(source, declarations, declaration_index))
                        .or_default()
                        .push(declaration_index as u32);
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
            if found.len() == 1 {
                (RelationshipEvidence::QualifiedCandidate, Some(found[0]))
            } else if found.len() > 1 {
                (RelationshipEvidence::Ambiguous, None)
            } else {
                (RelationshipEvidence::Unresolved, None)
            }
        } else {
            match self.by_name.get(raw.name).copied() {
                Some(MULTIPLE_CANDIDATES) => (RelationshipEvidence::Ambiguous, None),
                Some(index) => (RelationshipEvidence::LexicalCandidate, Some(index)),
                None => (RelationshipEvidence::Unresolved, None),
            }
        };
        let form = form_of(raw);
        self.total_usages = self.total_usages.saturating_add(1);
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
        true
    }
}

pub(super) fn extract_usages<'a, D: DeclarationRef, S: UsageSink>(
    source: &'a str,
    declarations: &'a [D],
    analysis_usages: &[RawUsage<'_>],
    limits: RelationshipLimits,
    names_only: bool,
    remote_only: bool,
    sink: &mut S,
) -> (bool, usize) {
    let mut resolver = UsageResolver::new(source, declarations, names_only, remote_only);
    for raw in analysis_usages {
        if !resolver.resolve(raw, limits, sink) {
            break;
        }
    }
    (resolver.usages_truncated(), resolver.total_usages())
}

fn form_of(raw: &RawUsage<'_>) -> UsageForm {
    match (raw.call, raw.qualified) {
        (true, true) => UsageForm::QualifiedCall,
        (true, false) => UsageForm::Call,
        (false, true) => UsageForm::Qualified,
        (false, false) => UsageForm::Identifier,
    }
}
