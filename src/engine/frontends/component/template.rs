//! Structured, lossless template markup parsing for Vue/Svelte content.

use super::COMPONENT_TEMPLATE_ELEMENT;
use super::tokens::{
    TOK_CLOSE_TAG, TOK_COMMENT, TOK_OPEN_TAG, TOK_TEMPLATE_CONTENT, TOK_WHITESPACE,
};
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind};
use crate::engine::schema::{NodeFlags, TokenFlags};
use crate::engine::tree::{GreenChild, GreenNode, GreenToken};
use crate::span::Span;
use std::sync::Arc;

pub(super) struct TemplateParse {
    pub children: Vec<GreenChild>,
    pub diagnostics: Vec<CoreDiagnostic>,
    pub recovered: bool,
}

struct Frame {
    name: String,
    open_span: Span,
    children: Vec<GreenChild>,
    recovered: bool,
}

fn token_child(kind: u16, span: Span, flags: TokenFlags) -> GreenChild {
    let width = span.end.saturating_sub(span.start);
    GreenChild::Token(GreenToken::new(kind, width, flags))
}

fn child_width(child: &GreenChild) -> u32 {
    match child {
        GreenChild::Node { node, .. } => node.width,
        GreenChild::Token(token) => token.width,
    }
}

fn element_node(children: Vec<GreenChild>, recovered: bool) -> GreenChild {
    let width = children
        .iter()
        .fold(0u32, |sum, child| sum.saturating_add(child_width(child)));
    let flags = if recovered {
        NodeFlags::RECOVERED
    } else {
        NodeFlags::NONE
    };
    GreenChild::Node {
        field: 0,
        node: Arc::new(GreenNode::new(
            COMPONENT_TEMPLATE_ELEMENT,
            width,
            flags,
            children.into_boxed_slice(),
        )),
    }
}

fn push_child(stack: &mut [Frame], root: &mut Vec<GreenChild>, mut child: GreenChild) {
    if let Some(frame) = stack.last_mut() {
        frame.children.push(child);
        return;
    }
    if root.is_empty()
        && let GreenChild::Token(ref mut token) = child
        && token.flags.contains(TokenFlags::TRIVIA)
    {
        token.kind = TOK_TEMPLATE_CONTENT;
        token.flags = TokenFlags::NONE;
    }
    root.push(child);
}

fn find_byte(haystack: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || from >= haystack.len() {
        return None;
    }
    haystack[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}

fn find_tag_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    let mut quote = 0u8;
    let mut brace = 0u32;
    while i < bytes.len() {
        let b = bytes[i];
        if quote != 0 {
            if b == quote && bytes.get(i.wrapping_sub(1)) != Some(&b'\\') {
                quote = 0;
            }
        } else if b == b'"' || b == b'\'' || b == b'`' {
            quote = b;
        } else if b == b'{' {
            brace += 1;
        } else if b == b'}' {
            brace = brace.saturating_sub(1);
        } else if b == b'>' && brace == 0 {
            return Some(i + 1);
        }
        i += 1;
    }
    None
}

fn find_brace_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut i = start;
    let mut depth = 0u32;
    let mut quote = 0u8;
    while i < bytes.len() {
        let b = bytes[i];
        if quote != 0 {
            if b == quote && bytes.get(i.wrapping_sub(1)) != Some(&b'\\') {
                quote = 0;
            }
        } else if b == b'"' || b == b'\'' || b == b'`' {
            quote = b;
        } else if b == b'{' {
            depth += 1;
        } else if b == b'}' {
            depth = depth.saturating_sub(1);
            if depth == 0 {
                return Some(i + 1);
            }
        }
        i += 1;
    }
    None
}

fn tag_name(text: &str, prefix: usize) -> &str {
    let rest = text.get(prefix..).unwrap_or("");
    rest.trim_start_matches(|c: char| c.is_whitespace())
        .split(|c: char| c.is_whitespace() || c == '/' || c == '>')
        .next()
        .unwrap_or("")
}

fn is_space_only(text: &str) -> bool {
    text.chars().all(char::is_whitespace)
}

