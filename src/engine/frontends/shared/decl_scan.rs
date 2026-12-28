//! Lexical lookahead helpers for the shared declaration lexer.

use crate::engine::schema::TokenKindId;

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
    loop {
        let line_start = pos;
        while pos < bytes.len() && !matches!(bytes[pos], b'\n' | b'\r') {
            pos += 1;
        }
        let mut trimmed = pos;
        while trimmed > line_start && matches!(bytes[trimmed - 1], b' ' | b'\t') {
            trimmed -= 1;
        }
        if !(trimmed > line_start && bytes[trimmed - 1] == b'\\') {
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
pub(super) fn skip_alternate_branch(source: &str, mut pos: usize) -> usize {
    let bytes = source.as_bytes();
    let mut depth = 1i32;
    while pos < bytes.len() && depth > 0 {
        if bytes[pos] == b'\r' {
            pos += 1;
            if bytes.get(pos) == Some(&b'\n') {
                pos += 1;
            }
            continue;
        }
        if bytes[pos] == b'\n' {
            pos += 1;
            continue;
        }
        let line_start = pos;
        while pos < bytes.len() && !matches!(bytes[pos], b'\n' | b'\r') {
            pos += 1;
        }
        let line = &source[line_start..pos];
        let trimmed = line.trim_start_matches([' ', '\t']);
        if let Some(rest) = trimmed.strip_prefix('#') {
            let rest = rest.trim_start_matches([' ', '\t']);
            let end = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
            let word = &rest[..end];
            if matches!(word, "if" | "ifdef" | "ifndef") {
                depth += 1;
            } else if word == "endif" {
                depth -= 1;
            }
        }
    }
    pos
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

/// Extend a C++ `operator` identifier through its symbolic punctuation name.
pub(super) fn operator_name_end(source: &str, start: usize, mut end: usize) -> usize {
    let bytes = source.as_bytes();
    if &source[start..end] != "operator" {
        return end;
    }
    // `operator()` / `operator[]` are only valid as the whole symbolic name;
    // after any symbol has been consumed, a following `()` belongs to the
    // parameter list or expression, not the operator name (for example
    // `operator*()` must keep its parentheses as a function header).
    let pair_allowed = end;
    while let Some(&b) = bytes.get(end) {
        if b"~!%^&*+=|?:<>/-".contains(&b) {
            end += 1;
        } else if end == pair_allowed
            && ((b == b'[' && bytes.get(end + 1) == Some(&b']'))
                || (b == b'(' && bytes.get(end + 1) == Some(&b')')))
        {
            end += 2;
        } else {
            break;
        }
    }
    end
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
