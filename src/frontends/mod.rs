//! Language frontends owned by this crate.
//!
//! Each language exposes one frontend module. Execution modes (streaming
//! outline vs. deep fact analysis) consume that frontend's lexical and grammar
//! primitives behind a shared lexical contract.

pub mod js_ts;
