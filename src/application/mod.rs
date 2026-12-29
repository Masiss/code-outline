//! Request-driven application runtime and compact workspace intelligence.
//!
//! This module owns document revisions and bounded in-memory indexing; it does
//! not crawl a filesystem, run background work, or replace language-specific
//! frontends or the optional analysis layer.

mod checks;
mod edit_certificate;
mod feedback;
mod incremental;
mod incremental_lines;
mod relationship;
mod runtime;
mod source_identity;
mod types;
mod workspace;

pub use checks::{
    CheckEvidence, CheckFinding, CheckFix, CheckKind, CheckLimits, CheckReport, CheckTarget,
    check_file, check_file_cancellable,
};
pub use feedback::{
    DiagnosticDelta, DiagnosticDeltaItem, DiagnosticDeltaKind, StructuralChange,
    StructuralChangeKind, StructuralDelta, diagnostic_delta, mixed_diagnostics, mixed_queries,
    structural_delta,
};
pub use incremental::{incremental_outline_matches, incremental_outline_parse};
pub use relationship::{
    AffectedUsage, ArgumentLiterals, BindingKind, CallableContract, CallableSignature,
    CrossFileAffectedUsage, DeclarationTypeFact, HeritageFact, MAX_RELATIONSHIP_SOURCE_BYTES,
    NullableAccessFact, RelationshipBinding, RelationshipChange, RelationshipChangeKind,
    RelationshipCoverage, RelationshipDeclaration, RelationshipDelta, RelationshipError,
    RelationshipEvidence, RelationshipExport, RelationshipExportKind, RelationshipImport,
    RelationshipImportKind, RelationshipIndex, RelationshipLimits, RelationshipSemantics,
    RelationshipSnapshot, RelationshipUpdate, RelationshipUpdateContext, RelationshipUsage,
    RelationshipWorkspace, ResolvedCallTarget, ResolvedSymbol, ReturnExprFact, ReturnExprKind,
    ReturnFact, ReturnValue, SymbolSource, SymbolVisibility, TypeKind, UsageForm,
    import_resolves_to, relationship_delta, relationship_snapshot,
    relationship_snapshot_cancellable, resolve_call_target,
};
pub use runtime::{ApplicationRuntime, source_outline_artifact};
pub use source_identity::{SourceIdentity, VerifiedSource};
pub use types::{
    AppDiagnostic, AppDiagnosticKind, AppParseStatus, AppSymbolKind, ApplicationError,
    ApplicationSnapshot, ByteRange, DeclarationView, DocumentId, DocumentRevision, EvidenceLevel,
    OpaqueRegionView, QueryCapture, RuntimeLimits, RuntimeStats, RuntimeWork, SessionBackend,
    SourceBoundOutline,
};
pub use workspace::detect_language;
pub use workspace::{
    FileRevision, FileSystemSourceProvider, IndexLimits, IndexOutcome, IndexRejection, IndexStats,
    LookupCoverage, LookupResult, QualifiedCandidate, QualifiedLookupResult, QualifiedMatchKind,
    QualifiedSyntaxIssue, ScopeFrame, SourceBackedWorkspaceIndex, SymbolCandidate, UnindexedFile,
    WorkspaceContext, WorkspaceError, WorkspaceIndex, WorkspacePath, WorkspaceRevision,
    WorkspaceRoot, WorkspaceSourceProvider, WorkspaceSourceStamp,
};

#[cfg(feature = "analysis")]
pub use runtime::RevisionedAnalysis;
