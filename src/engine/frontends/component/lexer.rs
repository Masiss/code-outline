//! Lossless component document lexer shared by Vue and Svelte frontends.
//! Tokens stay coarse at region boundaries (open tag, embedded payload, close
//! tag) so embedded languages are owned by their own frontends.

use super::ComponentLanguage;
use super::tokens::{
    TOK_CLOSE_TAG, TOK_COMMENT, TOK_OPEN_TAG, TOK_SCRIPT_CONTENT, TOK_STYLE_CONTENT,
    TOK_TEMPLATE_CONTENT, TOK_WHITESPACE,
};
use crate::engine::diagnostics::CoreDiagnostic;
use crate::engine::lex::{LexedSource, LosslessToken};
use crate::engine::lex_incremental::{IncrementalLexer, LexStep};
use crate::engine::schema::TokenFlags;
use crate::span::Span;
use std::marker::PhantomData;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TagKind {
    Template,
    Script,
    Style,
}

const STATE_TOP: u8 = 0;
const STATE_SCRIPT_CONTENT: u8 = 1;
const STATE_SCRIPT_CLOSE: u8 = 2;
const STATE_STYLE_CONTENT: u8 = 3;
const STATE_STYLE_CLOSE: u8 = 4;
const STATE_TEMPLATE_CONTENT: u8 = 5;
const STATE_TEMPLATE_CLOSE: u8 = 6;

fn starts_tag_ci(bytes: &[u8], at: usize, name: &[u8]) -> bool {
    let Some(slice) = bytes.get(at..at + name.len()) else {
        return false;
    };
    if !slice.eq_ignore_ascii_case(name) {
        return false;
    }
    let next = bytes.get(at + name.len()).copied();
    next.is_none_or(|b| b == b'>' || b == b'/' || b.is_ascii_whitespace())
}

pub(crate) fn tag_at(source: &str, pos: usize) -> Option<(TagKind, usize)> {
    let bytes = source.as_bytes();
    if bytes.get(pos) != Some(&b'<') {
        return None;
    }
    let rest = pos + 1;
    let (kind, name) = if starts_tag_ci(bytes, rest, b"template") {
        (TagKind::Template, "template")
    } else if starts_tag_ci(bytes, rest, b"script") {
        (TagKind::Script, "script")
    } else if starts_tag_ci(bytes, rest, b"style") {
        (TagKind::Style, "style")
    } else {
        return None;
    };
    let _ = name;
    let end = find_tag_end(source, pos)?;
    Some((kind, end))
}

pub(crate) fn tag_kind_of_open(source: &str, token: LosslessToken) -> Option<TagKind> {
    tag_at(source, token.span.start as usize).map(|(kind, _)| kind)
}

fn find_tag_end(source: &str, start: usize) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut quote: Option<u8> = None;
    let mut brace = 0u32;
    let mut index = start + 1;
    while index < bytes.len() {
        let byte = bytes[index];
        if let Some(q) = quote {
            if byte == q {
                quote = None;
            }
        } else if byte == b'"' || byte == b'\'' || byte == b'`' {
            quote = Some(byte);
        } else if byte == b'{' {
            brace += 1;
        } else if byte == b'}' {
            brace = brace.saturating_sub(1);
        } else if byte == b'>' && brace == 0 {
            return Some(index + 1);
        }
        index += 1;
    }
    None
}

fn close_tag_at(source: &str, pos: usize, name: &[u8]) -> Option<usize> {
    let bytes = source.as_bytes();
    if bytes.get(pos..pos + 2) != Some(b"</") {
        return None;
    }
    if !starts_tag_ci(bytes, pos + 2, name) {
        return None;
    }
    find_tag_end(source, pos)
}

fn find_close_tag(source: &str, from: usize, name: &[u8]) -> Option<(usize, usize)> {
    let bytes = source.as_bytes();
    let mut index = from;
    while index + 2 < bytes.len() {
        if bytes[index] == b'<'
            && bytes[index + 1] == b'/'
            && let Some(end) = close_tag_at(source, index, name)
        {
            return Some((index, end));
        }
        index += 1;
    }
    None
}

