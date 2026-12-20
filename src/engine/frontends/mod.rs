//! Built-in language frontends registered by the core engine.

mod common;
#[cfg(feature = "grammar-dev")]
pub(crate) mod generated;

#[cfg(feature = "grammar-dev")]
pub mod go;
pub mod javascript;
pub mod python;
