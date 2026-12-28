//! Post-pass annotation of local/parameter bindings with simple receiver type
//! names and nested JS/TS callable signatures.

use crate::application::relationship::types::{CallableSignature, DeclarationTypeFact};
use crate::application::types::AppSymbolKind;
use crate::language::Language;

use super::super::syntax::{is_keyword, is_primitive_type, parameter_shape_from_tokens};
use super::super::token::{TokenKind, TokenSlice};
use super::{RawBinding, RelationshipDeclaration};

mod variables;

pub(super) use variables::collect_variable_facts;

pub(super) fn token_index(tokens: TokenSlice<'_>, start: u32, end: u32) -> Option<usize> {
    let first = tokens.partition_point(|token| token.start < start);
    (first..tokens.len())
        .take_while(|&index| tokens.at(index).start == start)
        .find(|&index| tokens.at(index).end == end)
}

pub(super) fn annotate_bindings(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    bindings: &mut [RawBinding],
) {
    for binding in bindings {
        let Some(token_index) = token_index(tokens, binding.range.start, binding.range.end) else {
            continue;
        };
        if tokens.at(token_index).kind != TokenKind::Ident {
            continue;
        }
        binding.type_name = binding_type_name(source, language, tokens, token_index);
        binding.callable = binding_callable(source, language, tokens, token_index);
    }
}

fn is_builtin_type(word: &str) -> bool {
    is_primitive_type(word)
        || matches!(
            word,
            "string"
                | "String"
                | "str"
                | "number"
                | "Number"
                | "boolean"
                | "Boolean"
                | "bool"
                | "None"
                | "void"
                | "int"
                | "float"
                | "double"
                | "long"
                | "short"
                | "byte"
                | "char"
                | "auto"
                | "var"
        )
}

fn valid_type_name(word: &str, language: Language) -> bool {
    !word.is_empty()
        && !is_keyword(language, word)
        && !is_builtin_type(word)
        && word
            .chars()
            .next()
            .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_' || ch == '$')
}