fn find_comment_end(source: &str, from: usize) -> Option<usize> {
    source
        .get(from..)?
        .find("-->")
        .map(|offset| from + offset + 3)
}

fn find_template_close(source: &str, from: usize) -> Option<(usize, usize)> {
    let bytes = source.as_bytes();
    let mut depth = 1usize;
    let mut index = from;
    while index < bytes.len() {
        if bytes[index] != b'<' {
            index += 1;
            continue;
        }
        if source[index..].starts_with("<!--") {
            if let Some(end) = find_comment_end(source, index) {
                index = end;
                continue;
            }
            return None;
        }
        if source[index..].starts_with("</") {
            let name_start = index + 2;
            let mut name_end = name_start;
            while name_end < bytes.len()
                && (bytes[name_end].is_ascii_alphanumeric()
                    || matches!(bytes[name_end], b'-' | b':' | b'_'))
            {
                name_end += 1;
            }
            let name = &source[name_start..name_end];
            let end = find_tag_end(source, index)?;
            if name.eq_ignore_ascii_case("template") {
                depth -= 1;
                if depth == 0 {
                    return Some((index, end));
                }
            }
            index = end;
            continue;
        }
        if bytes.get(index + 1).is_some_and(u8::is_ascii_alphanumeric) {
            let name_start = index + 1;
            let mut name_end = name_start;
            while name_end < bytes.len()
                && (bytes[name_end].is_ascii_alphanumeric()
                    || matches!(bytes[name_end], b'-' | b':' | b'_'))
            {
                name_end += 1;
            }
            let name = &source[name_start..name_end];
            let end = find_tag_end(source, index)?;
            let self_closing = bytes.get(end.saturating_sub(2)) == Some(&b'/');
            if name.eq_ignore_ascii_case("template") && !self_closing {
                depth += 1;
            }
            index = end;
            continue;
        }
        index += 1;
    }
    None
}

fn find_marker(source: &str, from: usize, svelte: bool) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut index = from;
    if !svelte {
        while index < bytes.len() {
            if bytes[index] != b'<' {
                index += 1;
                continue;
            }
            if source[index..].starts_with("<!--") {
                if let Some(end) = find_comment_end(source, index) {
                    index = end;
                    continue;
                }
                return None;
            }
            let rest = index + 1;
            let recognized = (starts_tag_ci(bytes, rest, b"template")
                || starts_tag_ci(bytes, rest, b"script")
                || starts_tag_ci(bytes, rest, b"style"))
                && find_tag_end(source, index).is_some();
            if recognized {
                return Some(index);
            }
            index += 1;
        }
        return None;
    }
    let mut depth = 0i32;
    while index < bytes.len() {
        if bytes[index] != b'<' {
            index += 1;
            continue;
        }
        if source[index..].starts_with("<!--") {
            if let Some(end) = find_comment_end(source, index) {
                index = end;
                continue;
            }
            return None;
        }
        let rest = index + 1;
        let recognized = (starts_tag_ci(bytes, rest, b"script")
            || starts_tag_ci(bytes, rest, b"style"))
            && find_tag_end(source, index).is_some();
        if recognized && depth == 0 {
            return Some(index);
        }
        let Some(end) = find_tag_end(source, index) else {
            index += 1;
            continue;
        };
        if bytes.get(rest) == Some(&b'/') {
            depth = (depth - 1).max(0);
        } else if bytes
            .get(rest)
            .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        {
            let self_closing = source[index..end].trim_end().ends_with("/>");
            if !self_closing {
                depth += 1;
            }
        }
        index = end;
    }
    None
}

