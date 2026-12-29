//! Lexical lookahead helpers for the shared declaration lexer.

use crate::engine::schema::TokenKindId;

pub(crate) use super::decl_validate::{
    preprocessor_diagnostics, trailing_operator_diagnostics, unmatched_bracket_diagnostics,
};

pub(crate) struct ScanItemConfig<'a> {
    pub(crate) collect_cuts: bool,
    pub(crate) cut_markers: &'a [&'a str],
    pub(crate) standalone_kind: Option<TokenKindId>,
    pub(crate) aggregate_tail_enabled: bool,
    pub(crate) macro_style_items: bool,
}

/// Consume a preprocessor directive starting at `start`, including backslash
/// continuations. Returns the end offset and whether this is an alternate
/// branch directive (`else`/`elif`).
pub(super) fn directive_end(source: &str, start: usize) -> (usize, bool) {
    let bytes = source.as_bytes();
    let mut p = start + 1;
    while p < bytes.len() && matches!(bytes[p], b' ' | b'\t') {
        p += 1;
    }
    let name_start = p;
    while p < bytes.len() && bytes[p].is_ascii_alphabetic() {
        p += 1;
    }
    let directive = &source[name_start..p];
    let skip_alternate = matches!(directive, "else" | "elif");
    let mut pos = start;
    let mut block_comment = false;
    loop {
        let line_start = pos;
        while pos < bytes.len() {
            if block_comment {
                if bytes.get(pos) == Some(&b'*') && bytes.get(pos + 1) == Some(&b'/') {
                    block_comment = false;
                    pos += 2;
                } else {
                    pos += 1;
                }
                continue;
            }
            if bytes.get(pos) == Some(&b'/') && bytes.get(pos + 1) == Some(&b'*') {
                block_comment = true;
                pos += 2;
                continue;
            }
            if matches!(bytes.get(pos), Some(b'\n' | b'\r')) {
                break;
            }
            pos += 1;
        }
        let continued = block_comment || {
            let mut trimmed = pos;
            while trimmed > line_start && matches!(bytes[trimmed - 1], b' ' | b'\t') {
                trimmed -= 1;
            }
            trimmed > line_start && bytes[trimmed - 1] == b'\\'
        };
        if !continued {
            break;
        }
        if bytes.get(pos) == Some(&b'\r') {
            pos += 1;
        }
        if bytes.get(pos) == Some(&b'\n') {
            pos += 1;
        } else {
            break;
        }
    }
    (pos, skip_alternate)
}

/// Skip a preprocessor alternate branch through its matching `#endif`.
pub(crate) fn skip_alternate_branch(source: &str, mut pos: usize) -> usize {
    let bytes = source.as_bytes();
    let mut depth = 1i32;
    let mut in_block_comment = false;
    while pos < bytes.len() && depth > 0 {
        if in_block_comment {
            if bytes[pos] == b'*' && bytes.get(pos + 1) == Some(&b'/') {
                in_block_comment = false;
                pos += 2;
            } else {
                pos += 1;
            }
            continue;
        }
        if matches!(bytes[pos], b'\n' | b'\r') {
            pos += 1;
            continue;
        }
        let line_start = pos;
        let mut lead = pos;
        while matches!(bytes.get(lead), Some(b' ' | b'\t')) {
            lead += 1;
        }
        if bytes.get(lead) == Some(&b'#') {
            let (end, _) = directive_end(source, lead);
            let rest = source.get(lead + 1..end).unwrap_or("");
            let rest = rest.trim_start_matches([' ', '\t']);
            let word_len = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
            let word = &rest[..word_len];
            if matches!(word, "if" | "ifdef" | "ifndef") {
                depth += 1;
            } else if word == "endif" {
                depth -= 1;
            }
            pos = end.max(line_start + 1);
            continue;
        }
        while pos < bytes.len() && !matches!(bytes[pos], b'\n' | b'\r') {
            if bytes[pos] == b'/' && bytes.get(pos + 1) == Some(&b'/') {
                while pos < bytes.len() && !matches!(bytes[pos], b'\n' | b'\r') {
                    pos += 1;
                }
                break;
            }
            if bytes[pos] == b'/' && bytes.get(pos + 1) == Some(&b'*') {
                in_block_comment = true;
                pos += 2;
                break;
            }
            if matches!(bytes[pos], b'"' | b'\'') {
                let quote = bytes[pos];
                pos += 1;
                while pos < bytes.len() && bytes[pos] != quote {
                    pos += if bytes[pos] == b'\\' { 2 } else { 1 };
                }
                pos = (pos + 1).min(bytes.len());
                continue;
            }
            pos += 1;
        }
    }
    pos
}

