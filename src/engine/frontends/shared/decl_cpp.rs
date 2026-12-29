//! C++-specific declaration-lexer helpers (operator names, macro lines,
//! attributes).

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

pub(super) fn cpp_macro_call_line_end(source: &str, open: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    if bytes.get(open) != Some(&b'(') {
        return None;
    }
    let mut pos = open + 1;
    let mut depth = 1i32;
    while pos < bytes.len() && depth > 0 {
        match bytes[pos] {
            b'(' => {
                depth += 1;
                pos += 1;
            }
            b')' => {
                depth -= 1;
                pos += 1;
            }
            b'"' | b'\'' => {
                let quote = bytes[pos];
                pos += 1;
                while pos < bytes.len() && bytes[pos] != quote {
                    pos += if bytes[pos] == b'\\' { 2 } else { 1 };
                }
                if pos < bytes.len() {
                    pos += 1;
                }
            }
            b'/' if bytes.get(pos + 1) == Some(&b'*') => {
                pos += 2;
                while pos + 1 < bytes.len() && !(bytes[pos] == b'*' && bytes[pos + 1] == b'/') {
                    pos += 1;
                }
                pos = (pos + 2).min(bytes.len());
            }
            b'/' if bytes.get(pos + 1) == Some(&b'/') => {
                while pos < bytes.len() && !matches!(bytes[pos], b'\n' | b'\r') {
                    pos += 1;
                }
            }
            _ => pos += 1,
        }
    }
    if depth != 0 {
        return None;
    }
    let end = pos;
    // The macro call must be the only code on its line (trailing comments ok).
    let mut line_tail = end;
    loop {
        while matches!(bytes.get(line_tail), Some(b' ' | b'\t')) {
            line_tail += 1;
        }
        if bytes.get(line_tail) == Some(&b'/') && bytes.get(line_tail + 1) == Some(&b'/') {
            while line_tail < bytes.len() && !matches!(bytes[line_tail], b'\n' | b'\r') {
                line_tail += 1;
            }
            break;
        }
        if bytes.get(line_tail) == Some(&b'/') && bytes.get(line_tail + 1) == Some(&b'*') {
            line_tail += 2;
            while line_tail + 1 < bytes.len()
                && !(bytes[line_tail] == b'*' && bytes[line_tail + 1] == b'/')
            {
                line_tail += 1;
            }
            line_tail = (line_tail + 2).min(bytes.len());
            continue;
        }
        break;
    }
    if !matches!(bytes.get(line_tail), None | Some(b'\n' | b'\r')) {
        return None;
    }
    // Directives/usages are followed by another declaration or directive, not
    // a block/expression continuation.
    let mut next = line_tail;
    loop {
        while matches!(bytes.get(next), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            next += 1;
        }
        if bytes.get(next) == Some(&b'/') && bytes.get(next + 1) == Some(&b'/') {
            while next < bytes.len() && !matches!(bytes[next], b'\n' | b'\r') {
                next += 1;
            }
            continue;
        }
        if bytes.get(next) == Some(&b'/') && bytes.get(next + 1) == Some(&b'*') {
            next += 2;
            while next + 1 < bytes.len() && !(bytes[next] == b'*' && bytes[next + 1] == b'/') {
                next += 1;
            }
            next = (next + 2).min(bytes.len());
            continue;
        }
        break;
    }
    match bytes.get(next) {
        None | Some(b'#' | b'a'..=b'z' | b'A'..=b'Z' | b'_') => Some(end),
        Some(b'[') if bytes.get(next + 1) == Some(&b'[') => Some(end),
        _ => None,
    }
}

pub(super) fn cpp_attribute_end(source: &str, start: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    if bytes.get(start..start + 2) != Some(b"[[") {
        return None;
    }
    let mut pos = start + 2;
    while pos + 1 < bytes.len() {
        if bytes[pos] == b' ' || bytes[pos] == b'\t' || bytes[pos] == b'\n' || bytes[pos] == b'\r' {
            pos += 1;
            continue;
        }
        if bytes[pos] == b']' && bytes[pos + 1] == b']' {
            return Some(pos + 2);
        }
        if bytes[pos] == b'"' || bytes[pos] == b'\'' {
            let quote = bytes[pos];
            pos += 1;
            while pos < bytes.len() && bytes[pos] != quote {
                pos += if bytes[pos] == b'\\' { 2 } else { 1 };
            }
            pos += 1;
        } else {
            pos += 1;
        }
    }
    None
}

/// Return the new end offset when a C++ uppercase macro line or macro-call
/// line should be lexed as lossless modifier trivia.
pub(super) fn bare_macro_line_token(source: &str, start: usize, word_end: usize) -> Option<usize> {
    let word = source.get(start..word_end)?;
    if word.len() < 4
        || !word
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
        || !word.bytes().any(|byte| byte.is_ascii_uppercase())
    {
        return None;
    }
    let bytes = source.as_bytes();
    if bytes.get(word_end) == Some(&b'(') {
        return cpp_macro_call_line_end(source, word_end);
    }
    let mut index = word_end;
    while matches!(bytes.get(index), Some(b' ' | b'\t')) {
        index += 1;
    }
    if matches!(bytes.get(index), None | Some(b'\n' | b'\r')) {
        Some(word_end)
    } else {
        None
    }
}

pub(super) fn cpp_multi_punct_end(source: &str, start: usize) -> Option<usize> {
    let rest = source.get(start..)?;
    for op in ["<<=", ">>=", "<<", "<=", ">="] {
        if rest.starts_with(op) {
            return Some(start + op.len());
        }
    }
    None
}

pub(super) fn non_sealed_modifier_end(
    source: &str,
    start: usize,
    current: usize,
    enabled: bool,
) -> usize {
    if !enabled
        || !source
            .get(start..)
            .is_some_and(|rest| rest.starts_with("non-sealed"))
    {
        return current;
    }
    let boundary = source
        .as_bytes()
        .get(start + 10)
        .is_none_or(|byte| !(*byte == b'_' || byte.is_ascii_alphanumeric() || *byte >= 0x80));
    if boundary { start + 10 } else { current }
}

pub(super) fn apply_bare_macro_line(
    source: &str,
    start: usize,
    current: usize,
    enabled: bool,
) -> (usize, bool) {
    if !enabled {
        return (current, false);
    }
    match bare_macro_line_token(source, start, current) {
        Some(end) => (end, true),
        None => (current, false),
    }
}

pub(super) fn template_macro_modifier(source: &str, pos: usize, word: &str) -> bool {
    if word != "template" {
        return false;
    }
    let rest = source[pos..].trim_start();
    let keyword: String = rest
        .chars()
        .take_while(|ch| ch.is_ascii_alphabetic())
        .collect();
    !rest.starts_with('<')
        && !matches!(
            keyword.as_str(),
            "class" | "struct" | "union" | "enum" | "namespace" | "using"
        )
}
