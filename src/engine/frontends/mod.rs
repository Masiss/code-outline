//! Built-in language frontends registered by the core engine.

mod common;
#[cfg(feature = "grammar-dev")]
pub(crate) mod generated;
#[cfg(feature = "grammar-dev")]
mod simple_generated;

#[cfg(feature = "grammar-dev")]
pub mod csharp;
#[cfg(feature = "grammar-dev")]
pub mod go;
pub mod javascript;
pub mod python;
#[cfg(feature = "grammar-dev")]
pub mod rust;
