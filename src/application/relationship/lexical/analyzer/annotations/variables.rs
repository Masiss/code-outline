//! Variable type/initializer facts derived from simple annotations and
//! literal initializers.

use std::collections::HashMap;

use crate::application::relationship::types::{TypeKind, VariableFact};
use crate::application::types::AppSymbolKind;
use crate::language::Language;

use super::super::super::syntax::classify_type_word;
use super::super::super::token::{Token, TokenKind};
use super::super::{RawBinding, RelationshipDeclaration};

fn declared_info_for_token(
    source: &str,
    language: Language,
    tokens: &[Token],
    index: usize,
) -> (TypeKind, bool) {
    let next = tokens.get(index + 1);
    if matches!(
        language,
        Language::TypeScript | Language::Vue | Language::Svelte | Language::Python | Language::Rust
    ) && next.is_some_and(|token| token.kind == TokenKind::Punct && token.text(source) == ":")
    {
        let Some(type_token) = tokens.get(index + 2) else {
            return (TypeKind::Unknown, false);
        };
        if language == Language::Python
            && type_token.kind == TokenKind::Ident
            && type_token.text(source) == "Optional"
            && tokens
                .get(index + 3)
                .is_some_and(|token| token.kind == TokenKind::Punct && token.text(source) == "[")
            && let Some(inner) = tokens.get(index + 4)
            && inner.kind == TokenKind::Ident
        {
            return (classify_type_word(language, inner.text(source)), true);
        }
        if type_token.kind != TokenKind::Ident {
            return (TypeKind::Unknown, false);
        }
        let base = classify_type_word(language, type_token.text(source));
        let mut nullable = false;
        let mut cursor = index + 3;
        while let Some(token) = tokens.get(cursor) {
            if token.kind == TokenKind::Punct && token.text(source) == "|" {
                let Some(part) = tokens.get(cursor + 1) else {
                    break;
                };
                if part.kind == TokenKind::Ident
                    && matches!(part.text(source), "null" | "undefined" | "None")
                {
                    nullable = true;
                    cursor += 2;
                    continue;
                }
                return (TypeKind::Unknown, false);
            }
            if token.kind == TokenKind::Punct
                && matches!(token.text(source), "&" | "<" | "[" | "?" | ".")
            {
                return (TypeKind::Unknown, false);
            }
            break;
        }
        return (base, nullable);
    }
    if language == Language::Go {
        if let Some(type_token) = next
            && type_token.kind == TokenKind::Ident
        {
            return (classify_type_word(language, type_token.text(source)), false);
        }
        return (TypeKind::Unknown, false);
    }
    if matches!(
        language,
        Language::Java | Language::CSharp | Language::C | Language::Cpp
    ) && let Some(previous) = tokens.get(index.wrapping_sub(1))
        && previous.kind == TokenKind::Ident
    {
        let before = tokens.get(index.wrapping_sub(2));
        if before.is_none_or(|token| {
            !(token.kind == TokenKind::Punct
                && matches!(token.text(source), ":" | "." | "*" | "&" | "<" | ">"))
        }) {
            return (classify_type_word(language, previous.text(source)), false);
        }
    }
    (TypeKind::Unknown, false)
}

fn literal_kind(token: Token, source: &str, language: Language) -> TypeKind {
    match token.kind {
        TokenKind::String => {
            let text = token.text(source);
            let char_quote = text.starts_with('\'') || (text.contains('\'') && !text.contains('"'));
            if char_quote {
                match language {
                    Language::Go => TypeKind::Number,
                    Language::Python
                    | Language::JavaScript
                    | Language::TypeScript
                    | Language::Vue
                    | Language::Svelte => TypeKind::String,
                    _ => TypeKind::Unknown,
                }
            } else {
                TypeKind::String
            }
        }
        TokenKind::Number => TypeKind::Number,
        TokenKind::Ident => match token.text(source) {
            "true" | "false" | "True" | "False" => TypeKind::Bool,
            _ => TypeKind::Unknown,
        },
        _ => TypeKind::Unknown,
    }
}

