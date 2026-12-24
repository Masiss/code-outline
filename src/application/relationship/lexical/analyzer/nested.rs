//! Nested JS/TS function and arrow parameter bindings that are not present in
//! the top-level outline declaration table.

use super::super::syntax::{is_keyword, parameter_names_from_tokens};
use super::super::token::{Token, TokenKind};
use super::RawBinding;
use crate::application::relationship::types::BindingKind;
use crate::application::types::ByteRange;
use crate::language::Language;

fn matching(
    tokens: &[Token],
    source: &str,
    open_index: usize,
    open: &str,
    close: &str,
) -> Option<usize> {
    let mut depth = 0usize;
    for (index, token) in tokens.iter().enumerate().skip(open_index) {
        if token.kind != TokenKind::Punct {
            continue;
        }
        match token.text(source) {
            text if text == open => depth += 1,
            text if text == close => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

fn matching_open(
    tokens: &[Token],
    source: &str,
    close_index: usize,
    open: &str,
    close: &str,
) -> Option<usize> {
    let mut depth = 0usize;
    for index in (0..=close_index).rev() {
        let token = tokens.get(index)?;
        if token.kind != TokenKind::Punct {
            continue;
        }
        match token.text(source) {
            text if text == close => depth += 1,
            text if text == open => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}

fn expression_scope_end(tokens: &[Token], source: &str, start_index: usize) -> u32 {
    let mut round = 0usize;
    let mut square = 0usize;
    let mut curly = 0usize;
    for token in tokens.iter().skip(start_index) {
        if token.kind == TokenKind::Punct {
            match token.text(source) {
                "(" => round += 1,
                ")" => round = round.saturating_sub(1),
                "[" => square += 1,
                "]" => square = square.saturating_sub(1),
                "{" => curly += 1,
                "}" => curly = curly.saturating_sub(1),
                ";" if round == 0 && square == 0 && curly == 0 => {
                    return token.end;
                }
                _ => {}
            }
        }
        if token.has_line_break_before() && round == 0 && square == 0 && curly == 0 {
            return token.start;
        }
    }
    u32::try_from(source.len()).unwrap_or(u32::MAX)
}

fn enclosing_scope(
    decl_ranges: &[(u32, u32)],
    token_start: u32,
    token_end: u32,
    source_len: u32,
) -> ByteRange {
    let mut best: Option<(u32, u32)> = None;
    for &(start, end) in decl_ranges {
        if start <= token_start && end >= token_end {
            let span = end.saturating_sub(start);
            if best.is_none_or(|(best_start, best_end)| span < best_end.saturating_sub(best_start))
            {
                best = Some((start, end));
            }
        }
    }
    best.map_or(
        ByteRange {
            start: 0,
            end: source_len,
        },
        |(start, end)| ByteRange { start, end },
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_nested_bindings(
    source: &str,
    language: Language,
    tokens: &[Token],
    skipped: &mut [bool],
    bindings: &mut Vec<RawBinding>,
    bindings_truncated: &mut bool,
    max_bindings: usize,
    max_name_bytes: usize,
    decl_ranges: &[(u32, u32)],
    declaration_names: &[(u32, u32)],
) {
    let source_len = u32::try_from(source.len()).unwrap_or(u32::MAX);
    let mut push = |name: String,
                    kind: BindingKind,
                    range: ByteRange,
                    scope_range: ByteRange,
                    bindings: &mut Vec<RawBinding>,
                    bindings_truncated: &mut bool| {
        if bindings.len() >= max_bindings || name.len() > max_name_bytes {
            *bindings_truncated = true;
            return;
        }
        bindings.push(RawBinding {
            name,
            kind,
            range,
            scope_range,
        });
    };
    let mut index = 0usize;
    while index < tokens.len() {
        let token = tokens[index];
        if token.kind == TokenKind::Ident && token.text(source) == "function" {
            let mut cursor = index + 1;
            let name_index = match tokens.get(cursor) {
                Some(next)
                    if next.kind == TokenKind::Ident
                        && !is_keyword(language, next.text(source)) =>
                {
                    cursor += 1;
                    Some(next)
                }
                _ => None,
            };
            let Some(name_token) = name_index else {
                // Anonymous function: still scan parameters.
                if tokens
                    .get(cursor)
                    .is_some_and(|next| next.kind == TokenKind::Punct && next.text(source) == "(")
                {
                    let open = cursor;
                    if let Some(close) = matching(tokens, source, open, "(", ")") {
                        add_params(
                            source,
                            language,
                            tokens,
                            open,
                            close,
                            skipped,
                            bindings,
                            bindings_truncated,
                            &mut push,
                            decl_ranges,
                            source_len,
                        );
                        index = close + 1;
                        continue;
                    }
                }
                index += 1;
                continue;
            };
            let name_range = ByteRange {
                start: name_token.start,
                end: name_token.end,
            };
            if declaration_names.contains(&(name_token.start, name_token.end)) {
                index = cursor;
                continue;
            }
            if tokens
                .get(cursor)
                .is_some_and(|next| next.kind == TokenKind::Punct && next.text(source) == "(")
            {
                let open = cursor;
                if let Some(close) = matching(tokens, source, open, "(", ")") {
                    let scope =
                        enclosing_scope(decl_ranges, name_token.start, name_token.end, source_len);
                    push(
                        name_token.text(source).to_owned(),
                        BindingKind::Local,
                        name_range,
                        scope,
                        bindings,
                        bindings_truncated,
                    );
                    if let Some(slot) = skipped.get_mut(index + 1) {
                        *slot = true;
                    }
                    add_params(
                        source,
                        language,
                        tokens,
                        open,
                        close,
                        skipped,
                        bindings,
                        bindings_truncated,
                        &mut push,
                        decl_ranges,
                        source_len,
                    );
                    index = close + 1;
                    continue;
                }
            }
            index += 1;
            continue;
        }
        if token.kind == TokenKind::Punct && token.text(source) == "=>" {
            let Some(previous) = index.checked_sub(1) else {
                index += 1;
                continue;
            };
            let (open_close, param_indices) = match tokens.get(previous) {
                Some(token) if token.kind == TokenKind::Punct && token.text(source) == ")" => {
                    match matching_open(tokens, source, previous, "(", ")") {
                        Some(open) => (Some((open, previous)), None),
                        None => (None, None),
                    }
                }
                Some(token) if token.kind == TokenKind::Ident => {
                    (None, Some((previous, token.text(source).to_owned())))
                }
                _ => (None, None),
            };
            let body_start = index + 1;
            let scope_end = tokens
                .get(body_start)
                .filter(|next| next.kind == TokenKind::Punct && next.text(source) == "{")
                .and_then(|_| matching(tokens, source, body_start, "{", "}"))
                .and_then(|close| tokens.get(close))
                .map_or_else(
                    || expression_scope_end(tokens, source, body_start),
                    |close| close.end,
                );
            let scope_range = ByteRange {
                start: token.start,
                end: scope_end,
            };
            if let Some((open, close)) = open_close {
                add_params(
                    source,
                    language,
                    tokens,
                    open,
                    close,
                    skipped,
                    bindings,
                    bindings_truncated,
                    &mut push,
                    decl_ranges,
                    source_len,
                );
            } else if let Some((param_index, name)) = param_indices
                && let Some(param_token) = tokens.get(param_index)
                && !skipped.get(param_index).copied().unwrap_or(false)
            {
                push(
                    name,
                    BindingKind::Parameter,
                    ByteRange {
                        start: param_token.start,
                        end: param_token.end,
                    },
                    scope_range,
                    bindings,
                    bindings_truncated,
                );
                if let Some(slot) = skipped.get_mut(param_index) {
                    *slot = true;
                }
            }
            index += 1;
            continue;
        }
        index += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn add_params(
    source: &str,
    language: Language,
    tokens: &[Token],
    open: usize,
    close: usize,
    skipped: &mut [bool],
    bindings: &mut Vec<RawBinding>,
    bindings_truncated: &mut bool,
    push: &mut impl FnMut(String, BindingKind, ByteRange, ByteRange, &mut Vec<RawBinding>, &mut bool),
    decl_ranges: &[(u32, u32)],
    source_len: u32,
) {
    let params = parameter_names_from_tokens(source, language, tokens, open, close);
    if params.is_empty() {
        return;
    }
    let body_start = close + 1;
    let scope_range = tokens
        .get(body_start)
        .filter(|next| next.kind == TokenKind::Punct && next.text(source) == "{")
        .and_then(|_| matching(tokens, source, body_start, "{", "}"))
        .and_then(|close| tokens.get(close))
        .map(|close| ByteRange {
            start: tokens
                .get(body_start)
                .map_or(close.start, |open| open.start),
            end: close.end,
        })
        .unwrap_or_else(|| {
            enclosing_scope(
                decl_ranges,
                tokens[open].start,
                tokens.get(close).map_or(tokens[open].end, |t| t.end),
                source_len,
            )
        });
    for (name, start, end) in params {
        let Some(token_index) = tokens.iter().position(|token| {
            token.start == start && token.end == end && token.kind == TokenKind::Ident
        }) else {
            continue;
        };
        if skipped.get(token_index).copied().unwrap_or(false) {
            continue;
        }
        push(
            name,
            BindingKind::Parameter,
            ByteRange { start, end },
            scope_range,
            bindings,
            bindings_truncated,
        );
        if let Some(slot) = skipped.get_mut(token_index) {
            *slot = true;
        }
    }
}
