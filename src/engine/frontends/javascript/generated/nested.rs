//! Generated-frontend tokenization with structured JS template interpolation.
//!
//! The base lossless scanner reports a whole template literal as one opaque
//! token. For the generated frontend that token is segmented into head /
//! middle / tail pieces around recursively tokenized interpolation
//! expressions. Outer token boundaries keep the base scanner's restartable
//! checkpoints; inner segment checkpoints are non-restartable (horizon at the
//! enclosing template end), so incremental edits inside a template restart at
//! the template boundary without losing tail reuse.

use super::super::lexer::JsLexer;
use super::super::{TOK_PUNCT, TOK_TEMPLATE};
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

pub(super) struct GeneratedJavascriptLexer<'a> {
    source: &'a str,
    raw: JsLexer<'a>,
    pending: VecDeque<PendingToken>,
    diagnostics: Vec<CoreDiagnostic>,
}

impl<'a> GeneratedJavascriptLexer<'a> {
    fn new_raw(source: &'a str, raw: JsLexer<'a>) -> Self {
        Self {
            source,
            raw,
            pending: VecDeque::new(),
            diagnostics: Vec::new(),
        }
    }

    fn expand_template(&mut self, token: LosslessToken, state: &[u8], step: &LexStep) -> bool {
        let Some(expanded) = expand_template(self.source, token) else {
            return false;
        };
        let unchanged = expanded.len() == 1
            && expanded[0].span == token.span
            && expanded[0].kind == token.kind
            && expanded[0].flags == token.flags;
        if unchanged {
            return false;
        }
        let template_end = token.span.end;
        for (index, piece) in expanded.into_iter().enumerate() {
            let (boundary, horizon, piece_state) = if index == 0 {
                (step.boundary, step.horizon, state.to_vec())
            } else {
                (
                    piece.span.start,
                    template_end.max(piece.span.start + 1),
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

enum TemplateBreak {
    Interpolation(usize),
    End(usize),
}

fn find_template_break(source: &str, from: usize, end: usize) -> Option<TemplateBreak> {
    let bytes = source.as_bytes();
    let mut index = from;
    while index < end {
        match bytes[index] {
            b'\\' => index += 2,
            b'`' => return Some(TemplateBreak::End(index)),
            b'$' if index + 1 < end && bytes[index + 1] == b'{' => {
                return Some(TemplateBreak::Interpolation(index));
            }
            _ => index += 1,
        }
    }
    None
}

fn plain_template_flags(flags: TokenFlags) -> TokenFlags {
    TokenFlags(flags.0 & !TokenFlags::OPAQUE.0)
}

fn template_piece(span: Span, flags: TokenFlags) -> LosslessToken {
    LosslessToken::new(TOK_TEMPLATE, span, plain_template_flags(flags))
}

fn expand_template(source: &str, token: LosslessToken) -> Option<Vec<LosslessToken>> {
    let start = token.span.start as usize;
    let end = token.span.end as usize;
    if source.as_bytes().get(start) != Some(&b'`') {
        return None;
    }
    let first = find_template_break(source, start + 1, end)?;
    let TemplateBreak::Interpolation(interp) = first else {
        return Some(vec![LosslessToken::new(
            TOK_TEMPLATE,
            token.span,
            plain_template_flags(token.flags),
        )]);
    };
    let mut out = Vec::new();
    let first_end = interp + 2;
    out.push(template_piece(
        Span::new(start as u32, first_end as u32),
        token.flags,
    ));
    let mut expression_start = first_end;
    loop {
        let close = expand_expression(source, expression_start, end, &mut out)?;
        let break_at = find_template_break(source, close + 1, end)?;
        match break_at {
            TemplateBreak::Interpolation(next) => {
                let segment_end = next + 2;
                out.push(template_piece(
                    Span::new(close as u32, segment_end as u32),
                    TokenFlags::NONE,
                ));
                expression_start = segment_end;
            }
            TemplateBreak::End(backtick) => {
                let segment_end = backtick + 1;
                out.push(template_piece(
                    Span::new(close as u32, segment_end as u32),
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
    let mut lexer = JsLexer::start_expression(source, start);
    let mut brace_depth = 0usize;
    loop {
        let step = lexer.next_token_step()?;
        let token = step.token;
        let token_start = token.span.start as usize;
        let token_end = token.span.end as usize;
        if token_start < start || token_end > limit {
            return None;
        }
        if token.kind == TOK_PUNCT {
            let text = source.get(token_start..token_end)?;
            if text == "{" {
                brace_depth += 1;
            } else if text == "}" {
                if brace_depth == 0 {
                    return Some(token_start);
                }
                brace_depth -= 1;
            }
        }
        if token.kind == TOK_TEMPLATE {
            let pieces = expand_template(source, token)?;
            out.extend(pieces);
        } else {
            out.push(token);
        }
    }
}

impl<'a> IncrementalLexer<'a> for GeneratedJavascriptLexer<'a> {
    type State = ();

    fn new(source: &'a str) -> Self {
        Self::new_raw(source, JsLexer::new(source))
    }

    fn resume(source: &'a str, boundary: u32, state: &[u8]) -> Option<Self> {
        let raw = <JsLexer as IncrementalLexer>::resume(source, boundary, state)?;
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
        let step = <JsLexer as IncrementalLexer>::next_token_into(&mut self.raw, state_out)?;
        <JsLexer as IncrementalLexer>::drain_diagnostics(&mut self.raw, &mut self.diagnostics);
        if step.token.kind == TOK_TEMPLATE
            && self.expand_template(step.token, state_out, &step)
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
        <JsLexer as IncrementalLexer>::final_state_into(&mut self.raw, state_out, boundary)
    }

    fn drain_diagnostics(&mut self, out: &mut Vec<CoreDiagnostic>) {
        out.append(&mut self.diagnostics);
    }

    fn examined(&self) -> u32 {
        <JsLexer as IncrementalLexer>::examined(&self.raw)
    }

    fn encode_state(_state: &Self::State, _boundary: u32, _out: &mut Vec<u8>) {}
}

pub(super) fn tokenize(source: &str) -> LexedSource {
    let mut lexer = GeneratedJavascriptLexer::new(source);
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
    build_lex_document::<GeneratedJavascriptLexer>(source)
        .unwrap_or_else(|_| LexDocument::without_checkpoints(tokenize(source)))
}

pub(super) fn lex_incremental(
    old_source: &str,
    old: &LexDocument,
    edit: &crate::engine::source::Edit,
    new_source: &str,
) -> Result<IncrementalLex, &'static str> {
    incremental_lex_document::<GeneratedJavascriptLexer>(old_source, old, edit, new_source)
}
