//! Shared token cursor and transactional helpers used by procedural language
//! frontends.

use crate::engine::diagnostics::CoreDiagnostic;

pub(crate) use crate::engine::tree::green_children_from_vec;
pub use crate::engine::tree::{GreenChildSink, GreenTrivia, PooledChildren};

pub use crate::engine::parser_cursor::{CursorCheckpoint, TokenCursor};

/// Format diagnostics/tokens for tests.
#[must_use]
pub fn diagnostics_debug(diagnostics: &[CoreDiagnostic]) -> String {
    diagnostics
        .iter()
        .map(|d| format!("{:?}@{}", d.kind, d.span))
        .collect::<Vec<_>>()
        .join(",")
}
