//! Structured, lossless JSX/TSX element parsing over the lexer's JSX span.
//! This models elements, attributes, text and expression containers for
//! declaration/outline/query coverage without claiming a full JSX type checker.

use super::super::lexer::JsLexer;
use super::super::{
    JSX_ATTRIBUTE, JSX_CLOSING_ELEMENT, JSX_ELEMENT, JSX_EXPRESSION_CONTAINER, JSX_OPENING_ELEMENT,
    JSX_TEXT, TOK_IDENT, TOK_JSX, TOK_PUNCT, TOK_STRING, TOK_WHITESPACE,
};
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind};
use crate::engine::schema::{NodeFlags, TokenFlags};
use crate::engine::tree::{GreenChild, GreenNode, GreenToken};
use crate::span::Span;
use std::sync::Arc;

pub(super) struct JsxOutcome {
    pub children: Vec<GreenChild>,
    pub diagnostics: Vec<CoreDiagnostic>,
    pub recovered: bool,
}

fn token_child(kind: u16, width: u32, flags: TokenFlags) -> GreenChild {
    GreenChild::Token(GreenToken::new(kind, width, flags))
}

fn child_width(child: &GreenChild) -> u32 {
    match child {
        GreenChild::Node { node, .. } => node.width,
        GreenChild::Token(token) => token.width,
    }
}

fn node(kind: u16, children: Vec<GreenChild>, recovered: bool) -> GreenChild {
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
            kind,
            width,
            flags,
            children.into_boxed_slice(),
        )),
    }
}

struct Parser<'a> {
    source: &'a str,
    base: u32,
    diagnostics: Vec<CoreDiagnostic>,
    recovered: bool,
}

impl<'a> Parser<'a> {
    fn new(source: &'a str, base: u32) -> Self {
        Self {
            source,
            base,
            diagnostics: Vec::new(),
            recovered: false,
        }
    }

