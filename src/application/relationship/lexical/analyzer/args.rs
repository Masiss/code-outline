//! Call-argument count scanning for relationship usages.

use crate::application::relationship::types::{ArgumentLiterals, TypeKind};
use crate::application::types::ByteRange;
use crate::language::Language;

use super::super::token::{Token, TokenKind};

pub(super) fn call_argument_shape(
    tokens: &[Token],
    source: &str,
    open_index: usize,
    language: Language,
) -> Option<(u16, ArgumentLiterals, Vec<ByteRange>)> {
    let open = tokens.get(open_index)?;
    if open.kind != TokenKind::Punct || open.text(source) != "(" {
        return None;
    }
    let js_like = matches!(
        language,
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
    );
    let mut round = 0usize;
    let mut square = 0usize;
    let mut curly = 0usize;
    let mut has_token = false;
    let mut count = 0u16;
    let mut literals = ArgumentLiterals::empty();
    let mut spans = Vec::new();
    let mut current: Vec<Token> = Vec::new();
    for token in tokens.iter().skip(open_index + 1) {
        if token.kind == TokenKind::Punct {
            let text = token.text(source);
            match text {
                ")" if round == 0 && square == 0 && curly == 0 => {
                    if has_token {
                        literals.set(
                            count as usize,
                            classify_argument(&current, source, language),
                        );
                        if let (Some(first), Some(last)) = (current.first(), current.last()) {
                            spans.push(ByteRange {
                                start: first.start,
                                end: last.end,
                            });
                        }
                        count = count.saturating_add(1);
                    }
                    return Some((count, literals, spans));
                }
                ")" => {
                    round = round.saturating_sub(1);
                    has_token = true;
                    current.push(*token);
                }
                "(" => {
                    round += 1;
                    has_token = true;
                    current.push(*token);
                }
                "]" => {
                    square = square.saturating_sub(1);
                    has_token = true;
                    current.push(*token);
                }
                "[" => {
                    square += 1;
                    has_token = true;
                    current.push(*token);
                }
                "}" => {
                    curly = curly.saturating_sub(1);
                    has_token = true;
                    current.push(*token);
                }
                "{" => {
                    curly += 1;
                    has_token = true;
                    current.push(*token);
                }
                "," if round == 0 && square == 0 && curly == 0 => {
                    if has_token {
                        literals.set(
                            count as usize,
                            classify_argument(&current, source, language),
                        );
                        if let (Some(first), Some(last)) = (current.first(), current.last()) {
                            spans.push(ByteRange {
                                start: first.start,
                                end: last.end,
                            });
                        }
                        count = count.saturating_add(1);
                        has_token = false;
                        current.clear();
                    }
                }
                ".." if js_like && round == 0 && square == 0 && curly == 0 => {
                    return None;
                }
                "*" if language == Language::Python && round == 0 && square == 0 && curly == 0 => {
                    return None;
                }
                _ => {
                    has_token = true;
                    current.push(*token);
                }
            }
        } else {
            has_token = true;
            current.push(*token);
        }
    }
    None
}

fn string_literal_kind(token: Token, source: &str, language: Language) -> TypeKind {
    let text = token.text(source);
    let char_quote = text.starts_with('\'') || (text.contains('\'') && !text.contains('"'));
    if char_quote {
        return match language {
            Language::Go => TypeKind::Number,
            Language::Python
            | Language::JavaScript
            | Language::TypeScript
            | Language::Vue
            | Language::Svelte => TypeKind::String,
            _ => TypeKind::Unknown,
        };
    }
    TypeKind::String
}

fn classify_argument(tokens: &[Token], source: &str, language: Language) -> TypeKind {
    if let [open, element, close] = tokens
        && open.kind == TokenKind::Punct
        && open.text(source) == "["
        && close.kind == TokenKind::Punct
        && close.text(source) == "]"
    {
        return TypeKind::array_of(classify_argument(&[*element], source, language));
    }
    if let [name, bang, open, element, close] = tokens
        && name.kind == TokenKind::Ident
        && name.text(source) == "vec"
        && bang.kind == TokenKind::Punct
        && bang.text(source) == "!"
        && open.kind == TokenKind::Punct
        && open.text(source) == "["
        && close.kind == TokenKind::Punct
        && close.text(source) == "]"
    {
        return TypeKind::array_of(classify_argument(&[*element], source, language));
    }
    match tokens {
        [token] if token.kind == TokenKind::String => string_literal_kind(*token, source, language),
        [token] if token.kind == TokenKind::Number => TypeKind::Number,
        [token] if token.kind == TokenKind::Ident => match token.text(source) {
            "true" | "false" | "True" | "False" => TypeKind::Bool,
            _ => TypeKind::Unknown,
        },
        [sign, number]
            if sign.kind == TokenKind::Punct
                && matches!(sign.text(source), "-" | "+")
                && number.kind == TokenKind::Number =>
        {
            TypeKind::Number
        }
        _ => TypeKind::Unknown,
    }
}
