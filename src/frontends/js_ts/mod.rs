//! JavaScript/TypeScript language frontend.

#[cfg(feature = "analysis")]
pub(crate) mod deep;
pub mod lex;
pub(crate) mod outline;
