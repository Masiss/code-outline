//! Checked source coordinates, edits, revisions, and included ranges for the
//! Phase 12 core engine.
//!
//! The legacy outline/analysis surfaces keep their existing `TextRange`/`Span`
//! representations. The engine uses `crate::span::Span` as its checked byte
//! coordinate and validates ordering, bounds, and UTF-8 boundaries at every
//! external boundary.

use crate::span::Span;
use std::fmt;

pub use crate::span::Span as EngineSpan;

/// Errors produced by source, edit, or included-range validation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SourceError {
    TooLarge,
    InvertedRange,
    OutOfBounds,
    NotCharBoundary,
    InvalidRangeOrder,
    OverlappingRanges,
    InvalidReplacement,
    SourceMismatch,
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge => f.write_str("source exceeds the 4 GiB byte range"),
            Self::InvertedRange => f.write_str("range start is greater than range end"),
            Self::OutOfBounds => f.write_str("range exceeds source length"),
            Self::NotCharBoundary => f.write_str("offset is not a UTF-8 character boundary"),
            Self::InvalidRangeOrder => f.write_str("included ranges are not sorted"),
            Self::OverlappingRanges => f.write_str("included ranges overlap"),
            Self::InvalidReplacement => f.write_str("replacement is not valid UTF-8"),
            Self::SourceMismatch => f.write_str("provided source does not match the edit result"),
        }
    }
}

impl std::error::Error for SourceError {}

/// Validate a span against `source`: bounds, ordering, and UTF-8 boundaries.
pub fn validate_span(source: &str, span: Span) -> Result<Span, SourceError> {
    let len = source.len();
    if len > u32::MAX as usize {
        return Err(SourceError::TooLarge);
    }
    if span.start > span.end {
        return Err(SourceError::InvertedRange);
    }
    let end = span.end as usize;
    if end > len {
        return Err(SourceError::OutOfBounds);
    }
    let start = span.start as usize;
    if !source.is_char_boundary(start) || !source.is_char_boundary(end) {
        return Err(SourceError::NotCharBoundary);
    }
    Ok(span)
}

/// Validate a span against a raw source length and boundaries.
pub fn validate_span_len(source: &str, start: usize, end: usize) -> Result<Span, SourceError> {
    if source.len() > u32::MAX as usize {
        return Err(SourceError::TooLarge);
    }
    if start > end {
        return Err(SourceError::InvertedRange);
    }
    if end > source.len() {
        return Err(SourceError::OutOfBounds);
    }
    if !source.is_char_boundary(start) || !source.is_char_boundary(end) {
        return Err(SourceError::NotCharBoundary);
    }
    let start = u32::try_from(start).map_err(|_| SourceError::TooLarge)?;
    let end = u32::try_from(end).map_err(|_| SourceError::TooLarge)?;
    Ok(Span::new(start, end))
}

/// A borrowed, checked source view. It never copies or hashes the source.
#[derive(Clone, Copy, Debug)]
pub struct SourceText<'a> {
    text: &'a str,
}

impl<'a> SourceText<'a> {
    pub fn new(text: &'a str) -> Result<Self, SourceError> {
        if text.len() > u32::MAX as usize {
            return Err(SourceError::TooLarge);
        }
        Ok(Self { text })
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.text.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    #[must_use]
    pub fn as_str(&self) -> &'a str {
        self.text
    }

    pub fn validate(&self, span: Span) -> Result<Span, SourceError> {
        validate_span(self.text, span)
    }

    pub fn slice(&self, span: Span) -> Result<&'a str, SourceError> {
        self.validate(span)?;
        Ok(&self.text[span.start as usize..span.end as usize])
    }

    pub fn span(&self, start: usize, end: usize) -> Result<Span, SourceError> {
        validate_span_len(self.text, start, end)
    }
}

/// How included ranges map to the logical source yielded by a parse.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum YieldContract {
    /// The entire physical source, with excluded gaps represented explicitly.
    PhysicalSource,
    /// Only the concatenation of selected ranges, with explicit gap markers.
    SelectedRanges,
    /// A virtual document whose gaps are explicit excluded regions.
    VirtualDocument,
}

