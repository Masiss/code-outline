//! Lossless cpp subset lexer built on the shared declaration lexer.

use crate::engine::frontends::decl_common::{DeclLexer, DeclLexerLanguage};
use crate::engine::lex::LexedSource;

pub struct CPPLexerLanguage;

impl DeclLexerLanguage for CPPLexerLanguage {
    const KEYWORDS: &'static [&'static str] = &[
        "struct",
        "union",
        "enum",
        "class",
        "namespace",
        "template",
        "using",
        "if",
        "for",
        "while",
        "switch",
        "catch",
    ];
    const MODIFIERS: &'static [&'static str] = &[
        "typedef",
        "extern",
        "static",
        "const",
        "constexpr",
        "consteval",
        "constinit",
        "volatile",
        "inline",
        "virtual",
        "explicit",
        "friend",
        "mutable",
        "register",
        "thread_local",
        "noexcept",
        "override",
        "final",
        "signed",
        "unsigned",
        "short",
        "long",
        "typename",
        "auto",
        "decltype",
        "wchar_t",
        "char8_t",
        "char16_t",
        "char32_t",
        "alignas",
        "alignof",
        "__attribute__",
        "__extension__",
    ];
    const PREPROCESSOR: bool = true;
    const SKIP_PREPROCESSOR_ALTERNATE_BRANCH: bool = false;
    const ANNOTATIONS: bool = false;
    const CPP_RAW_STRINGS: bool = true;
    const JAVA_TEXT_BLOCKS: bool = false;
    const CPP_ACCESS_LABELS: bool = true;
    const CPP_OPERATOR_NAMES: bool = true;
    const CPP_BARE_MACRO_TRIVIA: bool = true;
    const CPP_TEMPLATE_MODIFIER: bool = true;
}

pub type CppLexer<'a> = DeclLexer<'a, CPPLexerLanguage>;

#[must_use]
pub fn tokenize(source: &str) -> LexedSource {
    CppLexer::tokenize(source)
}
