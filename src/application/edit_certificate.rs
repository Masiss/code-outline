//! Shared conservative line-edit certificates used by outline and
//! relationship incremental patchers.

use crate::language::Language;

/// A line is certifiably self-contained only when it has no construct that can
/// span or alter the lexical/parser state of adjacent lines: comments,
/// strings/templates, directives, escapes, region markup or unbalanced
/// delimiters. It must end as a complete statement/declaration and, for
/// Python, not be an indented/block-header line. Other shapes are left to a
/// full parse/extraction fallback.
pub(crate) fn line_is_self_contained(language: Language, line: &str) -> bool {
    let Some(trimmed) = line
        .strip_suffix('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
    else {
        return false;
    };
    if trimmed.is_empty()
        || trimmed.as_bytes()[0].is_ascii_whitespace()
        || trimmed.bytes().any(|byte| {
            matches!(
                byte,
                b'\'' | b'"' | b'`' | b'\\' | b'/' | b'#' | b'<' | b'\0' | b'\r' | b'\n'
            )
        })
    {
        return false;
    }
    let mut parens = 0i32;
    let mut brackets = 0i32;
    let mut braces = 0i32;
    for byte in trimmed.bytes() {
        match byte {
            b'(' => parens += 1,
            b')' => parens -= 1,
            b'[' => brackets += 1,
            b']' => brackets -= 1,
            b'{' => braces += 1,
            b'}' => braces -= 1,
            _ => {}
        }
        if parens < 0 || brackets < 0 || braces < 0 {
            return false;
        }
    }
    if parens != 0 || brackets != 0 || braces != 0 {
        return false;
    }
    if language == Language::Python {
        !trimmed.ends_with(':') && !trimmed.ends_with(';')
    } else {
        trimmed.ends_with(';') || trimmed.ends_with('}')
    }
}
