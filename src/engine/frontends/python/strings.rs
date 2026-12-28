//! Lossless Python string, f-string and t-string lexical scanners.

pub(super) fn string_prefix_len(bytes: &[u8], pos: usize) -> Option<usize> {
    let len = bytes.len();
    let quote_at = |index: usize| bytes.get(index).is_some_and(|b| matches!(b, b'\'' | b'"'));
    if pos < len && quote_at(pos) {
        return Some(0);
    }
    let first = *bytes.get(pos)?;
    if matches!(
        first,
        b'r' | b'R' | b'u' | b'U' | b'b' | b'B' | b'f' | b'F' | b't' | b'T'
    ) {
        if quote_at(pos + 1) {
            return Some(1);
        }
        if let Some(second) = bytes.get(pos + 1)
            && matches!(
                second,
                b'r' | b'R' | b'b' | b'B' | b'f' | b'F' | b't' | b'T'
            )
            && quote_at(pos + 2)
        {
            return Some(2);
        }
    }
    None
}

pub(super) fn scan_string(source: &str, start: usize, prefix: usize) -> (usize, bool) {
    let bytes = source.as_bytes();
    let quote = bytes[start + prefix];
    let triple = bytes.get(start + prefix + 1) == Some(&quote)
        && bytes.get(start + prefix + 2) == Some(&quote);
    let formatted = source[start..start + prefix]
        .bytes()
        .any(|b| matches!(b, b'f' | b'F' | b't' | b'T'));
    let body = start + prefix + if triple { 3 } else { 1 };
    if formatted {
        return scan_formatted_string(source, body, quote, triple, 0);
    }
    let mut index = body;
    let mut escaped = false;
    while index < bytes.len() {
        let byte = bytes[index];
        if triple {
            if !escaped
                && byte == quote
                && bytes.get(index + 1) == Some(&quote)
                && bytes.get(index + 2) == Some(&quote)
            {
                return (index + 3, true);
            }
        } else if !escaped && byte == quote {
            return (index + 1, true);
        } else if !escaped && byte == b'\n' {
            return (index, false);
        }
        if escaped {
            escaped = false;
        } else if byte == b'\\' {
            escaped = true;
        }
        index += 1;
    }
    (bytes.len(), false)
}

fn scan_formatted_string(
    source: &str,
    mut index: usize,
    quote: u8,
    triple: bool,
    depth: u32,
) -> (usize, bool) {
    let bytes = source.as_bytes();
    if depth > 64 {
        return (bytes.len(), false);
    }
    while index < bytes.len() {
        let byte = bytes[index];
        if byte == b'\\' {
            if bytes
                .get(index + 1)
                .is_some_and(|next| matches!(next, b'{' | b'}'))
            {
                index += 1;
                continue;
            }
            index = (index + 2).min(bytes.len());
            continue;
        }
        if !triple && byte == b'\n' {
            return (index, false);
        }
        if byte == quote {
            if triple {
                if bytes.get(index + 1) == Some(&quote) && bytes.get(index + 2) == Some(&quote) {
                    return (index + 3, true);
                }
                index += 1;
                continue;
            }
            return (index + 1, true);
        }
        if byte == b'{' {
            if bytes.get(index + 1) == Some(&b'{') {
                index += 2;
                continue;
            }
            let (next, closed) = scan_formatted_expression(source, index + 1, depth + 1);
            if !closed {
                return (bytes.len(), false);
            }
            index = next;
            continue;
        }
        if byte == b'}' {
            if bytes.get(index + 1) == Some(&b'}') {
                index += 2;
                continue;
            }
            // A single `}` outside an interpolation is a syntax error in
            // Python f-strings; stop so the lexer emits UnclosedDelimiter.
            return (index, false);
        }
        index += 1;
    }
    (bytes.len(), false)
}

fn scan_formatted_expression(source: &str, mut index: usize, depth: u32) -> (usize, bool) {
    let bytes = source.as_bytes();
    let mut brackets = 0usize;
    while index < bytes.len() {
        if depth > 64 {
            return (bytes.len(), false);
        }
        let byte = bytes[index];
        if byte == b'#' {
            while index < bytes.len() && !matches!(bytes[index], b'\n' | b'\r') {
                index += 1;
            }
            continue;
        }
        if byte == b'{' || byte == b'(' || byte == b'[' {
            brackets += 1;
            index += 1;
            continue;
        }
        if byte == b'}' {
            if brackets == 0 {
                return (index + 1, true);
            }
            brackets -= 1;
            index += 1;
            continue;
        }
        if byte == b')' || byte == b']' {
            brackets = brackets.saturating_sub(1);
            index += 1;
            continue;
        }
        if byte == b':' && brackets == 0 {
            return scan_format_spec(source, index + 1, depth);
        }
        if let Some(prefix) = string_prefix_len(bytes, index) {
            let (end, _closed) = scan_string(source, index, prefix);
            index = end.max(index + 1);
            continue;
        }
        index += 1;
    }
    (bytes.len(), false)
}

fn scan_format_spec(source: &str, mut index: usize, depth: u32) -> (usize, bool) {
    let bytes = source.as_bytes();
    while index < bytes.len() {
        if depth > 64 {
            return (bytes.len(), false);
        }
        if bytes[index] == b'}' {
            return (index + 1, true);
        }
        if bytes[index] == b'{' {
            let (next, closed) = scan_formatted_expression(source, index + 1, depth + 1);
            if !closed {
                return (bytes.len(), false);
            }
            index = next;
            continue;
        }
        index += 1;
    }
    (bytes.len(), false)
}
