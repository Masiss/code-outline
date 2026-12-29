//! Cursor lookahead for path-qualified Rust macro invocations.

pub(super) fn path_macro_open(
    source: &str,
    ident_end: usize,
    is_ident_start: impl Fn(char) -> bool,
    is_ident_continue: impl Fn(char) -> bool,
) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut path_end = ident_end;
    while bytes.get(path_end) == Some(&b':') && bytes.get(path_end + 1) == Some(&b':') {
        let mut p = path_end + 2;
        while bytes.get(p).is_some_and(u8::is_ascii_whitespace) {
            p += 1;
        }
        let Some(seg_end) = ident_segment_end(source, p, &is_ident_start, &is_ident_continue)
        else {
            break;
        };
        path_end = seg_end;
    }
    if path_end == ident_end || bytes.get(path_end) != Some(&b'!') {
        return None;
    }
    let mut p = path_end + 1;
    while bytes.get(p).is_some_and(u8::is_ascii_whitespace) {
        p += 1;
    }
    matches!(bytes.get(p), Some(b'(' | b'[' | b'{')).then_some(p)
}

/// End offset of a Rust raw string starting at `pos` (`r#"..."#`, `br#"..."#`).
pub(super) fn raw_string_end(source: &str, pos: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut p = pos;
    if bytes.get(p) == Some(&b'b') && bytes.get(p + 1) == Some(&b'r') {
        p += 2;
    } else if bytes.get(p) == Some(&b'r') {
        p += 1;
    } else {
        return None;
    }
    let mut hashes = 0usize;
    while bytes.get(p) == Some(&b'#') {
        p += 1;
        hashes += 1;
    }
    if bytes.get(p) != Some(&b'"') {
        return None;
    }
    p += 1;
    while p < bytes.len() {
        if bytes[p] == b'"'
            && bytes
                .get(p + 1..p + 1 + hashes)
                .is_some_and(|trail| trail.iter().all(|b| *b == b'#'))
        {
            return Some(p + 1 + hashes);
        }
        p += 1;
    }
    Some(bytes.len())
}

fn ident_segment_end(
    source: &str,
    p: usize,
    is_ident_start: &impl Fn(char) -> bool,
    is_ident_continue: &impl Fn(char) -> bool,
) -> Option<usize> {
    let raw = source.get(p..).is_some_and(|rest| rest.starts_with("r#"));
    let start = if raw { p + 2 } else { p };
    let ch = source.get(start..).and_then(|s| s.chars().next())?;
    if !is_ident_start(ch) {
        return None;
    }
    let mut end = start + ch.len_utf8();
    while let Some(next) = source.get(end..).and_then(|s| s.chars().next()) {
        if is_ident_continue(next) {
            end += next.len_utf8();
        } else {
            break;
        }
    }
    Some(end)
}

pub(super) fn raw_ident_macro_open(
    source: &str,
    ident_end: usize,
    is_ident_start: impl Fn(char) -> bool,
    is_ident_continue: impl Fn(char) -> bool,
) -> Option<usize> {
    if let Some(open) = path_macro_open(source, ident_end, &is_ident_start, &is_ident_continue) {
        return Some(open);
    }
    let bytes = source.as_bytes();
    if bytes.get(ident_end) != Some(&b'!') {
        return None;
    }
    let mut p = ident_end + 1;
    while bytes.get(p).is_some_and(u8::is_ascii_whitespace) {
        p += 1;
    }
    matches!(bytes.get(p), Some(b'(' | b'[' | b'{')).then_some(p)
}

/// End offset (including newline) of a Ruby-style shebang line at crate start.
pub(super) fn shebang_end(source: &str) -> Option<usize> {
    if !source.starts_with("#!") || source.starts_with("#![") {
        return None;
    }
    let end = source.find('\n').map_or(source.len(), |index| index + 1);
    Some(end)
}

/// End offset of experimental Rust crate-root frontmatter (after optional
/// shebang): a line of at least three hyphens closed by a line with the same
/// number of hyphens.
pub(super) fn frontmatter_end(source: &str, pos: usize) -> Option<usize> {
    let prefix = source.get(..pos)?;
    let without_shebang = if prefix.starts_with("#!") && !prefix.starts_with("#![") {
        prefix.split_once('\n').map_or("", |(_, rest)| rest)
    } else {
        prefix
    };
    if !without_shebang.trim().is_empty() {
        return None;
    }
    let line_end = source.get(pos..)?.find('\n')? + pos;
    let opener = source.get(pos..line_end)?;
    let hyphens = opener.bytes().take_while(|byte| *byte == b'-').count();
    if hyphens < 3 || hyphens != opener.len() {
        return None;
    }
    let mut cursor = line_end + 1;
    while cursor < source.len() {
        let end = source[cursor..]
            .find('\n')
            .map_or(source.len(), |offset| cursor + offset);
        let line = source.get(cursor..end)?;
        if line.len() == hyphens && line.bytes().all(|byte| byte == b'-') {
            return Some((end + 1).min(source.len()));
        }
        cursor = end + 1;
    }
    None
}
