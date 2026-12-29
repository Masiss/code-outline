//! Validation-diagnostic fast path for incremental session edits.

use crate::engine::frontend::Frontend;
use crate::engine::lex::LosslessToken;
use crate::engine::lex_incremental::ReusedTokenSegment;

fn single_text_token_edit_is_validation_neutral(
    frontend: &dyn Frontend,
    old_tokens: &[LosslessToken],
    new_tokens: &[LosslessToken],
    segments: &[crate::engine::lex_incremental::ReusedTokenSegment],
) -> bool {
    if old_tokens.len() != new_tokens.len() || old_tokens.is_empty() {
        return false;
    }
    let old_reused: usize = segments
        .iter()
        .map(|segment| segment.old_end.saturating_sub(segment.old_start))
        .sum();
    let new_reused: usize = segments
        .iter()
        .map(|segment| segment.new_end.saturating_sub(segment.new_start))
        .sum();
    if old_tokens.len().saturating_sub(old_reused) != 1
        || new_tokens.len().saturating_sub(new_reused) != 1
    {
        return false;
    }
    let uncovered = |segments: &[crate::engine::lex_incremental::ReusedTokenSegment],
                     len: usize,
                     old_side: bool|
     -> Option<usize> {
        let mut ranges: Vec<(usize, usize)> = segments
            .iter()
            .map(|segment| {
                if old_side {
                    (segment.old_start, segment.old_end)
                } else {
                    (segment.new_start, segment.new_end)
                }
            })
            .collect();
        ranges.sort_unstable();
        let mut cursor = 0usize;
        for (start, end) in ranges {
            if start > cursor {
                return Some(cursor);
            }
            cursor = cursor.max(end);
            if cursor >= len {
                return None;
            }
        }
        (cursor < len).then_some(cursor)
    };
    let (Some(old_index), Some(new_index)) = (
        uncovered(segments, old_tokens.len(), true),
        uncovered(segments, new_tokens.len(), false),
    ) else {
        return false;
    };
    let old_token = old_tokens[old_index];
    let new_token = new_tokens[new_index];
    let allowed = |kind| {
        matches!(
            frontend.spec().token_name(kind),
            Some("ident" | "keyword" | "number" | "char")
        )
    };
    if !allowed(old_token.kind) || !allowed(new_token.kind) {
        return false;
    }
    // Changing the first syntax token can affect language validation rules
    // anchored at document/item start (for example Go's package clause).
    new_tokens[..new_index]
        .iter()
        .any(|token| !token.is_trivia())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn document_validation_has_findings(
    frontend: &dyn Frontend,
    source: &str,
    new_tokens: &[LosslessToken],
    old_tokens: Option<&[LosslessToken]>,
    segments: &[ReusedTokenSegment],
    edit: &crate::engine::source::Edit,
    previous_clean_complete: bool,
    lexed_diagnostics_empty: bool,
) -> bool {
    let validation_neutral = old_tokens.is_some()
        && previous_clean_complete
        && lexed_diagnostics_empty
        && single_text_token_edit_is_validation_neutral(
            frontend,
            old_tokens.unwrap_or(&[]),
            new_tokens,
            segments,
        );
    if validation_neutral {
        false
    } else {
        frontend.document_validation_has_findings_after_edit(
            source,
            new_tokens,
            old_tokens,
            segments,
            edit,
            previous_clean_complete,
            lexed_diagnostics_empty,
        )
    }
}
