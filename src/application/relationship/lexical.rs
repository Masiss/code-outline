//! Conservative bounded lexical token scanning for relationship candidates.
//! Comments and strings are skipped; candidates never claim semantic binding.

use unicode_ident::{is_xid_continue, is_xid_start};

use crate::language::Language;

pub(super) struct ScanState {
    pub(super) chain: Vec<String>,
    pub(super) expect_qualifier: bool,
    pub(super) expect_binding: bool,
}

impl ScanState {
    pub(super) fn new() -> Self {
        Self {
            chain: Vec::new(),
            expect_qualifier: false,
            expect_binding: false,
        }
    }

    pub(super) fn reset(&mut self) {
        self.chain.clear();
        self.expect_qualifier = false;
        self.expect_binding = false;
    }
}

pub(super) struct RawUsage<'a> {
    pub(super) name: &'a str,
    pub(super) start: usize,
    pub(super) end: usize,
    pub(super) qualified: bool,
    pub(super) qualifier: Vec<String>,
    pub(super) call: bool,
    pub(super) binding: bool,
}

pub(super) fn scan_next<'a>(
    source: &'a str,
    language: Language,
    index: usize,
    state: &mut ScanState,
) -> Option<(usize, Option<RawUsage<'a>>)> {
    let bytes = source.as_bytes();
    if index >= bytes.len() {
        return None;
    }
    let b = bytes[index];
    if b.is_ascii_whitespace() {
        return Some((index + 1, None));
    }
    // Comments and strings are skipped conservatively and reset the chain.
    if language == Language::Python && b == b'#' {
        let end = source[index..]
            .find('\n')
            .map_or(source.len(), |at| index + at);
        state.reset();
        return Some((end, None));
    }
    if b == b'/' && bytes.get(index + 1) == Some(&b'/') {
        let end = source[index..]
            .find('\n')
            .map_or(source.len(), |at| index + at);
        state.reset();
        return Some((end, None));
    }
    if b == b'/' && bytes.get(index + 1) == Some(&b'*') {
        let end = block_comment_end(source, index, language == Language::Rust);
        state.reset();
        return Some((end, None));
    }
    if language == Language::Rust
        && b == b'r'
        && let Some(end) = rust_raw_string_end(source, index)
    {
        state.reset();
        return Some((end, None));
    }
    if matches!(
        language,
        Language::JavaScript | Language::TypeScript | Language::Go
    ) && b == b'`'
    {
        let end = quoted_end(source, index, b'`');
        state.reset();
        return Some((end, None));
    }
    if language == Language::Python
        && (source[index..].starts_with("\"\"\"") || source[index..].starts_with("'''"))
    {
        let quote = b;
        let mut end = index + 3;
        while end < bytes.len() {
            if bytes[end] == quote
                && source[end..].starts_with(if quote == b'"' { "\"\"\"" } else { "'''" })
            {
                end += 3;
                break;
            }
            end += 1;
        }
        state.reset();
        return Some((end.min(source.len()), None));
    }
    if b == b'"' || b == b'\'' {
        if language == Language::Rust
            && b == b'\''
            && let Some(end) = rust_lifetime_or_char_end(source, index)
        {
            state.reset();
            return Some((end, None));
        }
        let end = quoted_end(source, index, b);
        state.reset();
        return Some((end, None));
    }
    if b.is_ascii_digit() {
        let mut end = index + 1;
        while end < bytes.len()
            && (bytes[end].is_ascii_alphanumeric() || matches!(bytes[end], b'_' | b'.'))
        {
            end += 1;
        }
        state.reset();
        return Some((end, None));
    }
    if b == b'.' {
        state.expect_qualifier = true;
        return Some((index + 1, None));
    }
    if b == b':' && bytes.get(index + 1) == Some(&b':') {
        state.expect_qualifier = true;
        return Some((index + 2, None));
    }
    if is_ident_start(source, index) {
        let end = scan_ident(source, index);
        let name = &source[index..end];
        let call = next_non_ws_byte(source, end) == Some(b'(');
        if is_keyword(language, name) {
            let binding_keyword = matches!(name, "let" | "const" | "var");
            let keep_binding = state.expect_binding && name == "mut";
            state.reset();
            if binding_keyword || keep_binding {
                state.expect_binding = true;
            }
            return Some((end, None));
        }
        let binding = state.expect_binding;
        state.expect_binding = false;
        let qualified = state.expect_qualifier;
        let qualifier = if qualified {
            state.chain.clone()
        } else {
            Vec::new()
        };
        if qualified {
            state.chain.push(name.to_owned());
        } else {
            state.chain.clear();
            state.chain.push(name.to_owned());
        }
        state.expect_qualifier = false;
        return Some((
            end,
            Some(RawUsage {
                name,
                start: index,
                end,
                qualified,
                qualifier,
                call,
                binding,
            }),
        ));
    }
    state.reset();
    Some((index + 1, None))
}

