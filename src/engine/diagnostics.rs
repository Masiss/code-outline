//! Core diagnostics and parse status contract.

use crate::span::Span;
use std::fmt;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, PartialOrd, Ord)]
pub enum DiagnosticKind {
    LexicalError,
    UnexpectedToken,
    MissingToken,
    UnclosedDelimiter,
    Recovery,
    ResourceExceeded,
    Ambiguity,
    OpaqueRegion,
    Unsupported,
}

impl DiagnosticKind {
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::LexicalError => 1,
            Self::UnexpectedToken => 2,
            Self::MissingToken => 3,
            Self::UnclosedDelimiter => 4,
            Self::Recovery => 5,
            Self::ResourceExceeded => 6,
            Self::Ambiguity => 7,
            Self::OpaqueRegion => 8,
            Self::Unsupported => 9,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct CoreDiagnostic {
    pub kind: DiagnosticKind,
    pub span: Span,
}

impl CoreDiagnostic {
    #[must_use]
    pub const fn new(kind: DiagnosticKind, span: Span) -> Self {
        Self { kind, span }
    }
}

impl Ord for CoreDiagnostic {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.span.start, self.span.end, self.kind.code()).cmp(&(
            other.span.start,
            other.span.end,
            other.kind.code(),
        ))
    }
}

impl PartialOrd for CoreDiagnostic {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Deterministic diagnostic ordering/coalescing helper: sort by source order,
/// then kind code and drop exact duplicates without changing distinct spans.
pub fn normalize_diagnostics(diagnostics: &mut Vec<CoreDiagnostic>, limit: usize) -> u64 {
    diagnostics.sort_unstable();
    diagnostics.dedup();
    let total = diagnostics.len() as u64;
    if limit == 0 {
        diagnostics.clear();
    } else if diagnostics.len() > limit {
        diagnostics.truncate(limit);
    }
    total
}

/// Honest completion status for new engine APIs. Legacy `ParseResult` is not
/// retrofitted with this vocabulary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParseStatus {
    Complete,
    Recovered,
    Partial(&'static str),
    Cancelled,
    ResourceExceeded(&'static str),
    Unsupported(&'static str),
}

impl ParseStatus {
    #[must_use]
    pub const fn is_complete_lossless(self) -> bool {
        matches!(self, Self::Complete | Self::Recovered)
    }

    #[must_use]
    pub const fn is_success(self) -> bool {
        matches!(self, Self::Complete | Self::Recovered)
    }

    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Self::Complete => 0,
            Self::Recovered => 1,
            Self::Partial(_) => 2,
            Self::Cancelled => 3,
            Self::ResourceExceeded(_) => 4,
            Self::Unsupported(_) => 5,
        }
    }

    /// Combine statuses while retaining the most severe cause.
    #[must_use]
    pub fn combine(self, other: Self) -> Self {
        if other.rank() > self.rank() {
            other
        } else {
            self
        }
    }
}

impl fmt::Display for ParseStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Complete => f.write_str("complete"),
            Self::Recovered => f.write_str("recovered"),
            Self::Partial(reason) => write!(f, "partial: {reason}"),
            Self::Cancelled => f.write_str("cancelled"),
            Self::ResourceExceeded(reason) => write!(f, "resource_exceeded: {reason}"),
            Self::Unsupported(reason) => write!(f, "unsupported: {reason}"),
        }
    }
}
