//! Call-argument count scanning for relationship usages.

use crate::application::relationship::types::{ArgumentLiterals, TypeKind};
use crate::application::types::ByteRange;
use crate::language::Language;

use super::super::token::{Token, TokenKind, TokenSlice};

pub(super) fn call_argument_shape(
    tokens: TokenSlice<'_>,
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
                            classify_argument(TokenSlice::Owned(&current), source, language),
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
                    current.push(token);
                }
                "(" => {
                    round += 1;
                    has_token = true;
                    current.push(token);
                }
                "]" => {
                    square = square.saturating_sub(1);
                    has_token = true;
                    current.push(token);
                }
                "[" => {
                    square += 1;
                    has_token = true;
                    current.push(token);
                }
                "}" => {
                    curly = curly.saturating_sub(1);
                    has_token = true;
                    current.push(token);
                }
                "{" => {
                    curly += 1;
                    has_token = true;
                    current.push(token);
                }
                "," if round == 0 && square == 0 && curly == 0 => {
                    if has_token {
                        literals.set(
                            count as usize,
                            classify_argument(TokenSlice::Owned(&current), source, language),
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
                    current.push(token);
                }
            }
        } else {
            has_token = true;
            current.push(token);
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

fn classify_argument(tokens: TokenSlice<'_>, source: &str, language: Language) -> TypeKind {
    if tokens.len() == 3 {
        let open = tokens.at(0);
        let element = tokens.at(1);
        let close = tokens.at(2);
        if open.kind == TokenKind::Punct
            && open.text(source) == "["
            && close.kind == TokenKind::Punct
            && close.text(source) == "]"
        {
            return TypeKind::array_of(classify_argument(
                TokenSlice::Owned(&[element]),
                source,
                language,
            ));
        }
    }
    if tokens.len() == 5 {
        let name = tokens.at(0);
        let bang = tokens.at(1);
        let open = tokens.at(2);
        let element = tokens.at(3);
        let close = tokens.at(4);
        if name.kind == TokenKind::Ident
            && name.text(source) == "vec"
            && bang.kind == TokenKind::Punct
            && bang.text(source) == "!"
            && open.kind == TokenKind::Punct
            && open.text(source) == "["
            && close.kind == TokenKind::Punct
            && close.text(source) == "]"
        {
            return TypeKind::array_of(classify_argument(
                TokenSlice::Owned(&[element]),
                source,
                language,
            ));
        }
    }
    if tokens.len() == 1 {
        let token = tokens.at(0);
        if token.kind == TokenKind::String {
            return string_literal_kind(token, source, language);
        }
        if token.kind == TokenKind::Number {
            return TypeKind::Number;
        }
        if token.kind == TokenKind::Ident {
            return match token.text(source) {
                "true" | "false" | "True" | "False" => TypeKind::Bool,
                _ => TypeKind::Unknown,
            };
        }
    }
    if tokens.len() == 2 {
        let sign = tokens.at(0);
        let number = tokens.at(1);
        if sign.kind == TokenKind::Punct
            && matches!(sign.text(source), "-" | "+")
            && number.kind == TokenKind::Number
        {
            return TypeKind::Number;
        }
    }
    TypeKind::Unknown
}
