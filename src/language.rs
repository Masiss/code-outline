//! Language identifiers shared by the legacy outline API and engine adapters.

/// Languages targeted by the eventual multi-language parser.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Language {
    C,
    Cpp,
    CSharp,
    Go,
    Java,
    JavaScript,
    Python,
    Rust,
    TypeScript,
    Vue,
    Svelte,
}