/// A half-open included range in original source coordinates.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct IncludedRange {
    pub span: Span,
}

impl IncludedRange {
    pub fn new(source: &str, span: Span) -> Result<Self, SourceError> {
        validate_span(source, span)?;
        Ok(Self { span })
    }

    pub fn from_usize(source: &str, start: usize, end: usize) -> Result<Self, SourceError> {
        Ok(Self {
            span: validate_span_len(source, start, end)?,
        })
    }
}

/// Validate sorted, non-overlapping included ranges.
pub fn validate_included_ranges(source: &str, ranges: &[IncludedRange]) -> Result<(), SourceError> {
    let mut previous_end: Option<(u32, u32)> = None;
    for range in ranges {
        validate_span(source, range.span)?;
        if let Some((prev_start, prev_end)) = previous_end {
            if range.span.start < prev_start {
                return Err(SourceError::InvalidRangeOrder);
            }
            if range.span.start < prev_end {
                return Err(SourceError::OverlappingRanges);
            }
        }
        previous_end = Some((range.span.start, range.span.end));
    }
    Ok(())
}

/// A single validated replacement edit against an old source revision.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Edit {
    pub start: u32,
    pub end: u32,
    pub replacement: String,
}

impl Edit {
    pub fn new(start: u32, end: u32, replacement: impl Into<String>) -> Self {
        Self {
            start,
            end,
            replacement: replacement.into(),
        }
    }

    pub fn validate(&self, source: &str) -> Result<(), SourceError> {
        if source.len() > u32::MAX as usize {
            return Err(SourceError::TooLarge);
        }
        if self.start > self.end {
            return Err(SourceError::InvertedRange);
        }
        if self.end as usize > source.len() {
            return Err(SourceError::OutOfBounds);
        }
        if !source.is_char_boundary(self.start as usize)
            || !source.is_char_boundary(self.end as usize)
        {
            return Err(SourceError::NotCharBoundary);
        }
        let new_len = source
            .len()
            .saturating_sub((self.end - self.start) as usize)
            .saturating_add(self.replacement.len());
        if new_len > u32::MAX as usize {
            return Err(SourceError::TooLarge);
        }
        Ok(())
    }

    /// Apply the edit to `source`, returning the new source string.
    pub fn apply(&self, source: &str) -> Result<String, SourceError> {
        self.validate(source)?;
        let mut out = String::with_capacity(
            source
                .len()
                .saturating_sub((self.end - self.start) as usize)
                .saturating_add(self.replacement.len()),
        );
        out.push_str(&source[..self.start as usize]);
        out.push_str(&self.replacement);
        out.push_str(&source[self.end as usize..]);
        Ok(out)
    }

    /// True when `after` is exactly this edit applied to `before`, without
    /// allocating the replacement string. Callers use this to adopt an
    /// already-owned replacement source Arc while preserving edit provenance.
    pub(crate) fn matches_result(&self, before: &str, after: &str) -> bool {
        let start = self.start as usize;
        let end = self.end as usize;
        if start > end
            || end > before.len()
            || start > after.len()
            || !before.is_char_boundary(start)
            || !before.is_char_boundary(end)
        {
            return false;
        }
        let replacement_len = self.replacement.len();
        let Some(replacement_end) = start.checked_add(replacement_len) else {
            return false;
        };
        let Some(suffix_after_start) = replacement_end.checked_add(before.len() - end) else {
            return false;
        };
        if after.len() != suffix_after_start {
            return false;
        }
        after.get(..start) == Some(&before[..start])
            && after.get(start..replacement_end) == Some(self.replacement.as_str())
            && after.get(replacement_end..) == Some(&before[end..])
    }

