//! Shared frontend infrastructure: declaration lexing, generated token
//! mapping/artifacts, simple generated item framing, and common node helpers.

pub mod common;
#[cfg(feature = "grammar-dev")]
pub mod decl_common;
#[cfg(feature = "grammar-dev")]
pub(crate) mod decl_cpp;
#[cfg(feature = "grammar-dev")]
pub(crate) mod decl_header;
#[cfg(feature = "grammar-dev")]
pub(crate) mod decl_lowering;
#[cfg(feature = "grammar-dev")]
pub(crate) mod decl_scan;
#[cfg(feature = "grammar-dev")]
pub(crate) mod decl_tokens;
#[cfg(feature = "grammar-dev")]
pub(crate) mod decl_validate;
#[cfg(feature = "grammar-dev")]
pub(crate) mod generated;
#[cfg(feature = "grammar-dev")]
pub(crate) mod member_reuse;
pub(crate) mod outline_stream;
#[cfg(feature = "grammar-dev")]
pub(crate) mod parse_invariance;
#[cfg(feature = "grammar-dev")]
pub mod recovery_tokens;
#[cfg(feature = "grammar-dev")]
pub mod simple_generated;
#[cfg(feature = "grammar-dev")]
pub(crate) mod simple_generated_adapter;
#[cfg(feature = "grammar-dev")]
pub mod simple_recovery;
#[cfg(feature = "grammar-dev")]
pub mod simple_scan;
#[cfg(feature = "grammar-dev")]
pub(crate) mod structural;
#[cfg(feature = "grammar-dev")]
mod structural_expr;
#[cfg(feature = "grammar-dev")]
mod structural_lambda;
#[cfg(feature = "grammar-dev")]
mod structural_parse;
#[cfg(feature = "grammar-dev")]
mod structural_stmt;
pub(crate) mod varint;
