//! Public snapshot extraction entry points.

use crate::language::Language;
use crate::outline::ParseResult;

use crate::engine::cancel::CancelToken;

use super::super::types::{RelationshipError, RelationshipLimits, RelationshipSnapshot};
use super::snapshot_impl;

pub(in crate::application::relationship) fn snapshot(
    source: &str,
    language: Language,
    parsed: &ParseResult,
    limits: RelationshipLimits,
) -> RelationshipSnapshot {
    snapshot_impl(source, language, parsed, limits, false, false, true, None)
        .expect("non-cancellable snapshot cannot be cancelled")
        .0
}

pub(in crate::application::relationship) fn snapshot_cancellable(
    source: &str,
    language: Language,
    parsed: &ParseResult,
    limits: RelationshipLimits,
    cancel: &CancelToken,
) -> Result<RelationshipSnapshot, RelationshipError> {
    snapshot_impl(
        source,
        language,
        parsed,
        limits,
        false,
        false,
        true,
        Some(cancel),
    )
    .map(|(snapshot, _)| snapshot)
}

pub(in crate::application::relationship) fn remote_snapshot(
    source: &str,
    language: Language,
    parsed: &ParseResult,
    limits: RelationshipLimits,
) -> RelationshipSnapshot {
    snapshot_impl(source, language, parsed, limits, true, false, false, None)
        .expect("non-cancellable snapshot cannot be cancelled")
        .0
}

/// Extract all lexical relationship facts needed for same-document change
/// detection without semantic side tables (scale-index active updates).
pub(in crate::application::relationship) fn lexical_snapshot(
    source: &str,
    language: Language,
    parsed: &ParseResult,
    limits: RelationshipLimits,
) -> RelationshipSnapshot {
    snapshot_impl(source, language, parsed, limits, false, false, false, None)
        .expect("non-cancellable lexical snapshot cannot be cancelled")
        .0
}

/// Extract only distinct cross-file usage names and the total lexical usage
/// count for passive/live index maintenance. Full ranges/forms are recovered
/// lazily from source for bounded cross-file queries.
pub(in crate::application::relationship) fn remote_name_index(
    source: &str,
    language: Language,
    parsed: &ParseResult,
    limits: RelationshipLimits,
) -> (RelationshipSnapshot, usize) {
    snapshot_impl(source, language, parsed, limits, true, true, false, None)
        .expect("non-cancellable name index cannot be cancelled")
}
