//! Conservative local-binding patterns for declarations and assignments.

use crate::language::Language;

use super::super::token::{TokenKind, TokenSlice};
use super::{
    BindingToken, binding_from_token, is_js_like, is_keyword, is_modifier, is_primitive_type,
};

pub(crate) fn js_declarator_names(
    tokens: TokenSlice<'_>,
    source: &str,
    start: usize,
) -> Vec<BindingToken> {
    let mut names = Vec::new();
    let mut cursor = start;
    let mut expecting_pattern = true;
    let mut round = 0usize;
    let mut square = 0usize;
    let mut curly = 0usize;
    while cursor < tokens.len() && names.len() < 64 {
        let token = tokens.at(cursor);
        if cursor > start
            && round == 0
            && square == 0
            && curly == 0
            && token.has_line_break_before()
        {
            break;
        }
        if token.kind == TokenKind::Punct {
            let value = token.text(source);
            match value {
                "(" => round += 1,
                ")" => round = round.saturating_sub(1),
                "[" => square += 1,
                "]" => square = square.saturating_sub(1),
                "{" => curly += 1,
                "}" => {
                    if curly == 0 {
                        break;
                    }
                    curly -= 1;
                }
                ";" if round == 0 && square == 0 && curly == 0 => break,
                "," if round == 0 && square == 0 && curly == 0 => {
                    expecting_pattern = true;
                    cursor += 1;
                    continue;
                }
                _ => {}
            }
            cursor += 1;
            continue;
        }
        if expecting_pattern
            && token.kind == TokenKind::Ident
            && !is_keyword(Language::JavaScript, token.text(source))
        {
            let next = tokens.get(cursor + 1);
            let followed_by_colon =
                next.is_some_and(|next| next.kind == TokenKind::Punct && next.text(source) == ":");
            if followed_by_colon && curly > 0 {
                cursor += 1;
                continue;
            }
            names.push(binding_from_token(cursor, token, source));
            if next.is_some_and(|next| next.kind == TokenKind::Punct && next.text(source) == "=")
                || (curly == 0 && square == 0 && round == 0)
            {
                expecting_pattern = false;
            }
        } else if expecting_pattern
            && token.kind == TokenKind::Ident
            && curly == 0
            && square == 0
            && round == 0
        {
            expecting_pattern = false;
        }
        cursor += 1;
    }
    names
}

pub(crate) fn rust_pattern_names(
    tokens: TokenSlice<'_>,
    source: &str,
    start: usize,
    stop_at_in: bool,
) -> Vec<BindingToken> {
    let mut names = Vec::new();
    let mut cursor = start;
    let mut depth = 0usize;
    while cursor < tokens.len() && names.len() < 64 {
        let token = tokens.at(cursor);
        if token.kind == TokenKind::Punct {
            let value = token.text(source);
            match value {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => depth = depth.saturating_sub(1),
                "=" | ":" if depth == 0 => break,
                ";" | "=>" | "|" if depth == 0 => break,
                _ => {}
            }
            cursor += 1;
            continue;
        }
        if token.kind == TokenKind::Ident {
            let word = token.text(source);
            if stop_at_in && word == "in" && depth == 0 {
                break;
            }
            if word == "mut" || is_keyword(Language::Rust, word) {
                cursor += 1;
                continue;
            }
            let previous_sep = cursor > start
                && tokens.at(cursor - 1).kind == TokenKind::Punct
                && tokens.at(cursor - 1).text(source) == "::";
            let next = tokens.get(cursor + 1);
            let next_sep =
                next.is_some_and(|next| next.kind == TokenKind::Punct && next.text(source) == "::");
            let next_brace =
                next.is_some_and(|next| next.kind == TokenKind::Punct && next.text(source) == "{");
            if !previous_sep
                && !next_sep
                && !next_brace
                && !word.chars().next().is_some_and(char::is_uppercase)
            {
                names.push(binding_from_token(cursor, token, source));
            }
        }
        cursor += 1;
    }
    names
}

pub(crate) fn python_for_names(
    tokens: TokenSlice<'_>,
    source: &str,
    start: usize,
) -> Vec<BindingToken> {
    let mut names = Vec::new();
    let mut cursor = start;
    let mut depth = 0usize;
    while cursor < tokens.len() && names.len() < 64 {
        let token = tokens.at(cursor);
        if token.kind == TokenKind::Punct {
            match token.text(source) {
                "(" | "[" => depth += 1,
                ")" | "]" => depth = depth.saturating_sub(1),
                _ => {}
            }
            cursor += 1;
            continue;
        }
        if token.kind == TokenKind::Ident {
            let word = token.text(source);
            if word == "in" && depth == 0 {
                break;
            }
            if !is_keyword(Language::Python, word) {
                names.push(binding_from_token(cursor, token, source));
            }
        }
        cursor += 1;
    }
    names
}

