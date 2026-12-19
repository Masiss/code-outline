//! Python generated-frontend token-kind and terminal mappings.

use super::super::{
    TOK_DEDENT, TOK_IDENT, TOK_INDENT, TOK_KEYWORD, TOK_NUMBER, TOK_PUNCT, TOK_STRING,
};
use super::layout::TOK_LAYOUT_NEWLINE;
use crate::engine::grammar::TerminalId;
use crate::engine::lex::LosslessToken;
use crate::engine::schema::TokenKindId;
use std::collections::HashMap;

pub(super) fn terminal_token_kind(name: &str) -> TokenKindId {
    match name {
        "IDENT" => TOK_IDENT,
        "NUMBER" => TOK_NUMBER,
        "STRING" | "FSTRING_HEAD" | "FSTRING_MIDDLE" | "FSTRING_TAIL" => TOK_STRING,
        "NEWLINE" => TOK_LAYOUT_NEWLINE,
        "INDENT" => TOK_INDENT,
        "DEDENT" => TOK_DEDENT,
        "DEF" | "CLASS" | "IF" | "ELIF" | "ELSE" | "WHILE" | "FOR" | "IN" | "RETURN" | "PASS"
        | "BREAK" | "CONTINUE" | "RAISE" | "ASSERT" | "WITH" | "TRY" | "EXCEPT" | "FINALLY"
        | "AS" | "IS" | "IMPORT" | "FROM" | "TRUE" | "FALSE" | "NONE" | "AND" | "OR" | "NOT"
        | "LAMBDA" | "ASYNC" | "AWAIT" | "GLOBAL" | "NONLOCAL" | "YIELD" | "TYPE" => TOK_KEYWORD,
        "PLUS" | "MINUS" | "STAR" | "SLASH" | "SLASH_SLASH" | "PERCENT" | "STAR_STAR" | "AMP"
        | "PIPE" | "CARET" | "SHIFT_LEFT" | "SHIFT_RIGHT" | "TILDE" | "AT" | "EQ" | "NEQ"
        | "LT" | "GT" | "LE" | "GE" | "LPAREN" | "RPAREN" | "LBRACKET" | "RBRACKET" | "LBRACE"
        | "RBRACE" | "COMMA" | "COLON" | "DOT" | "ASSIGN" | "PLUS_ASSIGN" | "MINUS_ASSIGN"
        | "STAR_ASSIGN" | "SLASH_ASSIGN" | "PERCENT_ASSIGN" | "SLASH_SLASH_ASSIGN"
        | "STAR_STAR_ASSIGN" | "AMP_ASSIGN" | "PIPE_ASSIGN" | "CARET_ASSIGN"
        | "SHIFT_LEFT_ASSIGN" | "SHIFT_RIGHT_ASSIGN" | "AT_ASSIGN" | "ARROW" | "PREC_UNARY" => {
            TOK_PUNCT
        }
        other => panic!("unmapped generated Python terminal {other}"),
    }
}

pub(super) fn map_terminal(
    terminal_ids: &HashMap<String, TerminalId>,
    token: LosslessToken,
    source: &str,
) -> Option<TerminalId> {
    let terminal_name = match token.kind {
        TOK_LAYOUT_NEWLINE => "NEWLINE",
        TOK_INDENT => "INDENT",
        TOK_DEDENT => "DEDENT",
        TOK_IDENT => "IDENT",
        TOK_NUMBER => "NUMBER",
        TOK_STRING => {
            let text = token.text(source);
            if text.starts_with('}') || text.starts_with(':') || text.starts_with('!') {
                if text.ends_with('{') {
                    "FSTRING_MIDDLE"
                } else {
                    "FSTRING_TAIL"
                }
            } else if let Some(quote) = text.bytes().position(|byte| byte == b'\'' || byte == b'"')
            {
                let prefix = &text[..quote];
                if prefix.bytes().any(|byte| byte == b'f' || byte == b'F') && text.ends_with('{') {
                    "FSTRING_HEAD"
                } else {
                    "STRING"
                }
            } else {
                "STRING"
            }
        }
        TOK_KEYWORD => match token.text(source) {
            "def" => "DEF",
            "class" => "CLASS",
            "if" => "IF",
            "elif" => "ELIF",
            "else" => "ELSE",
            "while" => "WHILE",
            "for" => "FOR",
            "in" => "IN",
            "return" => "RETURN",
            "pass" => "PASS",
            "break" => "BREAK",
            "continue" => "CONTINUE",
            "raise" => "RAISE",
            "assert" => "ASSERT",
            "with" => "WITH",
            "try" => "TRY",
            "except" => "EXCEPT",
            "finally" => "FINALLY",
            "as" => "AS",
            "is" => "IS",
            "import" => "IMPORT",
            "from" => "FROM",
            "True" => "TRUE",
            "False" => "FALSE",
            "None" => "NONE",
            "and" => "AND",
            "or" => "OR",
            "not" => "NOT",
            "lambda" => "LAMBDA",
            "async" => "ASYNC",
            "await" => "AWAIT",
            "global" => "GLOBAL",
            "nonlocal" => "NONLOCAL",
            "yield" => "YIELD",
            "type" => "TYPE",
            _ => return None,
        },
        TOK_PUNCT => match token.text(source) {
            "+" => "PLUS",
            "-" => "MINUS",
            "*" => "STAR",
            "/" => "SLASH",
            "//" => "SLASH_SLASH",
            "%" => "PERCENT",
            "**" => "STAR_STAR",
            "&" => "AMP",
            "|" => "PIPE",
            "^" => "CARET",
            "<<" => "SHIFT_LEFT",
            ">>" => "SHIFT_RIGHT",
            "~" => "TILDE",
            "@" => "AT",
            "==" => "EQ",
            "!=" => "NEQ",
            "<" => "LT",
            ">" => "GT",
            "<=" => "LE",
            ">=" => "GE",
            "(" => "LPAREN",
            ")" => "RPAREN",
            "[" => "LBRACKET",
            "]" => "RBRACKET",
            "{" => "LBRACE",
            "}" => "RBRACE",
            "," => "COMMA",
            ":" => "COLON",
            "." => "DOT",
            "=" => "ASSIGN",
            "+=" => "PLUS_ASSIGN",
            "-=" => "MINUS_ASSIGN",
            "*=" => "STAR_ASSIGN",
            "/=" => "SLASH_ASSIGN",
            "%=" => "PERCENT_ASSIGN",
            "//=" => "SLASH_SLASH_ASSIGN",
            "**=" => "STAR_STAR_ASSIGN",
            "&=" => "AMP_ASSIGN",
            "|=" => "PIPE_ASSIGN",
            "^=" => "CARET_ASSIGN",
            "<<=" => "SHIFT_LEFT_ASSIGN",
            ">>=" => "SHIFT_RIGHT_ASSIGN",
            "@=" => "AT_ASSIGN",
            "->" => "ARROW",
            _ => return None,
        },
        _ => return None,
    };
    terminal_ids.get(terminal_name).copied()
}

pub(super) fn fallback_terminal(
    terminal_ids: &HashMap<String, TerminalId>,
    token: LosslessToken,
) -> Option<TerminalId> {
    let name = match token.kind {
        TOK_NUMBER => "NUMBER",
        TOK_STRING => "STRING",
        TOK_IDENT | TOK_KEYWORD => "IDENT",
        _ => return None,
    };
    terminal_ids.get(name).copied()
}
