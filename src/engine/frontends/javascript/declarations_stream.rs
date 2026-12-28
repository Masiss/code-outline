//! Shared token-stream helpers for bounded JS/TS declaration lowering over
//! flattened green trees (class/interface/enum/namespace members and function
//! header scanning).

use super::declarations::trim_end;
use crate::engine::schema::LanguageSpec;
use crate::engine::tree::{GreenChild, GreenNode, GreenToken};
use crate::span::Span;

pub(super) fn note_doc_token(
    spec: &LanguageSpec,
    token: GreenToken,
    span: Span,
    pending: &mut Option<Span>,
) {
    match spec.token_name(token.kind) {
        Some("doc_comment") => {
            let start = pending.map_or(span.start, |current| current.start);
            *pending = Some(Span::new(start, span.end));
        }
        Some("comment") => *pending = None,
        _ => {}
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum BodyKind {
    Ident,
    Literal,
    Punct,
    Other,
}

#[derive(Clone, Copy)]
pub(super) struct BodyToken {
    pub(super) kind: BodyKind,
    pub(super) span: Span,
}

#[derive(Clone, Copy)]
enum RawToken {
    Doc(Span),
    Reset,
    Sig(BodyToken),
}

pub(super) struct TokenStream<'a> {
    source: &'a str,
    raw: Vec<RawToken>,
    pos: usize,
    pending_doc: Option<Span>,
}

impl<'a> TokenStream<'a> {
    fn new(source: &'a str, raw: Vec<RawToken>) -> Self {
        Self {
            source,
            raw,
            pos: 0,
            pending_doc: None,
        }
    }

    pub(super) fn skip_trivia(&mut self) {
        while let Some(token) = self.raw.get(self.pos).copied() {
            match token {
                RawToken::Doc(span) => {
                    let start = self.pending_doc.map_or(span.start, |current| current.start);
                    self.pending_doc = Some(Span::new(start, span.end));
                    self.pos += 1;
                }
                RawToken::Reset => {
                    self.pending_doc = None;
                    self.pos += 1;
                }
                RawToken::Sig(_) => break,
            }
        }
    }

    pub(super) fn peek(&mut self) -> Option<BodyToken> {
        self.skip_trivia();
        match self.raw.get(self.pos).copied() {
            Some(RawToken::Sig(token)) => Some(token),
            _ => None,
        }
    }

    pub(super) fn bump(&mut self) -> Option<BodyToken> {
        self.skip_trivia();
        match self.raw.get(self.pos).copied() {
            Some(RawToken::Sig(token)) => {
                self.pos += 1;
                Some(token)
            }
            _ => None,
        }
    }

    pub(super) fn peek_ahead(&self, mut remaining: usize) -> Option<BodyToken> {
        let mut pos = self.pos;
        loop {
            match self.raw.get(pos).copied()? {
                RawToken::Sig(token) => {
                    if remaining == 0 {
                        return Some(token);
                    }
                    remaining -= 1;
                    pos += 1;
                }
                _ => pos += 1,
            }
        }
    }

    pub(super) fn text(&self, token: BodyToken) -> &'a str {
        self.source
            .get(token.span.start as usize..token.span.end as usize)
            .unwrap_or("")
    }

    pub(super) fn take_pending_doc(&mut self) -> Option<Span> {
        self.skip_trivia();
        self.pending_doc.take()
    }
}

fn collect_raw_tokens(spec: &LanguageSpec, node: &GreenNode, base: u32) -> Option<Vec<RawToken>> {
    let mut raw = Vec::new();
    let mut offset = base;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Node { .. } => return None,
            GreenChild::Token(token) => {
                let span = Span::new(offset, offset.saturating_add(token.width));
                offset = span.end;
                match spec.token_name(token.kind) {
                    Some("doc_comment") => raw.push(RawToken::Doc(span)),
                    Some("comment") => raw.push(RawToken::Reset),
                    Some("whitespace") => {}
                    Some("ident") => raw.push(RawToken::Sig(BodyToken {
                        kind: BodyKind::Ident,
                        span,
                    })),
                    Some("number" | "string") => raw.push(RawToken::Sig(BodyToken {
                        kind: BodyKind::Literal,
                        span,
                    })),
                    Some("punct") => raw.push(RawToken::Sig(BodyToken {
                        kind: BodyKind::Punct,
                        span,
                    })),
                    Some(_) => raw.push(RawToken::Sig(BodyToken {
                        kind: BodyKind::Other,
                        span,
                    })),
                    None => return None,
                }
            }
        }
    }
    Some(raw)
}

