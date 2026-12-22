//! Built-in language frontends registered by the core engine.

pub mod shared;
pub use shared::common;
#[cfg(feature = "grammar-dev")]
pub mod component;
#[cfg(feature = "grammar-dev")]
pub use shared::decl_common;
#[cfg(feature = "grammar-dev")]
pub(crate) use shared::generated;
#[cfg(feature = "grammar-dev")]
pub use shared::simple_generated;

#[cfg(feature = "grammar-dev")]
pub mod c;
#[cfg(feature = "grammar-dev")]
pub mod cpp;
#[cfg(feature = "grammar-dev")]
pub mod csharp;
#[cfg(feature = "grammar-dev")]
pub mod go;
#[cfg(feature = "grammar-dev")]
pub mod java;
pub mod javascript;
pub mod python;
#[cfg(feature = "grammar-dev")]
pub mod rust;
#[cfg(feature = "grammar-dev")]
pub mod svelte;
#[cfg(feature = "grammar-dev")]
pub mod vue;
