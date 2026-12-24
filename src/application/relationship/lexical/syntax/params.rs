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
    let profile = match language {
        Language::Vue | Language::Svelte => Language::TypeScript,
        other => other,
    };
    let stream = tokenize(signature, profile);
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

pub(crate) fn parameter_shape(
    source: &str,
    language: Language,
    kind: crate::application::types::AppSymbolKind,
    name_range: crate::application::types::ByteRange,
    signature_range: crate::application::types::ByteRange,
    method_like: bool,
) -> Option<crate::application::relationship::types::CallableSignature> {
    if kind != crate::application::types::AppSymbolKind::Function {
        return None;
    }
    let signature_start = signature_range.start as usize;
    let signature_end = signature_range.end as usize;
    let signature = source.get(signature_start..signature_end)?;
    let local_name_end = name_range
        .end
        .saturating_sub(signature_range.start)
        .min(signature.len() as u32);
    let profile = match language {
        Language::Vue | Language::Svelte => Language::TypeScript,
        other => other,
    };
    let stream = tokenize(signature, profile);
    let tokens = &stream.tokens;
    let open = tokens.iter().position(|token| {
        token.kind == TokenKind::Punct
            && token.text(signature) == "("
            && token.start >= local_name_end
    })?;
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
    let close = close?;
    let inside = &tokens[open + 1..close];
    let mut segments: Vec<&[Token]> = Vec::new();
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
                    if segment_start < index {
                        segments.push(&inside[segment_start..index]);
                    }
                    segment_start = index + 1;
                }
                _ => {}
            }
        }
    }
    if segment_start < inside.len() {
        segments.push(&inside[segment_start..]);
    }
    let mut min_args = 0u16;
    let mut param_count = 0u16;
    let mut variadic = false;
    let c_void_parameter = matches!(language, Language::C | Language::Cpp)
        && segments.len() == 1
        && segments[0]
            .iter()
            .filter(|token| token.kind == TokenKind::Ident || token.kind == TokenKind::Punct)
            .map(|token| token.text(signature))
            .eq(["void"]);
    let c_unspecified = language == Language::C && segments.is_empty();
    if c_unspecified {
        variadic = true;
    }
    let mut first_param = true;
    for segment in segments {
        if segment.is_empty() || c_void_parameter {
            continue;
        }
        let is_first = first_param;
        first_param = false;
        let texts: Vec<&str> = segment
            .iter()
            .filter(|token| token.kind == TokenKind::Punct || token.kind == TokenKind::Ident)
            .map(|token| token.text(signature))
            .collect();
        let has_ident = segment.iter().any(|token| token.kind == TokenKind::Ident);
        if language == Language::Python
            && segment.len() == 1
            && matches!(texts.first().copied(), Some("*" | "/"))
        {
            continue;
        }
        if is_first
            && language == Language::Rust
            && texts.contains(&"self")
            && (method_like || texts.contains(&"&"))
        {
            continue;
        }
        if is_first
            && language == Language::Python
            && method_like
            && matches!(texts.first().copied(), Some("self" | "cls"))
        {
            continue;
        }
        if is_first
            && matches!(
                language,
                Language::TypeScript | Language::Vue | Language::Svelte
            )
            && texts.first().copied() == Some("this")
        {
            continue;
        }
        if is_first
            && matches!(language, Language::CSharp)
            && texts.first().copied() == Some("this")
            && method_like
        {
            continue;
        }
        let js_like = matches!(
            language,
            Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
        );
        let segment_variadic = match language {
            Language::Python => texts.contains(&"*"),
            Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte => {
                texts.contains(&"..")
            }
            Language::Go | Language::Java | Language::C | Language::Cpp => texts.contains(&".."),
            Language::CSharp => texts.contains(&"..") || texts.contains(&"params"),
            Language::Rust => false,
        };
        if segment_variadic && !has_ident && !js_like && language != Language::Python {
            // Bare C/C++ `...` contributes an unbounded tail, not a parameter.
            variadic = true;
            continue;
        }
        let optional = segment_variadic
            || texts.contains(&"=")
            || (matches!(
                language,
                Language::TypeScript | Language::Vue | Language::Svelte
            ) && texts.contains(&"?"));
        param_count = param_count.saturating_add(1);
        if !optional {
            min_args = min_args.saturating_add(1);
        }
        if segment_variadic {
            variadic = true;
        }
    }
    Some(crate::application::relationship::types::CallableSignature {
        min_args,
        max_args: if variadic { u16::MAX } else { param_count },
        param_count,
        variadic,
    })
}

pub(in crate::application::relationship) fn parameter_names_from_tokens(
    source: &str,
    language: Language,
    tokens: &[Token],
    open: usize,
    close: usize,
) -> Vec<(String, u32, u32)> {
    if open >= close || close >= tokens.len() {
        return Vec::new();
    }
    let profile = match language {
        Language::Vue | Language::Svelte => Language::TypeScript,
        other => other,
    };
    let inside = &tokens[open + 1..close];
    let mut names = Vec::new();
    let mut segment_start = 0usize;
    let mut round = 0usize;
    let mut square = 0usize;
    let mut curly = 0usize;
    let mut angle = 0usize;
    let track_angle = matches!(
        profile,
        Language::C
            | Language::Cpp
            | Language::Java
            | Language::CSharp
            | Language::Rust
            | Language::TypeScript
    );
    for (index, token) in inside.iter().enumerate() {
        if token.kind == TokenKind::Punct {
            match token.text(source) {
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
                        source,
                        0,
                        profile,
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
        collect_param_names(source, 0, profile, &inside[segment_start..], &mut names);
    }
    names.sort_by_key(|(_, start, _)| *start);
    names.dedup_by_key(|(_, start, _)| *start);
    names
}
