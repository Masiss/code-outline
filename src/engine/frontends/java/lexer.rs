//! Lossless java subset lexer built on the shared declaration lexer.

use crate::engine::frontends::decl_common::{DeclLexer, DeclLexerLanguage};
use crate::engine::lex::LexedSource;

pub struct JAVALexerLanguage;

impl DeclLexerLanguage for JAVALexerLanguage {
    const KEYWORDS: &'static [&'static str] =
        &["package", "import", "class", "interface", "enum", "record"];
    const MODIFIERS: &'static [&'static str] = &[
        "public",
        "private",
        "protected",
        "static",
        "final",
        "abstract",
        "synchronized",
        "native",
        "transient",
        "volatile",
        "strictfp",
        "default",
        "sealed",
        "permits",
        "non",
        "non-sealed",
        "var",
    ];
    const PREPROCESSOR: bool = false;
    const ANNOTATIONS: bool = true;
    const CPP_RAW_STRINGS: bool = false;
    const JAVA_TEXT_BLOCKS: bool = true;
}

pub type JavaLexer<'a> = DeclLexer<'a, JAVALexerLanguage>;

#[must_use]
pub fn tokenize(source: &str) -> LexedSource {
    JavaLexer::tokenize(source)
}
