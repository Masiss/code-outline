//! Lossless c subset lexer built on the shared declaration lexer.

use crate::engine::frontends::decl_common::{DeclLexer, DeclLexerLanguage};
use crate::engine::lex::LexedSource;

pub struct CLexerLanguage;

impl DeclLexerLanguage for CLexerLanguage {
    const KEYWORDS: &'static [&'static str] = &["struct", "union", "enum"];
    const MODIFIERS: &'static [&'static str] = &[
        "typedef",
        "extern",
        "static",
        "const",
        "volatile",
        "inline",
        "restrict",
        "register",
        "auto",
        "signed",
        "unsigned",
        "short",
        "long",
        "_Bool",
        "_Complex",
        "_Imaginary",
        "_Atomic",
        "_Thread_local",
        "_Noreturn",
        "__attribute__",
        "__extension__",
        "__restrict",
        "__inline",
        "__inline__",
        "__volatile__",
    ];
    const PREPROCESSOR: bool = true;
    const SKIP_PREPROCESSOR_ALTERNATE_BRANCH: bool = false;
    const ANNOTATIONS: bool = false;
    const CPP_RAW_STRINGS: bool = false;
    const JAVA_TEXT_BLOCKS: bool = false;
    const C_FOLD_FUNCTION_MACRO: bool = true;
    const CPP_BARE_MACRO_TRIVIA: bool = true;
}

pub type CLexer<'a> = DeclLexer<'a, CLexerLanguage>;

#[must_use]
pub fn tokenize(source: &str) -> LexedSource {
    CLexer::tokenize(source)
}
