//! Bounded explicit-registration workspace declaration index.

mod index;
mod lazy;
mod types;

pub use index::{WorkspaceIndex, detect_language};
pub use lazy::{
    FileSystemSourceProvider, SourceBackedWorkspaceIndex, WorkspaceSourceProvider,
    WorkspaceSourceStamp,
};
pub use types::{
    FileRevision, IndexLimits, IndexOutcome, IndexRejection, IndexStats, LookupCoverage,
    LookupResult, QualifiedCandidate, QualifiedLookupResult, QualifiedMatchKind,
    QualifiedSyntaxIssue, ScopeFrame, SymbolCandidate, UnindexedFile, WorkspaceContext,
    WorkspaceError, WorkspacePath, WorkspaceRevision, WorkspaceRoot,
};