    /// Map an old byte offset to the new source, or `None` if it lies inside
    /// the replaced range. An insertion at `offset == start` maps offsets at
    /// or after the insertion point to after the inserted text.
    #[must_use]
    pub fn map_old_offset(&self, offset: u32) -> Option<u32> {
        let delta = self.replacement.len() as i64 - (self.end - self.start) as i64;
        let before_or_at_clean_endpoint = if self.start == self.end {
            offset < self.start
        } else {
            offset <= self.start
        };
        if before_or_at_clean_endpoint {
            Some(offset)
        } else if offset >= self.end {
            let mapped = i64::from(offset) + delta;
            if mapped < 0 || mapped > i64::from(u32::MAX) {
                None
            } else {
                Some(mapped as u32)
            }
        } else {
            None
        }
    }

    /// Map an old span to a new span when both endpoints are outside the
    /// replaced region.
    #[must_use]
    pub fn map_old_span(&self, span: Span) -> Option<Span> {
        let start = self.map_old_offset(span.start)?;
        let end = self.map_old_offset(span.end)?;
        (start <= end).then_some(Span::new(start, end))
    }

    /// The byte delta applied to offsets after the edit.
    #[must_use]
    pub fn delta(&self) -> i64 {
        self.replacement.len() as i64 - (self.end - self.start) as i64
    }

    /// True if this edit can affect bytes in `span` (including adjacent
    /// token/trivia boundary changes are handled by callers).
    #[must_use]
    pub fn overlaps(&self, span: Span) -> bool {
        if self.start == self.end {
            // Insertion at a span boundary can change the boundary token
            // sequence; treat as overlapping both adjacent spans.
            self.start >= span.start && self.start <= span.end
        } else {
            self.start < span.end && self.end > span.start
                || (self.start == self.end && self.start >= span.start && self.start <= span.end)
        }
    }
}

/// Optional lazy physical line index; parsing never depends on it.
#[derive(Clone, Debug, Default)]
pub struct LineIndex {
    starts: Vec<u32>,
}

impl LineIndex {
    #[must_use]
    pub fn new(source: &str) -> Self {
        let mut starts = Vec::new();
        if source.len() <= u32::MAX as usize {
            starts.push(0);
            for (index, byte) in source.bytes().enumerate() {
                if byte == b'\n' {
                    let next = index + 1;
                    if next <= u32::MAX as usize {
                        starts.push(u32::try_from(next).unwrap_or(u32::MAX));
                    }
                }
            }
        }
        Self { starts }
    }

    #[must_use]
    pub fn line_count(&self) -> usize {
        self.starts.len()
    }

    /// Returns 1-based line and 1-based byte column for a byte offset.
    #[must_use]
    pub fn line_col(&self, offset: u32) -> (u32, u32) {
        if self.starts.is_empty() {
            return (1, 1);
        }
        let line_idx = match self.starts.binary_search(&offset) {
            Ok(index) => index,
            Err(index) => index.saturating_sub(1),
        };
        let line_start = self.starts[line_idx];
        let line = u32::try_from(line_idx + 1).unwrap_or(u32::MAX);
        let col = offset.saturating_sub(line_start).saturating_add(1);
        (line, col)
    }
}

/// Cheap deterministic source-content identity (byte length + 64-bit mixing
/// hash) used as source-integrity evidence for bound parsed artifacts, index
/// caches and helper provenance. Not a cryptographic proof of byte identity.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct SourceIdentity {
    hash: u64,
    len: u32,
}