/// End offset after a C/C++ `__attribute__((...))` trivia group.
pub(super) fn attribute_group_end(source: &str, word_end: usize) -> usize {
    let bytes = source.as_bytes();
    let mut pos = word_end;
    while pos < bytes.len() && matches!(bytes[pos], b' ' | b'\t' | b'\r' | b'\n') {
        pos += 1;
    }
    if bytes.get(pos) != Some(&b'(') {
        return word_end;
    }
    let mut depth = 0i32;
    while pos < bytes.len() {
        match bytes[pos] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return pos + 1;
                }
            }
            b'"' | b'\'' => {
                let quote = bytes[pos];
                pos += 1;
                while pos < bytes.len() && bytes[pos] != quote {
                    pos += if bytes[pos] == b'\\' { 2 } else { 1 };
                }
            }
            _ => {}
        }
        pos += 1;
    }
    word_end
}

/// Fold `macroname(args)` into one identifier token when immediately followed
/// by another `(` (C function-name macro decoration).
pub(super) fn fold_function_macro_end(source: &str, ident_end: usize) -> usize {
    let bytes = source.as_bytes();
    if bytes.get(ident_end) != Some(&b'(') {
        return ident_end;
    }
    let mut scan = ident_end + 1;
    let mut depth = 1i32;
    while scan < bytes.len() && depth > 0 {
        match bytes[scan] {
            b'(' => depth += 1,
            b')' => depth -= 1,
            _ => {}
        }
        scan += 1;
    }
    if depth == 0 && bytes.get(scan) == Some(&b'(') {
        scan
    } else {
        ident_end
    }
}

/// End offset after a C/C++ backslash line continuation.
pub(super) fn line_continuation_end(source: &str, start: usize) -> usize {
    let bytes = source.as_bytes();
    let mut pos = start + 1;
    if bytes.get(pos) == Some(&b'\r') {
        pos += 1;
        if bytes.get(pos) == Some(&b'\n') {
            pos += 1;
        }
    } else if bytes.get(pos) == Some(&b'\n') {
        pos += 1;
    }
    pos
}

/// Validate preprocessor-only hazards that the declaration lexer treats as
/// opaque trivia: unmatched conditional directives at EOF, and comments or
/// string literals that begin inside directives and remain open at EOF.
/// Missing-operand validation shared by brace/semicolon generated grammars
/// whose item grammars model statement/expression bodies as balanced token
/// groups. Deliberately excludes `<`, `>`, shifts and arrows because those
/// appear in valid generic/template/arrow syntax; only unambiguously binary
/// operators whose right-hand operand is absent before a closer are flagged.
pub(super) fn preceded_by_operator_word(source: &str, start: usize) -> bool {
    let bytes = source.as_bytes();
    let mut index = start;
    while index > 0 && bytes[index - 1].is_ascii_whitespace() {
        index -= 1;
    }
    let end = index;
    while index > 0 && (bytes[index - 1].is_ascii_alphanumeric() || bytes[index - 1] == b'_') {
        index -= 1;
    }
    &source[index..end] == "operator"
}

pub(super) fn at_line_start(source: &str, pos: usize) -> bool {
    let bytes = source.as_bytes();
    let mut index = pos;
    while index > 0 {
        let byte = bytes[index - 1];
        if byte == b'\n' || byte == b'\r' {
            break;
        }
        if !byte.is_ascii_whitespace() {
            return false;
        }
        index -= 1;
    }
    true
}
