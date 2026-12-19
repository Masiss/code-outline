//! Single-pass Python structural scanner shared by item boundaries,
//! selective projection cuts, whole-document projection, and session reuse.
//!
//! The scanner consumes the normalized layout token stream once per item. It
//! maintains block descent explicitly instead of re-scanning bodies for each
//! boundary and projection decision, and all definition/continuation
//! classification comes from `definition_head`/`decorated_target_index` here.

use super::super::{TOK_DEDENT, TOK_INDENT};
use super::layout::TOK_LAYOUT_NEWLINE;
use crate::engine::lex::LosslessToken;

#[derive(Clone, Copy, Eq, PartialEq)]
enum BlockMode {
    Top,
    ClassBody,
}

struct StatementShape<'a> {
    target: usize,
    keyword: &'a str,
    definition: Option<&'static str>,
}

struct BlockScan {
    close: usize,
    closed: bool,
}

struct Scanner<'a> {
    source: &'a str,
    tokens: &'a [LosslessToken],
    cuts: Vec<(usize, usize)>,
}

impl<'a> Scanner<'a> {
    fn new(source: &'a str, tokens: &'a [LosslessToken]) -> Self {
        Self {
            source,
            tokens,
            cuts: Vec::new(),
        }
    }

    fn skip_trivia(&self, mut index: usize, limit: usize) -> usize {
        while index < limit && self.tokens[index].is_trivia() {
            index += 1;
        }
        index
    }

    fn next_clause_index(&self, mut index: usize, limit: usize) -> Option<usize> {
        while index < limit {
            let token = &self.tokens[index];
            if token.is_trivia() || matches!(token.kind, TOK_INDENT | TOK_DEDENT) {
                index += 1;
                continue;
            }
            return Some(index);
        }
        None
    }

    fn find_suite_indent(&self, mut index: usize, limit: usize) -> Option<usize> {
        while index < limit {
            if self.tokens[index].kind == TOK_LAYOUT_NEWLINE {
                let next = self.skip_trivia(index + 1, limit);
                return (next < limit && self.tokens[next].kind == TOK_INDENT).then_some(next);
            }
            index += 1;
        }
        None
    }

    fn find_matching_dedent(&self, indent: usize, limit: usize) -> Option<usize> {
        let mut depth = 1i32;
        for (index, token) in self.tokens.iter().enumerate().take(limit).skip(indent + 1) {
            if token.kind == TOK_INDENT {
                depth += 1;
            } else if token.kind == TOK_DEDENT {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
        }
        None
    }

    fn simple_end(&self, start: usize, limit: usize) -> usize {
        let mut index = start;
        while index < limit {
            let token = self.tokens[index];
            if !token.is_trivia() && token.kind == TOK_LAYOUT_NEWLINE {
                return index + 1;
            }
            index += 1;
        }
        limit
    }

    fn classify(&self, start: usize, limit: usize) -> Option<StatementShape<'a>> {
        let first = self.tokens.get(start)?;
        let initial_text = first.text(self.source);
        let mut target = start;
        if initial_text == "@" {
            target = decorated_target_index(self.source, self.tokens, start);
            if target >= limit || target >= self.tokens.len() {
                return None;
            }
            let target_text = self.tokens[target].text(self.source);
            if !matches!(target_text, "def" | "class" | "async") {
                return Some(StatementShape {
                    target,
                    keyword: target_text,
                    definition: None,
                });
            }
        }
        let definition =
            definition_head(self.source, self.tokens, start, limit).map(|(_, keyword)| keyword);
        let keyword = definition.unwrap_or_else(|| self.tokens[target].text(self.source));
        Some(StatementShape {
            target,
            keyword,
            definition,
        })
    }

    /// Find a statement's end without collecting nested projection cuts.
    fn skip_statement(&self, start: usize, limit: usize, mode: BlockMode) -> usize {
        let shape = match self.classify(start, limit) {
            Some(shape) => shape,
            None => return limit,
        };
        if mode == BlockMode::ClassBody && shape.definition.is_none() {
            // The whole class-member statement is an opaque projection cut.
            return self.skip_any_statement(&shape, limit);
        }
        self.skip_any_statement(&shape, limit)
    }