impl SourceIdentity {
    #[must_use]
    pub fn from_source(source: &str) -> Self {
        let bytes = source.as_bytes();
        let mut hash = 0x9e37_79b9_7f4a_7c15_u64 ^ (bytes.len() as u64);
        let (chunks, remainder) = bytes.as_chunks::<8>();
        for chunk in chunks {
            hash ^= u64::from_le_bytes(*chunk);
            hash = hash.rotate_left(27).wrapping_mul(0x3c79_ac49_2ba7_b653);
        }
        for byte in remainder {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= hash >> 33;
        hash = hash.wrapping_mul(0xff51_afd7_ed55_8ccd);
        let hash = hash ^ (hash >> 33);
        Self {
            hash,
            len: u32::try_from(source.len()).unwrap_or(u32::MAX),
        }
    }

    #[must_use]
    pub const fn fingerprint(self) -> u64 {
        self.hash
    }

    #[must_use]
    pub const fn byte_len(self) -> u32 {
        self.len
    }

    /// Legacy packed form `(len << 64) | hash`, with a nonzero low word used by
    /// existing workspace/index identity fields.
    #[must_use]
    pub fn as_u128(self) -> u128 {
        (u128::from(self.len) << 64) | u128::from(self.hash | u64::from(self.hash == 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_rejects_bad_spans_and_boundaries() {
        let source = "aé中";
        assert_eq!(
            validate_span_len(source, 0, source.len()),
            Ok(Span::new(0, 6))
        );
        assert_eq!(
            validate_span_len(source, 0, 2),
            Err(SourceError::NotCharBoundary)
        );
        assert_eq!(
            validate_span_len(source, 0, 99),
            Err(SourceError::OutOfBounds)
        );
        assert_eq!(
            validate_span_len(source, 3, 2),
            Err(SourceError::InvertedRange)
        );
    }

    #[test]
    fn edit_apply_and_mapping() {
        let source = "let café = 1;\n";
        let edit = Edit::new(4, 9, "x");
        assert_eq!(edit.apply(source).unwrap(), "let x = 1;\n");
        assert_eq!(edit.map_old_offset(0), Some(0));
        assert_eq!(edit.map_old_offset(4), Some(4));
        assert_eq!(edit.map_old_offset(8), None);
        assert_eq!(edit.map_old_offset(9), Some(5));
        assert_eq!(edit.map_old_offset(13), Some(9));
        assert_eq!(edit.map_old_span(Span::new(0, 4)), Some(Span::new(0, 4)));
        assert_eq!(edit.map_old_span(Span::new(3, 9)), Some(Span::new(3, 5)));
        assert_eq!(edit.map_old_span(Span::new(3, 8)), None);
    }

    #[test]
    fn insertion_maps_offsets_at_edit_point_after_insert() {
        let source = "abc";
        let edit = Edit::new(1, 1, "XY");
        assert_eq!(edit.apply(source).unwrap(), "aXYbc");
        assert_eq!(edit.map_old_offset(0), Some(0));
        assert_eq!(edit.map_old_offset(1), Some(3));
        assert_eq!(edit.map_old_offset(2), Some(4));
    }

    #[test]
    fn edit_rejects_invalid_utf8_boundary_and_bounds() {
        let source = "é";
        let bad = Edit::new(1, 1, "x");
        assert_eq!(bad.validate(source), Err(SourceError::NotCharBoundary));
        let bounds = Edit::new(3, 3, "x");
        assert_eq!(bounds.validate(source), Err(SourceError::OutOfBounds));
        let inverted = Edit::new(2, 0, "");
        assert_eq!(inverted.validate(source), Err(SourceError::InvertedRange));
    }

    #[test]
    fn included_ranges_validate_order_and_overlap() {
        let source = "abcdef";
        let ranges = [
            IncludedRange::from_usize(source, 0, 2).unwrap(),
            IncludedRange::from_usize(source, 3, 5).unwrap(),
        ];
        assert_eq!(validate_included_ranges(source, &ranges), Ok(()));
        let overlap = [
            IncludedRange::from_usize(source, 0, 3).unwrap(),
            IncludedRange::from_usize(source, 2, 5).unwrap(),
        ];
        assert_eq!(
            validate_included_ranges(source, &overlap),
            Err(SourceError::OverlappingRanges)
        );
        let order = [
            IncludedRange::from_usize(source, 3, 5).unwrap(),
            IncludedRange::from_usize(source, 0, 2).unwrap(),
        ];
        assert_eq!(
            validate_included_ranges(source, &order),
            Err(SourceError::InvalidRangeOrder)
        );
    }

    #[test]
    fn line_index_is_lazy_and_one_based() {
        let source = "a\nbc\r\nd";
        let index = LineIndex::new(source);
        assert_eq!(index.line_count(), 3);
        assert_eq!(index.line_col(0), (1, 1));
        assert_eq!(index.line_col(2), (2, 1));
        assert_eq!(index.line_col(6), (3, 1));
    }
}