pub(crate) struct ComponentLexer<'a, K: ComponentLanguage> {
    source: &'a str,
    pos: usize,
    state: u8,
    diagnostics: Vec<CoreDiagnostic>,
    examined: u32,
    marker: PhantomData<fn() -> K>,
}

impl<'a, K: ComponentLanguage> ComponentLexer<'a, K> {
    pub(crate) fn new(source: &'a str) -> Self {
        Self {
            source,
            pos: 0,
            state: STATE_TOP,
            diagnostics: Vec::new(),
            examined: 0,
            marker: PhantomData,
        }
    }

    fn token(&mut self, kind: u16, start: usize, flags: TokenFlags) -> LosslessToken {
        self.examined = self.examined.max(self.pos as u32);
        LosslessToken::new(kind, Span::new(start as u32, self.pos as u32), flags)
    }

    fn open_tag(&mut self, start: usize, kind: TagKind, end: usize) -> LosslessToken {
        self.pos = end;
        self.state = match kind {
            TagKind::Script => STATE_SCRIPT_CONTENT,
            TagKind::Style => STATE_STYLE_CONTENT,
            TagKind::Template => STATE_TEMPLATE_CONTENT,
        };
        self.token(TOK_OPEN_TAG, start, TokenFlags::NONE)
    }

    fn close_tag(&mut self, start: usize, end: usize) -> LosslessToken {
        self.pos = end;
        self.state = STATE_TOP;
        self.token(TOK_CLOSE_TAG, start, TokenFlags::NONE)
    }

    fn content_or_close(
        &mut self,
        start: usize,
        kind: TagKind,
        state_after_content: u8,
        name: &[u8],
    ) -> Option<LosslessToken> {
        let close = match kind {
            TagKind::Template => find_template_close(self.source, start),
            TagKind::Script => find_close_tag(self.source, start, name),
            TagKind::Style => find_close_tag(self.source, start, name),
        };
        if let Some((close_start, close_end)) = close
            && close_start == start
        {
            return Some(self.close_tag(start, close_end));
        }
        let content_end = close.map_or(self.source.len(), |(close_start, _)| close_start);
        if content_end <= start {
            return None;
        }
        self.pos = content_end;
        self.state = state_after_content;
        let (token_kind, flags) = match kind {
            TagKind::Script => (TOK_SCRIPT_CONTENT, TokenFlags::NONE),
            TagKind::Style => (TOK_STYLE_CONTENT, TokenFlags::NONE),
            TagKind::Template => (TOK_TEMPLATE_CONTENT, TokenFlags::NONE),
        };
        Some(self.token(token_kind, start, flags))
    }

    fn pending_close(&mut self, start: usize, kind: TagKind, name: &[u8]) -> Option<LosslessToken> {
        let end = match kind {
            TagKind::Template => {
                if let Some((close_start, close_end)) = find_template_close(self.source, start)
                    && close_start == start
                {
                    Some(close_end)
                } else {
                    None
                }
            }
            TagKind::Script | TagKind::Style => close_tag_at(self.source, start, name),
        }?;
        Some(self.close_tag(start, end))
    }

    fn top_token(&mut self, start: usize) -> Option<LosslessToken> {
        if K::SVELTE {
            if self.source[start..].starts_with("<!--") {
                let end = find_comment_end(self.source, start).unwrap_or(self.source.len());
                self.pos = end;
                return Some(self.token(TOK_COMMENT, start, TokenFlags::TRIVIA));
            }
            if let Some((kind, end)) = tag_at(self.source, start) {
                return Some(self.open_tag(start, kind, end));
            }
            let marker = find_marker(self.source, start + 1, true);
            let end = marker.unwrap_or(self.source.len());
            self.pos = end;
            if self.source[start..end].trim().is_empty() {
                return Some(self.token(TOK_WHITESPACE, start, TokenFlags::TRIVIA));
            }
            return Some(self.token(TOK_TEMPLATE_CONTENT, start, TokenFlags::NONE));
        }
        let bytes = self.source.as_bytes();
        if bytes[start].is_ascii_whitespace() {
            while self
                .source
                .as_bytes()
                .get(self.pos)
                .is_some_and(u8::is_ascii_whitespace)
            {
                self.pos += 1;
            }
            return Some(self.token(TOK_WHITESPACE, start, TokenFlags::TRIVIA));
        }
        if self.source[start..].starts_with("<!--") {
            let end = find_comment_end(self.source, start).unwrap_or(self.source.len());
            self.pos = end;
            return Some(self.token(TOK_COMMENT, start, TokenFlags::TRIVIA));
        }
        if let Some((kind, end)) = tag_at(self.source, start) {
            return Some(self.open_tag(start, kind, end));
        }
        let marker = find_marker(self.source, start + 1, false);
        let end = marker.unwrap_or(self.source.len());
        self.pos = end;
        Some(self.token(TOK_TEMPLATE_CONTENT, start, TokenFlags::NONE))
    }
}

