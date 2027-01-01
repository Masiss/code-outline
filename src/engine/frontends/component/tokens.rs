//! Shared mixed-language component token kinds (Vue/Svelte document layer).

use crate::engine::schema::{TokenKindId, TokenKindSpec};

pub const TOK_WHITESPACE: TokenKindId = 16;
pub const TOK_COMMENT: TokenKindId = 17;
pub const TOK_OPEN_TAG: TokenKindId = 18;
pub const TOK_CLOSE_TAG: TokenKindId = 19;
pub const TOK_SCRIPT_CONTENT: TokenKindId = 20;
pub const TOK_STYLE_CONTENT: TokenKindId = 21;
pub const TOK_TEMPLATE_CONTENT: TokenKindId = 22;

pub static TOKEN_KINDS: [TokenKindSpec; 7] = [
    TokenKindSpec {
        id: TOK_WHITESPACE,
        name: std::borrow::Cow::Borrowed("whitespace"),
        is_trivia: true,
    },
    TokenKindSpec {
        id: TOK_COMMENT,
        name: std::borrow::Cow::Borrowed("comment"),
        is_trivia: true,
    },
    TokenKindSpec {
        id: TOK_OPEN_TAG,
        name: std::borrow::Cow::Borrowed("open_tag"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_CLOSE_TAG,
        name: std::borrow::Cow::Borrowed("close_tag"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_SCRIPT_CONTENT,
        name: std::borrow::Cow::Borrowed("script_content"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_STYLE_CONTENT,
        name: std::borrow::Cow::Borrowed("style_content"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_TEMPLATE_CONTENT,
        name: std::borrow::Cow::Borrowed("template_content"),
        is_trivia: false,
    },
];
