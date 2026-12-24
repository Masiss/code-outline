//! Literal and regex scanning helpers for the lightweight token stream.

use crate::language::Language;

pub(super) fn is_ident_start(byte: u8) -> bool {
    byte == b'_' || byte == b'$' || byte.is_ascii_alphabetic() || byte >= 0x80
}

pub(super) fn is_ident_continue(byte: u8) -> bool {
    is_ident_start(byte) || byte.is_ascii_digit()
}

pub(super) fn scan_quoted(source: &str, start: usize, quote: u8, lane: Option<u8>) -> usize {
    let bytes = source.as_bytes();
    let mut index = start + 1;
    while index < bytes.len() {
        if let Some(end_quote) = lane
            && bytes[index] == end_quote
        {
            index += 1;
            while index < bytes.len() && bytes[index] == end_quote {
                index += 1;
            }
            if index < bytes.len() && bytes[index] == quote {
                return index + 1;
            }
            continue;
        }
        if bytes[index] == b'\\' {
            index += 2;
            continue;
        }
        if bytes[index] == quote {
            return index + 1;
        }
        index += 1;
    }
    bytes.len()
}

pub(super) fn scan_triple(source: &str, start: usize, quote: u8) -> usize {
    let bytes = source.as_bytes();
    let mut index = start + 3;
    while index + 2 < bytes.len() {
        if bytes[index] == b'\\' {
            index += 2;
            continue;
        }
        if bytes[index] == quote && bytes[index + 1] == quote && bytes[index + 2] == quote {
            return index + 3;
        }
        index += 1;
    }
    bytes.len()
}

pub(super) fn scan_rust_string(source: &str, start: usize) -> Option<(usize, bool)> {
    let bytes = source.as_bytes();
    let mut index = start;
    if bytes.get(index) == Some(&b'b') || bytes.get(index) == Some(&b'c') {
        index += 1;
    }
    if bytes.get(index) == Some(&b'r') {
        index += 1;
        let mut hashes = 0usize;
        while bytes.get(index) == Some(&b'#') {
            hashes += 1;
            index += 1;
        }
        if bytes.get(index) != Some(&b'"') {
            return None;
        }
        index += 1;
        while index < bytes.len() {
            if bytes[index] == b'"' {
                let mut tail = index + 1;
                let mut found = 0usize;
                while found < hashes && bytes.get(tail) == Some(&b'#') {
                    found += 1;
                    tail += 1;
                }
                if found == hashes {
                    return Some((tail, true));
                }
            }
            index += 1;
        }
        return Some((bytes.len(), true));
    }
    if start < index && bytes.get(index) == Some(&b'"') {
        return Some((scan_quoted(source, index, b'"', None), true));
    }
    if bytes.get(start) == Some(&b'\'') {
        let after = start + 1;
        if bytes.get(after) == Some(&b'\\') {
            return Some((scan_quoted(source, start, b'\'', None), true));
        }
        let mut index = after;
        while index < bytes.len() && is_ident_continue(bytes[index]) {
            index += 1;
        }
        if bytes.get(index) == Some(&b'\'') {
            return Some((index + 1, true));
        }
        return Some((index, false));
    }
    None
}

pub(super) fn scan_prefixed_string(
    source: &str,
    start: usize,
    language: Language,
) -> Option<usize> {
    let bytes = source.as_bytes();
    let rest = &bytes[start..];
    match language {
        Language::Python => {
            let mut index = 0usize;
            while index < rest.len() && index < 2 {
                let byte = rest[index].to_ascii_lowercase();
                if matches!(byte, b'r' | b'b' | b'f' | b'u') {
                    index += 1;
                } else {
                    break;
                }
            }
            if index > 0 && matches!(rest.get(index), Some(b'\'') | Some(b'"')) {
                let quote = rest[index];
                if rest.get(index + 1) == Some(&quote) && rest.get(index + 2) == Some(&quote) {
                    return Some(scan_triple(source, start + index, quote));
                }
                return Some(scan_quoted(source, start + index, quote, None));
            }
            None
        }
        Language::Rust => scan_rust_string(source, start).map(|(end, _)| end),
        Language::CSharp => {
            let mut index = 0usize;
            let mut verbatim = false;
            while index < rest.len() && index < 2 {
                match rest[index] {
                    b'@' => {
                        verbatim = true;
                        index += 1;
                    }
                    b'$' => index += 1,
                    _ => break,
                }
            }
            if index > 0 && rest.get(index) == Some(&b'"') {
                return Some(if verbatim {
                    scan_quoted(source, start + index, b'"', Some(b'"'))
                } else {
                    scan_quoted(source, start + index, b'"', None)
                });
            }
            None
        }
        Language::C | Language::Cpp | Language::Java => {
            if rest.first() == Some(&b'R') && rest.get(1) == Some(&b'"') {
                let delim_start = start + 2;
                let mut paren = delim_start;
                while paren < bytes.len() && bytes[paren] != b'(' {
                    paren += 1;
                }
                let delim = &source[delim_start..paren];
                let closing = format!("\"{delim}\"");
                return Some(
                    source[paren + 1..]
                        .find(&closing)
                        .map_or(bytes.len(), |offset| paren + 1 + offset + closing.len()),
                );
            }
            let mut index = 0usize;
            if rest.get(index) == Some(&b'u')
                && rest.get(index + 1) == Some(&b'8')
                && rest.get(index + 2) == Some(&b'"')
            {
                index += 2;
            } else if matches!(rest.first(), Some(b'L') | Some(b'u') | Some(b'U'))
                && rest.get(1) == Some(&b'"')
            {
                index += 1;
            }
            if index > 0 && rest.get(index) == Some(&b'"') {
                return Some(scan_quoted(source, start + index, b'"', None));
            }
            None
        }
        _ => None,
    }
}

pub(super) fn scan_js_regex(source: &str, start: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut index = start + 1;
    let mut in_class = false;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\\' {
            index += 2;
            continue;
        }
        if byte == b'\n' || byte == b'\r' {
            return None;
        }
        if byte == b'[' {
            in_class = true;
        } else if byte == b']' {
            in_class = false;
        } else if byte == b'/' && !in_class {
            index += 1;
            while index < bytes.len() && bytes[index].is_ascii_alphabetic() {
                index += 1;
            }
            return Some(index);
        }
        index += 1;
    }
    None
}

pub(super) fn keyword_allows_regex(text: &str) -> bool {
    matches!(
        text,
        "return"
            | "case"
            | "throw"
            | "else"
            | "do"
            | "typeof"
            | "instanceof"
            | "in"
            | "of"
            | "new"
            | "delete"
            | "void"
            | "yield"
            | "await"
    )
}

pub(super) fn is_js_like(language: Language) -> bool {
    matches!(
        language,
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
    )
}
