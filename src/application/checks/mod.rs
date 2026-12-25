//! Conservative live integrity checks over relationship facts.
//!
//! Findings are lexical/structural candidates, not compiler diagnostics: each
//! finding carries explicit evidence and uncertainty, and the pass stays
//! bounded by finding count and existing snapshot limits.

use std::collections::BTreeSet;

use crate::engine::cancel::CancelToken;
use crate::language::Language;

use super::relationship::{RelationshipSnapshot, SymbolSource};
use super::types::ByteRange;

mod helpers;
mod rules_calls;
mod rules_duplicates;
mod rules_heritage;
mod rules_imports;
mod rules_nullability;
mod rules_types;
mod rules_usages;
mod typo;
pub(crate) mod workspace_exports;

use helpers::resolved_targets;
use rules_calls::check_call_rules;
use rules_duplicates::check_duplicate_rules;
use rules_heritage::check_heritage_rules;
use rules_imports::check_import_rules;
use rules_nullability::check_nullability_rules;
use rules_types::{check_flow_rules, check_return_rules, check_variable_rules};
use rules_usages::check_usage_rules;
pub(crate) use workspace_exports::WorkspaceExports;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum CheckKind {
    MissingModule,
    MissingExport,
    MissingImport,
    PossibleTypo,
    DuplicateDeclaration,
    WrongArity,
    WrongArgumentType,
    WrongReturnType,
    MissingReturn,
    UnexpectedReturnValue,
    WrongInitializerType,
    WrongAssignmentType,
    CallNonCallable,
    UnreachableCode,
    MissingInterfaceMember,
    IncompatibleOverride,
    MissingMember,
    PossibleNullAccess,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum CheckEvidence {
    ImportFact,
    DeclarationFact,
    LexicalCandidate,
    SignatureFact,
    TypeFact,
    ReturnFact,
    FlowFact,
    AssignmentFact,
    HeritageFact,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct CheckLimits {
    pub max_findings: usize,
}

impl Default for CheckLimits {
    fn default() -> Self {
        Self { max_findings: 16 }
    }
}

/// Optional machine-applicable replacement for a finding range.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct CheckFix {
    pub range: ByteRange,
    pub replacement: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct CheckFinding {
    pub kind: CheckKind,
    pub name: String,
    pub range: ByteRange,
    pub related_path: Option<String>,
    pub related_range: Option<ByteRange>,
    pub suggestion: Option<String>,
    pub fix: Option<CheckFix>,
    pub evidence: CheckEvidence,
    pub uncertain: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct CheckReport {
    pub path: String,
    pub findings: Vec<CheckFinding>,
    pub truncated: bool,
    pub coverage_uncertain: bool,
    pub cancelled: bool,
}

#[derive(Clone, Copy)]
pub struct CheckTarget<'a> {
    pub path: &'a str,
    pub language: Language,
    pub snapshot: &'a RelationshipSnapshot,
}

pub(super) struct CheckState<'a> {
    pub(super) path: &'a str,
    pub(super) language: Language,
    pub(super) snapshot: &'a RelationshipSnapshot,
    pub(super) targets: &'a [CheckTarget<'a>],
    pub(super) limits: CheckLimits,
    pub(super) findings: Vec<CheckFinding>,
    pub(super) seen: BTreeSet<(u8, u32, u32, String)>,
    pub(super) truncated: bool,
    pub(super) coverage_uncertain: bool,
    pub(super) workspace_exports: Option<&'a WorkspaceExports>,
    pub(super) cancel: Option<&'a CancelToken>,
}

impl CheckState<'_> {
    pub(super) fn cancelled(&self) -> bool {
        self.cancel.is_some_and(CancelToken::is_cancelled)
    }

    fn push(&mut self, finding: CheckFinding) {
        let key = (
            finding.kind as u8,
            finding.range.start,
            finding.range.end,
            finding.name.clone(),
        );
        if !self.seen.insert(key) {
            return;
        }
        if self.findings.len() >= self.limits.max_findings {
            self.truncated = true;
            return;
        }
        self.findings.push(finding);
    }
}

