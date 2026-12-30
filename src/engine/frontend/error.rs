//! Frontend/engine error type shared by parsing and session APIs.

use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EngineError {
    UnknownLanguage(String),
    UnsupportedPlan(&'static str),
    SourceTooLarge,
    InvalidSource(crate::engine::source::SourceError),
    InvalidTokenStream(String),
    InvalidEdit(crate::engine::source::SourceError),
    InvalidQuery(String),
    UnsupportedRequest(&'static str),
    Invariant(String),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownLanguage(id) => write!(f, "unknown language frontend: {id}"),
            Self::UnsupportedPlan(plan) => write!(f, "unsupported parse plan: {plan}"),
            Self::SourceTooLarge => f.write_str("source exceeds the 4 GiB byte range"),
            Self::InvalidSource(error) => write!(f, "invalid source: {error}"),
            Self::InvalidTokenStream(error) => write!(f, "invalid token stream: {error}"),
            Self::InvalidEdit(error) => write!(f, "invalid edit: {error}"),
            Self::InvalidQuery(error) => write!(f, "invalid query: {error}"),
            Self::UnsupportedRequest(reason) => write!(f, "unsupported request: {reason}"),
            Self::Invariant(error) => write!(f, "engine invariant: {error}"),
        }
    }
}

impl std::error::Error for EngineError {}

impl From<crate::engine::source::SourceError> for EngineError {
    fn from(error: crate::engine::source::SourceError) -> Self {
        Self::InvalidSource(error)
    }
}