fn push_text(stack: &mut [Frame], root: &mut Vec<GreenChild>, span: Span, text: &str) {
    if text.is_empty() {
        return;
    }
    let (kind, flags) = if is_space_only(text) {
        (TOK_WHITESPACE, TokenFlags::TRIVIA)
    } else {
        (TOK_TEMPLATE_CONTENT, TokenFlags::NONE)
    };
    push_child(stack, root, token_child(kind, span, flags));
}

fn handle_close(
    stack: &mut Vec<Frame>,
    root: &mut Vec<GreenChild>,
    close_name: &str,
    close_token: GreenChild,
    close_span: Span,
    diagnostics: &mut Vec<CoreDiagnostic>,
    recovered: &mut bool,
) {
    if stack.is_empty() {
        *recovered = true;
        diagnostics.push(CoreDiagnostic::new(
            DiagnosticKind::UnexpectedToken,
            close_span,
        ));
        push_child(stack, root, close_token);
        return;
    }
    let top_matches = stack.last().is_some_and(|frame| frame.name == close_name);
    if top_matches {
        let frame = stack.pop().expect("checked stack");
        let mut children = frame.children;
        children.push(close_token);
        let node = element_node(children, frame.recovered);
        push_child(stack, root, node);
        return;
    }
    let mut found = false;
    while let Some(frame) = stack.pop() {
        if frame.name == close_name {
            let mut children = frame.children;
            children.push(close_token.clone());
            let node = element_node(children, frame.recovered);
            push_child(stack, root, node);
            found = true;
            break;
        }
        *recovered = true;
        diagnostics.push(CoreDiagnostic::new(
            DiagnosticKind::UnclosedDelimiter,
            frame.open_span,
        ));
        let node = element_node(frame.children, true);
        push_child(stack, root, node);
    }
    if !found {
        *recovered = true;
        diagnostics.push(CoreDiagnostic::new(
            DiagnosticKind::UnexpectedToken,
            close_span,
        ));
        push_child(stack, root, close_token);
    }
}

fn is_void_element(name: &str) -> bool {
    !name.chars().any(char::is_uppercase)
        && matches!(
            name,
            "area"
                | "base"
                | "br"
                | "col"
                | "embed"
                | "hr"
                | "img"
                | "input"
                | "link"
                | "meta"
                | "param"
                | "source"
                | "track"
                | "wbr"
        )
}

fn skip_quoted(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut pos = start + 1;
    while pos < bytes.len() {
        if bytes[pos] == b'\\' {
            pos = (pos + 2).min(bytes.len());
            continue;
        }
        if bytes[pos] == quote {
            return pos + 1;
        }
        pos += 1;
    }
    pos
}

fn skip_braced(bytes: &[u8], start: usize) -> usize {
    let mut pos = start + 1;
    let mut depth = 1usize;
    while pos < bytes.len() && depth > 0 {
        match bytes[pos] {
            b'"' | b'\'' => pos = skip_quoted(bytes, pos),
            b'{' => {
                depth += 1;
                pos += 1;
            }
            b'}' => {
                depth -= 1;
                pos += 1;
            }
            _ => pos += 1,
        }
    }
    pos
}

