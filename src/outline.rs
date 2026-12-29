//! Public outline result types shared by legacy outline parsers and consumers.

use std::fmt;

use crate::language::Language;

/// Broad declaration categories shared by indexing consumers.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SymbolKind {
    Module,
    Class,
    Interface,
    Enum,
    Function,
    Value,
    Alias,
}

/// Half-open UTF-8 byte range into the original source.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TextRange {
    start: u32,
    end: u32,
}

impl TextRange {
    #[must_use]
    pub const fn start(self) -> u32 {
        self.start
    }

    #[must_use]
    pub const fn end(self) -> u32 {
        self.end
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.start == self.end
    }

    /// Borrow the text represented by this range, if it is valid for `source`.
    #[must_use]
    pub fn text(self, source: &str) -> Option<&str> {
        source.get(self.start as usize..self.end as usize)
    }

    pub(crate) fn from_usize(start: usize, end: usize) -> Self {
        // The public parser checks source length before constructing ranges.
        Self {
            start: start as u32,
            end: end as u32,
        }
    }
}

/// Index of the declaration that introduces an enclosing scope.
///
/// The index addresses [`ParseResult::declarations`], not a separate scope table.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ScopeId(pub(crate) u32);

impl ScopeId {
    #[must_use]
    pub const fn index(self) -> u32 {
        self.0
    }
}

/// A declaration discovered without constructing a syntax tree.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Declaration {
    pub kind: SymbolKind,
    pub name: TextRange,
    /// Range from the first modifier or declaration keyword through its body or `;`.
    /// Outer attributes are excluded.
    pub range: TextRange,
    /// Header range, including modifiers but excluding outer attributes and bodies.
    pub signature: TextRange,
    pub parent_scope: Option<ScopeId>,
    pub own_scope: Option<ScopeId>,
    /// Raw span of preceding comments. Doc attributes and owner-bound inner docs are
    /// represented separately in [`ParseResult::documentation_fragments`].
    pub documentation: Option<TextRange>,
}

/// Kind of a raw Rust documentation fragment.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocumentationFragmentKind {
    /// Outer doc comment (`///` or `/** ... */`).
    OuterComment,
    /// Outer doc attribute (`#[doc = ...]`).
    DocAttribute,
    /// Owner-bound inner doc (`//!`, `/*! ... */`, or `#![doc = ...]`).
    InnerDoc,
}

/// A raw documentation fragment emitted by a frontend.
///
/// The range addresses the original source. Decoding comments, string literals,
/// escapes, or inner-doc placement belongs to the adapter layer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DocumentationFragment {
    /// Declaration that owns this fragment, or `None` for crate-level inner docs.
    pub declaration_index: Option<usize>,
    pub range: TextRange,
    pub kind: DocumentationFragmentKind,
}

/// A recoverable parser diagnostic.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Diagnostic {
    pub range: TextRange,
    pub kind: DiagnosticKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DiagnosticKind {
    UnclosedDelimiter,
}

/// Result of parsing one source file.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ParseResult {
    pub declarations: Vec<Declaration>,
    pub documentation_fragments: Vec<DocumentationFragment>,
    pub diagnostics: Vec<Diagnostic>,
    /// True when the producing path has uncertain Core/recovery/coverage
    /// status that consumers must preserve instead of treating the outline as
    /// confirmed-complete.
    pub coverage_uncertain: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParseError {
    SourceTooLarge,
    UnsupportedLanguage(Language),
}

impl ParseResult {
    /// Whether this outline carries explicit recovery/parse uncertainty or
    /// diagnostics that consumers must surface rather than treating as clean.
    #[must_use]
    pub fn is_coverage_uncertain(&self) -> bool {
        self.coverage_uncertain || !self.diagnostics.is_empty()
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SourceTooLarge => formatter.write_str("source exceeds the 4 GiB range limit"),
            Self::UnsupportedLanguage(language) => {
                write!(formatter, "{language:?} frontend is not implemented")
            }
        }
    }
}

impl std::error::Error for ParseError {}
