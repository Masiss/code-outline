//! Snapshot DTO and query helpers for an [`crate::engine::session::IncrementalSession`].

use crate::engine::budget::WorkCounters;
use crate::engine::diagnostics::{CoreDiagnostic, ParseStatus};
use crate::engine::frontend::{OpaqueRegion, SourceSegment};
use crate::engine::query::{Capture, SyntaxQuery, query};
use crate::engine::query_text::{CompiledQuery, QueryError, QueryLimits};
use crate::engine::tree::CoreTree;
use std::sync::Arc;

use super::IncrementalSession;

#[derive(Clone, Debug)]
pub struct DocumentSnapshot {
    pub revision: u64,
    pub source: Arc<str>,
    pub tree: CoreTree,
    pub diagnostics: Vec<CoreDiagnostic>,
    pub opaque_regions: Vec<OpaqueRegion>,
    pub source_map: Vec<SourceSegment>,
    pub status: ParseStatus,
    pub work: WorkCounters,
}

impl IncrementalSession<'_> {
    #[must_use]
    pub fn snapshot(&self) -> DocumentSnapshot {
        DocumentSnapshot {
            revision: self.revision,
            source: Arc::clone(&self.source),
            tree: self.tree.clone(),
            diagnostics: self.diagnostics.clone(),
            opaque_regions: self.opaque_regions.clone(),
            source_map: self.source_map.clone(),
            status: self.status,
            work: self.work.clone(),
        }
    }
}

impl DocumentSnapshot {
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    #[must_use]
    pub fn tree(&self) -> &CoreTree {
        &self.tree
    }

    #[must_use]
    pub fn diagnostics(&self) -> &[CoreDiagnostic] {
        &self.diagnostics
    }

    #[must_use]
    pub fn status(&self) -> ParseStatus {
        self.status
    }

    #[must_use]
    pub fn query(&self, syntax: &SyntaxQuery) -> Vec<Capture> {
        query(&self.tree, syntax)
    }

    /// Execute a compiled textual structural query over this snapshot.
    pub fn query_text(
        &self,
        query: &CompiledQuery,
        range: Option<crate::span::Span>,
        limits: QueryLimits,
    ) -> Result<Vec<Capture>, QueryError> {
        query.execute(&self.tree, &self.source, range, limits)
    }
}