    fn bytes(&self) -> &'a [u8] {
        self.source.as_bytes()
    }

    fn span(&self, start: usize, end: usize) -> Span {
        Span::new(
            self.base.saturating_add(start as u32),
            self.base.saturating_add(end as u32),
        )
    }

    fn diagnose(&mut self, kind: DiagnosticKind, start: usize, end: usize) {
        self.recovered = true;
        self.diagnostics.push(CoreDiagnostic::new(
            kind,
            self.span(start, end.max(start + 1)),
        ));
    }

    fn parse_children_until_close(
        &mut self,
        pos: &mut usize,
        end: usize,
        tag_name: &str,
    ) -> (Vec<GreenChild>, Option<GreenChild>) {
        let mut children = Vec::new();
        while *pos < end {
            if self.bytes().get(*pos..*pos + 2) == Some(b"</") {
                let close_start = *pos;
                let mut cursor = *pos + 2;
                while cursor < end && self.bytes()[cursor].is_ascii_whitespace() {
                    cursor += 1;
                }
                let name_start = cursor;
                while cursor < end && !is_name_end(self.bytes()[cursor]) {
                    cursor += 1;
                }
                let name_end = cursor;
                let close_name = &self.source[name_start..name_end];
                while cursor < end && self.bytes()[cursor].is_ascii_whitespace() {
                    cursor += 1;
                }
                if self.bytes().get(cursor) == Some(&b'>') {
                    cursor += 1;
                } else {
                    self.diagnose(DiagnosticKind::MissingToken, cursor, cursor);
                }
                if !tag_name.is_empty() && close_name != tag_name {
                    self.diagnose(DiagnosticKind::UnexpectedToken, close_start, cursor);
                }
                let mut close_children = vec![
                    token_child(TOK_PUNCT, 1, TokenFlags::NONE),
                    token_child(TOK_PUNCT, 1, TokenFlags::NONE),
                ];
                if name_end > name_start {
                    close_children.push(token_child(
                        TOK_IDENT,
                        (name_end - name_start) as u32,
                        TokenFlags::NONE,
                    ));
                }
                let consumed_width = (cursor - close_start) as u32;
                let built_width: u32 = close_children.iter().map(child_width).sum();
                if built_width < consumed_width {
                    close_children.push(token_child(
                        TOK_WHITESPACE,
                        consumed_width - built_width,
                        TokenFlags::TRIVIA,
                    ));
                }
                *pos = cursor;
                return (
                    children,
                    Some(node(JSX_CLOSING_ELEMENT, close_children, false)),
                );
            }
            if self.bytes()[*pos] == b'<' {
                children.push(self.parse_element(pos, end));
                continue;
            }
            if self.bytes()[*pos] == b'{' {
                children.push(self.parse_expression_container(pos, end));
                continue;
            }
            let text_start = *pos;
            while *pos < end && !matches!(self.bytes()[*pos], b'<' | b'{') {
                *pos += 1;
            }
            if *pos > text_start {
                let text = token_child(TOK_JSX, (*pos - text_start) as u32, TokenFlags::NONE);
                children.push(node(JSX_TEXT, vec![text], false));
            }
        }
        (children, None)
    }

    fn parse_element(&mut self, pos: &mut usize, end: usize) -> GreenChild {
        let start = *pos;
        if self.bytes().get(*pos) != Some(&b'<') {
            *pos = (*pos + 1).min(end);
            return node(
                JSX_ELEMENT,
                vec![token_child(TOK_JSX, (end - start) as u32, TokenFlags::NONE)],
                true,
            );
        }
        *pos += 1;
        if self.bytes().get(*pos) == Some(&b'>') {
            *pos += 1;
            let opening = node(
                JSX_OPENING_ELEMENT,
                vec![
                    token_child(TOK_PUNCT, 1, TokenFlags::NONE),
                    token_child(TOK_PUNCT, 1, TokenFlags::NONE),
                ],
                false,
            );
            let (mut children, closing) = self.parse_children_until_close(pos, end, "");
            let mut element_children = vec![opening];
            element_children.extend(std::mem::take(&mut children));
            if let Some(closing) = closing {
                element_children.push(closing);
            } else {
                self.diagnose(DiagnosticKind::UnclosedDelimiter, start, start + 1);
            }
            return node(JSX_ELEMENT, element_children, self.recovered);
        }
        let name_start = *pos;
        while *pos < end && !is_name_end(self.bytes()[*pos]) {
            *pos += 1;
        }
        let name_end = *pos;
        if name_end == name_start {
            self.diagnose(DiagnosticKind::MissingToken, start, start + 1);
        }
        let tag_name = self.source[name_start..name_end].to_owned();
        let mut opening_children = vec![token_child(TOK_PUNCT, 1, TokenFlags::NONE)];
        if name_end > name_start {
            opening_children.push(token_child(
                TOK_IDENT,
                (name_end - name_start) as u32,
                TokenFlags::NONE,
            ));
        }
        let mut self_closing = false;
        while *pos < end {
            let byte = self.bytes()[*pos];
            if byte.is_ascii_whitespace() {
                let ws_start = *pos;
                while *pos < end && self.bytes()[*pos].is_ascii_whitespace() {
                    *pos += 1;
                }
                opening_children.push(token_child(
                    TOK_WHITESPACE,
                    (*pos - ws_start) as u32,
                    TokenFlags::TRIVIA,
                ));
                continue;
            }
            if byte == b'>' {
                opening_children.push(token_child(TOK_PUNCT, 1, TokenFlags::NONE));
                *pos += 1;
                break;
            }
            if byte == b'/' && self.bytes().get(*pos + 1) == Some(&b'>') {
                opening_children.push(token_child(TOK_PUNCT, 1, TokenFlags::NONE));
                opening_children.push(token_child(TOK_PUNCT, 1, TokenFlags::NONE));
                *pos += 2;
                self_closing = true;
                break;
            }
            if byte == b'{' {
                opening_children.push(self.parse_expression_container(pos, end));
                continue;
            }
            let attr_start = *pos;
            while *pos < end
                && !self.bytes()[*pos].is_ascii_whitespace()
                && !matches!(self.bytes()[*pos], b'=' | b'>' | b'/' | b'{' | b'}')
            {
                *pos += 1;
            }
            if *pos == attr_start {
                self.diagnose(DiagnosticKind::UnexpectedToken, *pos, *pos + 1);
                *pos += 1;
                continue;
            }
            let mut attr_children = vec![token_child(
                TOK_IDENT,
                (*pos - attr_start) as u32,
                TokenFlags::NONE,
            )];
            let save = *pos;
            while *pos < end && self.bytes()[*pos].is_ascii_whitespace() {
                *pos += 1;
            }
            if self.bytes().get(*pos) == Some(&b'=') {
                if *pos > save {
                    attr_children.push(token_child(
                        TOK_WHITESPACE,
                        (*pos - save) as u32,
                        TokenFlags::TRIVIA,
                    ));
                }
                attr_children.push(token_child(TOK_PUNCT, 1, TokenFlags::NONE));
                *pos += 1;
                while *pos < end && self.bytes()[*pos].is_ascii_whitespace() {
                    *pos += 1;
                }
                if *pos < end && matches!(self.bytes()[*pos], b'"' | b'\'') {
                    let quote = self.bytes()[*pos];
                    let value_start = *pos;
                    *pos += 1;
                    let mut closed = false;
                    while *pos < end {
                        if self.bytes()[*pos] == b'\\' {
                            *pos = (*pos + 2).min(end);
                            continue;
                        }
                        if self.bytes()[*pos] == quote {
                            *pos += 1;
                            closed = true;
                            break;
                        }
                        *pos += 1;
                    }
                    if !closed {
                        self.diagnose(DiagnosticKind::UnclosedDelimiter, value_start, end);
                    }
                    attr_children.push(token_child(
                        TOK_STRING,
                        (*pos - value_start) as u32,
                        if closed {
                            TokenFlags::NONE
                        } else {
                            TokenFlags::ERROR
                        },
                    ));
                } else if self.bytes().get(*pos) == Some(&b'{') {
                    attr_children.push(self.parse_expression_container(pos, end));
                } else {
                    let value_start = *pos;
                    while *pos < end
                        && !self.bytes()[*pos].is_ascii_whitespace()
                        && !matches!(self.bytes()[*pos], b'>' | b'/')
                    {
                        *pos += 1;
                    }
                    if *pos > value_start {
                        attr_children.push(token_child(
                            TOK_IDENT,
                            (*pos - value_start) as u32,
                            TokenFlags::NONE,
                        ));
                    }
                }
            } else {
                *pos = save;
            }
            opening_children.push(node(JSX_ATTRIBUTE, attr_children, false));
        }
        let opening = node(JSX_OPENING_ELEMENT, opening_children, false);
        if self_closing {
            return node(JSX_ELEMENT, vec![opening], false);
        }
        let (mut children, closing) = self.parse_children_until_close(pos, end, &tag_name);
        let mut element_children = vec![opening];
        element_children.extend(std::mem::take(&mut children));
        if let Some(closing) = closing {
            element_children.push(closing);
        } else {
            self.diagnose(DiagnosticKind::UnclosedDelimiter, start, start + 1);
        }
        node(JSX_ELEMENT, element_children, self.recovered)
    }

    fn find_expression_end(&mut self, open: usize, end: usize) -> Option<usize> {
        let bytes = self.bytes();
        let mut pos = open + 1;
        let mut depth = 1usize;
        while pos < end {
            match bytes[pos] {
                b'\'' | b'"' => {
                    let quote = bytes[pos];
                    pos += 1;
                    while pos < end && bytes[pos] != quote {
                        pos += if bytes[pos] == b'\\' { 2 } else { 1 };
                    }
                    if pos < end {
                        pos += 1;
                    }
                }
                b'`' => {
                    pos += 1;
                    while pos < end && bytes[pos] != b'`' {
                        if bytes[pos] == b'\\' {
                            pos += 2;
                        } else if bytes[pos..].starts_with(b"${") {
                            pos += 2;
                            let mut inner = 1usize;
                            while pos < end && inner > 0 {
                                match bytes[pos] {
                                    b'{' => inner += 1,
                                    b'}' => inner -= 1,
                                    b'\'' | b'"' => {
                                        let quote = bytes[pos];
                                        pos += 1;
                                        while pos < end && bytes[pos] != quote {
                                            pos += if bytes[pos] == b'\\' { 2 } else { 1 };
                                        }
                                    }
                                    _ => {}
                                }
                                pos += 1;
                            }
                        } else {
                            pos += 1;
                        }
                    }
                    if pos < end {
                        pos += 1;
                    }
                }
                b'/' if bytes.get(pos + 1) == Some(&b'/') => {
                    while pos < end && !matches!(bytes[pos], b'\n' | b'\r') {
                        pos += 1;
                    }
                }
                b'/' if bytes.get(pos + 1) == Some(&b'*') => {
                    pos += 2;
                    while pos + 1 < end && !(bytes[pos] == b'*' && bytes[pos + 1] == b'/') {
                        pos += 1;
                    }
                    pos = (pos + 2).min(end);
                }
                b'{' => {
                    depth += 1;
                    pos += 1;
                }
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(pos);
                    }
                    pos += 1;
                }
                _ => pos += 1,
            }
        }
        None
    }

    fn parse_expression_container(&mut self, pos: &mut usize, end: usize) -> GreenChild {
        let start = *pos;
        let Some(close) = self.find_expression_end(start, end) else {
            self.diagnose(DiagnosticKind::UnclosedDelimiter, start, start + 1);
            *pos = end;
            return node(
                JSX_EXPRESSION_CONTAINER,
                vec![token_child(TOK_JSX, (end - start) as u32, TokenFlags::NONE)],
                true,
            );
        };
        let mut children = vec![token_child(TOK_PUNCT, 1, TokenFlags::NONE)];
        children.extend(self.lex_expression(start + 1, close));
        children.push(token_child(TOK_PUNCT, 1, TokenFlags::NONE));
        let expected = (close + 1 - start) as u32;
        let built: u32 = children.iter().map(child_width).sum();
        if built != expected {
            let raw = node(
                JSX_EXPRESSION_CONTAINER,
                vec![token_child(TOK_JSX, expected, TokenFlags::NONE)],
                false,
            );
            *pos = close + 1;
            return raw;
        }
        *pos = close + 1;
        node(JSX_EXPRESSION_CONTAINER, children, false)
    }

    fn lex_expression(&mut self, start: usize, end: usize) -> Vec<GreenChild> {
        let slice = &self.source[start..end];
        let mut lexer = JsLexer::new(slice);
        let mut children = Vec::new();
        let abs_base = self.base.saturating_add(start as u32);
        while let Some(step) = lexer.next_token_step() {
            let token = step.token;
            let width = token.width();
            if token.kind == TOK_JSX {
                let token_start = token.span.start as usize;
                let token_end = token.span.end as usize;
                let nested = parse_jsx_fragment(
                    &slice[token_start..token_end],
                    abs_base.saturating_add(token_start as u32),
                );
                self.diagnostics.extend(nested.diagnostics);
                self.recovered |= nested.recovered;
                if nested.children.len() == 1 {
                    children.extend(nested.children);
                } else {
                    children.push(node(JSX_ELEMENT, nested.children, nested.recovered));
                }
            } else {
                let flags = TokenFlags(token.flags.0 & !TokenFlags::OPAQUE.0);
                children.push(token_child(token.kind, width, flags));
            }
        }
        children
    }
}

fn is_name_end(byte: u8) -> bool {
    byte.is_ascii_whitespace()
        || matches!(byte, b'/' | b'>' | b'=' | b'{' | b'}' | b'<' | b'"' | b'\'')
}

pub(super) fn parse_jsx_span(source: &str, span: Span) -> JsxOutcome {
    let slice = source
        .get(span.start as usize..span.end as usize)
        .unwrap_or("");
    parse_jsx_fragment(slice, span.start)
}

fn parse_jsx_fragment(source: &str, base: u32) -> JsxOutcome {
    let mut parser = Parser::new(source, base);
    let mut pos = 0usize;
    let end = source.len();
    let mut children = Vec::new();
    while pos < end {
        if source.as_bytes()[pos] == b'<' {
            children.push(parser.parse_element(&mut pos, end));
        } else {
            let start = pos;
            while pos < end && source.as_bytes()[pos] != b'<' {
                pos += 1;
            }
            if pos > start {
                let text = vec![token_child(TOK_JSX, (pos - start) as u32, TokenFlags::NONE)];
                children.push(node(JSX_TEXT, text, false));
            }
        }
    }
    JsxOutcome {
        children,
        diagnostics: parser.diagnostics,
        recovered: parser.recovered,
    }
}
