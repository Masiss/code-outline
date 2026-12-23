//! Lightweight, source-range-based code parsing and code intelligence.
//!
//! The default `outline` feature provides compact declarations for the
//! supported language portfolio. The opt-in `application` feature adds a
//! bounded revisioned document runtime and explicit-registration workspace
//! declaration index; it does not enable an LSP or semantic compiler engine.

#[cfg(feature = "analysis")]
pub mod analysis;
#[cfg(feature = "application")]
pub mod application;
pub mod engine;
pub mod frontends;
#[cfg(feature = "analysis")]
pub mod unified;

#[cfg(feature = "outline")]
mod c;
#[cfg(feature = "outline")]
mod component;
#[cfg(feature = "outline")]
mod cpp;
#[cfg(feature = "outline")]
mod csharp;
#[cfg(feature = "outline")]
mod go;
#[cfg(feature = "outline")]
mod grammar;
#[cfg(feature = "outline")]
mod java;
#[cfg(feature = "outline")]
mod language;
#[cfg(feature = "outline")]
mod lexer;
#[cfg(feature = "outline")]
mod python;
#[cfg(feature = "outline")]
mod rust;
mod scan;
mod span;

#[cfg(feature = "outline")]
mod outline;
#[cfg(feature = "outline")]
pub use language::Language;
#[cfg(feature = "outline")]
pub use outline::*;

/// Parse indexable declarations, retaining byte spans rather than owned text.
///
/// No fallback parser is invoked.
#[cfg(feature = "outline")]
pub fn parse_outline(source: &str, language: Language) -> Result<ParseResult, ParseError> {
    if source.len() > u32::MAX as usize {
        return Err(ParseError::SourceTooLarge);
    }
    match language {
        Language::Rust => Ok(rust::parse(source)),
        Language::C => Ok(c::parse(source)),
        Language::Cpp => Ok(cpp::parse(source)),
        Language::CSharp => Ok(csharp::parse(source)),
        Language::Go => Ok(go::parse(source)),
        Language::Java => Ok(java::parse(source)),
        Language::Python => Ok(python::parse(source)),
        Language::JavaScript | Language::TypeScript => Ok(frontends::js_ts::outline::parse(source)),
        Language::Vue | Language::Svelte => Ok(component::parse(source)),
    }
}
