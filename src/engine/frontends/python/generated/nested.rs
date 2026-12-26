//! Generated-frontend tokenization with structured Python f-string
//! interpolation.
//!
//! Normal layout tokenization reports an f-string as one opaque STRING token.
//! Here f-strings containing interpolation are segmented into head / middle /
//! tail string pieces around recursively tokenized expression tokens. Outer
//! boundaries keep the layout lexer's restartable checkpoints; inner segment
//! checkpoints are non-restartable at the enclosing string end, so edits
//! inside an f-string restart from the string boundary with tail reuse.

use super::super::{TOK_DEDENT, TOK_INDENT, TOK_PUNCT, TOK_STRING};
use super::layout::{LayoutLexer, TOK_LAYOUT_NEWLINE};
use crate::engine::diagnostics::CoreDiagnostic;
use crate::engine::lex::{LexedSource, LosslessToken};
use crate::engine::lex_incremental::{
    IncrementalLex, IncrementalLexer, LexDocument, LexStep, build_lex_document,
    incremental_lex_document,
};
use crate::engine::schema::TokenFlags;
use crate::span::Span;
use std::collections::VecDeque;

struct PendingToken {
    token: LosslessToken,
    boundary: u32,
    horizon: u32,
    state: Vec<u8>,
}

pub(super) struct GeneratedPythonLexer<'a> {
    source: &'a str,
    raw: LayoutLexer<'a>,
    pending: VecDeque<PendingToken>,
    diagnostics: Vec<CoreDiagnostic>,
}

impl<'a> GeneratedPythonLexer<'a> {
    fn new_raw(source: &'a str, raw: LayoutLexer<'a>) -> Self {
        Self {
            source,
            raw,
            pending: VecDeque::new(),
            diagnostics: Vec::new(),
        }
    }

    fn queue_fstring(&mut self, token: LosslessToken, state: &[u8], step: &LexStep) -> bool {
        let Some(expanded) = expand_fstring(self.source, token) else {
            return false;
        };
        if expanded.len() == 1
            && expanded[0].span == token.span
            && expanded[0].kind == token.kind
            && expanded[0].flags == token.flags
        {
            return false;
        }
        let string_end = token.span.end;
        for (index, piece) in expanded.into_iter().enumerate() {
            let (boundary, horizon, piece_state) = if index == 0 {
                (step.boundary, step.horizon, state.to_vec())
            } else {
                (
                    piece.span.start,
                    string_end.max(piece.span.start.saturating_add(1)),
                    vec![2],
                )
            };
            self.pending.push_back(PendingToken {
                token: piece,
                boundary,
                horizon,
                state: piece_state,
            });
        }
        true
    }
}

enum FstringBreak {
    Interpolation(usize),
    Quote(usize),
}

fn find_fstring_break(source: &str, from: usize, end: usize, quote: u8) -> Option<FstringBreak> {
    let bytes = source.as_bytes();
    let mut index = from;
    while index < end {
        match bytes[index] {
            b'\\' => index += 2,
            byte if byte == quote => return Some(FstringBreak::Quote(index)),
            b'{' => {
                if bytes.get(index + 1) == Some(&b'{') {
                    index += 2;
                } else {
                    return Some(FstringBreak::Interpolation(index));
                }
            }
            b'}' if bytes.get(index + 1) == Some(&b'}') => index += 2,
            _ => index += 1,
        }
    }
    None
}

fn plain_flags(flags: TokenFlags) -> TokenFlags {
    TokenFlags(flags.0 & !TokenFlags::OPAQUE.0)
}

fn fstring_piece(span: Span, flags: TokenFlags) -> LosslessToken {
    LosslessToken::new(TOK_STRING, span, plain_flags(flags))
}