pub(crate) fn python_assignment_names(
    tokens: TokenSlice<'_>,
    source: &str,
    token_index: usize,
    allow_annotated: bool,
) -> Vec<BindingToken> {
    let token = tokens.at(token_index);
    if token.kind != TokenKind::Ident || is_keyword(Language::Python, token.text(source)) {
        return Vec::new();
    }
    let mut cursor = token_index;
    let mut round = 0usize;
    let mut square = 0usize;
    let mut candidate_tokens = Vec::new();
    let mut found_equal = false;
    while cursor < tokens.len() && cursor - token_index < 64 {
        let current = tokens.at(cursor);
        if cursor > token_index && round == 0 && square == 0 && current.has_line_break_before() {
            break;
        }
        if current.kind == TokenKind::Punct {
            let value = current.text(source);
            match value {
                "(" | "[" => {
                    round += usize::from(value == "(");
                    square += usize::from(value == "[");
                }
                ")" | "]" => {
                    round = round.saturating_sub(1);
                    square = square.saturating_sub(1);
                }
                ";" if round == 0 && square == 0 => break,
                "=" if round == 0 && square == 0 => {
                    found_equal = true;
                    break;
                }
                ":" if round == 0 && square == 0 => {
                    if !allow_annotated {
                        return Vec::new();
                    }
                    // Annotation: accept identifiers before ':'.
                    found_equal = true;
                    break;
                }
                "." | "::" | "=" => return Vec::new(),
                _ => {}
            }
            cursor += 1;
            continue;
        }
        if current.kind == TokenKind::Ident {
            if is_keyword(Language::Python, current.text(source)) {
                return Vec::new();
            }
            candidate_tokens.push(cursor);
        } else if current.kind == TokenKind::Number || current.kind == TokenKind::String {
            return Vec::new();
        }
        cursor += 1;
    }
    if !found_equal || candidate_tokens.is_empty() {
        return Vec::new();
    }
    candidate_tokens
        .into_iter()
        .map(|index| binding_from_token(index, tokens.at(index), source))
        .collect()
}

pub(crate) fn go_short_binding_names(
    tokens: TokenSlice<'_>,
    source: &str,
    start: usize,
) -> Option<Vec<BindingToken>> {
    let token = tokens.get(start)?;
    if token.kind != TokenKind::Ident || is_keyword(Language::Go, token.text(source)) {
        return None;
    }
    let mut names = vec![binding_from_token(start, token, source)];
    let mut cursor = start + 1;
    loop {
        let current = tokens.get(cursor)?;
        if current.kind == TokenKind::Punct && current.text(source) == ":=" {
            return Some(names);
        }
        if current.kind == TokenKind::Punct && current.text(source) == "," {
            let next = tokens.get(cursor + 1)?;
            if next.kind != TokenKind::Ident || is_keyword(Language::Go, next.text(source)) {
                return None;
            }
            names.push(binding_from_token(cursor + 1, next, source));
            cursor += 2;
            continue;
        }
        return None;
    }
}

pub(crate) fn go_var_names(
    tokens: TokenSlice<'_>,
    source: &str,
    start: usize,
) -> Vec<BindingToken> {
    let mut names = Vec::new();
    let mut cursor = start;
    let mut expect_name = true;
    while cursor < tokens.len() && names.len() < 64 {
        let token = tokens.at(cursor);
        if cursor > start && token.has_line_break_before() {
            break;
        }
        if expect_name {
            if token.kind == TokenKind::Ident && !is_keyword(Language::Go, token.text(source)) {
                names.push(binding_from_token(cursor, token, source));
                expect_name = false;
            } else {
                break;
            }
        } else if token.kind == TokenKind::Punct && token.text(source) == "," {
            expect_name = true;
        } else {
            break;
        }
        cursor += 1;
    }
    names
}