fn is_ident_start(source: &str, index: usize) -> bool {
    let Some(ch) = source[index..].chars().next() else {
        return false;
    };
    ch == '_' || ch == '$' || is_xid_start(ch)
}

fn scan_ident(source: &str, start: usize) -> usize {
    let mut end = start;
    for (offset, ch) in source[start..].char_indices() {
        if offset == 0 {
            end = start + ch.len_utf8();
            continue;
        }
        if ch == '_' || ch == '$' || is_xid_continue(ch) {
            end = start + offset + ch.len_utf8();
        } else {
            break;
        }
    }
    end
}

fn next_non_ws_byte(source: &str, start: usize) -> Option<u8> {
    source
        .as_bytes()
        .iter()
        .skip(start)
        .copied()
        .find(|byte| !byte.is_ascii_whitespace())
}

fn quoted_end(source: &str, start: usize, quote: u8) -> usize {
    let bytes = source.as_bytes();
    let mut index = start + 1;
    while index < bytes.len() {
        if bytes[index] == b'\\' {
            index = (index + 2).min(bytes.len());
            continue;
        }
        if bytes[index] == quote {
            return index + 1;
        }
        if matches!(bytes[index], b'\n' | b'\r') {
            return index;
        }
        index += 1;
    }
    bytes.len()
}

fn block_comment_end(source: &str, start: usize, nested: bool) -> usize {
    let bytes = source.as_bytes();
    let mut index = start + 2;
    let mut depth = 1usize;
    while index + 1 < bytes.len() {
        if nested && bytes[index] == b'/' && bytes[index + 1] == b'*' {
            depth += 1;
            index += 2;
        } else if bytes[index] == b'*' && bytes[index + 1] == b'/' {
            depth -= 1;
            index += 2;
            if depth == 0 {
                return index;
            }
        } else {
            index += 1;
        }
    }
    bytes.len()
}

fn rust_raw_string_end(source: &str, start: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut index = start + 1;
    let mut hashes = 0usize;
    while bytes.get(index) == Some(&b'#') {
        hashes += 1;
        index += 1;
    }
    if bytes.get(index) != Some(&b'"') {
        return None;
    }
    index += 1;
    let mut current = index;
    while current < bytes.len() {
        if bytes[current] == b'"' {
            let mut tail = current + 1;
            let mut matched = 0usize;
            while matched < hashes && bytes.get(tail) == Some(&b'#') {
                matched += 1;
                tail += 1;
            }
            if matched == hashes {
                return Some(tail);
            }
        }
        current += 1;
    }
    Some(bytes.len())
}

fn rust_lifetime_or_char_end(source: &str, start: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut index = start + 1;
    if index >= bytes.len() {
        return None;
    }
    if bytes[index] == b'\\' {
        index += 2;
        if bytes.get(index) == Some(&b'\'') {
            return Some(index + 1);
        }
        return Some(index.min(bytes.len()));
    }
    let first = source[index..].chars().next()?;
    index += first.len_utf8();
    if bytes.get(index) == Some(&b'\'') {
        return Some(index + 1);
    }
    // A Rust lifetime `'ident` has no closing quote: skip it completely.
    while index < bytes.len() && is_ident_continue_at(source, index) {
        let ch = source[index..].chars().next()?;
        index += ch.len_utf8();
    }
    Some(index)
}

fn is_ident_continue_at(source: &str, index: usize) -> bool {
    source[index..]
        .chars()
        .next()
        .is_some_and(|ch| ch == '_' || ch == '$' || is_xid_continue(ch))
}

fn is_keyword(language: Language, word: &str) -> bool {
    let common = matches!(
        word,
        "if" | "else"
            | "for"
            | "while"
            | "return"
            | "break"
            | "continue"
            | "in"
            | "of"
            | "new"
            | "class"
            | "function"
            | "fn"
            | "def"
            | "let"
            | "var"
            | "const"
            | "mut"
            | "pub"
            | "struct"
            | "enum"
            | "trait"
            | "impl"
            | "mod"
            | "use"
            | "type"
            | "match"
            | "case"
            | "switch"
            | "default"
            | "import"
            | "export"
            | "from"
            | "as"
            | "try"
            | "catch"
            | "finally"
            | "throw"
            | "async"
            | "await"
            | "yield"
            | "static"
            | "true"
            | "false"
            | "null"
            | "nil"
            | "None"
            | "True"
            | "False"
            | "package"
            | "func"
            | "go"
            | "defer"
            | "interface"
            | "select"
    );
    let language_specific = match language {
        Language::Python => matches!(
            word,
            "and" | "or" | "not" | "is" | "lambda" | "pass" | "with" | "elif"
        ),
        Language::Go => matches!(
            word,
            "chan" | "range" | "make" | "map" | "string" | "int" | "bool" | "error"
        ),
        _ => false,
    };
    common || language_specific
}
