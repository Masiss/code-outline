//! Syntactic token views over generated declaration-subset trees.
//!
//! Some generated grammars model declaration headers as ordered token lists.
//! This helper flattens one subtree into lossless syntax tokens (trivia
//! filtered) with absolute spans so language-owned lowerings can locate
//! declaration names without duplicating tree traversal or trivia rules.

use crate::engine::facts::{DeclarationFact, DeclarationFactKind};
use crate::engine::schema::{LanguageSpec, TokenKindId};
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SyntaxToken<'a> {
    pub(crate) text: &'a str,
    pub(crate) span: Span,
    pub(crate) kind: TokenKindId,
    pub(crate) is_identifier: bool,
}

pub(crate) fn syntax_tokens<'a>(
    spec: &LanguageSpec,
    source: &'a str,
    node: &GreenNode,
    base: u32,
) -> Vec<SyntaxToken<'a>> {
    let mut out = Vec::new();
    let mut offset = base;
    collect(spec, source, node, &mut offset, &mut out);
    out
}

fn collect<'a>(
    spec: &LanguageSpec,
    source: &'a str,
    node: &GreenNode,
    offset: &mut u32,
    out: &mut Vec<SyntaxToken<'a>>,
) {
    for child in node.children.as_slice() {
        match child {
            GreenChild::Token(token) => {
                let start = *offset;
                let end = start.saturating_add(token.width);
                *offset = end;
                if token.is_trivia()
                    || spec.is_trivia_token(token.kind)
                    || token.is_missing()
                    || token.kind == crate::engine::schema::TOKEN_ERROR
                {
                    continue;
                }
                let Some(text) = source.get(start as usize..end as usize) else {
                    continue;
                };
                if text.is_empty() {
                    continue;
                }
                let is_identifier = spec.token_name(token.kind) == Some("ident");
                out.push(SyntaxToken {
                    text,
                    span: Span::new(start, end),
                    kind: token.kind,
                    is_identifier,
                });
            }
            GreenChild::Node { node: child, .. } => {
                collect(spec, source, child, offset, out);
            }
        }
    }
}

/// Last identifier-like token in `tokens` that appears at paren angle depth 0
/// and is not one of the supplied stop words.
pub(crate) fn last_identifier_before<'a>(
    tokens: &[SyntaxToken<'a>],
    stop_tokens: &[&str],
) -> Option<SyntaxToken<'a>> {
    let mut angle = 0i32;
    let mut bracket = 0i32;
    let mut paren = 0i32;
    let mut result = None;
    for token in tokens {
        match token.text {
            "<" => angle += 1,
            ">" => angle = (angle - 1).max(0),
            "[" => bracket += 1,
            "]" => bracket = (bracket - 1).max(0),
            "(" => paren += 1,
            ")" => paren = (paren - 1).max(0),
            _ => {}
        }
        if angle == 0
            && bracket == 0
            && paren == 0
            && token.is_identifier
            && !stop_tokens.contains(&token.text)
        {
            result = Some(*token);
        }
    }
    result
}

/// Find the identifier naming a callable before the first top-level `(`.
/// Handles generic method names (`name<T>(`) by skipping a trailing angle
/// group immediately before the opening parenthesis.
pub(crate) fn callable_name<'a>(header: &[SyntaxToken<'a>]) -> Option<SyntaxToken<'a>> {
    let mut angle = 0i32;
    let mut bracket = 0i32;
    let mut open_paren = None;
    for (index, token) in header.iter().enumerate() {
        match token.text {
            "<" => angle += 1,
            ">" => angle = (angle - 1).max(0),
            "[" => bracket += 1,
            "]" => bracket = (bracket - 1).max(0),
            "(" if angle == 0 && bracket == 0 => {
                open_paren = Some(index);
                break;
            }
            _ => {}
        }
    }
    let open = open_paren?;
    if header.get(open + 1).is_some_and(|token| token.text == "*") {
        let mut depth = 1i32;
        let mut close = None;
        for (index, token) in header.iter().enumerate().skip(open + 1) {
            match token.text {
                "(" => depth += 1,
                ")" => {
                    depth -= 1;
                    if depth == 0 {
                        close = Some(index);
                        break;
                    }
                }
                _ => {}
            }
        }
        if let Some(close) = close
            && let Some(name) = last_identifier_before(&header[open + 1..close], &[])
        {
            return Some(name);
        }
    }
    let mut end = open.checked_sub(1)?;
    if header[end].text == ">" {
        let mut depth = 0i32;
        loop {
            let token = header.get(end)?;
            match token.text {
                ">" => depth += 1,
                "<" => {
                    depth -= 1;
                    if depth == 0 {
                        end = end.checked_sub(1)?;
                        break;
                    }
                }
                _ => {}
            }
            end = end.checked_sub(1)?;
        }
    }
    let name = header.get(end)?;
    if name.is_identifier && !matches!(name.text, "if" | "for" | "while" | "switch" | "catch") {
        Some(*name)
    } else {
        None
    }
}