/// Return the token index of a local variable name in a C-family declaration
/// starting at `start`, or `None` when the statement is not a declaration.
pub(crate) fn c_like_decl_name(
    tokens: TokenSlice<'_>,
    source: &str,
    start: usize,
    language: Language,
) -> Option<usize> {
    let mut cursor = start;
    while cursor < tokens.len() {
        let token = tokens.at(cursor);
        if token.kind == TokenKind::Ident && is_modifier(token.text(source)) {
            cursor += 1;
            continue;
        }
        if token.kind == TokenKind::Ident
            && matches!(
                token.text(source),
                "struct" | "class" | "enum" | "union" | "typename"
            )
        {
            cursor += 1;
            continue;
        }
        break;
    }
    let first = tokens.get(cursor)?;
    if first.kind == TokenKind::Punct && matches!(first.text(source), "@" | "#") {
        return None;
    }
    let mut consumed_type = false;
    if first.kind == TokenKind::Ident {
        let first_word = first.text(source);
        if is_primitive_type(first_word) || !is_keyword(language, first_word) {
            consumed_type = true;
            cursor += 1;
            while cursor + 1 < tokens.len()
                && tokens.at(cursor).kind == TokenKind::Punct
                && matches!(tokens.at(cursor).text(source), "::" | ".")
                && tokens.at(cursor + 1).kind == TokenKind::Ident
            {
                cursor += 2;
            }
            if cursor < tokens.len()
                && tokens.at(cursor).kind == TokenKind::Ident
                && is_primitive_type(tokens.at(cursor).text(source))
                && matches!(first_word, "unsigned" | "signed")
            {
                consumed_type = true;
                cursor += 1;
            }
            if cursor < tokens.len()
                && tokens.at(cursor).kind == TokenKind::Punct
                && tokens.at(cursor).text(source) == "<"
            {
                let mut depth = 0usize;
                while cursor < tokens.len() {
                    if tokens.at(cursor).kind == TokenKind::Punct {
                        match tokens.at(cursor).text(source) {
                            "<" => depth += 1,
                            ">" => {
                                depth = depth.saturating_sub(1);
                                if depth == 0 {
                                    cursor += 1;
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    cursor += 1;
                }
            }
        }
    }
    if !consumed_type {
        return None;
    }
    while cursor < tokens.len()
        && tokens.at(cursor).kind == TokenKind::Punct
        && matches!(tokens.at(cursor).text(source), "*" | "&" | "?" | "&&")
    {
        cursor += 1;
    }
    while cursor + 1 < tokens.len()
        && tokens.at(cursor).kind == TokenKind::Punct
        && tokens.at(cursor).text(source) == "["
        && tokens.at(cursor + 1).kind == TokenKind::Punct
        && tokens.at(cursor + 1).text(source) == "]"
    {
        cursor += 2;
    }
    let name_token = tokens.get(cursor)?;
    if name_token.kind != TokenKind::Ident || is_keyword(language, name_token.text(source)) {
        return None;
    }
    let next = tokens.get(cursor + 1);
    let valid_follow = match next {
        None => true,
        Some(next) => {
            next.kind == TokenKind::Punct
                && matches!(next.text(source), "=" | ";" | "," | ")" | "[" | ":" | "{")
        }
    };
    valid_follow.then_some(cursor)
}

pub(crate) fn catch_binding_name(
    tokens: TokenSlice<'_>,
    source: &str,
    catch_index: usize,
    language: Language,
) -> Option<usize> {
    let mut cursor = catch_index + 1;
    while cursor < tokens.len()
        && !(tokens.at(cursor).kind == TokenKind::Punct && tokens.at(cursor).text(source) == "(")
    {
        cursor += 1;
    }
    if cursor >= tokens.len() {
        return None;
    }
    let open = cursor;
    let mut depth = 0usize;
    let mut close = open;
    while close < tokens.len() {
        if tokens.at(close).kind == TokenKind::Punct {
            match tokens.at(close).text(source) {
                "(" => depth += 1,
                ")" => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        break;
                    }
                }
                _ => {}
            }
        }
        close += 1;
    }
    let inside = tokens.slice(open + 1..close.min(tokens.len()));
    if is_js_like(language) {
        return inside
            .iter()
            .enumerate()
            .find(|(_, token)| {
                token.kind == TokenKind::Ident && !is_keyword(language, token.text(source))
            })
            .map(|(offset, _)| open + 1 + offset);
    }
    inside
        .iter()
        .enumerate()
        .filter(|(_, token)| {
            token.kind == TokenKind::Ident && !is_keyword(language, token.text(source))
        })
        .map(|(offset, _)| open + 1 + offset)
        .last()
}

pub(crate) fn js_brace_starts_function_body(
    tokens: TokenSlice<'_>,
    source: &str,
    brace_index: usize,
) -> bool {
    if brace_index == 0 {
        return false;
    }
    let previous = tokens.at(brace_index - 1);
    if previous.kind != TokenKind::Punct {
        return false;
    }
    match previous.text(source) {
        "=>" => return true,
        ")" => {}
        _ => return false,
    }
    let mut depth = 1usize;
    let mut cursor = brace_index - 1;
    let mut open = None;
    while cursor > 0 {
        cursor -= 1;
        let token = tokens.at(cursor);
        if token.kind != TokenKind::Punct {
            continue;
        }
        match token.text(source) {
            ")" => depth += 1,
            "(" => {
                depth -= 1;
                if depth == 0 {
                    open = Some(cursor);
                    break;
                }
            }
            _ => {}
        }
    }
    let Some(open) = open else {
        return false;
    };
    if open == 0 {
        return false;
    }
    let before = tokens.at(open - 1);
    if before.kind != TokenKind::Ident {
        return true;
    }
    let word = before.text(source);
    if matches!(word, "if" | "for" | "while" | "switch" | "catch" | "with") {
        return false;
    }
    if word == "await"
        && open >= 2
        && tokens.at(open - 2).kind == TokenKind::Ident
        && tokens.at(open - 2).text(source) == "for"
    {
        return false;
    }
    if word == "function" {
        return true;
    }
    if open >= 2
        && tokens.at(open - 2).kind == TokenKind::Ident
        && tokens.at(open - 2).text(source) == "function"
    {
        return true;
    }
    // Method/accessor definitions `name(...) {` are function scopes; calls
    // followed by a block are not valid expressions anyway.
    true
}
