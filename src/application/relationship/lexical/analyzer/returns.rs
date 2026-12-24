//! Lightweight return-statement facts attributed to callable declarations.

use crate::application::relationship::types::{ReturnFact, ReturnValue, TypeKind};
use crate::application::types::{AppSymbolKind, ByteRange};
use crate::language::Language;

use super::super::token::{Token, TokenKind};
use crate::application::relationship::types::RelationshipDeclaration;

const MAX_RETURN_FACTS: usize = 1024;

pub(super) fn collect_returns(
    source: &str,
    language: Language,
    tokens: &[Token],
    declarations: &[RelationshipDeclaration],
    nested_ranges: &[ByteRange],
) -> (Vec<ReturnFact>, bool) {
    let functions: Vec<(usize, ByteRange)> = declarations
        .iter()
        .enumerate()
        .filter(|(_, declaration)| declaration.kind == AppSymbolKind::Function)
        .map(|(index, declaration)| (index, declaration.range))
        .collect();
    let mut returns = Vec::new();
    let mut truncated = false;
    for (index, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::Ident || token.text(source) != "return" {
            continue;
        }
        if nested_ranges
            .iter()
            .any(|range| range.start <= token.start && range.end >= token.end)
        {
            continue;
        }
        let Some((declaration, _)) = functions
            .iter()
            .filter(|(_, range)| range.start <= token.start && range.end >= token.end)
            .min_by_key(|(_, range)| range.end.saturating_sub(range.start))
        else {
            continue;
        };
        if returns.len() >= MAX_RETURN_FACTS {
            truncated = true;
            break;
        }
        let value = return_value(source, language, tokens, index);
        returns.push(ReturnFact {
            declaration: u32::try_from(*declaration).unwrap_or(u32::MAX),
            range: ByteRange {
                start: token.start,
                end: token.end,
            },
            value,
        });
    }
    if language == Language::Rust && !truncated {
        for (declaration, range) in &functions {
            if returns
                .iter()
                .any(|fact| fact.declaration == u32::try_from(*declaration).unwrap_or(u32::MAX))
            {
                continue;
            }
            if let Some((token, value)) = rust_tail_return(source, language, tokens, *range) {
                if returns.len() >= MAX_RETURN_FACTS {
                    truncated = true;
                    break;
                }
                returns.push(ReturnFact {
                    declaration: u32::try_from(*declaration).unwrap_or(u32::MAX),
                    range: ByteRange {
                        start: token.start,
                        end: token.end,
                    },
                    value,
                });
            }
        }
    }
    (returns, truncated)
}

fn return_value(source: &str, language: Language, tokens: &[Token], index: usize) -> ReturnValue {
    let Some(next) = tokens.get(index + 1) else {
        return ReturnValue::Bare;
    };
    let js_like = matches!(
        language,
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
    );
    if next.has_line_break_before()
        && (language == Language::Python || js_like || language == Language::Go)
    {
        return ReturnValue::Bare;
    }
    if next.kind == TokenKind::Punct && matches!(next.text(source), ";" | "}" | ")") {
        return ReturnValue::Bare;
    }
    ReturnValue::Value(classify_return_token(source, language, tokens, index + 1))
}

fn classify_return_token(
    source: &str,
    language: Language,
    tokens: &[Token],
    index: usize,
) -> TypeKind {
    let Some(token) = tokens.get(index) else {
        return TypeKind::Unknown;
    };
    if token.kind == TokenKind::Punct && matches!(token.text(source), "-" | "+") {
        return tokens
            .get(index + 1)
            .filter(|next| next.kind == TokenKind::Number)
            .map_or(TypeKind::Unknown, |_| TypeKind::Number);
    }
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

fn rust_tail_return(
    source: &str,
    language: Language,
    tokens: &[Token],
    range: ByteRange,
) -> Option<(Token, ReturnValue)> {
    let inside: Vec<(usize, Token)> = tokens
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, token)| token.start >= range.start && token.end <= range.end)
        .collect();
    let (_, last) = inside.last().copied()?;
    if last.kind == TokenKind::Punct && last.text(source) == "}" {
        let (_, previous) = inside.get(inside.len().checked_sub(2)?).copied()?;
        if previous.kind == TokenKind::Punct && matches!(previous.text(source), ";" | "{") {
            return None;
        }
        if previous.kind == TokenKind::Punct && previous.text(source) == "}" {
            return Some((previous, ReturnValue::Value(TypeKind::Unknown)));
        }
        let value =
            classify_return_token(source, language, tokens, previous_index(tokens, previous));
        return Some((previous, ReturnValue::Value(value)));
    }
    None
}

fn previous_index(tokens: &[Token], target: Token) -> usize {
    tokens
        .iter()
        .position(|token| token.start == target.start && token.end == target.end)
        .unwrap_or(tokens.len())
}