pub(super) fn body_stream<'a>(
    spec: &LanguageSpec,
    source: &'a str,
    node: &GreenNode,
    base: u32,
) -> Option<TokenStream<'a>> {
    let raw = collect_raw_tokens(spec, node, base)?;
    Some(TokenStream::new(source, raw))
}

fn collect_raw_tokens_recursive(
    spec: &LanguageSpec,
    node: &GreenNode,
    base: u32,
    raw: &mut Vec<RawToken>,
) -> Option<()> {
    let mut offset = base;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Node {
                node: child_node, ..
            } => {
                collect_raw_tokens_recursive(spec, child_node, offset, raw)?;
                offset = offset.saturating_add(child_node.width);
            }
            GreenChild::Token(token) => {
                let span = Span::new(offset, offset.saturating_add(token.width));
                offset = span.end;
                push_raw_token(spec, *token, span, raw)?;
            }
        }
    }
    Some(())
}

pub(super) fn node_stream<'a>(
    spec: &LanguageSpec,
    source: &'a str,
    node: &GreenNode,
    base: u32,
) -> Option<TokenStream<'a>> {
    let mut raw = Vec::new();
    collect_raw_tokens_recursive(spec, node, base, &mut raw)?;
    Some(TokenStream::new(source, raw))
}

fn push_raw_token(
    spec: &LanguageSpec,
    token: GreenToken,
    span: Span,
    raw: &mut Vec<RawToken>,
) -> Option<()> {
    match spec.token_name(token.kind) {
        Some("doc_comment") => raw.push(RawToken::Doc(span)),
        Some("comment") => raw.push(RawToken::Reset),
        Some("whitespace") => {}
        Some("ident") => raw.push(RawToken::Sig(BodyToken {
            kind: BodyKind::Ident,
            span,
        })),
        Some("number" | "string") => raw.push(RawToken::Sig(BodyToken {
            kind: BodyKind::Literal,
            span,
        })),
        Some("punct") => raw.push(RawToken::Sig(BodyToken {
            kind: BodyKind::Punct,
            span,
        })),
        Some(_) => raw.push(RawToken::Sig(BodyToken {
            kind: BodyKind::Other,
            span,
        })),
        None => return None,
    }
    Some(())
}

fn is_type_prefix(text: &str) -> bool {
    matches!(
        text,
        "readonly"
            | "keyof"
            | "typeof"
            | "infer"
            | "unique"
            | "new"
            | "abstract"
            | "asserts"
            | "is"
            | "out"
            | "in"
            | "const"
    )
}

