//! Raw analyzer facts shared with relationship extraction.

use crate::application::types::ByteRange;

use super::super::super::types::{
    ArgumentLiterals, AssignmentFact, BindingKind, CallableSignature, DeclarationTypeFact,
    FunctionFlowFact, HeritageFact, NullableAccessFact, RelationshipExport, RelationshipImport,
    ReturnExprFact, ReturnFact, UnreachableFact, VariableFact,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::application::relationship) enum RawHint {
    None,
    LocalBinding,
    ImportedCandidate,
    MemberOfLocal,
}

#[derive(Clone, Debug)]
pub(in crate::application::relationship) struct RawUsage<'a> {
    pub name: &'a str,
    pub start: u32,
    pub end: u32,
    pub qualified: bool,
    pub qualifier: Vec<&'a str>,
    pub call: bool,
    pub hint: RawHint,
    pub argument_count: Option<u16>,
    pub argument_literals: ArgumentLiterals,
    /// Byte spans for top-level call arguments (temporary; not retained).
    pub argument_spans: Vec<ByteRange>,
}

#[derive(Clone, Debug)]
pub(in crate::application::relationship) struct RawBinding {
    pub kind: BindingKind,
    pub range: ByteRange,
    pub scope_range: ByteRange,
    pub type_name: Option<String>,
    pub callable: Option<CallableSignature>,
}

pub(in crate::application::relationship) struct Analysis<'a> {
    pub usages: Vec<RawUsage<'a>>,
    pub imports: Vec<RelationshipImport>,
    pub exports: Vec<RelationshipExport>,
    pub import_ranges: Vec<ByteRange>,
    pub export_ranges: Vec<ByteRange>,
    pub bindings: Vec<RawBinding>,
    pub returns: Vec<ReturnFact>,
    pub return_expressions: Vec<ReturnExprFact>,
    pub declaration_types: Vec<DeclarationTypeFact>,
    pub variables: Vec<VariableFact>,
    pub flow: Vec<FunctionFlowFact>,
    pub unreachable: Vec<UnreachableFact>,
    pub assignments: Vec<AssignmentFact>,
    pub heritage: Vec<HeritageFact>,
    pub nullable_accesses: Vec<NullableAccessFact>,
    pub imports_truncated: bool,
    pub exports_truncated: bool,
    pub bindings_truncated: bool,
    pub semantics_truncated: bool,
}
