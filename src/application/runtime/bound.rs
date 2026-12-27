//! Source-bound outline opening for ApplicationRuntime.

use super::*;
use crate::application::types::SourceBoundOutline;

impl ApplicationRuntime {
    /// Open a document using a parsed outline bound to its source/language.
    /// Mismatched or stale artifacts are rejected before creating document
    /// state.
    pub fn open_with_bound_outline(
        &mut self,
        language: Language,
        source: impl Into<String>,
        bound: SourceBoundOutline<'_>,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        let source = Arc::from(source.into().into_boxed_str());
        self.open_with_bound_outline_shared_internal(language, source, bound)
    }

    /// Open with a bound parsed outline while sharing the caller's immutable
    /// source allocation.
    pub fn open_with_bound_outline_shared(
        &mut self,
        language: Language,
        source: Arc<str>,
        bound: SourceBoundOutline<'_>,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        self.open_with_bound_outline_shared_internal(language, source, bound)
    }

    fn open_with_bound_outline_shared_internal(
        &mut self,
        language: Language,
        source: Arc<str>,
        bound: SourceBoundOutline<'_>,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        if !bound.matches(language, &source) {
            return Err(ApplicationError::SourceBindingMismatch);
        }
        self.open_internal_arc(language, source, Some(Arc::new(bound.parsed().clone())))
    }

    /// Open with a shared bound parsed outline artifact, avoiding a deep
    /// ParseResult clone for outline-only backends.
    pub fn open_with_bound_parsed_shared(
        &mut self,
        language: Language,
        source: Arc<str>,
        parsed: Arc<crate::outline::ParseResult>,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        let bound = SourceBoundOutline::new(language, &source, &parsed);
        if !bound.matches(language, &source) {
            return Err(ApplicationError::SourceBindingMismatch);
        }
        self.open_internal_arc(language, source, Some(parsed))
    }
}