pub(super) fn scan_js_header(stream: &mut TokenStream<'_>) -> Option<(u32, u32)> {
    let mut parens = 0usize;
    let mut brackets = 0usize;
    let mut angles = 0usize;
    let mut in_return_type = false;
    let mut expect_type_token = false;
    let mut sig_end = stream.peek()?.span.start;
    loop {
        let token = stream.peek()?;
        let text = stream.text(token);
        if parens == 0 && brackets == 0 {
            if text == "{" && angles > 0 {
                let end = skip_balanced_braces(stream)?;
                sig_end = end;
                continue;
            }
            if text == "{" && in_return_type && expect_type_token {
                let end = skip_balanced_braces(stream)?;
                sig_end = end;
                expect_type_token = false;
                continue;
            }
            if matches!(text, "{" | ";" | "}") {
                let delimiter = token;
                let mut end = delimiter.span.end;
                match text {
                    "{" => end = skip_balanced_braces(stream)?,
                    ";" => {
                        stream.bump()?;
                    }
                    "}" => {}
                    _ => return None,
                }
                return Some((end, sig_end));
            }
        }
        let at_top_before = parens == 0 && brackets == 0;
        if at_top_before && text == ":" && angles == 0 {
            in_return_type = true;
            expect_type_token = true;
        }
        let mut ignored_braces = 0usize;
        apply_nesting(
            text,
            &mut parens,
            &mut brackets,
            &mut ignored_braces,
            &mut angles,
        );
        if in_return_type && parens == 0 && brackets == 0 {
            match token.kind {
                BodyKind::Ident => {
                    if expect_type_token && !is_type_prefix(text) {
                        expect_type_token = false;
                    }
                }
                BodyKind::Literal => expect_type_token = false,
                BodyKind::Punct => {
                    let byte = text.as_bytes().first().copied();
                    match byte {
                        Some(b'|' | b'&' | b'=' | b'<') => expect_type_token = true,
                        Some(b'>' | b')' | b']') => expect_type_token = false,
                        Some(b',') if angles > 0 => expect_type_token = true,
                        _ => {}
                    }
                }
                BodyKind::Other => {}
            }
        }
        sig_end = token.span.end;
        stream.bump()?;
    }
}

pub(super) fn is_modifier_word(word: &str) -> bool {
    matches!(
        word,
        "public"
            | "private"
            | "protected"
            | "static"
            | "readonly"
            | "abstract"
            | "override"
            | "async"
            | "accessor"
            | "declare"
            | "get"
            | "set"
    )
}

pub(super) fn modifier_context(stream: &TokenStream<'_>, word: &str) -> bool {
    let Some(next) = stream.peek_ahead(1) else {
        return false;
    };
    let next_text = stream.text(next);
    match word {
        "static" => !matches!(next_text, "(" | "=" | ";" | ":"),
        "get" | "set" => {
            matches!(next.kind, BodyKind::Ident | BodyKind::Literal) || next_text == "["
        }
        "async" => matches!(next.kind, BodyKind::Ident) || next_text == "*" || next_text == "[",
        _ => true,
    }
}

fn is_continuation_text(text: &str) -> bool {
    text.len() == 1
        && matches!(
            text.as_bytes()[0],
            b'=' | b':'
                | b','
                | b'.'
                | b'('
                | b'['
                | b'{'
                | b'+'
                | b'-'
                | b'*'
                | b'/'
                | b'%'
                | b'&'
                | b'|'
                | b'^'
                | b'?'
                | b'<'
                | b'@'
        )
}

fn line_break_between(source: &str, start: u32, end: u32) -> bool {
    source
        .as_bytes()
        .get(start as usize..end as usize)
        .is_some_and(|bytes| bytes.contains(&b'\n') || bytes.contains(&b'\r'))
}

fn apply_nesting(
    text: &str,
    parens: &mut usize,
    brackets: &mut usize,
    braces: &mut usize,
    angles: &mut usize,
) {
    let bytes = text.as_bytes();
    let mut index = 0usize;
    while index < bytes.len() {
        if bytes[index] == b'=' && bytes.get(index + 1) == Some(&b'>') {
            index += 2;
            continue;
        }
        match bytes[index] {
            b'(' => *parens += 1,
            b')' => *parens = parens.saturating_sub(1),
            b'[' => *brackets += 1,
            b']' => *brackets = brackets.saturating_sub(1),
            b'{' => *braces += 1,
            b'}' => *braces = braces.saturating_sub(1),
            b'<' => *angles += 1,
            b'>' => *angles = angles.saturating_sub(1),
            _ => {}
        }
        index += 1;
    }
}

pub(super) fn skip_angles(stream: &mut TokenStream<'_>) -> Option<()> {
    let first = stream.peek()?;
    if stream.text(first) != "<" {
        return Some(());
    }
    let mut depth = 0usize;
    loop {
        let token = stream.bump()?;
        let text = stream.text(token);
        for byte in text.bytes() {
            if byte == b'<' {
                depth += 1;
            } else if byte == b'>' {
                depth = depth.saturating_sub(1);
            }
        }
        if depth == 0 {
            return Some(());
        }
    }
}

