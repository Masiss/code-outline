//! Neutral diagnostic facts shared by JS lexical adapters and analysis consumers.

use crate::span::Span;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticKind {
    UnexpectedToken,
    UnclosedDelimiter,
    RecursionLimit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct DiagnosticFact {
    pub kind: DiagnosticKind,
    pub span: Span,
}
