//! Public snapshot extraction entry points.

use crate::language::Language;
use crate::outline::ParseResult;

use super::super::types::{RelationshipLimits, RelationshipSnapshot};
use super::snapshot_impl;

pub(in crate::application::relationship) fn snapshot(
    source: &str,
    language: Language,
    parsed: &ParseResult,
    limits: RelationshipLimits,
) -> RelationshipSnapshot {
    snapshot_impl(source, language, parsed, limits, false, false).0
}

pub(in crate::application::relationship) fn remote_snapshot(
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
pub(in crate::application::relationship) fn remote_name_index(
    source: &str,
    language: Language,
    parsed: &ParseResult,
    limits: RelationshipLimits,
) -> (RelationshipSnapshot, usize) {
    snapshot_impl(source, language, parsed, limits, true, true)
}