fn validate_tag_attributes(source: &str, tag_start: usize, tag_end: usize) -> Vec<CoreDiagnostic> {
    let bytes = &source.as_bytes()[tag_start..tag_end];
    let mut diagnostics = Vec::new();
    let mut pos = 1usize;
    while pos < bytes.len()
        && !bytes[pos].is_ascii_whitespace()
        && !matches!(bytes[pos], b'>' | b'/')
    {
        pos += 1;
    }
    while pos < bytes.len() {
        let byte = bytes[pos];
        if byte.is_ascii_whitespace() {
            pos += 1;
            continue;
        }
        if byte == b'>' || (byte == b'/' && bytes.get(pos + 1) == Some(&b'>')) {
            break;
        }
        if byte == b'/' {
            let start = tag_start + pos;
            diagnostics.push(CoreDiagnostic::new(
                DiagnosticKind::UnexpectedToken,
                Span::new(start as u32, (start + 1) as u32),
            ));
            pos += 1;
            continue;
        }
        if matches!(byte, b'@' | b'#' | b':') {
            let next = bytes.get(pos + 1).copied();
            if !next.is_some_and(|b| {
                b == b'_' || b == b'$' || b == b'[' || b.is_ascii_alphabetic() || b >= 0x80
            }) {
                let start = tag_start + pos;
                diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::UnexpectedToken,
                    Span::new(start as u32, (start + 1) as u32),
                ));
                pos += 1;
                continue;
            }
        }
        if byte == b'"' || byte == b'\'' {
            pos = skip_quoted(bytes, pos);
            continue;
        }
        if byte == b'{' {
            pos = skip_braced(bytes, pos);
            continue;
        }
        let attr_start = pos;
        while pos < bytes.len()
            && !bytes[pos].is_ascii_whitespace()
            && !matches!(bytes[pos], b'=' | b'>' | b'/' | b'{' | b'"' | b'\'')
        {
            pos += 1;
        }
        let attr_name = &bytes[attr_start..pos];
        let expression_attr = attr_name
            .first()
            .is_some_and(|b| matches!(b, b'@' | b':' | b'#'))
            || attr_name.starts_with(b"v-");
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if bytes.get(pos) == Some(&b'=') {
            pos += 1;
            while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
                pos += 1;
            }
            if pos < bytes.len() {
                match bytes[pos] {
                    b'"' | b'\'' => {
                        let value_start = pos + 1;
                        let value_end = skip_quoted(bytes, pos);
                        if expression_attr
                            && let Some(offset) = bytes[value_start.min(value_end)..value_end]
                                .windows(3)
                                .position(|w| w == b"@@@")
                        {
                            let start = tag_start + value_start + offset;
                            diagnostics.push(CoreDiagnostic::new(
                                DiagnosticKind::UnexpectedToken,
                                Span::new(start as u32, (start + 3) as u32),
                            ));
                        }
                        pos = value_end;
                    }
                    b'{' => pos = skip_braced(bytes, pos),
                    _ => {
                        while pos < bytes.len()
                            && !bytes[pos].is_ascii_whitespace()
                            && !matches!(bytes[pos], b'>' | b'/')
                        {
                            pos += 1;
                        }
                    }
                }
            }
        }
    }
    diagnostics
}