/// Header tokens before the first top-level `{` (body/initializer block).
pub(crate) fn header_before_body<'a>(tokens: &'a [SyntaxToken<'a>]) -> &'a [SyntaxToken<'a>] {
    let mut paren = 0i32;
    let mut bracket = 0i32;
    for (index, token) in tokens.iter().enumerate() {
        match token.text {
            "(" => paren += 1,
            ")" => paren = (paren - 1).max(0),
            "[" => bracket += 1,
            "]" => bracket = (bracket - 1).max(0),
            "{" if paren == 0 && bracket == 0 => return &tokens[..index],
            _ => {}
        }
    }
    tokens
}

/// End of a signature span: before a trailing `;`, otherwise the last syntax
/// token end (excludes trailing trivia).
pub(crate) fn signature_end(header: &[SyntaxToken<'_>], range_end: u32) -> u32 {
    match header.last() {
        Some(token) if token.text == ";" => token.span.start,
        Some(token) => token.span.end,
        None => range_end,
    }
}

/// Identifier token immediately after the first token whose text is one of
/// `keywords` (or the first identifier token when `keywords` is empty).
pub(crate) fn name_after_keyword<'a>(
    header: &[SyntaxToken<'a>],
    keywords: &[&str],
) -> Option<SyntaxToken<'a>> {
    if keywords.is_empty() {
        return header.iter().copied().find(|token| token.is_identifier);
    }
    let start = header
        .iter()
        .position(|token| keywords.contains(&token.text))?;
    header[start + 1..]
        .iter()
        .copied()
        .find(|token| token.is_identifier)
}

/// Extend a declaration start backwards over same-line modifier keywords
/// (which the generated lexers intentionally keep as trivia tokens).
pub(crate) fn modifier_start(source: &str, base: u32, modifiers: &[&str]) -> u32 {
    let bytes = source.as_bytes();
    let mut pos = (base as usize).min(bytes.len());
    let mut start = pos;
    loop {
        let mut scan = pos;
        while scan > 0 && matches!(bytes[scan - 1], b' ' | b'\t') {
            scan -= 1;
        }
        if scan == 0 || matches!(bytes[scan - 1], b'\n' | b'\r') {
            break;
        }
        let end = scan;
        while scan > 0 && (bytes[scan - 1].is_ascii_alphanumeric() || bytes[scan - 1] == b'_') {
            scan -= 1;
        }
        if scan == end {
            break;
        }
        let word = &source[scan..end];
        if modifiers.contains(&word) {
            start = scan;
            pos = scan;
        } else {
            break;
        }
    }
    u32::try_from(start).unwrap_or(base)
}

/// Signature end before a top-level body delimiter (`{` or `=>`), trimming
/// trailing whitespace so trailing trivia modifiers (for example C++ `const`,
/// `noexcept`, `override` or Java/C# method modifiers) remain inside the
/// signature. Falls back to [`signature_end`] when no body delimiter exists.
pub(crate) fn header_signature_end(
    source: &str,
    tokens: &[SyntaxToken<'_>],
    range_end: u32,
) -> u32 {
    let mut paren = 0i32;
    let mut bracket = 0i32;
    for token in tokens {
        match token.text {
            "(" => paren += 1,
            ")" => paren = (paren - 1).max(0),
            "[" => bracket += 1,
            "]" => bracket = (bracket - 1).max(0),
            "{" | "=>" if paren == 0 && bracket == 0 => {
                let mut end = token.span.start;
                let bytes = source.as_bytes();
                while end > 0 && bytes[(end - 1) as usize].is_ascii_whitespace() {
                    end -= 1;
                }
                return end;
            }
            _ => {}
        }
    }
    signature_end(header_before_body(tokens), range_end)
}

/// Build a neutral declaration fact with the shared scope-opening rule.
pub(crate) fn declaration_fact(
    kind: DeclarationFactKind,
    name: Span,
    range: Span,
    signature: Span,
    parent: Option<u32>,
) -> DeclarationFact {
    DeclarationFact {
        kind,
        name,
        range,
        signature,
        parent,
        opens_scope: matches!(
            kind,
            DeclarationFactKind::Function
                | DeclarationFactKind::Class
                | DeclarationFactKind::Interface
                | DeclarationFactKind::Enum
                | DeclarationFactKind::Module
        ),
        documentation: None,
    }
}

/// Last identifier naming each top-level declarator in a declaration header
/// (comma-separated, respecting angle/bracket/paren nesting).
pub(crate) fn declarator_names<'a>(header: &[SyntaxToken<'a>]) -> Vec<SyntaxToken<'a>> {
    let mut names = Vec::new();
    let mut start = 0usize;
    let mut angle = 0i32;
    let mut bracket = 0i32;
    let mut paren = 0i32;
    for (index, token) in header.iter().enumerate() {
        match token.text {
            "<" => angle += 1,
            ">" => angle = (angle - 1).max(0),
            "[" => bracket += 1,
            "]" => bracket = (bracket - 1).max(0),
            "(" => paren += 1,
            ")" => paren = (paren - 1).max(0),
            "," if angle == 0 && bracket == 0 && paren == 0 => {
                if let Some(name) = last_identifier_before(&header[start..index], &[]) {
                    names.push(name);
                }
                start = index + 1;
            }
            _ => {}
        }
    }
    if let Some(name) = last_identifier_before(&header[start..], &[]) {
        names.push(name);
    }
    names
}

