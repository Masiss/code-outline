//! Shared frontend infrastructure: declaration lexing, generated token
//! mapping/artifacts, simple generated item framing, and common node helpers.

pub mod common;
#[cfg(feature = "grammar-dev")]
pub mod decl_common;
#[cfg(feature = "grammar-dev")]
pub(crate) mod decl_lowering;
#[cfg(feature = "grammar-dev")]
pub(crate) mod decl_scan;
#[cfg(feature = "grammar-dev")]
pub(crate) mod decl_tokens;
#[cfg(feature = "grammar-dev")]
pub(crate) mod generated;
pub(crate) mod outline_stream;
#[cfg(feature = "grammar-dev")]
pub mod simple_generated;
pub(crate) mod varint;