pub fn check_file(
    path: &str,
    language: Language,
    snapshot: &RelationshipSnapshot,
    targets: &[CheckTarget<'_>],
    limits: CheckLimits,
) -> CheckReport {
    check_file_inner(path, language, snapshot, targets, limits, None, None)
}

/// Run live checks with cooperative cancellation. A cancelled check returns
/// an explicit `cancelled`/`coverage_uncertain` report with no findings.
pub fn check_file_cancellable(
    path: &str,
    language: Language,
    snapshot: &RelationshipSnapshot,
    targets: &[CheckTarget<'_>],
    limits: CheckLimits,
    cancel: &CancelToken,
) -> CheckReport {
    check_file_inner(
        path,
        language,
        snapshot,
        targets,
        limits,
        None,
        Some(cancel),
    )
}

pub(crate) fn check_file_with_exports(
    path: &str,
    language: Language,
    snapshot: &RelationshipSnapshot,
    targets: &[CheckTarget<'_>],
    limits: CheckLimits,
    workspace_exports: &WorkspaceExports,
) -> CheckReport {
    check_file_inner(
        path,
        language,
        snapshot,
        targets,
        limits,
        Some(workspace_exports),
        None,
    )
}

fn check_file_inner(
    path: &str,
    language: Language,
    snapshot: &RelationshipSnapshot,
    targets: &[CheckTarget<'_>],
    limits: CheckLimits,
    workspace_exports: Option<&WorkspaceExports>,
    cancel: Option<&CancelToken>,
) -> CheckReport {
    let cancelled_report = || CheckReport {
        path: path.to_owned(),
        findings: Vec::new(),
        truncated: true,
        coverage_uncertain: true,
        cancelled: true,
    };
    if cancel.is_some_and(CancelToken::is_cancelled) {
        return cancelled_report();
    }
    let mut coverage_uncertain = snapshot.coverage.truncated() || snapshot.coverage.parse_uncertain;
    if !snapshot.coverage.lexical_usages {
        coverage_uncertain = true;
    }
    let mut state = CheckState {
        path,
        language,
        snapshot,
        targets,
        limits,
        findings: Vec::new(),
        seen: BTreeSet::new(),
        truncated: false,
        coverage_uncertain,
        workspace_exports,
        cancel,
    };

    let mut resolved_by_import: Vec<Vec<&CheckTarget<'_>>> =
        Vec::with_capacity(snapshot.imports.len());
    for import in &snapshot.imports {
        let resolved = resolved_targets(path, language, &import.specifier, targets);
        resolved_by_import.push(resolved);
    }

    let mut sources = Vec::with_capacity(targets.len() + 1);
    sources.push(SymbolSource {
        path,
        language,
        snapshot,
    });
    sources.extend(targets.iter().map(|target| SymbolSource {
        path: target.path,
        language: target.language,
        snapshot: target.snapshot,
    }));

    check_import_rules(&mut state, &resolved_by_import);
    if state.cancelled() {
        return cancelled_report();
    }
    check_usage_rules(&mut state, &resolved_by_import);
    if state.cancelled() {
        return cancelled_report();
    }
    check_duplicate_rules(&mut state);
    if state.cancelled() {
        return cancelled_report();
    }
    check_call_rules(&mut state, &sources, &resolved_by_import);
    if state.cancelled() {
        return cancelled_report();
    }
    check_return_rules(&mut state, &sources);
    if state.cancelled() {
        return cancelled_report();
    }
    check_variable_rules(&mut state, &sources);
    if state.cancelled() {
        return cancelled_report();
    }
    check_flow_rules(&mut state, &sources);
    if state.cancelled() {
        return cancelled_report();
    }
    check_heritage_rules(&mut state, &sources);
    if state.cancelled() {
        return cancelled_report();
    }
    check_nullability_rules(&mut state);
    if state.cancelled() {
        return cancelled_report();
    }

    let mut findings = state.findings;
    let truncated = state.truncated;
    coverage_uncertain = state.coverage_uncertain;
    findings.sort_by_key(|finding| {
        (
            finding.range.start,
            finding.range.end,
            finding.kind as u8,
            finding.name.clone(),
        )
    });
    CheckReport {
        path: path.to_owned(),
        findings,
        truncated,
        coverage_uncertain,
        cancelled: false,
    }
}