fn fstring_prefix(source: &str, span: Span) -> Option<(u8, usize)> {
    let start = span.start as usize;
    let end = span.end as usize;
    let bytes = source.as_bytes();
    let mut quote_pos = start;
    while quote_pos < end && bytes[quote_pos].is_ascii_alphabetic() {
        quote_pos += 1;
    }
    if quote_pos >= end {
        return None;
    }
    let quote = bytes[quote_pos];
    if quote != b'\'' && quote != b'"' {
        return None;
    }
    if quote_pos + 2 < end && bytes[quote_pos + 1] == quote && bytes[quote_pos + 2] == quote {
        return None;
    }
    let prefix = source.get(start..quote_pos)?;
    if !prefix.bytes().any(|byte| byte == b'f' || byte == b'F') {
        return None;
    }
    Some((quote, quote_pos + 1))
}

fn expand_fstring(source: &str, token: LosslessToken) -> Option<Vec<LosslessToken>> {
    let (quote, content_start) = fstring_prefix(source, token.span)?;
    let start = token.span.start as usize;
    let end = token.span.end as usize;
    let first = find_fstring_break(source, content_start, end, quote)?;
    let FstringBreak::Interpolation(first_interp) = first else {
        return None;
    };
    let mut out = Vec::new();
    let first_end = first_interp + 1;
    out.push(fstring_piece(
        Span::new(start as u32, first_end as u32),
        token.flags,
    ));
    let mut expression_start = first_end;
    loop {
        let boundary = expand_expression(source, expression_start, end, &mut out)?;
        let boundary_byte = *source.as_bytes().get(boundary)?;
        let close_brace = if boundary_byte == b'}' {
            boundary
        } else if boundary_byte == b':' || boundary_byte == b'!' || boundary_byte == b'=' {
            let mut index = boundary + 1;
            let mut depth = 0i32;
            loop {
                let byte = *source.as_bytes().get(index)?;
                if index >= end {
                    return None;
                }
                if byte == b'{' {
                    if source.as_bytes().get(index + 1) == Some(&b'{') {
                        index += 2;
                        continue;
                    }
                    depth += 1;
                } else if byte == b'}' {
                    if depth == 0 {
                        break index;
                    }
                    depth -= 1;
                } else if byte == b'\\' {
                    index += 1;
                }
                index += 1;
            }
        } else {
            return None;
        };
        let break_at = find_fstring_break(source, close_brace + 1, end, quote)?;
        match break_at {
            FstringBreak::Interpolation(next) => {
                let segment_end = next + 1;
                out.push(fstring_piece(
                    Span::new(boundary as u32, segment_end as u32),
                    TokenFlags::NONE,
                ));
                expression_start = segment_end;
            }
            FstringBreak::Quote(quote_end) => {
                let segment_end = quote_end + 1;
                out.push(fstring_piece(
                    Span::new(boundary as u32, segment_end as u32),
                    TokenFlags::NONE,
                ));
                break;
            }
        }
    }
    let last = out.last()?;
    (last.span.end as usize == end).then_some(out)
}

fn expand_expression(
    source: &str,
    start: usize,
    limit: usize,
    out: &mut Vec<LosslessToken>,
) -> Option<usize> {
    let mut lexer = LayoutLexer::start_expression(source, start);
    let mut state = Vec::new();
    let mut parens = 0i64;
    let mut brackets = 0i64;
    let mut braces = 0i64;
    loop {
        let step = <LayoutLexer as IncrementalLexer>::next_token_into(&mut lexer, &mut state)?;
        let token = step.token;
        let token_start = token.span.start as usize;
        let token_end = token.span.end as usize;
        if token_start < start || token_end > limit || token_start >= limit {
            return None;
        }
        if token.is_trivia() {
            out.push(token);
            continue;
        }
        if matches!(token.kind, TOK_INDENT | TOK_DEDENT | TOK_LAYOUT_NEWLINE) {
            if token.span.start == token.span.end {
                continue;
            }
            return None;
        }
        let top_level = parens == 0 && brackets == 0 && braces == 0;
        if top_level {
            let first_byte = source.as_bytes().get(token_start).copied()?;
            if first_byte == b'}' || first_byte == b':' || first_byte == b'!' {
                return Some(token_start);
            }
            if token.kind == TOK_PUNCT && token.text(source) == "=" {
                return Some(token_start);
            }
        }
        if token.kind == TOK_PUNCT {
            match token.text(source) {
                "(" => parens += 1,
                ")" => parens = (parens - 1).max(0),
                "[" => brackets += 1,
                "]" => brackets = (brackets - 1).max(0),
                "{" => braces += 1,
                "}" => braces = (braces - 1).max(0),
                _ => {}
            }
        }
        if token.kind == TOK_STRING
            && let Some(pieces) = expand_fstring(source, token)
        {
            out.extend(pieces);
            continue;
        }
        out.push(token);
    }
}