fn initializer_for_token(
    source: &str,
    language: Language,
    tokens: &[Token],
    index: usize,
) -> Option<(crate::application::types::ByteRange, TypeKind)> {
    let mut cursor = index + 1;
    let mut depth = 0usize;
    while let Some(token) = tokens.get(cursor) {
        let mut value_cursor = None;
        if token.kind == TokenKind::Punct {
            let text = token.text(source);
            match text {
                "(" | "[" | "{" => depth += 1,
                ")" | "]" | "}" => {
                    if depth == 0 {
                        return None;
                    }
                    depth = depth.saturating_sub(1);
                }
                "=" if depth == 0 => value_cursor = Some(cursor + 1),
                ":=" if depth == 0 => value_cursor = Some(cursor + 1),
                ":" if depth == 0
                    && language == Language::Go
                    && tokens.get(cursor + 1).is_some_and(|next| {
                        next.kind == TokenKind::Punct && next.text(source) == "="
                    }) =>
                {
                    value_cursor = Some(cursor + 2);
                }
                ";" | "," if depth == 0 => return None,
                _ => {}
            }
        }
        if let Some(value_cursor) = value_cursor {
            let first = tokens.get(value_cursor)?;
            if first.kind == TokenKind::Punct
                && matches!(first.text(source), "-" | "+")
                && let Some(number) = tokens.get(value_cursor + 1)
                && number.kind == TokenKind::Number
            {
                return Some((
                    crate::application::types::ByteRange {
                        start: first.start,
                        end: number.end,
                    },
                    TypeKind::Number,
                ));
            }
            let kind = literal_kind(*first, source, language);
            if kind == TypeKind::Unknown {
                return None;
            }
            return Some((
                crate::application::types::ByteRange {
                    start: first.start,
                    end: first.end,
                },
                kind,
            ));
        }
        if depth == 0
            && token.has_line_break_before()
            && matches!(
                language,
                Language::Python
                    | Language::JavaScript
                    | Language::TypeScript
                    | Language::Vue
                    | Language::Svelte
                    | Language::Go
            )
        {
            return None;
        }
        cursor += 1;
    }
    None
}

pub(in crate::application::relationship) fn collect_variable_facts(
    source: &str,
    language: Language,
    tokens: &[Token],
    bindings: &[RawBinding],
    declarations: &[RelationshipDeclaration],
) -> Vec<VariableFact> {
    let index: HashMap<(u32, u32), usize> = tokens
        .iter()
        .enumerate()
        .map(|(position, token)| ((token.start, token.end), position))
        .collect();
    let mut facts = Vec::new();
    for (binding_index, binding) in bindings.iter().enumerate() {
        let Some(&token_index) = index.get(&(binding.range.start, binding.range.end)) else {
            continue;
        };
        let (declared_type, nullable) =
            declared_info_for_token(source, language, tokens, token_index);
        let (initializer_range, initializer_kind) =
            initializer_for_token(source, language, tokens, token_index)
                .map_or((None, TypeKind::Unknown), |(range, kind)| {
                    (Some(range), kind)
                });
        if !declared_type.is_concrete_value() && !initializer_kind.is_concrete_value() {
            continue;
        }
        facts.push(VariableFact {
            declaration: None,
            binding: Some(u32::try_from(binding_index).unwrap_or(u32::MAX)),
            name: binding.name.clone(),
            declared_type,
            initializer_range,
            initializer_kind,
            nullable,
        });
    }
    for (declaration_index, declaration) in declarations.iter().enumerate() {
        if declaration.kind != AppSymbolKind::Value {
            continue;
        }
        let Some(&token_index) =
            index.get(&(declaration.name_range.start, declaration.name_range.end))
        else {
            continue;
        };
        let (declared_type, nullable) =
            declared_info_for_token(source, language, tokens, token_index);
        let (initializer_range, initializer_kind) =
            initializer_for_token(source, language, tokens, token_index)
                .map_or((None, TypeKind::Unknown), |(range, kind)| {
                    (Some(range), kind)
                });
        if !declared_type.is_concrete_value() && !initializer_kind.is_concrete_value() {
            continue;
        }
        facts.push(VariableFact {
            declaration: Some(u32::try_from(declaration_index).unwrap_or(u32::MAX)),
            binding: None,
            name: declaration.name.clone(),
            declared_type,
            initializer_range,
            initializer_kind,
            nullable,
        });
    }
    facts
}
