//! Source-bound parsed-outline index updates.

use super::*;
use crate::application::source_identity::VerifiedSource;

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
        let source = VerifiedSource::new(source);
        self.upsert_bound_parsed_verified(path, language, source, bound)
    }

    pub fn upsert_bound_parsed_verified(
        &mut self,
        path: &str,
        language: Language,
        source: VerifiedSource<'_>,
        bound: crate::application::types::SourceBoundOutline<'_>,
    ) -> Result<IndexOutcome, WorkspaceError> {
        if !bound.matches_verified(language, source) {
            return Err(WorkspaceError::SourceMismatch);
        }
        self.upsert_internal(
            path,
            language,
            source.as_str(),
            Some(bound.parsed()),
            Some(source.identity()),
        )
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
        let source = VerifiedSource::new(source);
        self.upsert_bound_parsed_incremental_verified(
            path,
            language,
            source,
            bound,
            before_source,
            before_parsed,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_bound_parsed_incremental_verified(
        &mut self,
        path: &str,
        language: Language,
        source: VerifiedSource<'_>,
        bound: crate::application::types::SourceBoundOutline<'_>,
        before_source: &str,
        before_parsed: &crate::outline::ParseResult,
    ) -> Result<Option<IndexOutcome>, WorkspaceError> {
        if !bound.matches_verified(language, source) {
            return Err(WorkspaceError::SourceMismatch);
        }
        incremental::try_upsert(
            self,
            path,
            language,
            source.as_str(),
            bound.parsed(),
            before_source,
            before_parsed,
            source.identity(),
        )
    }

    pub fn upsert_verified(
        &mut self,
        path: &str,
        language: Language,
        source: VerifiedSource<'_>,
    ) -> Result<IndexOutcome, WorkspaceError> {
        self.upsert_internal(
            path,
            language,
            source.as_str(),
            None,
            Some(source.identity()),
        )
    }

    pub fn upsert_parsed_verified(
        &mut self,
        path: &str,
        language: Language,
        source: VerifiedSource<'_>,
        parsed: &crate::outline::ParseResult,
    ) -> Result<IndexOutcome, WorkspaceError> {
        self.upsert_internal(
            path,
            language,
            source.as_str(),
            Some(parsed),
            Some(source.identity()),
        )
    }
}
