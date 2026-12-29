use crate::engine::budget::{ParseLimits, WorkCounters};
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind, ParseStatus};
use crate::engine::frontend::OpaqueRegion;
use crate::engine::query::Capture;
use crate::language::Language;
use crate::outline::{
    Declaration, Diagnostic, DiagnosticKind as OutlineDiagnosticKind, SymbolKind,
};
use crate::span::Span;

use super::source_identity::{SourceIdentity, VerifiedSource};

/// A parsed outline bound to the exact source text and language it was
/// produced from. Safe APIs verify this binding before publishing facts,
/// avoiding stale caller-supplied parse artifacts across async/revision
/// boundaries. The hash remains source-integrity evidence, not a content
/// equality proof against adversarial collisions.
#[derive(Clone, Copy, Debug)]
pub struct SourceBoundOutline<'a> {
    language: Language,
    source_identity: SourceIdentity,
    parsed: &'a crate::outline::ParseResult,
}

impl<'a> SourceBoundOutline<'a> {
    #[must_use]
    pub fn new(language: Language, source: &str, parsed: &'a crate::outline::ParseResult) -> Self {
        Self::from_verified(language, VerifiedSource::new(source), parsed)
    }

    #[must_use]
    pub fn from_verified(
        language: Language,
        source: VerifiedSource<'_>,
        parsed: &'a crate::outline::ParseResult,
    ) -> Self {
        Self {
            language,
            source_identity: source.identity(),
            parsed,
        }
    }

    #[must_use]
    pub const fn parsed(self) -> &'a crate::outline::ParseResult {
        self.parsed
    }

    #[must_use]
    pub const fn source_identity(self) -> SourceIdentity {
        self.source_identity
    }

    #[must_use]
    pub fn matches(self, language: Language, source: &str) -> bool {
        self.language == language && self.source_identity == SourceIdentity::from_source(source)
    }

    #[must_use]
    pub fn matches_verified(self, language: Language, source: VerifiedSource<'_>) -> bool {
        self.language == language && self.source_identity == source.identity()
    }
}

/// Opaque identity assigned by one [`ApplicationRuntime`](super::ApplicationRuntime).
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct DocumentId(pub u64);

impl DocumentId {
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Monotonic revision owned by an application runtime, not by the parser.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct DocumentRevision(pub u64);

impl DocumentRevision {
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// Revision of the latest source observation received by a runtime, including
/// attempts whose analysis failed or was cancelled. Distinct from
/// `DocumentRevision`, which advances only on committed source revisions.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct ObservedRevision(pub u64);

/// Half-open UTF-8 byte range in the source revision named by its result.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct ByteRange {
    pub start: u32,
    pub end: u32,
}

impl ByteRange {
    #[must_use]
    pub const fn from_span(span: Span) -> Self {
        Self {
            start: span.start,
            end: span.end,
        }
    }

    #[must_use]
    pub const fn span(self) -> Span {
        Span::new(self.start, self.end)
    }
}

/// Application-visible parse status. Outline-only output is deliberately not
/// promoted to `Complete` because the legacy outline API has no such contract.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(
    feature = "application-serde",
    serde(tag = "status", content = "reason", rename_all = "snake_case")
)]
pub enum AppParseStatus {
    Complete,
    Recovered,
    Partial(String),
    Cancelled,
    ResourceExceeded(String),
    Unsupported(String),
    OutlineOnly,
}

impl From<ParseStatus> for AppParseStatus {
    fn from(value: ParseStatus) -> Self {
        match value {
            ParseStatus::Complete => Self::Complete,
            ParseStatus::Recovered => Self::Recovered,
            ParseStatus::Partial(reason) => Self::Partial(reason.to_owned()),
            ParseStatus::Cancelled => Self::Cancelled,
            ParseStatus::ResourceExceeded(reason) => Self::ResourceExceeded(reason.to_owned()),
            ParseStatus::Unsupported(reason) => Self::Unsupported(reason.to_owned()),
        }
    }
}

