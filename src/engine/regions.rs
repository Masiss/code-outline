//! Shared document-region descriptors for mixed-language frontends.

use crate::span::Span;

/// Kind of document-level region in a mixed-language source file.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum EmbeddedRegionKind {
    Template,
    Script,
    Style,
}

impl EmbeddedRegionKind {
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Template => "template",
            Self::Script => "script",
            Self::Style => "style",
        }
    }
}

/// A source-ordered mixed-language region discovered by a document frontend.
/// `span` includes region delimiters; `content_span` is the embedded payload
/// (without delimiters) and is the exact range routed to `language_id`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DocumentRegion {
    pub kind: EmbeddedRegionKind,
    pub span: Span,
    pub content_span: Span,
    pub language_id: Option<&'static str>,
    /// Explicit reason when this region's embedded syntax is not qualified.
    pub unsupported: Option<&'static str>,
}

mod component;

pub use component::component_regions;
#[cfg(feature = "outline")]
pub use component::unsupported_region_reason;
#[cfg(feature = "grammar-dev")]
pub(crate) use component::{
    TagKind, close_tag_at, find_close_tag, find_comment_end, find_marker, find_tag_end,
    find_template_close, script_language, tag_at,
};
