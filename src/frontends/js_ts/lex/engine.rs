//! Compatibility re-exports for the canonical JS/TS lexical scanner.
//!
//! The scanner implementation lives under `engine::js_lex` so the lossless
//! engine and the legacy outline/deep adapters share one dependency-free lexical
//! core without an engine-to-frontend dependency edge.

pub use crate::engine::js_lex::{LexDiagnostic, LexDiagnosticKind, Lexeme, LexemeKind, Scanner};
