//! Shared, standalone relationship facts and change-impact contracts.
//!
//! Facts are bounded syntactic observations or lexical candidates. They are
//! never semantic resolution, type checking, or compiler correctness claims.

use std::fmt;

use crate::language::Language;

use super::super::types::{AppSymbolKind, ByteRange};

mod semantics;

pub use semantics::*;

/// Explicit evidence state; numeric confidence is intentionally not used.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum RelationshipEvidence {
    /// Parsed outline declaration/container fact (syntactic, not semantic).
    SyntaxFact,
    /// Unique same-document declaration-name candidate (binding unverified).
    LexicalCandidate,
    /// Qualified usage candidate matching recorded container-chain evidence.
    QualifiedCandidate,
    /// Lexically bound by an explicit local/parameter binding in the
    /// enclosing scope; local evidence, not a cross-file target.
    LocalBinding,
    /// Usage of a locally imported binding or import namespace candidate.
    ImportedCandidate,
    /// More than one same-name/container candidate exists.
    Ambiguous,
    /// No declaration candidate; may be external, local, or unsupported.
    Unresolved,
    /// Language/syntax is outside lexical relationship support.
    Unsupported,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum UsageForm {
    Identifier,
    Call,
    Qualified,
    QualifiedCall,
}

impl UsageForm {
    #[must_use]
    pub const fn is_call(self) -> bool {
        matches!(self, Self::Call | Self::QualifiedCall)
    }

    #[must_use]
    pub const fn is_qualified(self) -> bool {
        matches!(self, Self::Qualified | Self::QualifiedCall)
    }
}

/// Conservative syntax-derived visibility class. This is a fact about source
/// modifiers and export intent, not a language-semantic accessibility check.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum SymbolVisibility {
    Public,
    Protected,
    Private,
    Package,
    Local,
    Unknown,
}

/// Conservative callable arity shape extracted from a declaration's parameter
/// list. `max_args == u16::MAX` with `variadic` means an unbounded tail.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct CallableSignature {
    pub min_args: u16,
    pub max_args: u16,
    pub param_count: u16,
    pub variadic: bool,
}

impl CallableSignature {
    #[must_use]
    pub const fn accepts(self, args: u16) -> bool {
        args >= self.min_args && (self.variadic || args <= self.max_args)
    }

    #[must_use]
    pub const fn is_unbounded(self) -> bool {
        self.variadic || self.max_args == u16::MAX
    }
}

/// Lexical scope-binding kind retained as a first-class fact.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum BindingKind {
    Parameter,
    Local,
    Catch,
}

