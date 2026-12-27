//! Parameter-list extraction from declaration signatures.

use crate::application::relationship::decl_ref::DeclarationRef;
use crate::language::Language;

use super::super::token::{Token, TokenKind, TokenSlice, tokenize};
use super::is_keyword;

pub(crate) fn collect_param_names(
    signature: &str,
    base: u32,
    language: Language,
    tokens: TokenSlice<'_>,
    names: &mut Vec<(u32, u32)>,
) {
    if tokens.is_empty() {
        return;
    }
    let push_token = |token: Token, names: &mut Vec<(u32, u32)>| {
        names.push((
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
            push_token(token, names);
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
        if let Some(token) = tokens
            .slice(..end)
            .iter()
            .filter(|token| {
                token.kind == TokenKind::Ident && !is_keyword(language, token.text(signature))
            })
            .last()
        {
            push_token(token, names);
        }
        return;
    }
    if language == Language::Rust {
        let mut depth = 0usize;
        let mut index = 0usize;
        while index < tokens.len() {
            let token = tokens.at(index);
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
        for token in tokens.iter() {
            if token.kind == TokenKind::Ident && !is_keyword(language, token.text(signature)) {
                push_token(token, names);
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
        let token = tokens.at(index);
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

fn find_parameter_bounds(
    source: &str,
    tokens: TokenSlice<'_>,
    name_end: u32,
) -> Option<(usize, usize)> {
    let open = tokens.iter().position(|token| {
        token.kind == TokenKind::Punct && token.text(source) == "(" && token.start >= name_end
    })?;
    let mut depth = 0usize;
    for (offset, token) in tokens.iter().enumerate().skip(open) {
        if token.kind == TokenKind::Punct {
            match token.text(source) {
                "(" => depth += 1,
                ")" => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return Some((open, offset));
                    }
                }
                _ => {}
            }
        }
    }
    None
}

pub(in crate::application::relationship) fn parameter_bounds_in_signature(
    source: &str,
    tokens: TokenSlice<'_>,
    signature_start: u32,
    signature_end: u32,
    name_end: u32,
) -> Option<(usize, usize)> {
    let bytes = source.as_bytes();
    if !bytes
        .get(name_end as usize..signature_end as usize)
        .is_some_and(|slice| slice.contains(&b'('))
    {
        return None;
    }
    let start = tokens.partition_point(|token| token.end <= signature_start);
    let end = tokens.partition_point(|token| token.start < signature_end);
    let slice = tokens.slice(start..end);
    let (open, close) = find_parameter_bounds(source, slice, name_end)?;
    Some((start + open, start + close))
}

fn declaration_parameter_bounds<D: DeclarationRef + ?Sized>(
    source: &str,
    tokens: TokenSlice<'_>,
    declaration: &D,
) -> Option<(usize, usize)> {
    parameter_bounds_in_signature(
        source,
        tokens,
        declaration.signature_range().start,
        declaration.signature_range().end,
        declaration.name_range().end,
    )
}

pub(in crate::application::relationship) fn parameter_names_for_declaration_into<
    D: DeclarationRef + ?Sized,
>(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    declaration: &D,
    names: &mut Vec<(u32, u32)>,
) {
    names.clear();
    let bytes = source.as_bytes();
    if !bytes
        .get(declaration.name_range().end as usize..declaration.signature_range().end as usize)
        .is_some_and(|slice| slice.contains(&b'('))
    {
        return;
    }
    let Some((open, close)) = declaration_parameter_bounds(source, tokens, declaration) else {
        return;
    };
    parameter_names_from_tokens_into(source, language, tokens, open, close, names);
}

pub(in crate::application::relationship) fn parameter_names_for_declaration_in_range_into<
    D: DeclarationRef + ?Sized,
>(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    declaration: &D,
    range_start: usize,
    range_end: usize,
    names: &mut Vec<(u32, u32)>,
) {
    names.clear();
    let bytes = source.as_bytes();
    if !bytes
        .get(declaration.name_range().end as usize..declaration.signature_range().end as usize)
        .is_some_and(|slice| slice.contains(&b'('))
    {
        return;
    }
    let slice = tokens.slice(range_start..range_end);
    let Some((open, close)) = find_parameter_bounds(source, slice, declaration.name_range().end)
    else {
        return;
    };
    parameter_names_from_tokens_into(
        source,
        language,
        tokens,
        range_start + open,
        range_start + close,
        names,
    );
}

pub(in crate::application::relationship) fn parameter_shape_from_tokens(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    open: usize,
    close: usize,
    method_like: bool,
) -> Option<crate::application::relationship::types::CallableSignature> {
    if open >= close || close >= tokens.len() {
        return None;
    }
    let inside = tokens.slice(open + 1..close);
    let mut segments: Vec<TokenSlice<'_>> = Vec::new();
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
                    if segment_start < index {
                        segments.push(inside.slice(segment_start..index));
                    }
                    segment_start = index + 1;
                }
                _ => {}
            }
        }
    }
    if segment_start < inside.len() {
        segments.push(inside.slice(segment_start..));
    }
    let mut min_args = 0u16;
    let mut param_count = 0u16;
    let mut variadic = false;
    let c_void_parameter = matches!(language, Language::C | Language::Cpp)
        && segments.len() == 1
        && segments[0]
            .iter()
            .filter(|token| token.kind == TokenKind::Ident || token.kind == TokenKind::Punct)
            .map(|token| token.text(source))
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
            .map(|token| token.text(source))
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
    let (open, close) = find_parameter_bounds(signature, stream.view(), local_name_end)?;
    parameter_shape_from_tokens(signature, language, stream.view(), open, close, method_like)
}

pub(in crate::application::relationship) fn parameter_names_from_tokens(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    open: usize,
    close: usize,
) -> Vec<(u32, u32)> {
    let mut names = Vec::new();
    parameter_names_from_tokens_into(source, language, tokens, open, close, &mut names);
    names
}

pub(in crate::application::relationship) fn parameter_names_from_tokens_into(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    open: usize,
    close: usize,
    names: &mut Vec<(u32, u32)>,
) {
    names.clear();
    if open >= close || close >= tokens.len() {
        return;
    }
    let profile = match language {
        Language::Vue | Language::Svelte => Language::TypeScript,
        other => other,
    };
    let inside = tokens.slice(open + 1..close);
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
                        inside.slice(segment_start..index),
                        names,
                    );
                    segment_start = index + 1;
                }
                _ => {}
            }
        }
    }
    if segment_start < inside.len() {
        collect_param_names(source, 0, profile, inside.slice(segment_start..), names);
    }
    names.sort_by_key(|(start, _)| *start);
    names.dedup_by_key(|(start, _)| *start);
}

#[cfg(test)]
#[path = "params_tests.rs"]
mod tests;