/// Trim trailing ASCII whitespace from a declaration range end.
pub(crate) fn trim_range_end(source: &str, start: u32, mut end: u32) -> u32 {
    let bytes = source.as_bytes();
    while end > start && bytes[(end - 1) as usize].is_ascii_whitespace() {
        end -= 1;
    }
    end
}

/// Tokens inside the first top-level `{ ... }` group (exclusive of braces).
pub(crate) fn braced_body_tokens<'a>(
    tokens: &'a [SyntaxToken<'a>],
) -> Option<&'a [SyntaxToken<'a>]> {
    let open = tokens.iter().position(|token| token.text == "{")?;
    let mut depth = 1i32;
    for (index, token) in tokens.iter().enumerate().skip(open + 1) {
        match token.text {
            "{" => depth += 1,
            "}" => {
                depth -= 1;
                if depth == 0 {
                    return Some(&tokens[open + 1..index]);
                }
            }
            _ => {}
        }
    }
    None
}

/// Split tokens at a top-level delimiter (respecting nested parentheses,
/// brackets, braces and generic angle groups).
pub(crate) fn split_top_level<'a>(
    tokens: &'a [SyntaxToken<'a>],
    delimiter: &str,
) -> Vec<&'a [SyntaxToken<'a>]> {
    let mut segments = Vec::new();
    let mut start = 0usize;
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut brace = 0i32;
    let mut angle = 0i32;
    for (index, token) in tokens.iter().enumerate() {
        match token.text {
            "(" => paren += 1,
            ")" => paren = (paren - 1).max(0),
            "[" => bracket += 1,
            "]" => bracket = (bracket - 1).max(0),
            "{" => brace += 1,
            "}" => brace = (brace - 1).max(0),
            "<" if paren == 0 && bracket == 0 && brace == 0 => angle += 1,
            ">" if paren == 0 && bracket == 0 && brace == 0 => angle = (angle - 1).max(0),
            text if text == delimiter && paren == 0 && bracket == 0 && brace == 0 && angle == 0 => {
                segments.push(&tokens[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    segments.push(&tokens[start..]);
    segments
}

/// Tokens before the first top-level `;` (exclusive).
pub(crate) fn tokens_before_top_level_semicolon<'a>(
    tokens: &'a [SyntaxToken<'a>],
) -> &'a [SyntaxToken<'a>] {
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut brace = 0i32;
    for (index, token) in tokens.iter().enumerate() {
        match token.text {
            "(" => paren += 1,
            ")" => paren = (paren - 1).max(0),
            "[" => bracket += 1,
            "]" => bracket = (bracket - 1).max(0),
            "{" => brace += 1,
            "}" => brace = (brace - 1).max(0),
            ";" if paren == 0 && bracket == 0 && brace == 0 => return &tokens[..index],
            _ => {}
        }
    }
    tokens
}

/// Lead and tail spans of a non-empty member token slice.
pub(crate) fn token_slice_span(tokens: &[SyntaxToken<'_>]) -> Option<Span> {
    Some(Span::new(
        tokens.first()?.span.start,
        tokens.last()?.span.end,
    ))
}

/// Emit enum constant/member facts from flattened enum body tokens. When
/// `stop_at_semicolon` is set (Java), only the leading constant list before a
/// top-level `;` is scanned.
pub(crate) fn enum_member_name_spans(
    tokens: &[SyntaxToken<'_>],
    stop_at_semicolon: bool,
) -> Vec<Span> {
    let body = if stop_at_semicolon {
        tokens_before_top_level_semicolon(tokens)
    } else {
        tokens
    };
    split_top_level(body, ",")
        .into_iter()
        .filter_map(|segment| member_name(segment).map(|(_, name)| name.span))
        .collect()
}

pub(crate) fn enum_member_facts(
    tokens: &[SyntaxToken<'_>],
    parent: Option<u32>,
    stop_at_semicolon: bool,
    out: &mut Vec<DeclarationFact>,
) {
    let body = if stop_at_semicolon {
        tokens_before_top_level_semicolon(tokens)
    } else {
        tokens
    };
    for segment in split_top_level(body, ",") {
        let Some((start_index, name)) = member_name(segment) else {
            continue;
        };
        let Some(range) = token_slice_span(&segment[start_index..]) else {
            continue;
        };
        out.push(declaration_fact(
            DeclarationFactKind::Value,
            name.span,
            range,
            range,
            parent,
        ));
    }
}

fn member_name<'a>(segment: &'a [SyntaxToken<'a>]) -> Option<(usize, SyntaxToken<'a>)> {
    let mut index = 0usize;
    while index < segment.len() {
        if segment[index].text == "@" {
            index += 1;
            if index < segment.len() {
                index += 1;
            }
            if index < segment.len() && segment[index].text == "(" {
                index = skip_balanced(segment, index, "(", ")")?;
            }
            continue;
        }
        if segment[index].text == "[" {
            index = skip_balanced(segment, index, "[", "]")?;
            continue;
        }
        break;
    }
    let name_index = segment[index..]
        .iter()
        .position(|token| token.is_identifier)?
        + index;
    Some((index, segment[name_index]))
}

fn skip_balanced(
    tokens: &[SyntaxToken<'_>],
    open_index: usize,
    open: &str,
    close: &str,
) -> Option<usize> {
    let mut depth = 0i32;
    for (index, token) in tokens.iter().enumerate().skip(open_index) {
        if token.text == open {
            depth += 1;
        } else if token.text == close {
            depth -= 1;
            if depth == 0 {
                return Some(index + 1);
            }
        }
    }
    None
}

/// Emit positional record component facts from a record header token slice.
fn record_component_tokens<'a>(tokens: &'a [SyntaxToken<'a>]) -> Option<&'a [SyntaxToken<'a>]> {
    let open = tokens.iter().position(|token| token.text == "(")?;
    let mut depth = 0i32;
    for (index, token) in tokens.iter().enumerate().skip(open) {
        if token.text == "(" {
            depth += 1;
        } else if token.text == ")" {
            depth -= 1;
            if depth == 0 {
                return Some(&tokens[open + 1..index]);
            }
        }
    }
    None
}

pub(crate) fn record_component_name_spans(tokens: &[SyntaxToken<'_>]) -> Vec<Span> {
    let Some(inner) = record_component_tokens(tokens) else {
        return Vec::new();
    };
    split_top_level(inner, ",")
        .into_iter()
        .filter_map(|segment| {
            let (start_index, _) = member_name(segment)?;
            segment[start_index..]
                .iter()
                .rev()
                .find(|token| token.is_identifier)
                .map(|token| token.span)
        })
        .collect()
}

pub(crate) fn record_component_facts(
    tokens: &[SyntaxToken<'_>],
    parent: Option<u32>,
    out: &mut Vec<DeclarationFact>,
) {
    let Some(inner) = record_component_tokens(tokens) else {
        return;
    };
    for segment in split_top_level(inner, ",") {
        let Some((start_index, _)) = member_name(segment) else {
            continue;
        };
        let Some(name) = segment[start_index..]
            .iter()
            .rev()
            .find(|token| token.is_identifier)
            .copied()
        else {
            continue;
        };
        let Some(range) = token_slice_span(&segment[start_index..]) else {
            continue;
        };
        out.push(declaration_fact(
            DeclarationFactKind::Value,
            name.span,
            range,
            range,
            parent,
        ));
    }
}
