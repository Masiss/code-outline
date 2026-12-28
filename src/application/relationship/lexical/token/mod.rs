//! Lightweight lossless token scanning for relationship analysis. This is
//! deliberately smaller than a parser lexer: it only separates identifiers,
//! strings, directives and punctuation while skipping comments.

use crate::language::Language;

mod literals;
mod view;
use literals::*;
pub(in crate::application::relationship) use view::{
    TokenSlice, TokenStream, tokenize_with_runtime_tokens,
};

const LINE_BREAK: u8 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub(in crate::application::relationship) enum TokenKind {
    Ident,
    Number,
    String,
    Punct,
    Directive,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::application::relationship) struct Token {
    pub kind: TokenKind,
    pub flags: u8,
    pub start: u32,
    pub end: u32,
}

impl Token {
    pub(super) fn has_line_break_before(self) -> bool {
        self.flags & LINE_BREAK != 0
    }

    pub(in crate::application::relationship) fn text(self, source: &str) -> &str {
        &source[self.start as usize..self.end as usize]
    }
}

struct Scanner<'a> {
    source: &'a str,
    language: Language,
    tokens: Vec<Token>,
}

impl<'a> Scanner<'a> {
    fn push(&mut self, kind: TokenKind, start: usize, end: usize, line_break: &mut bool) {
        if end <= start {
            return;
        }
        self.tokens.push(Token {
            kind,
            flags: u8::from(*line_break),
            start: start as u32,
            end: end as u32,
        });
        *line_break = false;
    }

    fn scan_range(&mut self, start: usize, end: usize, initial_line_break: bool) {
        let source = self.source;
        let bytes = source.as_bytes();
        let mut index = start;
        let mut line_break = initial_line_break;
        let mut regex_allowed = true;
        while index < end {
            let byte = bytes[index];
            if byte == b'\n' || byte == b'\r' {
                line_break = true;
                index += 1;
                continue;
            }
            if byte.is_ascii_whitespace() {
                index += 1;
                continue;
            }
            if self.language != Language::Python
                && byte == b'/'
                && bytes.get(index + 1) == Some(&b'/')
            {
                index += 2;
                while index < end && bytes[index] != b'\n' && bytes[index] != b'\r' {
                    index += 1;
                }
                continue;
            }
            if byte == b'/' && bytes.get(index + 1) == Some(&b'*') {
                let comment_start = index;
                let mut depth = 1usize;
                index += 2;
                while index < end && depth > 0 {
                    if bytes[index] == b'\n' || bytes[index] == b'\r' {
                        line_break = true;
                    }
                    if self.language == Language::Rust
                        && bytes.get(index) == Some(&b'/')
                        && bytes.get(index + 1) == Some(&b'*')
                    {
                        depth += 1;
                        index += 2;
                    } else if bytes.get(index) == Some(&b'*') && bytes.get(index + 1) == Some(&b'/')
                    {
                        depth -= 1;
                        index += 2;
                    } else {
                        index += 1;
                    }
                }
                if index <= comment_start {
                    index = comment_start + 2;
                }
                continue;
            }
            if self.language == Language::Python && byte == b'#' {
                while index < end && bytes[index] != b'\n' && bytes[index] != b'\r' {
                    index += 1;
                }
                continue;
            }
            if matches!(
                self.language,
                Language::C | Language::Cpp | Language::CSharp
            ) && byte == b'#'
                && self.at_line_start(index, start)
            {
                let directive_start = index;
                index += 1;
                while index < end {
                    if bytes[index] == b'\\'
                        && matches!(bytes.get(index + 1), Some(b'\n') | Some(b'\r'))
                    {
                        index += 2;
                        while matches!(bytes.get(index), Some(b'\n') | Some(b'\r')) {
                            index += 1;
                        }
                        line_break = true;
                        continue;
                    }
                    if bytes[index] == b'\n' || bytes[index] == b'\r' {
                        break;
                    }
                    index += 1;
                }
                self.push(
                    TokenKind::Directive,
                    directive_start,
                    index,
                    &mut line_break,
                );
                regex_allowed = true;
                continue;
            }
            if is_js_like(self.language) {
                if byte == b'`' {
                    let string_start = index;
                    index += 1;
                    while index < end {
                        if bytes[index] == b'\\' {
                            index += 2;
                            continue;
                        }
                        if bytes[index] == b'`' {
                            index += 1;
                            break;
                        }
                        index += 1;
                    }
                    self.push(TokenKind::String, string_start, index, &mut line_break);
                    regex_allowed = false;
                    continue;
                }
                if byte == b'/'
                    && bytes.get(index + 1) != Some(&b'=')
                    && regex_allowed
                    && let Some(regex_end) = scan_js_regex(source, index)
                    && regex_end <= end
                {
                    self.push(TokenKind::String, index, regex_end, &mut line_break);
                    regex_allowed = false;
                    continue;
                }
            }
            if let Some(prefixed_end) = scan_prefixed_string(source, index, self.language)
                && prefixed_end <= end
            {
                self.push(TokenKind::String, index, prefixed_end, &mut line_break);
                regex_allowed = false;
                index = prefixed_end;
                continue;
            }
            if byte == b'"' || byte == b'\'' {
                let quote = byte;
                let string_start = index;
                if (self.language == Language::Python
                    || self.language == Language::Go
                    || self.language == Language::Java
                    || self.language == Language::CSharp)
                    && bytes.get(index + 1) == Some(&quote)
                    && bytes.get(index + 2) == Some(&quote)
                {
                    index = scan_triple(source, index, quote);
                } else {
                    index = scan_quoted(source, index, quote, None);
                }
                self.push(
                    TokenKind::String,
                    string_start,
                    index.min(end),
                    &mut line_break,
                );
                regex_allowed = false;
                continue;
            }
            if byte == b'`' && self.language == Language::Go {
                let string_start = index;
                index += 1;
                while index < end && bytes[index] != b'`' {
                    index += 1;
                }
                if index < end {
                    index += 1;
                }
                self.push(TokenKind::String, string_start, index, &mut line_break);
                regex_allowed = false;
                continue;
            }
            if byte.is_ascii_digit() {
                let number_start = index;
                index += 1;
                while index < end {
                    let next = bytes[index];
                    if next.is_ascii_alphanumeric()
                        || next == b'_'
                        || next == b'.'
                        || (next == b'\'' && matches!(bytes.get(index + 1), Some(b'0'..=b'9')))
                    {
                        index += 1;
                    } else {
                        break;
                    }
                }
                self.push(TokenKind::Number, number_start, index, &mut line_break);
                regex_allowed = false;
                continue;
            }
            if is_ident_start(byte) {
                let ident_start = index;
                index += 1;
                while index < end && is_ident_continue(bytes[index]) {
                    index += 1;
                }
                let text = &source[ident_start..index];
                self.push(TokenKind::Ident, ident_start, index, &mut line_break);
                let mut allows = keyword_allows_regex(text);
                if is_js_like(self.language) {
                    allows = allows
                        || !matches!(
                            text,
                            "true" | "false" | "null" | "undefined" | "this" | "super"
                        );
                }
                regex_allowed = allows;
                continue;
            }
            let punct_start = index;
            let pair = bytes.get(index..index + 2);
            let multi = matches!(
                pair,
                Some(b"::")
                    | Some(b"->")
                    | Some(b"=>")
                    | Some(b":=")
                    | Some(b"==")
                    | Some(b"!=")
                    | Some(b"<=")
                    | Some(b">=")
                    | Some(b"&&")
                    | Some(b"||")
                    | Some(b"??")
                    | Some(b"?.")
                    | Some(b"..")
                    | Some(b"++")
                    | Some(b"--")
                    | Some(b"+=")
                    | Some(b"-=")
                    | Some(b"*=")
                    | Some(b"/=")
            );
            index += if multi { 2 } else { 1 };
            self.push(TokenKind::Punct, punct_start, index, &mut line_break);
            let punct = &source[punct_start..index];
            regex_allowed = !matches!(punct, ")" | "]" | "}" | "++" | "--");
        }
    }