fn matching(
    tokens: TokenSlice<'_>,
    source: &str,
    open_index: usize,
    open: &str,
    close: &str,
) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, token) in tokens.slice(open_index..).iter().enumerate() {
        let index = open_index + offset;
        if token.kind != TokenKind::Punct {
            continue;
        }
        match token.text(source) {
            text if text == open => depth += 1,
            text if text == close => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

fn binding_type_name(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    index: usize,
) -> Option<String> {
    let next = tokens.get(index + 1);
    if matches!(
        language,
        Language::TypeScript | Language::Vue | Language::Svelte | Language::Python | Language::Rust
    ) && next.is_some_and(|token| token.kind == TokenKind::Punct && token.text(source) == ":")
    {
        return colon_type_name(source, language, tokens, index + 2);
    }
    if matches!(
        language,
        Language::Java | Language::CSharp | Language::C | Language::Cpp
    ) {
        let mut previous_index = index.checked_sub(1);
        while let Some(previous) = previous_index.and_then(|idx| tokens.get(idx))
            && previous.kind == TokenKind::Punct
            && matches!(previous.text(source), "*" | "&")
        {
            previous_index = previous_index.and_then(|idx| idx.checked_sub(1));
        }
        if let Some(previous) = previous_index.and_then(|idx| tokens.get(idx))
            && previous.kind == TokenKind::Ident
        {
            let word = previous.text(source);
            if valid_type_name(word, language) {
                let before = previous_index.and_then(|idx| tokens.get(idx.wrapping_sub(1)));
                let simple = before.is_none_or(|token| {
                    !(token.kind == TokenKind::Punct
                        && matches!(token.text(source), ":" | "." | "*" | "&" | "<" | ">"))
                });
                if simple {
                    return Some(word.to_owned());
                }
            }
        }
    }
    if language == Language::Go {
        let mut cursor = index + 1;
        while let Some(token) = tokens.get(cursor)
            && token.kind == TokenKind::Punct
            && matches!(token.text(source), "*" | "[" | "]")
        {
            cursor += 1;
        }
        if let Some(next) = tokens.get(cursor)
            && next.kind == TokenKind::Ident
        {
            let word = next.text(source);
            if valid_type_name(word, language) {
                if tokens.get(cursor + 1).is_some_and(|token| {
                    token.kind == TokenKind::Punct && token.text(source) == "."
                }) && let Some(qualified) = tokens.get(cursor + 2)
                    && qualified.kind == TokenKind::Ident
                    && valid_type_name(qualified.text(source), language)
                {
                    return Some(qualified.text(source).to_owned());
                }
                return Some(word.to_owned());
            }
        }
    }
    infer_initializer_type(source, language, tokens, index)
}

fn colon_type_name(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    type_index: usize,
) -> Option<String> {
    let mut type_index = type_index;
    while let Some(token) = tokens.get(type_index) {
        let text = token.text(source);
        let prefix = token.kind == TokenKind::Punct && matches!(text, "&" | "*" | "?")
            || (token.kind == TokenKind::Ident && matches!(text, "mut" | "dyn" | "impl" | "const"))
            || (language == Language::Rust && text.starts_with('\''));
        if !prefix {
            break;
        }
        type_index += 1;
    }
    let type_token = tokens.get(type_index)?;
    if type_token.kind != TokenKind::Ident {
        return None;
    }
    let word = type_token.text(source);
    if !valid_type_name(word, language) {
        return None;
    }
    let after = tokens.get(type_index + 1);
    if after.is_some_and(|token| {
        token.kind == TokenKind::Punct
            && matches!(token.text(source), "|" | "&" | "<" | "[" | "?" | "." | ":")
    }) {
        return None;
    }
    Some(word.to_owned())
}

fn infer_initializer_type(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    index: usize,
) -> Option<String> {
    if !matches!(
        language,
        Language::JavaScript
            | Language::TypeScript
            | Language::Vue
            | Language::Svelte
            | Language::Python
            | Language::Rust
            | Language::Go
            | Language::Java
            | Language::CSharp
    ) {
        return None;
    }
    let mut cursor = index + 1;
    // Find `=` or `:=` before an expression/statement boundary.
    loop {
        let token = tokens.get(cursor)?;
        if token.kind == TokenKind::Punct {
            match token.text(source) {
                "=" => {
                    cursor += 1;
                    break;
                }
                ":" if language == Language::Go
                    && tokens.get(cursor + 1).is_some_and(|next| {
                        next.kind == TokenKind::Punct && next.text(source) == "="
                    }) =>
                {
                    cursor += 2;
                    break;
                }
                ":=" => {
                    cursor += 1;
                    break;
                }
                ";" | ")" | "{" => return None,
                _ => {}
            }
        }
        if token.has_line_break_before()
            && matches!(
                language,
                Language::Python | Language::JavaScript | Language::TypeScript
            )
        {
            return None;
        }
        cursor += 1;
    }
    let first = tokens.get(cursor)?;
    let mut type_token = first;
    let mut next_cursor = cursor + 1;
    if (first.kind == TokenKind::Ident && first.text(source) == "new")
        || (language == Language::Go && first.kind == TokenKind::Punct && first.text(source) == "&")
    {
        type_token = tokens.get(cursor + 1)?;
        next_cursor = cursor + 2;
    }
    if type_token.kind != TokenKind::Ident {
        return None;
    }
    let word = type_token.text(source);
    if !valid_type_name(word, language) {
        return None;
    }
    let after = tokens.get(next_cursor)?;
    let confirms = match language {
        Language::JavaScript
        | Language::TypeScript
        | Language::Vue
        | Language::Svelte
        | Language::Python
        | Language::Java
        | Language::CSharp => after.kind == TokenKind::Punct && after.text(source) == "(",
        Language::Rust => {
            after.kind == TokenKind::Punct && matches!(after.text(source), "::" | "{")
        }
        Language::Go => after.kind == TokenKind::Punct && after.text(source) == "{",
        _ => false,
    };
    if !confirms {
        return None;
    }
    Some(word.to_owned())
}

fn binding_callable(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    index: usize,
) -> Option<CallableSignature> {
    if !matches!(
        language,
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
    ) {
        return None;
    }
    if let Some(previous) = tokens.get(index.wrapping_sub(1))
        && previous.kind == TokenKind::Ident
        && previous.text(source) == "function"
    {
        return function_signature_after(source, language, tokens, index + 1);
    }
    let mut cursor = index + 1;
    let equals = tokens.get(cursor)?;
    if !(equals.kind == TokenKind::Punct && equals.text(source) == "=") {
        return None;
    }
    cursor += 1;
    if tokens
        .get(cursor)
        .is_some_and(|token| token.kind == TokenKind::Ident && token.text(source) == "async")
    {
        cursor += 1;
    }
    let first = tokens.get(cursor)?;
    if first.kind == TokenKind::Ident && first.text(source) == "function" {
        cursor += 1;
        if tokens
            .get(cursor)
            .is_some_and(|token| token.kind == TokenKind::Ident && token.text(source) != "(")
        {
            cursor += 1;
        }
        return function_signature_after(source, language, tokens, cursor);
    }
    if first.kind == TokenKind::Punct && first.text(source) == "(" {
        let close = matching(tokens, source, cursor, "(", ")")?;
        let mut arrow_cursor = close + 1;
        if tokens
            .get(arrow_cursor)
            .is_some_and(|token| token.kind == TokenKind::Punct && token.text(source) == ":")
        {
            arrow_cursor += 1;
            while let Some(token) = tokens.get(arrow_cursor) {
                if token.kind == TokenKind::Punct && token.text(source) == "=>" {
                    break;
                }
                if token.kind == TokenKind::Punct && matches!(token.text(source), ";" | "{") {
                    return None;
                }
                arrow_cursor += 1;
            }
        }
        let arrow = tokens.get(arrow_cursor)?;
        if !(arrow.kind == TokenKind::Punct && arrow.text(source) == "=>") {
            return None;
        }
        return parameter_shape_from_tokens(source, language, tokens, cursor, close, false);
    }
    if first.kind == TokenKind::Ident {
        let arrow = tokens.get(cursor + 1)?;
        if arrow.kind == TokenKind::Punct && arrow.text(source) == "=>" {
            return Some(CallableSignature {
                min_args: 1,
                max_args: 1,
                param_count: 1,
                variadic: false,
            });
        }
    }
    None
}

fn function_signature_after(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    cursor: usize,
) -> Option<CallableSignature> {
    let mut open_cursor = cursor;
    while let Some(token) = tokens.get(open_cursor) {
        if token.kind == TokenKind::Punct && token.text(source) == "(" {
            break;
        }
        if token.kind == TokenKind::Punct && matches!(token.text(source), "{" | ";") {
            return None;
        }
        open_cursor += 1;
    }
    let open = tokens.get(open_cursor)?;
    let close = matching(tokens, source, open_cursor, "(", ")")?;
    let _ = open;
    parameter_shape_from_tokens(source, language, tokens, open_cursor, close, false)
}

pub(super) fn annotate_declarations(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    declarations: &[RelationshipDeclaration],
) -> Vec<DeclarationTypeFact> {
    let mut facts = Vec::new();
    for (declaration_index, declaration) in declarations.iter().enumerate() {
        if declaration.kind != AppSymbolKind::Value {
            continue;
        }
        let Some(token_index) = token_index(
            tokens,
            declaration.name_range.start,
            declaration.name_range.end,
        ) else {
            continue;
        };
        if tokens.at(token_index).kind != TokenKind::Ident {
            continue;
        }
        if let Some(type_name) = binding_type_name(source, language, tokens, token_index) {
            facts.push(DeclarationTypeFact {
                declaration: u32::try_from(declaration_index).unwrap_or(u32::MAX),
                type_name,
            });
        }
    }
    facts
}
