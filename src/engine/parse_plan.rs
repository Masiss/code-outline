//! Backend-neutral parse plan and single-item result leaf types.

use crate::engine::diagnostics::{CoreDiagnostic, ParseStatus};
use crate::engine::tree::{AmbiguityForest, GreenChild, GreenNode};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParsePlan {
    FullSyntax,
    Surface,
    Outline,
}

impl ParsePlan {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::FullSyntax => "full_syntax",
            Self::Surface => "surface_syntax",
            Self::Outline => "outline",
        }
    }
}

/// Result of parsing one top-level item/unit.
#[derive(Clone, Debug)]
pub struct ItemParse {
    pub node: Arc<GreenNode>,
    pub next_token: usize,
    pub diagnostics: Vec<CoreDiagnostic>,
    pub ambiguity_forests: Vec<AmbiguityForest>,
    pub status: ParseStatus,
}

/// Whole-document frontend result for frontends that can parse a document in
/// one grammar entry instead of invoking the top-item driver per item.
/// `children` are the module-root children in source order; top-level node
/// children are marked `TOP_ITEM` by the shared module driver.
#[derive(Clone, Debug)]
pub struct DocumentParse {
    pub children: Vec<GreenChild>,
    pub diagnostics: Vec<CoreDiagnostic>,
    pub ambiguity_forests: Vec<AmbiguityForest>,
    pub status: ParseStatus,
    /// `None` means a complete document. `Some(index)` is a clean document
    /// prefix consumed through raw token `index`; the shared module driver
    /// continues the remaining tokens through the canonical per-item path.
    pub resume_token: Option<usize>,
}