pub(super) fn skip_balanced_braces(stream: &mut TokenStream<'_>) -> Option<u32> {
    let open = stream.bump()?;
    if stream.text(open) != "{" {
        return None;
    }
    let mut depth = 1usize;
    loop {
        let token = stream.bump()?;
        let text = stream.text(token);
        for byte in text.bytes() {
            if byte == b'{' {
                depth += 1;
            } else if byte == b'}' {
                depth -= 1;
                if depth == 0 {
                    return Some(token.span.end);
                }
            }
        }
    }
}

pub(super) fn skip_member_statement(stream: &mut TokenStream<'_>) -> Option<()> {
    let mut parens = 0usize;
    let mut brackets = 0usize;
    let mut braces = 0usize;
    loop {
        let token = stream.peek()?;
        let text = stream.text(token);
        if parens == 0 && brackets == 0 && braces == 0 && matches!(text, ";" | "}" | ",") {
            if text == ";" || text == "," {
                stream.bump()?;
            }
            return Some(());
        }
        stream.bump()?;
        match text.as_bytes().first().copied() {
            Some(b'(') => parens += 1,
            Some(b')') => parens = parens.saturating_sub(1),
            Some(b'[') => brackets += 1,
            Some(b']') => brackets = brackets.saturating_sub(1),
            Some(b'{') => braces += 1,
            Some(b'}') => braces = braces.saturating_sub(1),
            _ => {}
        }
    }
}

pub(super) fn parse_field_tail(
    stream: &mut TokenStream<'_>,
    start: u32,
    name: Span,
) -> Option<(u32, u32)> {
    let mut parens = 0usize;
    let mut brackets = 0usize;
    let mut braces = 0usize;
    let mut angles = 0usize;
    let mut end = name.end;
    let mut sig_end = name.end;
    let mut previous_end = name.end;
    let mut previous_continuation = false;
    loop {
        let token = stream.peek()?;
        let text = stream.text(token);
        let top = parens == 0 && brackets == 0 && braces == 0 && angles == 0;
        if top {
            if text == ";" {
                stream.bump()?;
                let range_end = token.span.end;
                return Some((range_end, sig_end));
            }
            if text == "}" {
                return Some((end.max(name.end), sig_end.max(name.end)));
            }
            if previous_end <= token.span.start
                && line_break_between(stream.source, previous_end, token.span.start)
                && !previous_continuation
            {
                return Some((end.max(name.end), sig_end.max(name.end)));
            }
        }
        if top && text == "=" {
            // Interface/type field initializers are not part of the bounded
            // field subset (default/arrow forms may alter legacy signatures).
            return None;
        }
        stream.bump()?;
        apply_nesting(text, &mut parens, &mut brackets, &mut braces, &mut angles);
        end = token.span.end;
        sig_end = token.span.end;
        previous_end = token.span.end;
        previous_continuation = is_continuation_text(text);
        let _ = start;
    }
}

pub(super) fn parse_callable_tail(
    stream: &mut TokenStream<'_>,
    start: u32,
    name: Span,
) -> Option<(u32, u32)> {
    let mut parens = 0usize;
    let mut brackets = 0usize;
    let mut braces = 0usize;
    let mut angles = 0usize;
    let mut last_end = name.end;
    loop {
        let token = stream.peek()?;
        let text = stream.text(token);
        if parens == 0 && brackets == 0 && matches!(text, "{" | ";" | "}") {
            let sig_end = trim_end(stream.source, token.span.start).max(last_end);
            match text {
                "{" => {
                    let end = skip_balanced_braces(stream)?;
                    return Some((end, sig_end));
                }
                ";" => {
                    stream.bump()?;
                    return Some((token.span.end, sig_end));
                }
                "}" => return Some((token.span.end, sig_end)),
                _ => return None,
            }
        }
        stream.bump()?;
        apply_nesting(text, &mut parens, &mut brackets, &mut braces, &mut angles);
        let _ = braces;
        last_end = token.span.end;
        let _ = start;
    }
}
