//! Shared helpers and result container for the JS/TS streaming declaration
//! projection.

use crate::engine::facts::DeclarationFact;
use crate::span::Span;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct ParseResult {
    pub(super) declarations: Vec<DeclarationFact>,
    pub(super) diagnostics: Vec<Span>,
}

pub(super) fn is_member_modifier(word: &str) -> bool {
    matches!(
        word,
        "public"
            | "private"
            | "protected"
            | "static"
            | "readonly"
            | "abstract"
            | "override"
            | "async"
            | "accessor"
            | "declare"
            | "get"
            | "set"
    )
}

pub(super) fn is_outline_statement_starter(word: &str) -> bool {
    matches!(
        word,
        "function"
            | "class"
            | "const"
            | "let"
            | "var"
            | "interface"
            | "type"
            | "enum"
            | "namespace"
            | "module"
            | "export"
            | "import"
            | "declare"
            | "abstract"
            | "async"
            | "public"
            | "private"
            | "protected"
            | "static"
    )
}
