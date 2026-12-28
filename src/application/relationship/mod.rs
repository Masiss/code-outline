//! Standalone live relationship and change-impact intelligence.
//!
//! This layer is independent of Pi, zg, serde and optional deep analysis. It
//! reuses the existing outline declaration/scope facts and stores bounded,
//! immutable snapshots; all usage links are lexical candidates, not semantic
//! resolution.

mod active_snapshot;
mod active_snapshot_lines;
mod decl_ref;
mod delta;
mod extract;
mod index;
mod lexical;
mod path_index;
mod resolution;
mod resolve;
mod summary;
mod types;
mod workspace;

pub use index::{RelationshipIndex, RelationshipUpdateContext};
pub use resolution::{ResolvedCallTarget, ResolvedSymbol, SymbolSource, resolve_call_target};
pub(crate) use resolution::{
    ancestor_indices_public, resolve_call_usage, resolve_heritage_type,
    type_member_locations_public,
};
pub use resolve::import_resolves_to;
pub use types::{
    AffectedUsage, ArgumentLiterals, BindingKind, CallableContract, CallableSignature,
    CrossFileAffectedUsage, DeclarationTypeFact, HeritageFact, NullableAccessFact,
    RelationshipBinding, RelationshipChange, RelationshipChangeKind, RelationshipCoverage,
    RelationshipDeclaration, RelationshipDelta, RelationshipError, RelationshipEvidence,
    RelationshipExport, RelationshipExportKind, RelationshipImport, RelationshipImportKind,
    RelationshipLimits, RelationshipSemantics, RelationshipSnapshot, RelationshipUpdate,
    RelationshipUsage, ReturnExprFact, ReturnExprKind, ReturnFact, ReturnValue, SymbolVisibility,
    TypeKind, UsageForm,
};
pub use workspace::{MAX_RELATIONSHIP_SOURCE_BYTES, RelationshipWorkspace};

use crate::language::Language;
use crate::outline::ParseResult;

/// Extract an immutable bounded relationship snapshot from existing parsed
/// outline facts plus a conservative lexical usage scan.
#[must_use]
pub fn relationship_snapshot(
    source: &str,
    language: Language,
    parsed: &ParseResult,
    limits: RelationshipLimits,
) -> RelationshipSnapshot {
    extract::snapshot(source, language, parsed, limits)
}

/// Extract a relationship snapshot with cooperative cancellation.
pub fn relationship_snapshot_cancellable(
    source: &str,
    language: Language,
    parsed: &ParseResult,
    limits: RelationshipLimits,
    cancel: &crate::engine::cancel::CancelToken,
) -> Result<RelationshipSnapshot, RelationshipError> {
    extract::snapshot_cancellable(source, language, parsed, limits, cancel)
}

/// Derive a conservative same-document change-impact delta from before/after
/// source revisions. Declaration changes use syntax facts; affected usages are
/// lexical candidates only.
#[must_use]
pub fn relationship_delta(
    before_source: &str,
    before: &ParseResult,
    after_source: &str,
    after: &ParseResult,
    language: Language,
    limits: RelationshipLimits,
) -> RelationshipDelta {
    let old = extract::snapshot(before_source, language, before, limits);
    let new = extract::snapshot(after_source, language, after, limits);
    delta::delta_between(&old, &new, limits)
}
