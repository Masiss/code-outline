//! Statement-boundary and line-terminator scanning for brace languages.

use crate::language::Language;

use super::super::super::token::{TokenKind, TokenSlice};

fn is_punct(tokens: TokenSlice<'_>, source: &str, index: usize, text: &str) -> bool {
    tokens
        .get(index)
        .is_some_and(|token| token.kind == TokenKind::Punct && token.text(source) == text)
}

pub(super) fn is_line_terminator(
    tokens: TokenSlice<'_>,
    source: &str,
    language: Language,
    index: usize,
) -> bool {
    let Some(token) = tokens.get(index) else {
        return true;
    };
    if !token.has_line_break_before() {
        return false;
    }
    if matches!(
        language,
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
    ) {
        if index > 0 {
            let previous = tokens.at(index - 1);
            if previous.kind == TokenKind::Punct
                && matches!(
                    previous.text(source),
                    "." | ","
                        | "("
                        | "["
                        | "{"
                        | "="
                        | ":"
                        | "+"
                        | "-"
                        | "*"
                        | "/"
                        | "%"
                        | "&&"
                        | "||"
                        | "??"
                        | "|"
                        | "&"
                        | "<"
                        | ">"
                        | "=="
                        | "==="
                        | "=>"
                        | "?"
                        | "!"
                        | "~"
                )
            {
                return false;
            }
        }
        if token.kind == TokenKind::Punct
            && matches!(
                token.text(source),
                "." | ","
                    | ")"
                    | "]"
                    | "}"
                    | ";"
                    | "?"
                    | ":"
                    | "="
                    | "+"
                    | "-"
                    | "*"
                    | "/"
                    | "%"
                    | "&&"
                    | "||"
                    | "??"
                    | "|"
                    | "&"
                    | "<"
                    | ">"
                    | "=="
                    | "==="
            )
        {
            return false;
        }
        if token.kind == TokenKind::Ident
            && matches!(
                token.text(source),
                "else" | "catch" | "finally" | "extends" | "implements" | "from" | "as"
            )
        {
            return false;
        }
        return true;
    }
    if language == Language::Go {
        let previous = if index > 0 {
            tokens.at(index - 1)
        } else {
            token
        };
        if previous.kind == TokenKind::Punct
            && matches!(
                previous.text(source),
                "." | ","
                    | "("
                    | "["
                    | "{"
                    | "="
                    | "+"
                    | "-"
                    | "*"
                    | "/"
                    | "%"
                    | "&&"
                    | "||"
                    | "!"
                    | "<"
                    | ">"
                    | "=="
                    | "!="
                    | "<="
                    | ">="
            )
        {
            return false;
        }
        return true;
    }
    false
}

fn closing_brace_boundary(tokens: TokenSlice<'_>, source: &str, next: usize, end: usize) -> bool {
    if next < end && is_punct(tokens, source, next, ";") {
        return true;
    }
    let continuation = next < end
        && tokens.at(next).kind == TokenKind::Punct
        && matches!(
            tokens.at(next).text(source),
            "." | "(" | "[" | "?" | ":" | "," | ")" | "]" | ";"
        );
    let else_like = next < end
        && tokens.at(next).kind == TokenKind::Ident
        && matches!(
            tokens.at(next).text(source),
            "else" | "catch" | "finally" | "while"
        );
    !continuation && !else_like
}

pub(super) fn skip_statement(
    tokens: TokenSlice<'_>,
    source: &str,
    language: Language,
    start: usize,
    end: usize,
) -> usize {
    let (mut round, mut square, mut curly) = (0usize, 0usize, 0usize);
    let mut index = start;
    let mut consumed = false;
    while index < end {
        let token = tokens.at(index);
        if consumed
            && round == 0
            && square == 0
            && curly == 0
            && is_line_terminator(tokens, source, language, index)
        {
            return index;
        }
        consumed = true;
        if token.kind == TokenKind::Punct {
            match token.text(source) {
                "(" => round += 1,
                ")" => round = round.saturating_sub(1),
                "[" => square += 1,
                "]" => square = square.saturating_sub(1),
                "{" => curly += 1,
                "}" => {
                    if curly == 0 {
                        return index;
                    }
                    curly -= 1;
                    if curly == 0 && round == 0 && square == 0 {
                        let next = index + 1;
                        if next < end && is_punct(tokens, source, next, ";") {
                            return next + 1;
                        }
                        if closing_brace_boundary(tokens, source, next, end) {
                            return next;
                        }
                    }
                }
                ";" if round == 0 && square == 0 && curly == 0 => return index + 1,
                _ => {}
            }
        }
        index += 1;
    }
    end
}

pub(super) fn skip_return(
    tokens: TokenSlice<'_>,
    source: &str,
    language: Language,
    start: usize,
    end: usize,
) -> usize {
    let (mut round, mut square, mut curly) = (0usize, 0usize, 0usize);
    let mut index = start;
    let mut consumed = false;
    while index < end {
        let token = tokens.at(index);
        if consumed
            && round == 0
            && square == 0
            && curly == 0
            && is_line_terminator(tokens, source, language, index)
        {
            return index;
        }
        consumed = true;
        if token.kind == TokenKind::Punct {
            match token.text(source) {
                "(" => round += 1,
                ")" => round = round.saturating_sub(1),
                "[" => square += 1,
                "]" => square = square.saturating_sub(1),
                "{" => curly += 1,
                "}" => {
                    if curly == 0 {
                        return index;
                    }
                    curly -= 1;
                }
                ";" if round == 0 && square == 0 && curly == 0 => return index + 1,
                _ => {}
            }
        }
        index += 1;
    }
    end
}
