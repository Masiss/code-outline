//! Bounded explicit-registration workspace declaration index.

mod index;
mod types;

pub use index::{WorkspaceIndex, detect_language};
pub use types::{
    FileRevision, IndexLimits, IndexOutcome, IndexRejection, IndexStats, LookupCoverage,
    LookupResult, QualifiedCandidate, QualifiedLookupResult, QualifiedMatchKind,
    QualifiedSyntaxIssue, ScopeFrame, SymbolCandidate, WorkspaceContext, WorkspaceError,
    WorkspacePath, WorkspaceRevision, WorkspaceRoot,
};
