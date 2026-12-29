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
        let ch = source.get(p..).and_then(|s| s.chars().next())?;
        if !is_ident_start(ch) {
            break;
        }
        let mut seg_end = p + ch.len_utf8();
        while let Some(next) = source.get(seg_end..).and_then(|s| s.chars().next()) {
            if is_ident_continue(next) {
                seg_end += next.len_utf8();
            } else {
                break;
            }
        }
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
