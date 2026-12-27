//! Conservative class/interface heritage name extraction from headers.

use crate::application::relationship::types::{HeritageFact, RelationshipDeclaration};
use crate::application::types::AppSymbolKind;
use crate::language::Language;

use super::super::token::{Token, TokenKind, TokenSlice};

const MAX_HERITAGE_FACTS: usize = 1024;

fn is_modifier(word: &str) -> bool {
    matches!(
        word,
        "public"
            | "private"
            | "protected"
            | "abstract"
            | "final"
            | "sealed"
            | "static"
            | "virtual"
            | "override"
            | "readonly"
            | "partial"
            | "internal"
            | "export"
            | "default"
            | "unsafe"
    )
}

fn skip_generic(tokens: TokenSlice<'_>, source: &str, mut index: usize, end: usize) -> usize {
    if index < end
        && tokens.at(index).kind == TokenKind::Punct
        && tokens.at(index).text(source) == "<"
    {
        let mut depth = 0usize;
        while index < end {
            if tokens.at(index).kind == TokenKind::Punct {
                match tokens.at(index).text(source) {
                    "<" => depth += 1,
                    ">" => {
                        depth = depth.saturating_sub(1);
                        index += 1;
                        if depth == 0 {
                            break;
                        }
                        continue;
                    }
                    _ => {}
                }
            }
            index += 1;
        }
    }
    index
}

fn base_names_in_range(
    tokens: TokenSlice<'_>,
    source: &str,
    start: usize,
    end: usize,
    collect_all_segments: bool,
) -> Vec<String> {
    let mut names = Vec::new();
    let mut segment: Vec<&str> = Vec::new();
    let mut depth = 0usize;
    let mut index = start;
    let push_segment = |segment: &mut Vec<&str>, names: &mut Vec<String>| {
        if let Some(name) = segment.iter().rev().copied().find(|word| {
            !is_modifier(word)
                && !matches!(
                    *word,
                    "extends"
                        | "implements"
                        | "with"
                        | "where"
                        | "new"
                        | "public"
                        | "private"
                        | "protected"
                        | "virtual"
                        | "sealed"
                )
        }) {
            let name = name.to_owned();
            if !names.contains(&name) && name.len() <= 256 {
                names.push(name);
            }
        }
        segment.clear();
    };
    while index < end {
        let token = tokens.at(index);
        if token.kind == TokenKind::Punct {
            let text = token.text(source);
            match text {
                "(" | "[" => depth += 1,
                ")" | "]" => depth = depth.saturating_sub(1),
                "<" => {
                    index = skip_generic(tokens, source, index, end);
                    continue;
                }
                "," | ":" if depth == 0 && collect_all_segments => {
                    push_segment(&mut segment, &mut names);
                }
                "{" | ";" if depth == 0 => break,
                _ => {}
            }
        } else if token.kind == TokenKind::Ident {
            let word = token.text(source);
            if collect_all_segments && matches!(word, "extends" | "implements" | "where") {
                break;
            }
            segment.push(word);
        }
        index += 1;
    }
    push_segment(&mut segment, &mut names);
    names
}

pub(super) fn collect_heritage(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    declarations: &[RelationshipDeclaration],
) -> (Vec<HeritageFact>, bool) {
    let mut facts = Vec::new();
    let mut truncated = false;
    for (index, declaration) in declarations.iter().enumerate() {
        if !matches!(
            declaration.kind,
            AppSymbolKind::Class | AppSymbolKind::Interface
        ) {
            continue;
        }
        let declaration_id = u32::try_from(index).unwrap_or(u32::MAX);
        let name_end = declaration.name_range.end;
        let range_end = declaration.range.end;
        let header: Vec<(usize, Token)> = tokens
            .iter()
            .enumerate()
            .filter(|(_, token)| token.start >= name_end && token.start < range_end)
            .take_while(|(_, token)| {
                if language == Language::Python {
                    !token.has_line_break_before()
                } else {
                    !(token.kind == TokenKind::Punct && token.text(source) == "{")
                        && !(token.kind == TokenKind::Ident && token.text(source) == "where")
                }
            })
            .collect();
        let Some((first_index, _)) = header.first().copied() else {
            continue;
        };
        let last_index = header.last().map_or(first_index, |(index, _)| index + 1);
        let mut names: Vec<String> = Vec::new();
        if language == Language::Python {
            if header
                .iter()
                .any(|(_, token)| token.kind == TokenKind::Punct && token.text(source) == "(")
            {
                let open = header
                    .iter()
                    .find(|(_, token)| token.kind == TokenKind::Punct && token.text(source) == "(")
                    .map(|(index, _)| *index)
                    .unwrap_or(first_index);
                names = base_names_in_range(tokens, source, open + 1, last_index, true);
            }
        } else if matches!(language, Language::CSharp | Language::Cpp) {
            if let Some((colon, _)) = header
                .iter()
                .find(|(_, token)| token.kind == TokenKind::Punct && token.text(source) == ":")
            {
                names = base_names_in_range(tokens, source, colon + 1, last_index, true);
            }
            if names.is_empty()
                && let Some((keyword, _)) = header.iter().find(|(_, token)| {
                    token.kind == TokenKind::Ident
                        && matches!(token.text(source), "extends" | "implements")
                })
            {
                names = base_names_in_range(tokens, source, keyword + 1, last_index, true);
            }
        } else {
            let mut scan = header
                .first()
                .map(|(index, _)| *index)
                .unwrap_or(first_index);
            while scan < last_index {
                let token = tokens.at(scan);
                if token.kind == TokenKind::Ident
                    && matches!(token.text(source), "extends" | "implements")
                {
                    let section_start = scan + 1;
                    let mut section_end = section_start;
                    while section_end < last_index {
                        let candidate = tokens.at(section_end);
                        if candidate.kind == TokenKind::Ident
                            && matches!(candidate.text(source), "extends" | "implements" | "where")
                        {
                            break;
                        }
                        if candidate.kind == TokenKind::Punct
                            && matches!(candidate.text(source), "{" | ";")
                        {
                            break;
                        }
                        section_end += 1;
                    }
                    for name in
                        base_names_in_range(tokens, source, section_start, section_end, true)
                    {
                        if !names.contains(&name) {
                            names.push(name);
                        }
                    }
                    scan = section_end;
                    continue;
                }
                scan += 1;
            }
        }
        for name in names {
            if facts.len() >= MAX_HERITAGE_FACTS {
                truncated = true;
                break;
            }
            facts.push(HeritageFact {
                declaration: declaration_id,
                name,
            });
        }
        if truncated {
            break;
        }
    }
    (facts, truncated)
}
