//! Shared top-level item boundary scanning for brace/semicolon languages.

use super::decl_scan::ScanItemConfig;
use crate::engine::lex::LosslessToken;

#[derive(Clone, Debug)]
pub(crate) struct SimpleItemStructure {
    pub(crate) end: usize,
    pub(crate) cuts: Vec<(usize, usize)>,
}

fn peek_syntax<'a>(
    source: &'a str,
    tokens: &[LosslessToken],
    mut index: usize,
) -> Option<(usize, usize, &'a str)> {
    while let Some(token) = tokens.get(index).copied() {
        if !token.is_trivia() {
            return Some((index, token.kind as usize, token.text(source)));
        }
        index += 1;
    }
    None
}

/// Scan one top-level item for a language whose items end at a top-level
/// semicolon or after a balanced top-level brace group. Comments/strings are
/// already lexical tokens, so only delimiter/brace nesting is tracked.
pub(crate) fn scan_brace_item(
    source: &str,
    tokens: &[LosslessToken],
    start: usize,
    config: ScanItemConfig<'_>,
) -> SimpleItemStructure {
    let ScanItemConfig {
        collect_cuts,
        cut_markers,
        standalone_kind,
        aggregate_tail_enabled,
        macro_style_items,
    } = config;
    let Some((first, _, first_text)) = peek_syntax(source, tokens, start) else {
        return SimpleItemStructure {
            end: tokens.len(),
            cuts: Vec::new(),
        };
    };
    if matches!(first_text, ")" | "]" | "}") {
        return SimpleItemStructure {
            end: first + 1,
            cuts: Vec::new(),
        };
    }
    let aggregate = matches!(first_text, "struct" | "union" | "enum" | "class");
    let mut saw_top_paren = false;
    let mut brace = 0i32;
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut pending_fn = false;
    let mut aggregate_tail = false;
    let mut saw_top_eq = false;
    let mut cut_open: Option<(usize, i32)> = None;
    let mut cuts = Vec::new();
    let mut end = tokens.len();
    let mut index = start;
    while let Some(token) = tokens.get(index).copied() {
        if token.is_trivia() {
            index += 1;
            continue;
        }
        let text = token.text(source);
        if index == first && standalone_kind.is_some_and(|kind| token.kind == kind) {
            let mut next = index + 1;
            while next < tokens.len() && tokens[next].is_trivia() {
                next += 1;
            }
            end = if next < tokens.len() && tokens[next].text(source) == ";" {
                next + 1
            } else {
                index + 1
            };
            break;
        }
        if cut_markers.contains(&text) {
            pending_fn = true;
        }
        match text {
            "(" => {
                if brace == 0 && paren == 0 && bracket == 0 {
                    saw_top_paren = true;
                }
                paren += 1;
            }
            ")" => {
                paren -= 1;
                if macro_style_items && brace == 0 && paren == 0 && bracket == 0 {
                    let mut next = index + 1;
                    while next < tokens.len() && tokens[next].is_trivia() {
                        next += 1;
                    }
                    let next_text = tokens.get(next).map(|t| t.text(source));
                    if !matches!(next_text, Some("{" | ";" | "," | "=" | "(" | "[")) {
                        end = index + 1;
                        break;
                    }
                }
            }
            "[" => bracket += 1,
            "]" => bracket -= 1,
            "{" => {
                if brace == 0 && paren == 0 && bracket == 0 && saw_top_eq {
                    saw_top_eq = true;
                }
                brace += 1;
                if pending_fn && cut_open.is_none() {
                    cut_open = Some((index, brace));
                }
                pending_fn = false;
            }
            "}" => {
                if let Some((open, depth)) = cut_open
                    && brace == depth
                {
                    if collect_cuts && index > open + 1 {
                        cuts.push((open + 1, index));
                    }
                    cut_open = None;
                }
                brace -= 1;
                if brace == 0 && paren == 0 && bracket == 0 {
                    let mut next = index + 1;
                    while next < tokens.len() && tokens[next].is_trivia() {
                        next += 1;
                    }
                    let next_text = tokens.get(next).map(|t| t.text(source));
                    let mut after_macro = false;
                    if macro_style_items && saw_top_eq && next_text != Some(";") {
                        let mut after = next + 1;
                        while after < tokens.len() && tokens[after].is_trivia() {
                            after += 1;
                        }
                        if next_text.is_some()
                            && tokens.get(after).map(|t| t.text(source)) == Some("(")
                        {
                            after_macro = true;
                        }
                    }
                    if aggregate && !saw_top_paren && aggregate_tail_enabled {
                        aggregate_tail = true;
                    } else if !after_macro {
                        let close = index;
                        end = if next_text == Some(";") {
                            next + 1
                        } else {
                            close + 1
                        };
                        break;
                    }
                }
            }
            "=" if brace == 0 && paren == 0 && bracket == 0 => {
                saw_top_eq = true;
            }
            ";" if brace == 0 && paren == 0 && bracket == 0 => {
                let _ = aggregate_tail;
                end = index + 1;
                break;
            }
            _ => {}
        }
        index += 1;
    }
    SimpleItemStructure { end, cuts }
}
