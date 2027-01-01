//! Shared Vue/Svelte markup scanning and embedded-language region descriptors.

use super::{DocumentRegion, EmbeddedRegionKind};
use crate::span::Span;

/// Component markup tag category shared by document lexing and region
/// descriptors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TagKind {
    Template,
    Script,
    Style,
}

pub(crate) fn starts_tag_ci(bytes: &[u8], at: usize, name: &[u8]) -> bool {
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
    let kind = if starts_tag_ci(bytes, rest, b"template") {
        TagKind::Template
    } else if starts_tag_ci(bytes, rest, b"script") {
        TagKind::Script
    } else if starts_tag_ci(bytes, rest, b"style") {
        TagKind::Style
    } else {
        return None;
    };
    let end = find_tag_end(source, pos)?;
    Some((kind, end))
}

pub(crate) fn find_tag_end(source: &str, start: usize) -> Option<usize> {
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

pub(crate) fn close_tag_at(source: &str, pos: usize, name: &[u8]) -> Option<usize> {
    let bytes = source.as_bytes();
    if bytes.get(pos..pos + 2) != Some(b"</") {
        return None;
    }
    if !starts_tag_ci(bytes, pos + 2, name) {
        return None;
    }
    find_tag_end(source, pos)
}

pub(crate) fn find_close_tag(source: &str, from: usize, name: &[u8]) -> Option<(usize, usize)> {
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

pub(crate) fn find_comment_end(source: &str, from: usize) -> Option<usize> {
    source
        .get(from..)?
        .find("-->")
        .map(|offset| from + offset + 3)
}

pub(crate) fn find_template_close(source: &str, from: usize) -> Option<(usize, usize)> {
    let bytes = source.as_bytes();
    let mut depth = 1usize;
    let mut index = from;
    while index < bytes.len() {
        if bytes[index] != b'<' {
            index += 1;
            continue;
        }
        let rest = source.get(index..)?;
        if rest.starts_with("<!--") {
            if let Some(end) = find_comment_end(source, index) {
                index = end;
                continue;
            }
            return None;
        }
        if rest.starts_with("</") {
            let name_start = index + 2;
            let mut name_end = name_start;
            while name_end < bytes.len()
                && (bytes[name_end].is_ascii_alphanumeric()
                    || matches!(bytes[name_end], b'-' | b':' | b'_'))
            {
                name_end += 1;
            }
            let name = source.get(name_start..name_end)?;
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
            let name = source.get(name_start..name_end)?;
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

pub(crate) fn find_marker(source: &str, from: usize, svelte: bool) -> Option<usize> {
    let bytes = source.as_bytes();
    let mut index = from;
    if !svelte {
        while index < bytes.len() {
            if bytes[index] != b'<' {
                index += 1;
                continue;
            }
            let rest = source.get(index..)?;
            if rest.starts_with("<!--") {
                if let Some(end) = find_comment_end(source, index) {
                    index = end;
                    continue;
                }
                return None;
            }
            let rest_index = index + 1;
            let recognized = (starts_tag_ci(bytes, rest_index, b"template")
                || starts_tag_ci(bytes, rest_index, b"script")
                || starts_tag_ci(bytes, rest_index, b"style"))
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
        let rest = source.get(index..)?;
        if rest.starts_with("<!--") {
            if let Some(end) = find_comment_end(source, index) {
                index = end;
                continue;
            }
            return None;
        }
        let rest_index = index + 1;
        let recognized = (starts_tag_ci(bytes, rest_index, b"script")
            || starts_tag_ci(bytes, rest_index, b"style"))
            && find_tag_end(source, index).is_some();
        if recognized && depth == 0 {
            return Some(index);
        }
        let Some(end) = find_tag_end(source, index) else {
            index += 1;
            continue;
        };
        if bytes.get(rest_index) == Some(&b'/') {
            depth = (depth - 1).max(0);
        } else if bytes
            .get(rest_index)
            .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        {
            let self_closing = source
                .get(index..end)
                .is_some_and(|tag| tag.trim_end().ends_with("/>"));
            if !self_closing {
                depth += 1;
            }
        }
        index = end;
    }
    None
}

pub(crate) fn script_language(open_text: &str) -> (Option<&'static str>, Option<&'static str>) {
    match attribute_value(open_text, "lang") {
        None => (Some("javascript"), None),
        Some(value) => match value.to_ascii_lowercase().as_str() {
            "" | "js" | "javascript" | "jsx" => (Some("javascript"), None),
            "ts" | "typescript" | "tsx" => (Some("typescript"), None),
            _ => (None, Some("unsupported_script_language")),
        },
    }
}

pub(crate) fn style_language(open_text: &str) -> (Option<&'static str>, Option<&'static str>) {
    match attribute_value(open_text, "lang") {
        None => (Some("css"), None),
        Some(value)
            if value.is_empty()
                || matches!(
                    value.to_ascii_lowercase().as_str(),
                    "css" | "scss" | "less" | "sass"
                ) =>
        {
            (Some("css"), None)
        }
        Some(_) => (None, Some("unsupported_style_language")),
    }
}

/// Extract a simple HTML-style attribute value from an opening tag.
fn attribute_value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let bytes = tag.as_bytes();
    let mut index = 0usize;
    while index + name.len() <= bytes.len() {
        if tag[index..].to_ascii_lowercase().starts_with(name) {
            let before_ok = index == 0 || bytes[index - 1].is_ascii_whitespace();
            let after = index + name.len();
            let mut cursor = after;
            while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
                cursor += 1;
            }
            if before_ok && bytes.get(cursor) == Some(&b'=') {
                cursor += 1;
                while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
                    cursor += 1;
                }
                let quote = bytes
                    .get(cursor)
                    .copied()
                    .filter(|b| *b == b'"' || *b == b'\'');
                if quote.is_some() {
                    cursor += 1;
                }
                let start = cursor;
                while let Some(byte) = bytes.get(cursor).copied() {
                    if let Some(quote) = quote {
                        if byte == quote {
                            break;
                        }
                    } else if byte.is_ascii_whitespace() || byte == b'>' {
                        break;
                    }
                    cursor += 1;
                }
                return tag.get(start..cursor);
            }
        }
        index += 1;
    }
    None
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum RegionTokenKind {
    Other,
    OpenTag,
    CloseTag,
    ScriptContent,
    StyleContent,
    TemplateContent,
}

fn content_kind(tag: TagKind) -> RegionTokenKind {
    match tag {
        TagKind::Script => RegionTokenKind::ScriptContent,
        TagKind::Style => RegionTokenKind::StyleContent,
        TagKind::Template => RegionTokenKind::TemplateContent,
    }
}

const STATE_TOP: u8 = 0;
const STATE_SCRIPT_CONTENT: u8 = 1;
const STATE_SCRIPT_CLOSE: u8 = 2;
const STATE_STYLE_CONTENT: u8 = 3;
const STATE_STYLE_CLOSE: u8 = 4;
const STATE_TEMPLATE_CONTENT: u8 = 5;
const STATE_TEMPLATE_CLOSE: u8 = 6;

struct RegionToken {
    kind: RegionTokenKind,
    span: Span,
}

fn component_region_tokens(source: &str, svelte: bool) -> Vec<RegionToken> {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut pos = 0usize;
    let mut state = STATE_TOP;
    let push = |tokens: &mut Vec<RegionToken>, kind, start, end| {
        if end > start {
            tokens.push(RegionToken {
                kind,
                span: Span::new(start as u32, end as u32),
            });
        }
    };
    while pos < source.len() {
        let start = pos;
        match state {
            STATE_TOP if svelte => {
                if source[start..].starts_with("<!--") {
                    pos = find_comment_end(source, start).unwrap_or(source.len());
                    push(&mut tokens, RegionTokenKind::Other, start, pos);
                    continue;
                }
                if let Some((kind, end)) = tag_at(source, start) {
                    pos = end;
                    push(&mut tokens, RegionTokenKind::OpenTag, start, end);
                    state = match kind {
                        TagKind::Script => STATE_SCRIPT_CONTENT,
                        TagKind::Style => STATE_STYLE_CONTENT,
                        TagKind::Template => STATE_TEMPLATE_CONTENT,
                    };
                    continue;
                }
                let marker = find_marker(source, start + 1, true);
                let end = marker.unwrap_or(source.len());
                pos = end;
                let text = source.get(start..end).unwrap_or("");
                push(
                    &mut tokens,
                    if text.trim().is_empty() {
                        RegionTokenKind::Other
                    } else {
                        RegionTokenKind::TemplateContent
                    },
                    start,
                    end,
                );
            }
            STATE_TOP => {
                if bytes.get(start).is_some_and(u8::is_ascii_whitespace) {
                    while bytes.get(pos).is_some_and(u8::is_ascii_whitespace) {
                        pos += 1;
                    }
                    push(&mut tokens, RegionTokenKind::Other, start, pos);
                    continue;
                }
                if source
                    .get(start..)
                    .is_some_and(|rest| rest.starts_with("<!--"))
                {
                    pos = find_comment_end(source, start).unwrap_or(source.len());
                    push(&mut tokens, RegionTokenKind::Other, start, pos);
                    continue;
                }
                if let Some((kind, end)) = tag_at(source, start) {
                    pos = end;
                    push(&mut tokens, RegionTokenKind::OpenTag, start, end);
                    state = match kind {
                        TagKind::Script => STATE_SCRIPT_CONTENT,
                        TagKind::Style => STATE_STYLE_CONTENT,
                        TagKind::Template => STATE_TEMPLATE_CONTENT,
                    };
                    continue;
                }
                let marker = find_marker(source, start + 1, false);
                let end = marker.unwrap_or(source.len());
                pos = end;
                push(&mut tokens, RegionTokenKind::TemplateContent, start, end);
            }
            STATE_SCRIPT_CONTENT | STATE_SCRIPT_CLOSE => {
                let close = find_close_tag(source, start, b"script");
                if state == STATE_SCRIPT_CLOSE
                    && let Some(end) = close_tag_at(source, start, b"script")
                {
                    pos = end;
                    push(&mut tokens, RegionTokenKind::CloseTag, start, end);
                    state = STATE_TOP;
                    continue;
                }
                if let Some((close_start, close_end)) = close
                    && close_start == start
                {
                    pos = close_end;
                    push(&mut tokens, RegionTokenKind::CloseTag, start, close_end);
                    state = STATE_TOP;
                    continue;
                }
                let end = close.map_or(source.len(), |(close_start, _)| close_start);
                if end <= start {
                    // Defensive progress: unmatched close tag syntax falls back
                    // to a single byte in normal tokenization; regions stop.
                    break;
                }
                pos = end;
                push(&mut tokens, RegionTokenKind::ScriptContent, start, end);
                state = STATE_SCRIPT_CLOSE;
            }
            STATE_STYLE_CONTENT | STATE_STYLE_CLOSE => {
                let close = find_close_tag(source, start, b"style");
                if state == STATE_STYLE_CLOSE
                    && let Some(end) = close_tag_at(source, start, b"style")
                {
                    pos = end;
                    push(&mut tokens, RegionTokenKind::CloseTag, start, end);
                    state = STATE_TOP;
                    continue;
                }
                if let Some((close_start, close_end)) = close
                    && close_start == start
                {
                    pos = close_end;
                    push(&mut tokens, RegionTokenKind::CloseTag, start, close_end);
                    state = STATE_TOP;
                    continue;
                }
                let end = close.map_or(source.len(), |(close_start, _)| close_start);
                if end <= start {
                    break;
                }
                pos = end;
                push(&mut tokens, RegionTokenKind::StyleContent, start, end);
                state = STATE_STYLE_CLOSE;
            }
            STATE_TEMPLATE_CONTENT | STATE_TEMPLATE_CLOSE => {
                let close = find_template_close(source, start);
                if state == STATE_TEMPLATE_CLOSE
                    && let Some((close_start, close_end)) = close
                    && close_start == start
                {
                    pos = close_end;
                    push(&mut tokens, RegionTokenKind::CloseTag, start, close_end);
                    state = STATE_TOP;
                    continue;
                }
                if let Some((close_start, close_end)) = close
                    && close_start == start
                {
                    pos = close_end;
                    push(&mut tokens, RegionTokenKind::CloseTag, start, close_end);
                    state = STATE_TOP;
                    continue;
                }
                let end = close.map_or(source.len(), |(close_start, _)| close_start);
                if end <= start {
                    break;
                }
                pos = end;
                push(&mut tokens, RegionTokenKind::TemplateContent, start, end);
                state = STATE_TEMPLATE_CLOSE;
            }
            _ => break,
        }
    }
    tokens
}

/// Shared descriptor extraction for Vue/Svelte component documents. The same
/// descriptors drive Core mixed parsing, declaration lowering and relationship
/// tokenization so embedded regions and dialect support are decided once.
#[must_use]
pub fn component_regions(source: &str, svelte: bool) -> Vec<DocumentRegion> {
    let tokens = component_region_tokens(source, svelte);
    let mut regions = Vec::new();
    let mut index = 0usize;
    while let Some(token) = tokens.get(index) {
        if token.kind == RegionTokenKind::TemplateContent {
            regions.push(DocumentRegion {
                kind: EmbeddedRegionKind::Template,
                span: token.span,
                content_span: token.span,
                language_id: None,
                unsupported: None,
            });
            index += 1;
            continue;
        }
        if token.kind != RegionTokenKind::OpenTag {
            index += 1;
            continue;
        }
        let open_span = token.span;
        let open_text = source
            .get(open_span.start as usize..open_span.end as usize)
            .unwrap_or("");
        let Some((tag, _)) = tag_at(source, open_span.start as usize) else {
            index += 1;
            continue;
        };
        let mut next = index + 1;
        let mut content_span = Span::new(open_span.end, open_span.end);
        let mut content_token = None;
        if let Some(content) = tokens.get(next)
            && content.kind == content_kind(tag)
        {
            content_span = content.span;
            content_token = Some(content);
            next += 1;
        }
        let close = tokens
            .get(next)
            .filter(|candidate| candidate.kind == RegionTokenKind::CloseTag);
        if close.is_some() {
            next += 1;
        }
        if content_token.is_none()
            && let Some(close) = close
        {
            content_span = Span::new(open_span.end, close.span.start);
        }
        let span_end = close.map_or_else(
            || content_token.map_or(open_span.end, |content| content.span.end),
            |close| close.span.end,
        );
        let span = Span::new(open_span.start, span_end);
        let (kind, language_id, unsupported) = match tag {
            TagKind::Script => {
                let (language, unsupported) = script_language(open_text);
                (EmbeddedRegionKind::Script, language, unsupported)
            }
            TagKind::Style => {
                let (language, unsupported) = style_language(open_text);
                (EmbeddedRegionKind::Style, language, unsupported)
            }
            TagKind::Template => (EmbeddedRegionKind::Template, None, None),
        };
        regions.push(DocumentRegion {
            kind,
            span,
            content_span,
            language_id,
            unsupported,
        });
        index = next;
    }
    regions
}

/// First unsupported embedded-region reason for a mixed-language document.
#[cfg(feature = "outline")]
#[must_use]
pub fn unsupported_region_reason(
    language: crate::language::Language,
    source: &str,
) -> Option<&'static str> {
    let svelte = match language {
        crate::language::Language::Vue => false,
        crate::language::Language::Svelte => true,
        _ => return None,
    };
    component_regions(source, svelte)
        .into_iter()
        .find_map(|region| region.unsupported)
}
