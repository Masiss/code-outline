//! Source-bound parsed-outline index updates.

use super::*;

impl WorkspaceIndex {
    /// Upsert using a parsed outline bound to its source/language. Rejects
    /// mismatched artifacts before mutating index state.
    pub fn upsert_bound_parsed(
        &mut self,
        path: &str,
        language: Language,
        source: &str,
        bound: crate::application::types::SourceBoundOutline<'_>,
    ) -> Result<IndexOutcome, WorkspaceError> {
        if !bound.matches(language, source) {
            return Err(WorkspaceError::SourceMismatch);
        }
        self.upsert_internal(path, language, source, Some(bound.parsed()))
    }

    /// Conservative incremental update using a source-bound parsed outline.
    pub fn upsert_bound_parsed_incremental(
        &mut self,
        path: &str,
        language: Language,
        source: &str,
        bound: crate::application::types::SourceBoundOutline<'_>,
        before_source: &str,
        before_parsed: &crate::outline::ParseResult,
    ) -> Result<Option<IndexOutcome>, WorkspaceError> {
        if !bound.matches(language, source) {
            return Err(WorkspaceError::SourceMismatch);
        }
        incremental::try_upsert(
            self,
            path,
            language,
            source,
            bound.parsed(),
            before_source,
            before_parsed,
        )
    }
}
