//! JavaScript generated-frontend token-kind and terminal mappings.

use super::super::{
    TOK_IDENT, TOK_JSX, TOK_NUMBER, TOK_PUNCT, TOK_REGEX, TOK_STRING, TOK_TEMPLATE,
};
use crate::engine::lex::LosslessToken;
use crate::engine::schema::TokenKindId;
use std::collections::HashMap;

pub(super) fn generated_terminal_token_kind(name: &str) -> TokenKindId {
    match name {
        "NUMBER" => TOK_NUMBER,
        "STRING" => TOK_STRING,
        "TEMPLATE" | "TEMPLATE_HEAD" | "TEMPLATE_MIDDLE" | "TEMPLATE_TAIL" => TOK_TEMPLATE,
        "REGEX" => TOK_REGEX,
        "IDENT" | "TRUE" | "FALSE" | "NULL" | "THIS" | "VAR" | "LET" | "CONST" | "FUNCTION"
        | "RETURN" | "IF" | "ELSE" | "WHILE" | "CLASS" | "EXTENDS" | "NEW" | "FOR" | "DO"
        | "BREAK" | "CONTINUE" | "SWITCH" | "CASE" | "DEFAULT" | "THROW" | "TRY" | "CATCH"
        | "FINALLY" | "TYPEOF" | "VOID" | "IMPORT" | "EXPORT" | "FROM" | "AS" | "OF" | "ASYNC"
        | "AWAIT" => TOK_IDENT,
        _ => TOK_PUNCT,
    }
}

pub(super) fn map_terminal(
    terminal_ids: &HashMap<String, u16>,
    token: LosslessToken,
    source: &str,
) -> Option<u16> {
    let text = token.text(source);
    let terminal_name = match token.kind {
        TOK_IDENT => match text {
            "true" => "TRUE",
            "false" => "FALSE",
            "null" => "NULL",
            "this" => "THIS",
            "var" => "VAR",
            "let" => "LET",
            "const" => "CONST",
            "function" => "FUNCTION",
            "return" => "RETURN",
            "if" => "IF",
            "else" => "ELSE",
            "while" => "WHILE",
            "class" => "CLASS",
            "extends" => "EXTENDS",
            "new" => "NEW",
            "for" => "FOR",
            "do" => "DO",
            "break" => "BREAK",
            "continue" => "CONTINUE",
            "switch" => "SWITCH",
            "case" => "CASE",
            "default" => "DEFAULT",
            "throw" => "THROW",
            "try" => "TRY",
            "catch" => "CATCH",
            "finally" => "FINALLY",
            "typeof" => "TYPEOF",
            "void" => "VOID",
            "import" => "IMPORT",
            "export" => "EXPORT",
            "from" => "FROM",
            "as" => "AS",
            "of" => "OF",
            "async" => "ASYNC",
            "await" => "AWAIT",
            _ => "IDENT",
        },
        TOK_NUMBER => "NUMBER",
        TOK_STRING => "STRING",
        TOK_TEMPLATE => {
            let text = token.text(source);
            if text.starts_with('`') && text.ends_with("${") {
                "TEMPLATE_HEAD"
            } else if text.starts_with('}') && text.ends_with("${") {
                "TEMPLATE_MIDDLE"
            } else if text.starts_with('}') && text.ends_with('`') {
                "TEMPLATE_TAIL"
            } else {
                "TEMPLATE"
            }
        }
        TOK_REGEX => "REGEX",
        TOK_PUNCT => match text {
            "(" => "LPAREN",
            ")" => "RPAREN",
            "{" => "LBRACE",
            "}" => "RBRACE",
            "[" => "LBRACKET",
            "]" => "RBRACKET",
            ";" => "SEMI",
            "," => "COMMA",
            "." => "DOT",
            ":" => "COLON",
            "..." => "ELLIPSIS",
            "=" => "ASSIGN",
            "+=" => "PLUS_ASSIGN",
            "-=" => "MINUS_ASSIGN",
            "*=" => "STAR_ASSIGN",
            "/=" => "SLASH_ASSIGN",
            "%=" => "PERCENT_ASSIGN",
            "++" => "INC",
            "--" => "DEC",
            "?" => "QUESTION",
            "=>" => "ARROW",
            "+" => "PLUS",
            "-" => "MINUS",
            "*" => "STAR",
            "/" => "SLASH",
            "%" => "PERCENT",
            "!" => "BANG",
            "==" | "===" => "EQ",
            "!=" | "!==" => "NEQ",
            "<" => "LT",
            ">" => "GT",
            "<=" => "LE",
            ">=" => "GE",
            "&&" => "AND_AND",
            "||" => "OR_OR",
            _ => return None,
        },
        _ => return None,
    };
    terminal_ids.get(terminal_name).copied()
}

pub(super) fn fallback_terminal(
    terminal_ids: &HashMap<String, u16>,
    token: LosslessToken,
) -> Option<u16> {
    let name = match token.kind {
        TOK_NUMBER => "NUMBER",
        TOK_STRING | TOK_TEMPLATE | TOK_REGEX | TOK_JSX => "STRING",
        _ => "IDENT",
    };
    terminal_ids.get(name).copied()
}