    fn skip_any_statement(&self, shape: &StatementShape<'a>, limit: usize) -> usize {
        let compound = shape.definition.is_some()
            || matches!(
                shape.keyword,
                "if" | "while" | "for" | "with" | "try" | "async"
            );
        if !compound {
            return self.simple_end(shape.target, limit);
        }
        if shape.definition.is_some() && shape.keyword != "class" {
            let Some(indent) = self.find_suite_indent(shape.target, limit) else {
                return limit;
            };
            return self
                .find_matching_dedent(indent, limit)
                .map_or(limit, |close| close + 1);
        }
        if shape.definition == Some("class") {
            let Some(indent) = self.find_suite_indent(shape.target, limit) else {
                return limit;
            };
            return self
                .find_matching_dedent(indent, limit)
                .map_or(limit, |close| close + 1);
        }
        self.skip_control(shape.keyword, shape.target, limit)
    }

    fn skip_control(&self, keyword: &str, mut header_start: usize, limit: usize) -> usize {
        loop {
            let Some(indent) = self.find_suite_indent(header_start, limit) else {
                return limit;
            };
            let Some(close) = self.find_matching_dedent(indent, limit) else {
                return limit;
            };
            let end = close + 1;
            let Some(next) = self.next_clause_index(end, limit) else {
                return end;
            };
            let next_text = self.tokens[next].text(self.source);
            if matches!(
                (keyword, next_text),
                ("if", "elif" | "else") | ("try", "except" | "else" | "finally")
            ) {
                header_start = next;
                continue;
            }
            return end;
        }
    }

    fn scan_statement(&mut self, start: usize, limit: usize, mode: BlockMode) -> usize {
        let Some(shape) = self.classify(start, limit) else {
            return limit;
        };
        if mode == BlockMode::ClassBody && shape.definition.is_none() {
            let end = self.skip_any_statement(&shape, limit);
            if end > start {
                self.cuts.push((start, end));
            }
            return end;
        }
        let compound = shape.definition.is_some()
            || matches!(
                shape.keyword,
                "if" | "while" | "for" | "with" | "try" | "async"
            );
        if !compound {
            return self.simple_end(shape.target, limit);
        }
        if shape.definition == Some("def") {
            let Some(indent) = self.find_suite_indent(shape.target, limit) else {
                return limit;
            };
            let Some(close) = self.find_matching_dedent(indent, limit) else {
                return limit;
            };
            if indent + 1 < close {
                self.cuts.push((indent + 1, close));
            }
            return close + 1;
        }
        if shape.definition == Some("class") {
            let Some(indent) = self.find_suite_indent(shape.target, limit) else {
                return limit;
            };
            let before = self.cuts.len();
            let block = self.scan_block(indent + 1, limit, BlockMode::ClassBody);
            if !block.closed {
                self.cuts.truncate(before);
                return limit;
            }
            return block.close + 1;
        }
        self.scan_control(shape.keyword, shape.target, limit)
    }

    fn scan_control(&mut self, keyword: &str, mut header_start: usize, limit: usize) -> usize {
        loop {
            let Some(indent) = self.find_suite_indent(header_start, limit) else {
                return limit;
            };
            let before = self.cuts.len();
            let block = self.scan_block(indent + 1, limit, BlockMode::Top);
            if !block.closed {
                self.cuts.truncate(before);
                return limit;
            }
            let end = block.close + 1;
            let Some(next) = self.next_clause_index(end, limit) else {
                return end;
            };
            let next_text = self.tokens[next].text(self.source);
            if matches!(
                (keyword, next_text),
                ("if", "elif" | "else") | ("try", "except" | "else" | "finally")
            ) {
                header_start = next;
                continue;
            }
            return end;
        }
    }

