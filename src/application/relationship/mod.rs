//! Standalone live relationship and change-impact intelligence.
//!
//! This layer is independent of Pi, zg, serde and optional deep analysis. It
//! reuses the existing outline declaration/scope facts and stores bounded,
//! immutable snapshots; all usage links are lexical candidates, not semantic
//! resolution.

mod delta;
mod extract;
mod lexical;
mod types;
mod workspace;

pub use types::{
    AffectedUsage, CrossFileAffectedUsage, RelationshipChange, RelationshipChangeKind,
    RelationshipCoverage, RelationshipDeclaration, RelationshipDelta, RelationshipError,
    RelationshipEvidence, RelationshipLimits, RelationshipSnapshot, RelationshipUpdate,
    RelationshipUsage, UsageForm,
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
