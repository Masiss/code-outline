//! Parameter-list extraction from declaration signatures.

use crate::application::relationship::types::RelationshipDeclaration;
use crate::language::Language;

use super::super::token::{Token, TokenKind, tokenize};
use super::is_keyword;

pub(crate) fn parameter_names(
    source: &str,
    language: Language,
    declaration: &RelationshipDeclaration,
) -> Vec<(String, u32, u32)> {
    let signature_start = declaration.signature_range.start as usize;
    let signature_end = declaration.signature_range.end as usize;
    let signature = source.get(signature_start..signature_end);
    let Some(signature) = signature else {
        return Vec::new();
    };
    let local_name_end = declaration
        .name_range
        .end
        .saturating_sub(declaration.signature_range.start)
        .min(signature.len() as u32);
    let stream = tokenize(signature, language);
    let tokens = &stream.tokens;
    let open = tokens.iter().position(|token| {
        token.kind == TokenKind::Punct
            && token.text(signature) == "("
            && token.start >= local_name_end
    });
    let Some(open) = open else {
        return Vec::new();
    };
    let mut depth = 0usize;
    let mut close = None;
    for (offset, token) in tokens.iter().enumerate().skip(open) {
        if token.kind == TokenKind::Punct {
            match token.text(signature) {
                "(" => depth += 1,
                ")" => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        close = Some(offset);
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    let Some(close) = close else {
        return Vec::new();
    };
    let inside = &tokens[open + 1..close];
    let base = declaration.signature_range.start;
    let mut names = Vec::new();
    let mut segment_start = 0usize;
    let mut round = 0usize;
    let mut square = 0usize;
    let mut curly = 0usize;
    let mut angle = 0usize;
    let track_angle = matches!(
        language,
        Language::C
            | Language::Cpp
            | Language::Java
            | Language::CSharp
            | Language::Rust
            | Language::TypeScript
    );
    for (index, token) in inside.iter().enumerate() {
        if token.kind == TokenKind::Punct {
            match token.text(signature) {
                "(" => round += 1,
                ")" => round = round.saturating_sub(1),
                "[" => square += 1,
                "]" => square = square.saturating_sub(1),
                "{" => curly += 1,
                "}" => curly = curly.saturating_sub(1),
                "<" if track_angle => angle += 1,
                ">" if track_angle => angle = angle.saturating_sub(1),
                "," if round == 0 && square == 0 && curly == 0 && angle == 0 => {
                    collect_param_names(
                        signature,
                        base,
                        language,
                        &inside[segment_start..index],
                        &mut names,
                    );
                    segment_start = index + 1;
                }
                _ => {}
            }
        }
    }
    if segment_start < inside.len() {
        collect_param_names(
            signature,
            base,
            language,
            &inside[segment_start..],
            &mut names,
        );
    }
    names.sort_by_key(|(_, start, _)| *start);
    names.dedup_by_key(|(_, start, _)| *start);
    names
}

pub(crate) fn collect_param_names(
    signature: &str,
    base: u32,
    language: Language,
    tokens: &[Token],
    names: &mut Vec<(String, u32, u32)>,
) {
    if tokens.is_empty() {
        return;
    }
    let push_token = |token: Token, names: &mut Vec<(String, u32, u32)>| {
        let name = token.text(signature).to_owned();
        names.push((
            name,
            base.saturating_add(token.start),
            base.saturating_add(token.end),
        ));
    };
    let go = language == Language::Go;
    let c_like = matches!(
        language,
        Language::C | Language::Cpp | Language::Java | Language::CSharp
    );
    if go {
        if let Some(token) = tokens.iter().find(|token| {
            token.kind == TokenKind::Ident && !is_keyword(language, token.text(signature))
        }) {
            push_token(*token, names);
        }
        return;
    }
    if c_like {
        let mut end = tokens.len();
        let mut round = 0usize;
        let mut square = 0usize;
        let mut angle = 0usize;
        for (index, token) in tokens.iter().enumerate() {
            if token.kind == TokenKind::Punct {
                match token.text(signature) {
                    "=" if round == 0 && square == 0 && angle == 0 => {
                        end = index;
                        break;
                    }
                    "(" => round += 1,
                    ")" => round = round.saturating_sub(1),
                    "[" => {
                        if round == 0 && square == 0 {
                            end = end.min(index);
                        }
                        square += 1;
                    }
                    "]" => square = square.saturating_sub(1),
                    "<" => angle += 1,
                    ">" => angle = angle.saturating_sub(1),
                    _ => {}
                }
            }
        }
        if let Some(token) = tokens[..end].iter().rev().find(|token| {
            token.kind == TokenKind::Ident && !is_keyword(language, token.text(signature))
        }) {
            push_token(*token, names);
        }
        return;
    }
    if language == Language::Rust {
        let mut depth = 0usize;
        let mut index = 0usize;
        while index < tokens.len() {
            let token = tokens[index];
            if token.kind == TokenKind::Punct {
                let value = token.text(signature);
                match value {
                    ":" | "=" if depth == 0 => break,
                    "(" | "[" | "{" | "<" => depth += 1,
                    ")" | "]" | "}" | ">" => depth = depth.saturating_sub(1),
                    _ => {}
                }
                index += 1;
                continue;
            }
            if token.kind == TokenKind::Ident {
                let word = token.text(signature);
                if is_keyword(language, word) {
                    index += 1;
                    continue;
                }
                let next = tokens.get(index + 1);
                let next_is_open = next.is_some_and(|next| {
                    next.kind == TokenKind::Punct && matches!(next.text(signature), "(" | "{" | "<")
                });
                if next_is_open {
                    index += 1;
                    continue;
                }
                push_token(token, names);
            }
            index += 1;
        }
        return;
    }
    if language == Language::Python {
        for token in tokens {
            if token.kind == TokenKind::Ident && !is_keyword(language, token.text(signature)) {
                push_token(*token, names);
                break;
            }
        }
        return;
    }
    // JS/TS destructuring patterns and TypeScript type annotations.
    let mut depth = 0usize;
    let mut skip_until_comma_at: Option<usize> = None;
    let mut index = 0usize;
    while index < tokens.len() {
        let token = tokens[index];
        if let Some(skip_depth) = skip_until_comma_at {
            if token.kind == TokenKind::Punct {
                let value = token.text(signature);
                if value == "," && depth == skip_depth {
                    skip_until_comma_at = None;
                    index += 1;
                    continue;
                }
                match value {
                    "(" | "[" | "{" => depth += 1,
                    ")" | "]" | "}" => {
                        depth = depth.saturating_sub(1);
                        if depth < skip_depth {
                            skip_until_comma_at = None;
                        }
                    }
                    _ => {}
                }
            }
            index += 1;
            continue;
        }
        if token.kind == TokenKind::Punct {
            match token.text(signature) {
                "(" | "[" | "{" | "<" => depth += 1,
                ")" | "]" | "}" | ">" => depth = depth.saturating_sub(1),
                "=" => {
                    skip_until_comma_at = Some(depth);
                }
                ":" if depth == 0 => {
                    skip_until_comma_at = Some(depth);
                }
                _ => {}
            }
            index += 1;
            continue;
        }
        if token.kind == TokenKind::Ident && !is_keyword(language, token.text(signature)) {
            let next = tokens.get(index + 1);
            let followed_by_colon = next
                .is_some_and(|next| next.kind == TokenKind::Punct && next.text(signature) == ":");
            if followed_by_colon && depth > 0 {
                index += 2;
                continue;
            }
            push_token(token, names);
            if followed_by_colon {
                skip_until_comma_at = Some(depth);
            }
        }
        index += 1;
    }
}
