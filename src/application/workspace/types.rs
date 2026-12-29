use std::fmt;

use crate::application::types::{AppSymbolKind, ByteRange, EvidenceLevel};

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct WorkspaceRoot(String);

impl WorkspaceRoot {
    pub fn new(value: impl Into<String>) -> Result<Self, WorkspaceError> {
        let value = value.into();
        if value.is_empty() || value.len() > 256 || value.chars().any(char::is_control) {
            return Err(WorkspaceError::InvalidRoot);
        }
        Ok(Self(value))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct WorkspacePath(String);

impl WorkspacePath {
    pub fn new(value: impl Into<String>) -> Result<Self, WorkspaceError> {
        let value = value.into();
        if value.is_empty()
            || value.len() > 256
            || value.starts_with('/')
            || value.contains('\\')
            || value.contains(':')
            || value.chars().any(char::is_control)
            || value
                .split('/')
                .any(|part| part.is_empty() || part == "." || part == "..")
        {
            return Err(WorkspaceError::InvalidPath(value));
        }
        Ok(Self(value))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct FileRevision(pub u64);

impl FileRevision {
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct WorkspaceRevision(pub u64);

impl WorkspaceRevision {
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct IndexLimits {
    pub max_files: usize,
    pub max_source_bytes_per_file: usize,
    pub max_declarations: usize,
    pub max_name_bytes: usize,
    pub max_retained_logical_bytes: usize,
    pub max_results: usize,
    pub max_context_bytes: usize,
    pub max_scope_depth: usize,
}

impl Default for IndexLimits {
    fn default() -> Self {
        Self {
            max_files: 256,
            max_source_bytes_per_file: 1024 * 1024,
            max_declarations: 50_000,
            max_name_bytes: 512,
            max_retained_logical_bytes: 16 * 1024 * 1024,
            max_results: 32,
            max_context_bytes: 256,
            max_scope_depth: 32,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(
    feature = "application-serde",
    serde(tag = "state", rename_all = "snake_case")
)]
pub enum IndexOutcome {
    Indexed {
        revision: FileRevision,
        declarations: usize,
    },
    Rejected {
        revision: Option<FileRevision>,
        reason: IndexRejection,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum IndexRejection {
    FileLimit,
    SourceLimit,
    DeclarationLimit,
    NameLimit,
    RetainedBytesLimit,
    ParseFailure,
}

/// Known registered path whose latest update was rejected; callers can surface
/// it explicitly instead of treating the index as complete.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct UnindexedFile {
    pub path: WorkspacePath,
    pub reason: IndexRejection,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct SymbolCandidate {
    pub path: WorkspacePath,
    pub file_revision: FileRevision,
    pub language_id: &'static str,
    pub evidence: EvidenceLevel,
    pub kind: AppSymbolKind,
    pub name: String,
    pub declaration_range: ByteRange,
    pub signature_range: ByteRange,
    pub parent_scope_index: Option<u32>,
    pub own_scope_index: Option<u32>,
    /// True when the source's declaration artifact had recovery/diagnostic
    /// uncertainty; keeps candidate evidence from being presented as clean.
    pub coverage_uncertain: bool,
    pub(super) file_id: u64,
    pub(super) symbol_index: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct LookupCoverage {
    /// Counts only files explicitly registered with this index.
    pub registered_files: usize,
    pub rejected_files: usize,
    pub rejected_registrations_at_file_limit: u64,
    /// False means even the explicitly registered set has an incomplete update.
    /// True still does not assert that the caller registered every workspace file.
    pub complete_for_registered_inputs: bool,
    /// Indexed files whose declaration artifact had parse/recovery uncertainty.
    pub uncertain_files: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct LookupResult {
    pub query: String,
    pub query_truncated: bool,
    pub workspace_revision: WorkspaceRevision,
    pub candidates: Vec<SymbolCandidate>,
    pub truncated: bool,
    pub coverage: LookupCoverage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum QualifiedMatchKind {
    /// Qualifier equals the complete recorded enclosing declaration chain.
    Exact,
    /// Qualifier equals a suffix of the recorded chain; outer scopes are omitted
    /// or the chain was truncated, so this is an explicitly uncertain candidate.
    Suffix,
    /// Bare-name fallback when no qualified match exists or the language does
    /// not support qualified declaration containers.
    BareFallback,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum QualifiedSyntaxIssue {
    MixedSeparators,
    EmptySegment,
    TooManySegments,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct QualifiedCandidate {
    pub candidate: SymbolCandidate,
    pub match_kind: Option<QualifiedMatchKind>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct QualifiedLookupResult {
    pub query: String,
    pub query_truncated: bool,
    pub workspace_revision: WorkspaceRevision,
    pub qualified: bool,
    pub syntax_issue: Option<QualifiedSyntaxIssue>,
    pub candidates: Vec<QualifiedCandidate>,
    pub truncated: bool,
    pub coverage: LookupCoverage,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct ScopeFrame {
    pub kind: AppSymbolKind,
    pub name: String,
    pub range: ByteRange,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct WorkspaceContext {
    pub candidate: SymbolCandidate,
    pub signature_excerpt: String,
    pub signature_truncated: bool,
    pub enclosing_scopes: Vec<ScopeFrame>,
    pub scope_path_truncated: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct IndexStats {
    pub workspace_revision: WorkspaceRevision,
    pub registered_files: usize,
    pub indexed_files: usize,
    pub rejected_files: usize,
    pub declarations: usize,
    pub retained_logical_bytes: usize,
    pub rejected_registrations_at_file_limit: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorkspaceError {
    InvalidRoot,
    InvalidPath(String),
    UnknownExtension(String),
    AmbiguousHeader(String),
    StaleCandidate,
    SourceMismatch,
    SourceTooLarge { actual: usize, max: usize },
    RevisionExhausted,
}

impl fmt::Display for WorkspaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRoot => f.write_str("invalid workspace root identity"),
            Self::InvalidPath(path) => write!(f, "invalid workspace-relative path: {path:?}"),
            Self::UnknownExtension(path) => write!(f, "language cannot be detected for {path}"),
            Self::AmbiguousHeader(path) => write!(f, "header language is ambiguous for {path}"),
            Self::StaleCandidate => f.write_str("workspace candidate is stale"),
            Self::SourceMismatch => f.write_str("source does not match indexed revision"),
            Self::SourceTooLarge { actual, max } => {
                write!(f, "context source size {actual} exceeds limit {max}")
            }
            Self::RevisionExhausted => f.write_str("workspace revision exhausted"),
        }
    }
}

impl std::error::Error for WorkspaceError {}