/// A bounded lexical binding with its declaration range and enclosing scope
/// range. Bindings are facts for resolution and shadowing, not type inference.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct RelationshipBinding {
    pub name: String,
    pub kind: BindingKind,
    pub range: ByteRange,
    pub scope_range: ByteRange,
    /// Simple declared/inferred receiver type name when syntactically unique.
    pub type_name: Option<String>,
    /// Callable signature for nested/local function bindings when observed.
    pub callable: Option<CallableSignature>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct RelationshipDeclaration {
    pub name: String,
    pub kind: AppSymbolKind,
    pub name_range: ByteRange,
    pub range: ByteRange,
    pub signature_range: ByteRange,
    /// FNV-1a fingerprint of the signature with the declaration name removed.
    pub signature_fingerprint: u64,
    pub signature_len: u32,
    /// Declares/contains edge: index of the enclosing declaration snapshot.
    pub parent: Option<u32>,
    /// Whether the declaration is a class/interface/impl member (method-like)
    /// rather than a free function; used for receiver/arity and resolution.
    pub member: bool,
    /// Language-visible export intent observed from declaration modifiers or
    /// module-level export rules (syntactic, not resolution).
    pub exported: bool,
    pub visibility: SymbolVisibility,
    pub signature: Option<CallableSignature>,
    pub evidence: RelationshipEvidence,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct RelationshipUsage {
    pub name: String,
    pub range: ByteRange,
    pub form: UsageForm,
    /// Innermost containing declaration index, if any.
    pub enclosing: Option<u32>,
    /// Same-document candidate target; binding/scope remains unverified.
    pub target: Option<u32>,
    /// Qualified receiver chain when syntactically observed (for example
    /// `ns` in `ns.helper` or `Class` in `Class.method`).
    pub qualifier: Vec<String>,
    pub evidence: RelationshipEvidence,
    /// Top-level call argument count when syntactically unambiguous; spread or
    /// variadic call syntax yields `None`.
    pub argument_count: Option<u16>,
    /// Literal-kind bitset aligned with top-level call arguments.
    pub argument_literals: ArgumentLiterals,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct RelationshipCoverage {
    /// Whether lexical usage scanning is supported for this document.
    pub lexical_usages: bool,
    pub declarations_truncated: bool,
    pub usages_truncated: bool,
    pub imports_truncated: bool,
    pub exports_truncated: bool,
    pub bindings_truncated: bool,
    /// Semantic contract/return side table hit its bound.
    pub semantics_truncated: bool,
    /// Outline parser reported diagnostics/recovery for this source.
    pub parse_uncertain: bool,
}

impl RelationshipCoverage {
    #[must_use]
    pub const fn truncated(self) -> bool {
        self.declarations_truncated
            || self.usages_truncated
            || self.imports_truncated
            || self.exports_truncated
            || self.bindings_truncated
            || self.semantics_truncated
            || self.parse_uncertain
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum RelationshipImportKind {
    Named,
    Default,
    Namespace,
    WholeModule,
    Wildcard,
    SideEffect,
    Include,
}

/// Extracted import/export directive with bounded strings. Specifiers retain
/// source spelling (quotes stripped) and are not resolved to files.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct RelationshipImport {
    pub specifier: String,
    pub imported_name: Option<String>,
    pub local_name: Option<String>,
    pub kind: RelationshipImportKind,
    pub range: ByteRange,
    pub name_range: Option<ByteRange>,
    pub local_range: Option<ByteRange>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum RelationshipExportKind {
    Named,
    Default,
    Reexport,
    Wildcard,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct RelationshipExport {
    /// Local/source name when known.
    pub name: Option<String>,
    /// Public exported name (`default` for default exports).
    pub exported_name: String,
    pub specifier: Option<String>,
    pub kind: RelationshipExportKind,
    pub range: ByteRange,
    pub name_range: Option<ByteRange>,
}

/// Immutable per-document relationship facts. No source text, syntax tree or
/// mutable pointer is retained.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct RelationshipSnapshot {
    pub language_id: &'static str,
    pub source_bytes: u32,
    pub source_fingerprint: u64,
    pub declarations: Vec<RelationshipDeclaration>,
    pub usages: Vec<RelationshipUsage>,
    pub imports: Vec<RelationshipImport>,
    pub exports: Vec<RelationshipExport>,
    pub bindings: Vec<RelationshipBinding>,
    /// Sparse contracts/return facts; absent in compact index snapshots.
    pub semantics: Option<Box<RelationshipSemantics>>,
    pub coverage: RelationshipCoverage,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct RelationshipLimits {
    pub max_source_bytes: usize,
    pub max_declarations_per_file: usize,
    pub max_usages_per_file: usize,
    pub max_imports_per_file: usize,
    pub max_exports_per_file: usize,
    pub max_bindings_per_file: usize,
    pub max_name_bytes: usize,
    pub max_workspace_files: usize,
    pub max_retained_bytes: usize,
    pub max_changes: usize,
    pub max_affected_usages: usize,
}

impl Default for RelationshipLimits {
    fn default() -> Self {
        Self {
            max_source_bytes: 1024 * 1024,
            max_declarations_per_file: 8_192,
            max_usages_per_file: 4_096,
            max_imports_per_file: 2_048,
            max_exports_per_file: 1_024,
            max_bindings_per_file: 2_048,
            max_name_bytes: 256,
            max_workspace_files: 64,
            max_retained_bytes: 8 * 1024 * 1024,
            max_changes: 32,
            max_affected_usages: 64,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum RelationshipChangeKind {
    Added,
    Removed,
    Renamed,
    SignatureChanged,
    ContainerChanged,
    ImportChanged,
    ExportChanged,
    Ambiguous,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct RelationshipChange {
    pub kind: RelationshipChangeKind,
    pub name: String,
    pub new_name: Option<String>,
    pub before: Option<ByteRange>,
    pub after: Option<ByteRange>,
    pub evidence: RelationshipEvidence,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct AffectedUsage {
    pub name: String,
    pub range: ByteRange,
    pub form: UsageForm,
    pub enclosing: Option<u32>,
    pub evidence: RelationshipEvidence,
    pub change_kind: RelationshipChangeKind,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct RelationshipDelta {
    pub changes: Vec<RelationshipChange>,
    pub affected_usages: Vec<AffectedUsage>,
    pub changes_truncated: bool,
    pub affected_truncated: bool,
    pub coverage_uncertain: bool,
}

impl RelationshipDelta {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty() && self.affected_usages.is_empty()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct CrossFileAffectedUsage {
    pub path: String,
    pub name: String,
    pub range: ByteRange,
    pub form: UsageForm,
    pub evidence: RelationshipEvidence,
    pub change_kind: RelationshipChangeKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct RelationshipUpdate {
    pub path: String,
    pub revision: u64,
    pub changed: bool,
    pub recomputed: bool,
    pub delta: RelationshipDelta,
    pub cross_file_affected: Vec<CrossFileAffectedUsage>,
    pub cross_file_truncated: bool,
    /// Number of other cached snapshots consulted for cross-file candidates.
    pub cached_other_files: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum RelationshipError {
    InvalidPath,
    SourceTooLarge,
    ParseFailure,
    FileLimit,
    RetainedBytesLimit,
}

impl fmt::Display for RelationshipError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPath => formatter.write_str("relationship workspace path is invalid"),
            Self::SourceTooLarge => formatter.write_str("relationship source exceeds bounded size"),
            Self::ParseFailure => formatter.write_str("relationship declaration extraction failed"),
            Self::FileLimit => formatter.write_str("relationship workspace file limit reached"),
            Self::RetainedBytesLimit => {
                formatter.write_str("relationship workspace retained-byte limit reached")
            }
        }
    }
}

impl std::error::Error for RelationshipError {}

impl RelationshipSnapshot {
    #[must_use]
    pub fn matches_source(&self, source: &str) -> bool {
        self.source_bytes as usize == source.len() && self.source_fingerprint == fnv1a(source)
    }

    #[must_use]
    pub fn retained_bytes(&self) -> usize {
        let declaration_names = self
            .declarations
            .iter()
            .map(|declaration| declaration.name.capacity())
            .sum::<usize>();
        let usage_names = self
            .usages
            .iter()
            .map(|usage| {
                usage.name.capacity() + usage.qualifier.iter().map(String::capacity).sum::<usize>()
            })
            .sum::<usize>();
        let import_bytes = self
            .imports
            .iter()
            .map(|import| {
                import.specifier.capacity()
                    + import.imported_name.as_ref().map_or(0, String::capacity)
                    + import.local_name.as_ref().map_or(0, String::capacity)
            })
            .sum::<usize>();
        let export_bytes = self
            .exports
            .iter()
            .map(|export| {
                export.exported_name.capacity()
                    + export.name.as_ref().map_or(0, String::capacity)
                    + export.specifier.as_ref().map_or(0, String::capacity)
            })
            .sum::<usize>();
        let binding_bytes = self
            .bindings
            .iter()
            .map(|binding| {
                binding.name.capacity() + binding.type_name.as_ref().map_or(0, String::capacity)
            })
            .sum::<usize>();
        let semantics_bytes = self.semantics.as_ref().map_or(0, |semantics| {
            std::mem::size_of::<RelationshipSemantics>()
                + semantics.contracts.capacity() * std::mem::size_of::<CallableContract>()
                + semantics
                    .contracts
                    .iter()
                    .map(|contract| {
                        contract.parameter_types.capacity() * std::mem::size_of::<TypeKind>()
                    })
                    .sum::<usize>()
                + semantics.returns.capacity() * std::mem::size_of::<ReturnFact>()
                + semantics
                    .declaration_types
                    .iter()
                    .map(|fact| {
                        std::mem::size_of::<DeclarationTypeFact>() + fact.type_name.capacity()
                    })
                    .sum::<usize>()
                + semantics
                    .variables
                    .iter()
                    .map(|fact| std::mem::size_of::<VariableFact>() + fact.name.capacity())
                    .sum::<usize>()
                + semantics.flow.capacity() * std::mem::size_of::<FunctionFlowFact>()
                + semantics.unreachable.capacity() * std::mem::size_of::<UnreachableFact>()
                + semantics
                    .unreachable
                    .iter()
                    .map(|fact| fact.name.capacity())
                    .sum::<usize>()
                + semantics.assignments.capacity() * std::mem::size_of::<AssignmentFact>()
                + semantics
                    .assignments
                    .iter()
                    .map(|fact| fact.name.capacity())
                    .sum::<usize>()
                + semantics.return_expressions.capacity() * std::mem::size_of::<ReturnExprFact>()
                + semantics
                    .return_expressions
                    .iter()
                    .map(|fact| {
                        fact.name.capacity()
                            + fact.qualifier.capacity() * std::mem::size_of::<String>()
                            + fact.qualifier.iter().map(String::capacity).sum::<usize>()
                    })
                    .sum::<usize>()
                + semantics.heritage.capacity() * std::mem::size_of::<HeritageFact>()
                + semantics
                    .heritage
                    .iter()
                    .map(|fact| fact.name.capacity())
                    .sum::<usize>()
        });
        std::mem::size_of::<Self>()
            + declaration_names
            + usage_names
            + self
                .usages
                .iter()
                .map(|usage| usage.qualifier.capacity() * std::mem::size_of::<String>())
                .sum::<usize>()
            + import_bytes
            + export_bytes
            + binding_bytes
            + self.declarations.capacity() * std::mem::size_of::<RelationshipDeclaration>()
            + self.usages.capacity() * std::mem::size_of::<RelationshipUsage>()
            + self.imports.capacity() * std::mem::size_of::<RelationshipImport>()
            + self.exports.capacity() * std::mem::size_of::<RelationshipExport>()
            + self.bindings.capacity() * std::mem::size_of::<RelationshipBinding>()
            + semantics_bytes
    }

    #[must_use]
    pub fn contract_for_declaration(&self, declaration: u32) -> Option<&CallableContract> {
        let contracts = &self.semantics.as_ref()?.contracts;
        contracts
            .binary_search_by_key(&declaration, |contract| contract.declaration)
            .ok()
            .map(|index| &contracts[index])
    }

    pub fn returns_for_declaration(
        &self,
        declaration: u32,
    ) -> impl Iterator<Item = &ReturnFact> + '_ {
        self.semantics
            .iter()
            .flat_map(|semantics| semantics.returns.iter())
            .filter(move |fact| fact.declaration == declaration)
    }

    #[must_use]
    pub fn variable_fact_for_declaration(&self, declaration: u32) -> Option<&VariableFact> {
        self.semantics
            .as_ref()?
            .variables
            .iter()
            .find(|fact| fact.declaration == Some(declaration))
    }

    #[must_use]
    pub fn variable_fact_for_binding(&self, binding: u32) -> Option<&VariableFact> {
        self.semantics
            .as_ref()?
            .variables
            .iter()
            .find(|fact| fact.binding == Some(binding))
    }

    #[must_use]
    pub fn declaration_type_name(&self, declaration: u32) -> Option<&str> {
        self.semantics
            .as_ref()?
            .declaration_types
            .iter()
            .find(|fact| fact.declaration == declaration)
            .map(|fact| fact.type_name.as_str())
    }
}

/// Fast deterministic internal source fingerprint for compact index caches.
/// Public snapshot fingerprints continue to use `fnv1a` for compatibility.
pub(crate) fn content_fingerprint(text: &str) -> u64 {
    let bytes = text.as_bytes();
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
    hash ^ (hash >> 33)
}

pub(crate) fn fnv1a(text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub(crate) fn language_id(language: Language) -> &'static str {
    super::super::types::language_id(language)
}
