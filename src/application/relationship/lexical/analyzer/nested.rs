//! Nested JS/TS function and arrow parameter bindings that are not present in
//! the top-level outline declaration table.

use super::super::syntax::{is_keyword, parameter_names_from_tokens};
use super::super::token::{TokenKind, TokenSlice};
use super::{RawBinding, SkippedMask};
use crate::application::relationship::types::BindingKind;
use crate::application::types::ByteRange;
use crate::engine::cancel::CancelToken;
use crate::language::Language;

fn matching(
    tokens: TokenSlice<'_>,
    source: &str,
    open_index: usize,
    open: &str,
    close: &str,
) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, token) in tokens.slice(open_index..).iter().enumerate() {
        if token.kind != TokenKind::Punct {
            continue;
        }
        match token.text(source) {
            text if text == open => depth += 1,
            text if text == close => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(open_index + offset);
                }
            }
            _ => {}
        }
    }
    None
}

fn matching_open(
    tokens: TokenSlice<'_>,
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

fn expression_scope_end(tokens: TokenSlice<'_>, source: &str, start_index: usize) -> u32 {
    let mut round = 0usize;
    let mut square = 0usize;
    let mut curly = 0usize;
    for token in tokens.slice(start_index..).iter() {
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

struct RangeIndex {
    ranges: Vec<(u32, u32)>,
    prefix_max_end: Vec<u32>,
}

impl RangeIndex {
    fn new(ranges: &[(u32, u32)]) -> Self {
        let mut ranges = ranges.to_vec();
        ranges.sort_unstable_by_key(|range| range.0);
        let mut prefix_max_end = Vec::with_capacity(ranges.len());
        let mut max_end = 0u32;
        for &(_, end) in &ranges {
            max_end = max_end.max(end);
            prefix_max_end.push(max_end);
        }
        Self {
            ranges,
            prefix_max_end,
        }
    }

    fn enclosing(&self, token_start: u32, token_end: u32) -> Option<(u32, u32)> {
        let upper = self.ranges.partition_point(|range| range.0 <= token_start);
        if upper == 0 || self.prefix_max_end[upper - 1] < token_end {
            return None;
        }
        let mut best: Option<(u32, u32)> = None;
        let mut best_span = u32::MAX;
        let mut cursor = upper;
        while cursor > 0 {
            cursor -= 1;
            let (start, end) = self.ranges[cursor];
            if token_end.saturating_sub(start) >= best_span {
                break;
            }
            if end >= token_end {
                let span = end.saturating_sub(start);
                if span < best_span {
                    best = Some((start, end));
                    best_span = span;
                }
            }
        }
        best
    }

    fn enclosing_or_all(&self, token_start: u32, token_end: u32, source_len: u32) -> ByteRange {
        self.enclosing(token_start, token_end).map_or(
            ByteRange {
                start: 0,
                end: source_len,
            },
            |(start, end)| ByteRange { start, end },
        )
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_nested_bindings(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    skipped: &mut SkippedMask,
    bindings: &mut Vec<RawBinding>,
    bindings_truncated: &mut bool,
    max_bindings: usize,
    max_name_bytes: usize,
    decl_ranges: &[(u32, u32)],
    declaration_names: &[(u32, u32)],
    nested_ranges: &mut Vec<ByteRange>,
    cancel: Option<&CancelToken>,
) {
    let source_len = u32::try_from(source.len()).unwrap_or(u32::MAX);
    let mut range_index: Option<RangeIndex> = None;
    let mut push = |name: &str,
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
            kind,
            range,
            scope_range,
            type_name: None,
            callable: None,
        });
    };
    let mut declaration_cursor = 0usize;
    let mut index = 0usize;
    while index < tokens.len() {
        if index & 1023 == 0 && cancel.is_some_and(CancelToken::is_cancelled) {
            return;
        }
        let token = tokens.at(index);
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
                        if tokens.get(close + 1).is_some_and(|next| {
                            next.kind == TokenKind::Punct && next.text(source) == "{"
                        }) && let Some(body_close) =
                            matching(tokens, source, close + 1, "{", "}")
                        {
                            nested_ranges.push(ByteRange {
                                start: tokens.at(close + 1).start,
                                end: tokens.at(body_close).end,
                            });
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
                            &mut range_index,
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
            while declaration_cursor < declaration_names.len()
                && declaration_names[declaration_cursor].0 < name_token.start
            {
                declaration_cursor += 1;
            }
            if declaration_names.get(declaration_cursor)
                == Some(&(name_token.start, name_token.end))
            {
                index = cursor;
                continue;
            }
            if tokens
                .get(cursor)
                .is_some_and(|next| next.kind == TokenKind::Punct && next.text(source) == "(")
            {
                let open = cursor;
                if let Some(close) = matching(tokens, source, open, "(", ")") {
                    let scope = range_index
                        .get_or_insert_with(|| RangeIndex::new(decl_ranges))
                        .enclosing_or_all(name_token.start, name_token.end, source_len);
                    if tokens.get(close + 1).is_some_and(|next| {
                        next.kind == TokenKind::Punct && next.text(source) == "{"
                    }) && let Some(body_close) = matching(tokens, source, close + 1, "{", "}")
                    {
                        nested_ranges.push(ByteRange {
                            start: tokens.at(close + 1).start,
                            end: tokens.at(body_close).end,
                        });
                    }
                    push(
                        name_token.text(source),
                        BindingKind::Local,
                        name_range,
                        scope,
                        bindings,
                        bindings_truncated,
                    );
                    skipped.set(index + 1);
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
                        &mut range_index,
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
                    (None, Some((previous, token.text(source))))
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
            nested_ranges.push(scope_range);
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
                    &mut range_index,
                    decl_ranges,
                    source_len,
                );
            } else if let Some((param_index, name)) = param_indices
                && let Some(param_token) = tokens.get(param_index)
                && !skipped.get(param_index)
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
                skipped.set(param_index);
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
    tokens: TokenSlice<'_>,
    open: usize,
    close: usize,
    skipped: &mut SkippedMask,
    bindings: &mut Vec<RawBinding>,
    bindings_truncated: &mut bool,
    push: &mut impl FnMut(&str, BindingKind, ByteRange, ByteRange, &mut Vec<RawBinding>, &mut bool),
    range_index: &mut Option<RangeIndex>,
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
            range_index
                .get_or_insert_with(|| RangeIndex::new(decl_ranges))
                .enclosing_or_all(
                    tokens.at(open).start,
                    tokens.get(close).map_or(tokens.at(open).end, |t| t.end),
                    source_len,
                )
        });
    for (start, end) in params {
        let Some(token_index) = (open + 1..close).find(|&index| {
            tokens.get(index).is_some_and(|token| {
                token.start == start && token.end == end && token.kind == TokenKind::Ident
            })
        }) else {
            continue;
        };
        if skipped.get(token_index) {
            continue;
        }
        let Some(name) = source.get(start as usize..end as usize) else {
            continue;
        };
        push(
            name,
            BindingKind::Parameter,
            ByteRange { start, end },
            scope_range,
            bindings,
            bindings_truncated,
        );
        skipped.set(token_index);
    }
}

pub(super) fn collect_closure_ranges(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    declarations: &[crate::application::relationship::types::RelationshipDeclaration],
    nested_ranges: &mut Vec<ByteRange>,
) {
    if matches!(language, Language::Go) {
        let function_ranges: Vec<(u32, u32)> = declarations
            .iter()
            .filter(|declaration| {
                declaration.kind == crate::application::types::AppSymbolKind::Function
            })
            .map(|declaration| (declaration.signature_range.end, declaration.range.end))
            .collect();
        for (index, token) in tokens.iter().enumerate() {
            if token.kind != TokenKind::Ident || token.text(source) != "func" {
                continue;
            }
            if !function_ranges
                .iter()
                .any(|(start, end)| token.start > *start && token.start < *end)
            {
                continue;
            }
            let Some(open) = tokens
                .get(index + 1)
                .filter(|next| next.kind == TokenKind::Punct && next.text(source) == "(")
            else {
                continue;
            };
            let _ = open;
            let Some(close) = matching(tokens, source, index + 1, "(", ")") else {
                continue;
            };
            let mut cursor = close + 1;
            while let Some(next) = tokens.get(cursor) {
                if next.kind == TokenKind::Punct && next.text(source) == "{" {
                    if let Some(body_close) = matching(tokens, source, cursor, "{", "}") {
                        nested_ranges.push(ByteRange {
                            start: next.start,
                            end: tokens.at(body_close).end,
                        });
                    }
                    break;
                }
                if next.kind == TokenKind::Punct && next.text(source) == ";" {
                    break;
                }
                cursor += 1;
            }
        }
    }
    if matches!(language, Language::Java | Language::CSharp) {
        for (index, token) in tokens.iter().enumerate() {
            if token.kind != TokenKind::Punct || !matches!(token.text(source), "->" | "=>") {
                continue;
            }
            if let Some(body_open) = tokens
                .get(index + 1)
                .filter(|next| next.kind == TokenKind::Punct && next.text(source) == "{")
                && let Some(body_close) = matching(tokens, source, index + 1, "{", "}")
            {
                nested_ranges.push(ByteRange {
                    start: body_open.start,
                    end: tokens.at(body_close).end,
                });
            }
        }
    }
}
