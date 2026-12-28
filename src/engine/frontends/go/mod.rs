//! Go subset frontend and language schema (grammar-dev research instrument).

mod declarations;
pub mod generated;
pub mod lexer;
pub mod schema;
pub use schema::*;

use crate::engine::frontend::Frontend;
use crate::engine::schema::LanguageSpec;

#[must_use]
pub fn frontend() -> &'static dyn Frontend {
    generated::frontend()
}

#[must_use]
pub fn spec() -> &'static LanguageSpec {
    &schema::SPEC
}
