//! Call-argument count scanning for relationship usages.

use crate::language::Language;

use super::super::token::{Token, TokenKind};

pub(super) fn call_argument_count(
    tokens: &[Token],
    source: &str,
    open_index: usize,
    language: Language,
) -> Option<u16> {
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
    for token in tokens.iter().skip(open_index + 1) {
        if token.kind == TokenKind::Punct {
            let text = token.text(source);
            match text {
                "(" => {
                    round += 1;
                    has_token = true;
                }
                ")" => {
                    if round == 0 && square == 0 && curly == 0 {
                        if has_token {
                            count = count.saturating_add(1);
                        }
                        return Some(count);
                    }
                    round = round.saturating_sub(1);
                    has_token = true;
                }
                "[" => {
                    square += 1;
                    has_token = true;
                }
                "]" => {
                    square = square.saturating_sub(1);
                    has_token = true;
                }
                "{" => {
                    curly += 1;
                    has_token = true;
                }
                "}" => {
                    curly = curly.saturating_sub(1);
                    has_token = true;
                }
                "," if round == 0 && square == 0 && curly == 0 => {
                    if has_token {
                        count = count.saturating_add(1);
                        has_token = false;
                    }
                }
                ".." if js_like && round == 0 && square == 0 && curly == 0 => {
                    return None;
                }
                "*" if language == Language::Python && round == 0 && square == 0 && curly == 0 => {
                    return None;
                }
                _ => has_token = true,
            }
        } else {
            has_token = true;
        }
    }
    None
}
