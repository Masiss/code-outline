//! Lightweight return-statement facts attributed to callable declarations.

use crate::application::relationship::types::{
    ReturnExprFact, ReturnExprKind, ReturnFact, ReturnValue, TypeKind,
};
use crate::application::types::{AppSymbolKind, ByteRange};
use crate::language::Language;

use super::super::token::{Token, TokenKind, TokenSlice};
use crate::application::relationship::types::RelationshipDeclaration;

const MAX_RETURN_FACTS: usize = 1024;

pub(super) fn collect_returns(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    declarations: &[RelationshipDeclaration],
    nested_ranges: &[ByteRange],
) -> (Vec<ReturnFact>, Vec<ReturnExprFact>, bool) {
    let mut functions: Vec<(usize, ByteRange)> = declarations
        .iter()
        .enumerate()
        .filter(|(_, declaration)| declaration.kind == AppSymbolKind::Function)
        .map(|(index, declaration)| (index, declaration.range))
        .collect();
    functions.sort_by_key(|(_, range)| range.start);
    let mut returns = Vec::new();
    let mut expressions = Vec::new();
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
        let candidate = functions.partition_point(|(_, range)| range.start <= token.start);
        let Some((declaration, _)) = functions[..candidate]
            .iter()
            .rev()
            .find(|(_, range)| range.start <= token.start && range.end >= token.end)
        else {
            continue;
        };
        if returns.len() >= MAX_RETURN_FACTS {
            truncated = true;
            break;
        }
        let value = return_value(source, language, tokens, index);
        let range = ByteRange {
            start: token.start,
            end: token.end,
        };
        let declaration_id = u32::try_from(*declaration).unwrap_or(u32::MAX);
        if matches!(value, ReturnValue::Value(TypeKind::Unknown))
            && let Some(expr) =
                return_expression(source, language, tokens, index, declaration_id, range)
        {
            expressions.push(expr);
        }
        returns.push(ReturnFact {
            declaration: declaration_id,
            range,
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
    expressions.sort_by_key(|expr| (expr.declaration, expr.range.start));
    (returns, expressions, truncated)
}

fn return_value(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    index: usize,
) -> ReturnValue {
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
    tokens: TokenSlice<'_>,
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
    tokens: TokenSlice<'_>,
    range: ByteRange,
) -> Option<(Token, ReturnValue)> {
    let inside: Vec<(usize, Token)> = tokens
        .iter()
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

fn previous_index(tokens: TokenSlice<'_>, target: Token) -> usize {
    tokens
        .iter()
        .position(|token| token.start == target.start && token.end == target.end)
        .unwrap_or(tokens.len())
}

fn is_js_like(language: Language) -> bool {
    matches!(
        language,
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
    )
}

fn is_terminator_after_expression(
    tokens: TokenSlice<'_>,
    source: &str,
    language: Language,
    index: usize,
) -> bool {
    let Some(next) = tokens.get(index) else {
        return true;
    };
    if next.kind == TokenKind::Punct && matches!(next.text(source), ";" | "}" | ")" | ",") {
        return true;
    }
    if next.has_line_break_before()
        && (language == Language::Python || is_js_like(language) || language == Language::Go)
    {
        return true;
    }
    false
}

fn return_expression(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    return_index: usize,
    declaration: u32,
    range: ByteRange,
) -> Option<ReturnExprFact> {
    let first_index = return_index + 1;
    let first = tokens.get(first_index)?;
    if first.kind != TokenKind::Ident {
        return None;
    }
    let first_word = first.text(source);
    if matches!(
        first_word,
        "true"
            | "false"
            | "True"
            | "False"
            | "null"
            | "None"
            | "undefined"
            | "not"
            | "await"
            | "new"
            | "yield"
    ) {
        return None;
    }
    let mut chain_indices = vec![first_index];
    let mut cursor = first_index;
    loop {
        let separator = tokens.get(cursor + 1);
        let next_ident = tokens.get(cursor + 2);
        if separator.is_some_and(|token| {
            token.kind == TokenKind::Punct && matches!(token.text(source), "." | "::")
        }) && next_ident.is_some_and(|token| token.kind == TokenKind::Ident)
        {
            cursor += 2;
            chain_indices.push(cursor);
        } else {
            break;
        }
    }
    let last_index = *chain_indices.last()?;
    let last_token = tokens.at(last_index);
    let after = tokens.get(last_index + 1);
    let is_call =
        after.is_some_and(|token| token.kind == TokenKind::Punct && token.text(source) == "(");
    if is_call {
        let open_index = last_index + 1;
        let (argument_count, argument_literals, _) =
            super::args::call_argument_shape(tokens, source, open_index, language)?;
        let mut end = last_token.end;
        let mut close_index = None;
        let mut depth = 0usize;
        for (offset, token) in tokens.iter().enumerate().skip(open_index) {
            if token.kind == TokenKind::Punct {
                match token.text(source) {
                    "(" => depth += 1,
                    ")" => {
                        depth = depth.saturating_sub(1);
                        end = token.end;
                        if depth == 0 {
                            close_index = Some(offset);
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }
        let close_index = close_index?;
        if !is_terminator_after_expression(tokens, source, language, close_index + 1) {
            return None;
        }
        let mut qualifier = Vec::new();
        for &chain_index in &chain_indices[..chain_indices.len().saturating_sub(1)] {
            qualifier.push(tokens.at(chain_index).text(source).to_owned());
        }
        return Some(ReturnExprFact {
            declaration,
            range,
            expression_range: ByteRange {
                start: first.start,
                end,
            },
            name: last_token.text(source).to_owned(),
            qualifier,
            kind: ReturnExprKind::Call,
            argument_count: Some(argument_count),
            argument_literals,
        });
    }
    if chain_indices.len() == 1
        && is_terminator_after_expression(tokens, source, language, last_index + 1)
    {
        return Some(ReturnExprFact {
            declaration,
            range,
            expression_range: ByteRange {
                start: first.start,
                end: first.end,
            },
            name: first_word.to_owned(),
            qualifier: Vec::new(),
            kind: ReturnExprKind::Identifier,
            argument_count: None,
            argument_literals: crate::application::relationship::types::ArgumentLiterals::empty(),
        });
    }
    None
}