/// Meaning of an application-facing fact; syntactic confirmation is never a
/// claim about types, modules, or compiler semantics.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum EvidenceLevel {
    ConfirmedSyntax,
    Candidate,
    Unresolved,
    Unsupported,
    Stale,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum SessionBackend {
    IncrementalCore,
    LegacyOutline,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum AppDiagnosticKind {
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

impl From<DiagnosticKind> for AppDiagnosticKind {
    fn from(value: DiagnosticKind) -> Self {
        match value {
            DiagnosticKind::LexicalError => Self::LexicalError,
            DiagnosticKind::UnexpectedToken => Self::UnexpectedToken,
            DiagnosticKind::MissingToken => Self::MissingToken,
            DiagnosticKind::UnclosedDelimiter => Self::UnclosedDelimiter,
            DiagnosticKind::Recovery => Self::Recovery,
            DiagnosticKind::ResourceExceeded => Self::ResourceExceeded,
            DiagnosticKind::Ambiguity => Self::Ambiguity,
            DiagnosticKind::OpaqueRegion => Self::OpaqueRegion,
            DiagnosticKind::Unsupported => Self::Unsupported,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct AppDiagnostic {
    pub kind: AppDiagnosticKind,
    pub range: ByteRange,
}

impl From<CoreDiagnostic> for AppDiagnostic {
    fn from(value: CoreDiagnostic) -> Self {
        Self {
            kind: value.kind.into(),
            range: value.span.into(),
        }
    }
}

impl From<Span> for ByteRange {
    fn from(value: Span) -> Self {
        Self::from_span(value)
    }
}

impl From<Diagnostic> for AppDiagnostic {
    fn from(value: Diagnostic) -> Self {
        Self {
            kind: match value.kind {
                OutlineDiagnosticKind::UnclosedDelimiter => AppDiagnosticKind::UnclosedDelimiter,
            },
            range: ByteRange {
                start: value.range.start(),
                end: value.range.end(),
            },
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct OpaqueRegionView {
    pub range: ByteRange,
    pub reason: String,
}

impl From<OpaqueRegion> for OpaqueRegionView {
    fn from(value: OpaqueRegion) -> Self {
        Self {
            range: value.span.into(),
            reason: value.reason.to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct RuntimeWork {
    pub input_bytes: u64,
    pub tokens: u64,
    pub steps: u64,
    pub nodes: u64,
    pub reused_nodes: u64,
    pub reused_bytes: u64,
    pub incremental_fallbacks: u64,
}

impl From<&WorkCounters> for RuntimeWork {
    fn from(value: &WorkCounters) -> Self {
        Self {
            input_bytes: value.input_bytes,
            tokens: value.tokens,
            steps: value.steps,
            nodes: value.nodes,
            reused_nodes: value.reused_nodes,
            reused_bytes: value.reused_bytes,
            incremental_fallbacks: value.incremental_fallbacks,
        }
    }
}

/// Compact immutable view; it intentionally does not own a source or tree.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct ApplicationSnapshot {
    pub document_id: DocumentId,
    /// Latest successful committed source/analysis revision.
    pub revision: DocumentRevision,
    /// Latest observed source attempt, including failed/cancelled analysis.
    pub observed_revision: ObservedRevision,
    pub language_id: &'static str,
    /// Committed source length for `revision`.
    pub source_bytes: u32,
    /// Observed source length for `observed_revision`.
    pub observed_source_bytes: u32,
    /// True when observed source is exactly the committed `revision` source.
    pub observed_is_current: bool,
    pub backend: SessionBackend,
    pub status: AppParseStatus,
    pub diagnostics: Vec<AppDiagnostic>,
    pub opaque_regions: Vec<OpaqueRegionView>,
    pub work: Option<RuntimeWork>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct DeclarationView {
    pub document_id: DocumentId,
    pub revision: DocumentRevision,
    pub language_id: &'static str,
    pub evidence: EvidenceLevel,
    pub kind: AppSymbolKind,
    pub name: String,
    pub range: ByteRange,
    pub signature_range: ByteRange,
    pub signature_excerpt: String,
    pub signature_truncated: bool,
    pub parent_scope_index: Option<u32>,
    pub own_scope_index: Option<u32>,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum AppSymbolKind {
    Module,
    Class,
    Interface,
    Enum,
    Function,
    Value,
    Alias,
}

impl From<SymbolKind> for AppSymbolKind {
    fn from(value: SymbolKind) -> Self {
        match value {
            SymbolKind::Module => Self::Module,
            SymbolKind::Class => Self::Class,
            SymbolKind::Interface => Self::Interface,
            SymbolKind::Enum => Self::Enum,
            SymbolKind::Function => Self::Function,
            SymbolKind::Value => Self::Value,
            SymbolKind::Alias => Self::Alias,
        }
    }
}

impl DeclarationView {
    pub(crate) fn from_outline(
        document_id: DocumentId,
        revision: DocumentRevision,
        language: Language,
        source: &str,
        declaration: Declaration,
        max_excerpt_bytes: usize,
    ) -> Option<Self> {
        let name = declaration.name.text(source)?.to_owned();
        let signature = declaration.signature.text(source)?;
        let (signature_excerpt, signature_truncated) = truncate_utf8(signature, max_excerpt_bytes);
        Some(Self {
            document_id,
            revision,
            language_id: language_id(language),
            evidence: EvidenceLevel::Candidate,
            kind: declaration.kind.into(),
            name,
            range: ByteRange {
                start: declaration.range.start(),
                end: declaration.range.end(),
            },
            signature_range: ByteRange {
                start: declaration.signature.start(),
                end: declaration.signature.end(),
            },
            signature_excerpt,
            signature_truncated,
            parent_scope_index: declaration.parent_scope.map(|scope| scope.index()),
            own_scope_index: declaration.own_scope.map(|scope| scope.index()),
        })
    }
}

pub(crate) fn language_id(language: Language) -> &'static str {
    match language {
        Language::C => "c",
        Language::Cpp => "cpp",
        Language::CSharp => "csharp",
        Language::Go => "go",
        Language::Java => "java",
        Language::JavaScript => "javascript",
        Language::Python => "python",
        Language::Rust => "rust",
        Language::TypeScript => "typescript",
        Language::Vue => "vue",
        Language::Svelte => "svelte",
    }
}

pub(crate) fn core_language_id(language: Language) -> Option<&'static str> {
    match language {
        Language::JavaScript => Some("javascript"),
        Language::Python => Some("python"),
        Language::TypeScript => Some("typescript"),
        #[cfg(feature = "grammar-dev")]
        Language::C => Some("c-generated"),
        #[cfg(feature = "grammar-dev")]
        Language::Cpp => Some("cpp-generated"),
        #[cfg(feature = "grammar-dev")]
        Language::CSharp => Some("csharp-generated"),
        #[cfg(feature = "grammar-dev")]
        Language::Go => Some("go-generated"),
        #[cfg(feature = "grammar-dev")]
        Language::Java => Some("java-generated"),
        #[cfg(feature = "grammar-dev")]
        Language::Rust => Some("rust-generated"),
        #[cfg(feature = "grammar-dev")]
        Language::Vue => Some("vue"),
        #[cfg(feature = "grammar-dev")]
        Language::Svelte => Some("svelte"),
        #[cfg(not(feature = "grammar-dev"))]
        Language::C
        | Language::Cpp
        | Language::CSharp
        | Language::Go
        | Language::Java
        | Language::Rust
        | Language::Vue
        | Language::Svelte => None,
    }
}

pub(crate) fn truncate_utf8(source: &str, max_bytes: usize) -> (String, bool) {
    if source.len() <= max_bytes {
        return (source.to_owned(), false);
    }
    let mut end = max_bytes;
    while end > 0 && !source.is_char_boundary(end) {
        end -= 1;
    }
    (source[..end].to_owned(), true)
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct QueryCapture {
    pub document_id: DocumentId,
    pub revision: DocumentRevision,
    pub language_id: &'static str,
    pub evidence: EvidenceLevel,
    pub name: String,
    pub range: ByteRange,
}

impl QueryCapture {
    pub(crate) fn from_core(
        document_id: DocumentId,
        revision: DocumentRevision,
        language_id: &'static str,
        capture: Capture,
        status: ParseStatus,
        has_opaque_regions: bool,
    ) -> Self {
        let evidence = if status == ParseStatus::Complete && !has_opaque_regions {
            EvidenceLevel::ConfirmedSyntax
        } else {
            EvidenceLevel::Candidate
        };
        Self {
            document_id,
            revision,
            language_id,
            evidence,
            name: capture.name,
            range: capture.span.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RuntimeLimits {
    pub max_open_documents: usize,
    pub max_total_source_bytes: usize,
    pub max_source_bytes: usize,
    pub parse_limits: ParseLimits,
}

impl Default for RuntimeLimits {
    fn default() -> Self {
        Self {
            max_open_documents: 8,
            max_total_source_bytes: 4 * 1024 * 1024,
            max_source_bytes: 1024 * 1024,
            parse_limits: ParseLimits {
                max_source_bytes: 1024 * 1024,
                max_steps: 5_000_000,
                max_tokens: 250_000,
                max_nodes: 250_000,
                max_diagnostics: 128,
                max_depth: 128,
                max_inspected_bytes: 4 * 1024 * 1024,
                max_recovery_attempts: 10_000,
                max_glr_branches: 8,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct RuntimeStats {
    pub open_documents: usize,
    pub live_source_bytes: usize,
    /// Estimated tree/child allocation storage retained by open documents.
    pub estimated_tree_bytes: usize,
    /// Estimated lexical token/checkpoint/state storage retained by open documents.
    pub estimated_lex_bytes: usize,
    /// Estimated declaration-fact storage retained by diagnostic summaries.
    pub estimated_facts_bytes: usize,
    /// Sum of source/tree/lex/facts retained estimates for open documents.
    pub estimated_retained_bytes: usize,
}

#[derive(Debug)]
pub enum ApplicationError {
    UnknownDocument(DocumentId),
    StaleRevision {
        document_id: DocumentId,
        expected: DocumentRevision,
        current: DocumentRevision,
    },
    RevisionExhausted(DocumentId),
    DocumentLimit,
    SourceByteLimit {
        requested: usize,
        limit: usize,
    },
    TotalSourceByteLimit {
        requested: usize,
        limit: usize,
    },
    UnsupportedCapability {
        language_id: &'static str,
        capability: &'static str,
    },
    Engine(crate::engine::frontend::EngineError),
    Outline(crate::ParseError),
    SourceBindingMismatch,
}

impl std::fmt::Display for ApplicationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownDocument(id) => write!(f, "unknown document {}", id.0),
            Self::StaleRevision {
                document_id,
                expected,
                current,
            } => write!(
                f,
                "stale revision {} for document {} (current {})",
                expected.0, document_id.0, current.0
            ),
            Self::RevisionExhausted(id) => write!(f, "revision exhausted for document {}", id.0),
            Self::DocumentLimit => f.write_str("open document limit exceeded"),
            Self::SourceByteLimit { requested, limit } => {
                write!(f, "document source size {requested} exceeds {limit} bytes")
            }
            Self::TotalSourceByteLimit { requested, limit } => {
                write!(f, "live source bytes {requested} exceed {limit}")
            }
            Self::UnsupportedCapability {
                language_id,
                capability,
            } => write!(f, "{capability} is unsupported for {language_id}"),
            Self::Engine(error) => error.fmt(f),
            Self::Outline(error) => error.fmt(f),
            Self::SourceBindingMismatch => {
                f.write_str("supplied parsed outline does not match the source/language")
            }
        }
    }
}

impl std::error::Error for ApplicationError {}

impl From<crate::engine::frontend::EngineError> for ApplicationError {
    fn from(value: crate::engine::frontend::EngineError) -> Self {
        Self::Engine(value)
    }
}

impl From<crate::ParseError> for ApplicationError {
    fn from(value: crate::ParseError) -> Self {
        Self::Outline(value)
    }
}
