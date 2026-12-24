//! Primitive type categories, callable contracts, return facts and sparse
//! variable facts shared by relationship checks and resolution.

use crate::application::types::ByteRange;

/// Conservative primitive type category for lightweight callable contracts.
/// `Unknown` covers unannotated, compound, generic, alias and nullable types.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum TypeKind {
    #[default]
    Unknown,
    String,
    Number,
    Bool,
    Void,
}

impl TypeKind {
    #[must_use]
    pub const fn is_concrete_value(self) -> bool {
        matches!(self, Self::String | Self::Number | Self::Bool)
    }
}

/// Compact literal-kind bitset for up to 20 syntactic call arguments. Each
/// argument uses three bits (0 unknown, 1 string, 2 number, 3 bool).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(transparent))]
pub struct ArgumentLiterals {
    bits: u64,
}

impl ArgumentLiterals {
    const BITS_PER_ARGUMENT: u32 = 3;
    const MAX_ARGUMENTS: usize = 20;

    #[must_use]
    pub const fn empty() -> Self {
        Self { bits: 0 }
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.bits == 0
    }

    pub fn set(&mut self, index: usize, kind: TypeKind) {
        if index >= Self::MAX_ARGUMENTS {
            return;
        }
        let code: u64 = match kind {
            TypeKind::Unknown | TypeKind::Void => 0,
            TypeKind::String => 1,
            TypeKind::Number => 2,
            TypeKind::Bool => 3,
        };
        let shift = (index as u32) * Self::BITS_PER_ARGUMENT;
        let mask = 0b111u64 << shift;
        self.bits = (self.bits & !mask) | (code << shift);
    }

    #[must_use]
    pub const fn get(self, index: usize) -> TypeKind {
        if index >= Self::MAX_ARGUMENTS {
            return TypeKind::Unknown;
        }
        let shift = (index as u32) * Self::BITS_PER_ARGUMENT;
        match (self.bits >> shift) & 0b111 {
            1 => TypeKind::String,
            2 => TypeKind::Number,
            3 => TypeKind::Bool,
            _ => TypeKind::Unknown,
        }
    }
}

/// Sparse syntax-derived callable contract. Parameter kinds align with
/// `CallableSignature` parameter positions (implicit receivers excluded).
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct CallableContract {
    pub declaration: u32,
    pub return_type: TypeKind,
    pub parameter_types: Vec<TypeKind>,
    pub has_body: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum ReturnValue {
    Bare,
    Value(TypeKind),
}

/// One syntactic return observation attributed to a callable declaration.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct ReturnFact {
    pub declaration: u32,
    pub range: ByteRange,
    pub value: ReturnValue,
}

/// Non-literal return expression captured for same-file/cross-file return
/// type propagation. Only simple identifier and call shapes are recorded.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
#[cfg_attr(feature = "application-serde", serde(rename_all = "snake_case"))]
pub enum ReturnExprKind {
    Identifier,
    Call,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct ReturnExprFact {
    pub declaration: u32,
    /// Range of the return keyword (or Rust tail token), matching `ReturnFact`.
    pub range: ByteRange,
    pub expression_range: ByteRange,
    pub name: String,
    pub qualifier: Vec<String>,
    pub kind: ReturnExprKind,
    pub argument_count: Option<u16>,
    pub argument_literals: ArgumentLiterals,
}

/// Declared/inferred simple type name for a variable-like declaration.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct DeclarationTypeFact {
    pub declaration: u32,
    pub type_name: String,
}

/// Declared primitive type and literal initializer observation for a variable
/// declaration or local binding.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct VariableFact {
    pub declaration: Option<u32>,
    pub binding: Option<u32>,
    pub name: String,
    pub declared_type: TypeKind,
    pub initializer_range: Option<ByteRange>,
    pub initializer_kind: TypeKind,
}

/// Conservative control-flow completeness observed for one callable body.
/// `falls_through` is true only when a reachable path can fall off the body end
/// without an explicit return/throw/raise/panic or Rust tail expression.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct FunctionFlowFact {
    pub declaration: u32,
    pub falls_through: bool,
}

/// Bounded statement known to follow an unconditional exit in the same block.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct UnreachableFact {
    pub declaration: Option<u32>,
    pub name: String,
    pub range: ByteRange,
}

/// Simple assignment observation for a local binding (or top-level variable).
/// `value_kind` is `Unknown` when the right-hand side is not a literal, which
/// invalidates earlier literal-flow knowledge conservatively.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct AssignmentFact {
    pub binding: Option<u32>,
    pub declaration: Option<u32>,
    pub name: String,
    pub target_range: ByteRange,
    pub value_range: ByteRange,
    pub value_kind: TypeKind,
}

/// Simple base-class/interface name observed on a class/interface header.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct HeritageFact {
    pub declaration: u32,
    pub name: String,
}

/// Sparse semantic side table kept only for full snapshots; compact index
/// snapshots leave this empty to preserve M27 memory ceilings.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct RelationshipSemantics {
    pub contracts: Vec<CallableContract>,
    pub returns: Vec<ReturnFact>,
    pub declaration_types: Vec<DeclarationTypeFact>,
    pub variables: Vec<VariableFact>,
    pub flow: Vec<FunctionFlowFact>,
    pub unreachable: Vec<UnreachableFact>,
    pub assignments: Vec<AssignmentFact>,
    pub return_expressions: Vec<ReturnExprFact>,
    pub heritage: Vec<HeritageFact>,
}