    fn scan_block(&mut self, mut index: usize, limit: usize, mode: BlockMode) -> BlockScan {
        loop {
            index = self.skip_trivia(index, limit);
            if index >= limit {
                return BlockScan {
                    close: limit,
                    closed: false,
                };
            }
            let token = self.tokens[index];
            if token.kind == TOK_DEDENT {
                return BlockScan {
                    close: index,
                    closed: true,
                };
            }
            if token.kind == TOK_INDENT {
                index += 1;
                continue;
            }
            let end = self.scan_statement(index, limit, mode);
            if end <= index {
                index += 1;
            } else {
                index = end;
            }
        }
    }
}

/// Return the first non-decorator token index of a decorated statement, or
/// the decorator line's next-token boundary when no `def`/`class` follows.
pub(super) fn decorated_target_index(
    source: &str,
    tokens: &[LosslessToken],
    start: usize,
) -> usize {
    let mut index = start;
    while tokens
        .get(index)
        .is_some_and(|token| token.text(source) == "@")
    {
        let mut line_end = index;
        while line_end < tokens.len() && tokens[line_end].kind != TOK_LAYOUT_NEWLINE {
            line_end += 1;
        }
        if line_end >= tokens.len() {
            return tokens.len();
        }
        let mut target = line_end + 1;
        while target < tokens.len() && tokens[target].is_trivia() {
            target += 1;
        }
        if target >= tokens.len() {
            return tokens.len();
        }
        let text = tokens[target].text(source);
        if text == "@" {
            index = target;
            continue;
        }
        return target;
    }
    start
}

/// Classify a statement head after optional decorators, seeing through the
/// contextual `async` prefix for `async def`/`async class` forms.
pub(super) fn definition_head(
    source: &str,
    tokens: &[LosslessToken],
    start: usize,
    end: usize,
) -> Option<(usize, &'static str)> {
    let mut target = if tokens
        .get(start)
        .is_some_and(|token| token.text(source) == "@")
    {
        decorated_target_index(source, tokens, start)
    } else {
        start
    };
    if target >= end || target >= tokens.len() {
        return None;
    }
    let mut text = tokens[target].text(source);
    if text == "async" {
        let mut next = target + 1;
        while next < end && next < tokens.len() && tokens[next].is_trivia() {
            next += 1;
        }
        if next < end && next < tokens.len() {
            let next_text = tokens[next].text(source);
            if matches!(next_text, "def" | "class") {
                target = next;
                text = next_text;
            }
        }
    }
    matches!(text, "def" | "class").then_some((target, if text == "def" { "def" } else { "class" }))
}

pub(super) struct ItemStructure {
    pub(super) end: usize,
    pub(super) cuts: Vec<(usize, usize)>,
}

pub(super) fn scan_item(
    source: &str,
    tokens: &[LosslessToken],
    start: usize,
    collect_cuts: bool,
) -> ItemStructure {
    if start >= tokens.len() {
        return ItemStructure {
            end: tokens.len(),
            cuts: Vec::new(),
        };
    }
    if !collect_cuts {
        let scanner = Scanner::new(source, tokens);
        let end = scanner.skip_statement(start, tokens.len(), BlockMode::Top);
        return ItemStructure {
            end,
            cuts: Vec::new(),
        };
    }
    let mut scanner = Scanner::new(source, tokens);
    let end = scanner.scan_statement(start, tokens.len(), BlockMode::Top);
    ItemStructure {
        end,
        cuts: scanner.cuts,
    }
}

pub(super) fn raw_item_end(source: &str, tokens: &[LosslessToken], start: usize) -> usize {
    scan_item(source, tokens, start, false).end
}

pub(super) fn cut_ranges(source: &str, tokens: &[LosslessToken]) -> Vec<(usize, usize)> {
    let mut cuts = Vec::new();
    let mut index = 0usize;
    while index < tokens.len() {
        while index < tokens.len() && tokens[index].is_trivia() {
            index += 1;
        }
        if index >= tokens.len() {
            break;
        }
        if matches!(tokens[index].kind, TOK_INDENT | TOK_DEDENT) {
            index += 1;
            continue;
        }
        let item = scan_item(source, tokens, index, true);
        cuts.extend(item.cuts);
        index = item.end.max(index + 1);
    }
    cuts.sort_unstable();
    cuts.dedup();
    cuts.into_iter()
        .filter(|(start, end)| start < end)
        .collect()
}
