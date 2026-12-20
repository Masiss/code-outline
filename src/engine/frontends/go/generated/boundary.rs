//! Go top-level item boundary and function-body projection cut scanner.

use crate::engine::frontends::go::TOK_SEMI;
use crate::engine::lex::LosslessToken;

pub(super) struct ItemStructure {
    pub(super) end: usize,
    pub(super) cuts: Vec<(usize, usize)>,
}

fn peek_syntax<'a>(
    source: &'a str,
    tokens: &[LosslessToken],
    mut index: usize,
) -> Option<(usize, &'a str)> {
    while index < tokens.len() {
        let token = tokens[index];
        if !token.is_trivia() {
            return Some((index, token.text(source)));
        }
        index += 1;
    }
    None
}

pub(super) fn scan_item_structure(
    source: &str,
    tokens: &[LosslessToken],
    start: usize,
    collect_cuts: bool,
) -> ItemStructure {
    let Some((first, first_text)) = peek_syntax(source, tokens, start) else {
        return ItemStructure {
            end: tokens.len(),
            cuts: Vec::new(),
        };
    };
    if matches!(first_text, ")" | "]" | "}") {
        return ItemStructure {
            end: first + 1,
            cuts: Vec::new(),
        };
    }
    let mut brace_depth = 0i32;
    let mut paren_depth = 0i32;
    let mut bracket_depth = 0i32;
    let mut pending_func = false;
    let mut cut_open: Option<(usize, i32)> = None;
    let mut cuts = Vec::new();
    let mut index = start;
    let mut end = tokens.len();
    while index < tokens.len() {
        let token = tokens[index];
        if token.is_trivia() {
            index += 1;
            continue;
        }
        let text = token.text(source);
        match text {
            "func" => pending_func = true,
            "(" => paren_depth += 1,
            ")" => paren_depth -= 1,
            "[" => bracket_depth += 1,
            "]" => bracket_depth -= 1,
            "{" => {
                brace_depth += 1;
                if pending_func && paren_depth <= 0 && bracket_depth <= 0 {
                    if collect_cuts {
                        cut_open = Some((index, brace_depth));
                    }
                    pending_func = false;
                }
            }
            "}" => {
                if let Some((open, depth)) = cut_open
                    && brace_depth == depth
                {
                    if index > open + 1 {
                        cuts.push((open + 1, index));
                    }
                    cut_open = None;
                }
                brace_depth -= 1;
                pending_func = false;
            }
            _ if token.kind == TOK_SEMI
                && brace_depth == 0
                && paren_depth == 0
                && bracket_depth == 0 =>
            {
                end = index + 1;
                break;
            }
            _ => {}
        }
        index += 1;
    }
    ItemStructure { end, cuts }
}

pub(super) fn raw_item_end_at(source: &str, tokens: &[LosslessToken], start: usize) -> usize {
    scan_item_structure(source, tokens, start, false).end
}

pub(super) fn cut_ranges(source: &str, tokens: &[LosslessToken]) -> Vec<(usize, usize)> {
    let mut cuts = Vec::new();
    let mut brace_depth = 0i32;
    let mut pending_func = false;
    let mut cut_open: Option<(usize, i32)> = None;
    for (index, token) in tokens.iter().enumerate() {
        if token.is_trivia() {
            continue;
        }
        match token.text(source) {
            "func" => pending_func = true,
            "{" => {
                brace_depth += 1;
                if pending_func {
                    cut_open = Some((index, brace_depth));
                    pending_func = false;
                }
            }
            "}" => {
                if let Some((open, depth)) = cut_open
                    && brace_depth == depth
                {
                    if index > open + 1 {
                        cuts.push((open + 1, index));
                    }
                    cut_open = None;
                }
                brace_depth -= 1;
                pending_func = false;
            }
            _ => {}
        }
    }
    cuts
}
