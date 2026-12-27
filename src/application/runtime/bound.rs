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
        let source = source.into();
        if !bound.matches(language, &source) {
            return Err(ApplicationError::SourceBindingMismatch);
        }
        self.open_internal(language, source, Some(bound.parsed()))
    }
}