pub(crate) fn tokenize<K: ComponentLanguage>(source: &str) -> LexedSource {
    let mut lexer = ComponentLexer::<K>::new(source);
    let mut tokens = Vec::new();
    let mut state = Vec::new();
    while let Some(step) = lexer.next_token_into(&mut state) {
        tokens.push(step.token);
    }
    LexedSource {
        tokens,
        diagnostics: lexer.diagnostics,
    }
}

impl<'a, K: ComponentLanguage> IncrementalLexer<'a> for ComponentLexer<'a, K> {
    type State = u8;

    fn new(source: &'a str) -> Self {
        Self::new(source)
    }

    fn resume(source: &'a str, boundary: u32, state: &[u8]) -> Option<Self> {
        if state.len() != 1 || state[0] > STATE_TEMPLATE_CLOSE {
            return None;
        }
        let pos = boundary as usize;
        if pos > source.len() || !source.is_char_boundary(pos) {
            return None;
        }
        Some(Self {
            source,
            pos,
            state: state[0],
            diagnostics: Vec::new(),
            examined: boundary,
            marker: PhantomData,
        })
    }

    fn next_token_into(&mut self, state_out: &mut Vec<u8>) -> Option<LexStep> {
        if self.pos >= self.source.len() {
            return None;
        }
        state_out.clear();
        state_out.push(self.state);
        let start = self.pos;
        let token = match self.state {
            STATE_TOP => self.top_token(start)?,
            STATE_SCRIPT_CONTENT => {
                self.content_or_close(start, TagKind::Script, STATE_SCRIPT_CLOSE, b"script")?
            }
            STATE_SCRIPT_CLOSE => self.pending_close(start, TagKind::Script, b"script")?,
            STATE_STYLE_CONTENT => {
                self.content_or_close(start, TagKind::Style, STATE_STYLE_CLOSE, b"style")?
            }
            STATE_STYLE_CLOSE => self.pending_close(start, TagKind::Style, b"style")?,
            STATE_TEMPLATE_CONTENT => {
                self.content_or_close(start, TagKind::Template, STATE_TEMPLATE_CLOSE, b"template")?
            }
            STATE_TEMPLATE_CLOSE => self.pending_close(start, TagKind::Template, b"template")?,
            _ => return None,
        };
        self.examined = self.examined.max(self.pos as u32);
        Some(LexStep {
            token,
            boundary: start as u32,
            horizon: start as u32,
        })
    }

    fn final_state_into(&mut self, state_out: &mut Vec<u8>, boundary: u32) -> u32 {
        state_out.clear();
        state_out.push(self.state);
        self.examined.max(boundary)
    }

    fn drain_diagnostics(&mut self, out: &mut Vec<CoreDiagnostic>) {
        out.append(&mut self.diagnostics);
    }

    fn examined(&self) -> u32 {
        self.examined
    }

    fn encode_state(state: &Self::State, _boundary: u32, out: &mut Vec<u8>) {
        out.clear();
        out.push(*state);
    }
}
