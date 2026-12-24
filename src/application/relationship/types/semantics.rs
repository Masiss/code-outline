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
    StringArray,
    NumberArray,
    BoolArray,
}

impl TypeKind {
    #[must_use]
    pub const fn is_concrete_value(self) -> bool {
        matches!(
            self,
            Self::String
                | Self::Number
                | Self::Bool
                | Self::StringArray
                | Self::NumberArray
                | Self::BoolArray
        )
    }

    #[must_use]
    pub const fn array_of(element: Self) -> Self {
        match element {
            Self::String => Self::StringArray,
            Self::Number => Self::NumberArray,
            Self::Bool => Self::BoolArray,
            _ => Self::Unknown,
        }
    }

    #[must_use]
    pub const fn array_element(self) -> Option<Self> {
        match self {
            Self::StringArray => Some(Self::String),
            Self::NumberArray => Some(Self::Number),
            Self::BoolArray => Some(Self::Bool),
            _ => None,
        }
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
            TypeKind::StringArray => 4,
            TypeKind::NumberArray => 5,
            TypeKind::BoolArray => 6,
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
            4 => TypeKind::StringArray,
            5 => TypeKind::NumberArray,
            6 => TypeKind::BoolArray,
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
    /// Annotation explicitly allows `null`/`undefined`/`None` (un-narrowed).
    pub nullable: bool,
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

/// Member access observed directly on a conservatively nullable binding.
#[derive(Clone, Debug, Eq, PartialEq)]
#[cfg_attr(feature = "application-serde", derive(serde::Serialize))]
pub struct NullableAccessFact {
    pub binding: Option<u32>,
    pub name: String,
    pub member: String,
    pub range: ByteRange,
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
    pub nullable_accesses: Vec<NullableAccessFact>,
}

impl RelationshipSemantics {
    #[must_use]
    pub(crate) fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.contracts.capacity() * std::mem::size_of::<CallableContract>()
            + self
                .contracts
                .iter()
                .map(|contract| {
                    contract.parameter_types.capacity() * std::mem::size_of::<TypeKind>()
                })
                .sum::<usize>()
            + self.returns.capacity() * std::mem::size_of::<ReturnFact>()
            + self
                .declaration_types
                .iter()
                .map(|fact| std::mem::size_of::<DeclarationTypeFact>() + fact.type_name.capacity())
                .sum::<usize>()
            + self
                .variables
                .iter()
                .map(|fact| std::mem::size_of::<VariableFact>() + fact.name.capacity())
                .sum::<usize>()
            + self.flow.capacity() * std::mem::size_of::<FunctionFlowFact>()
            + self.unreachable.capacity() * std::mem::size_of::<UnreachableFact>()
            + self
                .unreachable
                .iter()
                .map(|fact| fact.name.capacity())
                .sum::<usize>()
            + self.assignments.capacity() * std::mem::size_of::<AssignmentFact>()
            + self
                .assignments
                .iter()
                .map(|fact| fact.name.capacity())
                .sum::<usize>()
            + self.return_expressions.capacity() * std::mem::size_of::<ReturnExprFact>()
            + self
                .return_expressions
                .iter()
                .map(|fact| {
                    fact.name.capacity()
                        + fact.qualifier.capacity() * std::mem::size_of::<String>()
                        + fact.qualifier.iter().map(String::capacity).sum::<usize>()
                })
                .sum::<usize>()
            + self.heritage.capacity() * std::mem::size_of::<HeritageFact>()
            + self
                .heritage
                .iter()
                .map(|fact| fact.name.capacity())
                .sum::<usize>()
            + self.nullable_accesses.capacity() * std::mem::size_of::<NullableAccessFact>()
            + self
                .nullable_accesses
                .iter()
                .map(|fact| fact.name.capacity() + fact.member.capacity())
                .sum::<usize>()
    }
}