    fn at_line_start(&self, index: usize, start: usize) -> bool {
        let bytes = self.source.as_bytes();
        let mut cursor = index;
        while cursor > start {
            cursor -= 1;
            match bytes[cursor] {
                b'\n' | b'\r' => return true,
                b' ' | b'\t' => continue,
                _ => return false,
            }
        }
        true
    }
}

pub(in crate::application::relationship) fn tokenize(
    source: &str,
    language: Language,
) -> TokenStream<'static> {
    let mut tokens = Vec::new();
    if matches!(language, Language::Vue | Language::Svelte) {
        for (start, end, is_ts) in script_ranges(source) {
            let profile = if is_ts {
                Language::TypeScript
            } else {
                Language::JavaScript
            };
            let mut scanner = Scanner {
                source,
                language: profile,
                tokens: Vec::with_capacity((end - start) / 8),
            };
            scanner.scan_range(start, end, true);
            tokens.extend(scanner.tokens);
        }
    } else {
        let mut scanner = Scanner {
            source,
            language,
            tokens: Vec::with_capacity(source.len() / 8),
        };
        scanner.scan_range(0, source.len(), true);
        tokens = scanner.tokens;
    }
    TokenStream::owned(tokens)
}

pub(super) fn script_ranges(source: &str) -> Vec<(usize, usize, bool)> {
    let mut ranges = Vec::new();
    let bytes = source.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'<'
            && source[index..].len() >= 7
            && source[index..index + 7].eq_ignore_ascii_case("<script")
        {
            let open_start = index;
            index += 7;
            let mut quote = None;
            let mut tag_end = index;
            while index < bytes.len() {
                let byte = bytes[index];
                match quote {
                    Some(active) => {
                        if byte == active {
                            quote = None;
                        }
                    }
                    None => {
                        if byte == b'"' || byte == b'\'' {
                            quote = Some(byte);
                        } else if byte == b'>' {
                            tag_end = index;
                            break;
                        }
                    }
                }
                index += 1;
            }
            if tag_end == index && bytes.get(index) != Some(&b'>') {
                break;
            }
            let open_tag = &source[open_start..index];
            let is_ts = open_tag
                .split(|ch: char| ch.is_whitespace() || ch == '=')
                .any(|part| {
                    part.trim_matches('"')
                        .trim_matches('\'')
                        .eq_ignore_ascii_case("ts")
                })
                || open_tag.to_ascii_lowercase().contains("lang=\"ts\"")
                || open_tag.to_ascii_lowercase().contains("lang='ts'");
            let body_start = index + 1;
            let mut cursor = body_start;
            while cursor + 8 <= bytes.len() {
                if bytes[cursor] == b'<'
                    && source[cursor..cursor + 8].eq_ignore_ascii_case("</script")
                {
                    break;
                }
                cursor += 1;
            }
            ranges.push((body_start, cursor.min(source.len()), is_ts));
            index = (cursor + 8).min(bytes.len());
        } else {
            index += 1;
        }
    }
    ranges
}