pub(super) fn parse_template(source: &str, content: Span, svelte: bool) -> TemplateParse {
    let base = content.start as usize;
    let end = content.end as usize;
    let slice = source.get(base..end).unwrap_or("");
    let bytes = slice.as_bytes();
    let abs = |start: usize, stop: usize| {
        Span::new(
            content.start.saturating_add(start as u32),
            content.start.saturating_add(stop as u32),
        )
    };
    let mut root = Vec::new();
    let mut stack: Vec<Frame> = Vec::new();
    let mut diagnostics = Vec::new();
    let mut recovered = false;
    let mut i = 0usize;
    while i < bytes.len() {
        if slice[i..].starts_with("<!--") {
            if let Some(rel) = find_byte(bytes, i + 4, b"-->") {
                let stop = rel + 3;
                push_child(
                    &mut stack,
                    &mut root,
                    token_child(TOK_COMMENT, abs(i, stop), TokenFlags::TRIVIA),
                );
                i = stop;
            } else {
                recovered = true;
                diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::UnclosedDelimiter,
                    abs(i, i + 1),
                ));
                push_child(
                    &mut stack,
                    &mut root,
                    token_child(TOK_COMMENT, abs(i, bytes.len()), TokenFlags::TRIVIA),
                );
                break;
            }
            continue;
        }
        if slice[i..].starts_with("</") {
            let Some(stop) = find_tag_end(bytes, i + 2) else {
                recovered = true;
                diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::UnclosedDelimiter,
                    abs(i, i + 1),
                ));
                push_text(&mut stack, &mut root, abs(i, bytes.len()), &slice[i..]);
                break;
            };
            let text = &slice[i..stop];
            let name = tag_name(text, 2).to_owned();
            let close = token_child(TOK_CLOSE_TAG, abs(i, stop), TokenFlags::NONE);
            handle_close(
                &mut stack,
                &mut root,
                &name,
                close,
                abs(i, stop),
                &mut diagnostics,
                &mut recovered,
            );
            i = stop;
            continue;
        }
        if bytes[i] == b'<'
            && bytes
                .get(i + 1)
                .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        {
            let Some(stop) = find_tag_end(bytes, i + 1) else {
                recovered = true;
                diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::UnclosedDelimiter,
                    abs(i, i + 1),
                ));
                push_text(&mut stack, &mut root, abs(i, bytes.len()), &slice[i..]);
                break;
            };
            let text = &slice[i..stop];
            let name = tag_name(text, 1).to_owned();
            let trimmed = text.trim_end();
            let self_closing = trimmed.ends_with("/>");
            let open = token_child(TOK_OPEN_TAG, abs(i, stop), TokenFlags::NONE);
            let attr_diagnostics = validate_tag_attributes(source, base + i, base + stop);
            if !attr_diagnostics.is_empty() {
                recovered = true;
                diagnostics.extend(attr_diagnostics);
            }
            if self_closing || name.is_empty() || is_void_element(&name) {
                push_child(&mut stack, &mut root, element_node(vec![open], false));
            } else {
                stack.push(Frame {
                    name,
                    open_span: abs(i, stop),
                    children: vec![open],
                    recovered: false,
                });
            }
            i = stop;
            continue;
        }
        if svelte && bytes[i] == b'{' {
            let Some(stop) = find_brace_end(bytes, i) else {
                recovered = true;
                diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::UnclosedDelimiter,
                    abs(i, i + 1),
                ));
                push_text(&mut stack, &mut root, abs(i, bytes.len()), &slice[i..]);
                break;
            };
            let text = &slice[i..stop];
            let rest = &text[1..text.len().saturating_sub(1)];
            let rest_trim = rest.trim_start();
            if let Some(name) = rest_trim.strip_prefix('#') {
                let block = name
                    .split(|c: char| c.is_whitespace() || c == '}')
                    .next()
                    .unwrap_or("")
                    .to_owned();
                let token = token_child(TOK_OPEN_TAG, abs(i, stop), TokenFlags::NONE);
                stack.push(Frame {
                    name: format!("#{block}"),
                    open_span: abs(i, stop),
                    children: vec![token],
                    recovered: false,
                });
            } else if let Some(rest_trim) = rest_trim.strip_prefix('/') {
                let block = rest_trim
                    .split(|c: char| c.is_whitespace() || c == '}')
                    .next()
                    .unwrap_or("");
                let name = format!("#{block}");
                let close = token_child(TOK_CLOSE_TAG, abs(i, stop), TokenFlags::NONE);
                handle_close(
                    &mut stack,
                    &mut root,
                    &name,
                    close,
                    abs(i, stop),
                    &mut diagnostics,
                    &mut recovered,
                );
            } else {
                push_text(&mut stack, &mut root, abs(i, stop), text);
            }
            i = stop;
            continue;
        }
        let mut next = i + 1;
        while next < bytes.len() {
            if bytes[next] == b'<'
                && (next + 1 < bytes.len()
                    && (bytes[next + 1] == b'/'
                        || bytes[next + 1] == b'!'
                        || bytes[next + 1].is_ascii_alphabetic()
                        || bytes[next + 1] == b'_'))
            {
                break;
            }
            if svelte && bytes[next] == b'{' {
                break;
            }
            next += 1;
        }
        push_text(&mut stack, &mut root, abs(i, next), &slice[i..next]);
        i = next;
    }
    while let Some(frame) = stack.pop() {
        recovered = true;
        diagnostics.push(CoreDiagnostic::new(
            DiagnosticKind::UnclosedDelimiter,
            frame.open_span,
        ));
        let node = element_node(frame.children, true);
        push_child(&mut stack, &mut root, node);
    }
    if !svelte {
        super::template_validate::validate_vue_directives(
            &root,
            source,
            base,
            &mut diagnostics,
            &mut recovered,
        );
    }
    TemplateParse {
        children: root,
        diagnostics,
        recovered,
    }
}