impl<'a> IncrementalLexer<'a> for GeneratedPythonLexer<'a> {
    type State = ();

    fn new(source: &'a str) -> Self {
        Self::new_raw(source, LayoutLexer::new(source))
    }

    fn resume(source: &'a str, boundary: u32, state: &[u8]) -> Option<Self> {
        let raw = <LayoutLexer as IncrementalLexer>::resume(source, boundary, state)?;
        Some(Self::new_raw(source, raw))
    }

    fn next_token_into(&mut self, state_out: &mut Vec<u8>) -> Option<LexStep> {
        if let Some(pending) = self.pending.pop_front() {
            *state_out = pending.state;
            return Some(LexStep {
                token: pending.token,
                boundary: pending.boundary,
                horizon: pending.horizon,
            });
        }
        let step = <LayoutLexer as IncrementalLexer>::next_token_into(&mut self.raw, state_out)?;
        <LayoutLexer as IncrementalLexer>::drain_diagnostics(&mut self.raw, &mut self.diagnostics);
        if step.token.kind == TOK_STRING
            && self.queue_fstring(step.token, state_out, &step)
            && let Some(pending) = self.pending.pop_front()
        {
            *state_out = pending.state;
            return Some(LexStep {
                token: pending.token,
                boundary: pending.boundary,
                horizon: pending.horizon,
            });
        }
        Some(step)
    }

    fn final_state_into(&mut self, state_out: &mut Vec<u8>, boundary: u32) -> u32 {
        <LayoutLexer as IncrementalLexer>::final_state_into(&mut self.raw, state_out, boundary)
    }

    fn drain_diagnostics(&mut self, out: &mut Vec<CoreDiagnostic>) {
        out.append(&mut self.diagnostics);
    }

    fn examined(&self) -> u32 {
        <LayoutLexer as IncrementalLexer>::examined(&self.raw)
    }

    fn encode_state(_state: &Self::State, _boundary: u32, _out: &mut Vec<u8>) {}
}

pub(super) fn may_have_fstring(source: &str) -> bool {
    let bytes = source.as_bytes();
    for index in 0..bytes.len() {
        if bytes[index] != b'"' && bytes[index] != b'\'' {
            continue;
        }
        if index >= 1 && matches!(bytes[index - 1], b'f' | b'F') {
            return true;
        }
        if index >= 2
            && matches!(bytes[index - 1], b'f' | b'F' | b'r' | b'R')
            && matches!(bytes[index - 2], b'f' | b'F' | b'r' | b'R')
            && (matches!(bytes[index - 1], b'f' | b'F') || matches!(bytes[index - 2], b'f' | b'F'))
        {
            return true;
        }
    }
    false
}

pub(super) fn tokenize(source: &str) -> LexedSource {
    let mut lexer = GeneratedPythonLexer::new(source);
    let mut tokens = Vec::new();
    let mut diagnostics = Vec::new();
    let mut state = Vec::new();
    while let Some(step) = lexer.next_token_into(&mut state) {
        tokens.push(step.token);
        lexer.drain_diagnostics(&mut diagnostics);
    }
    lexer.drain_diagnostics(&mut diagnostics);
    LexedSource {
        tokens,
        diagnostics,
    }
}

pub(super) fn build_document(source: &str) -> LexDocument {
    build_lex_document::<GeneratedPythonLexer>(source)
        .unwrap_or_else(|_| LexDocument::without_checkpoints(tokenize(source)))
}

pub(super) fn lex_incremental(
    old_source: &str,
    old: &LexDocument,
    edit: &crate::engine::source::Edit,
    new_source: &str,
) -> Result<IncrementalLex, &'static str> {
    incremental_lex_document::<GeneratedPythonLexer>(old_source, old, edit, new_source)
}
