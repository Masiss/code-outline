//! Standalone live relationship and change-impact intelligence.
//!
//! This layer is independent of Pi, zg, serde and optional deep analysis. It
//! reuses the existing outline declaration/scope facts and stores bounded,
//! immutable snapshots; all usage links are lexical candidates, not semantic
//! resolution.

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

/// Conservative source-level fast-path predicate: sources differ only in
/// trailing whitespace/comment lines after an identical code prefix. Such a
/// change leaves lexical usage names, declaration ranges and totals unchanged.
#[must_use]
pub fn trivia_only_tail_change(before: &str, after: &str, language: Language) -> bool {
    if !extract::lexical_supported(language) || before == after {
        return false;
    }
    let before_bytes = before.as_bytes();
    let after_bytes = after.as_bytes();
    let limit = before_bytes.len().min(after_bytes.len());
    let mut common = 0usize;
    while common + 8 <= limit && before_bytes[common..common + 8] == after_bytes[common..common + 8]
    {
        common += 8;
    }
    while common < limit && before_bytes[common] == after_bytes[common] {
        common += 1;
    }
    if !before.is_char_boundary(common)
        || !after.is_char_boundary(common)
        || before[..common] != after[..common]
    {
        return false;
    }
    let boundary = before[..common]
        .rfind('\n')
        .map_or(0, |newline| newline + 1);
    before.is_char_boundary(boundary)
        && after.is_char_boundary(boundary)
        && before[..boundary] == after[..boundary]
        && trivia_only(language, &before[boundary..])
        && trivia_only(language, &after[boundary..])
}

fn trivia_only(language: Language, text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index].is_ascii_whitespace() {
            index += 1;
            continue;
        }
        if language == Language::Python && bytes[index] == b'#' {
            while index < bytes.len() && bytes[index] != b'\n' {
                index += 1;
            }
            continue;
        }
        if bytes[index..].starts_with(b"//") {
            index += 2;
            while index < bytes.len() && bytes[index] != b'\n' {
                index += 1;
            }
            continue;
        }
        if bytes[index..].starts_with(b"/*") {
            let Some(end) = text[index + 2..].find("*/") else {
                return false;
            };
            index += 2 + end + 2;
            continue;
        }
        return false;
    }
    true
}
