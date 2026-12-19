//! Layout-token normalization and incremental lexing for the generated Python
//! subset frontend.
//!
//! The procedural Python lexer emits line breaks as trivia whitespace and
//! INDENT/DEDENT as zero-width synthetic tokens. The generated LR grammar
//! treats a meaningful line break as the explicit `NEWLINE` terminal. This
//! adapter keeps the raw token stream lossless, marks only line breaks ending
//! a logical content line as non-trivia layout tokens, and implements the
//! generic `IncrementalLexer` contract over the normalized stream so resumed
//! lexing reuses the procedural lexer's byte/state checkpoints.

use super::super::lexer::PyLexer;
use super::super::{TOK_DEDENT, TOK_INDENT, TOK_PUNCT, TOK_WHITESPACE};
use crate::engine::lex::{LexedSource, LosslessToken};
use crate::engine::lex_incremental::{IncrementalLexer, LexDocument, LexStep};
use crate::engine::schema::{TokenFlags, TokenKindId};
use crate::span::Span;

pub(super) const TOK_LAYOUT_NEWLINE: TokenKindId = 25;

const STATE_VERSION: u8 = 1;

#[derive(Clone, Copy, Debug, Default)]
struct LayoutState {
    line_has_syntax: bool,
    indent_depth: u32,
    layout_depth: i32,
}

pub(super) struct LayoutLexer<'a> {
    source: &'a str,
    raw: PyLexer<'a>,
    layout: LayoutState,
    raw_done: bool,
    eof_pending_newline: bool,
    eof_pending_dedents: u32,
    raw_snapshot: Vec<u8>,
    raw_scratch: Vec<u8>,
    examined: u32,
}

impl<'a> LayoutLexer<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self {
            source,
            raw: PyLexer::new(source),
            layout: LayoutState::default(),
            raw_done: false,
            eof_pending_newline: false,
            eof_pending_dedents: 0,
            raw_snapshot: Vec::new(),
            raw_scratch: Vec::new(),
            examined: 0,
        }
    }

    pub(super) fn start_expression(source: &'a str, offset: usize) -> Self {
        Self {
            source,
            raw: PyLexer::start_at(source, offset),
            layout: LayoutState {
                line_has_syntax: false,
                indent_depth: 0,
                layout_depth: 1,
            },
            raw_done: false,
            eof_pending_newline: false,
            eof_pending_dedents: 0,
            raw_snapshot: Vec::new(),
            raw_scratch: Vec::new(),
            examined: offset as u32,
        }
    }

    fn encode_state(&self, raw_bytes: &[u8], out: &mut Vec<u8>) {
        out.clear();
        out.push(STATE_VERSION);
        out.push(u8::from(self.layout.line_has_syntax));
        out.extend_from_slice(&self.layout.layout_depth.to_le_bytes());
        out.extend_from_slice(&self.layout.indent_depth.to_le_bytes());
        out.push(u8::from(self.raw_done));
        out.push(u8::from(self.eof_pending_newline));
        out.extend_from_slice(&self.eof_pending_dedents.to_le_bytes());
        let len = u32::try_from(raw_bytes.len()).unwrap_or(u32::MAX);
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(raw_bytes);
    }

    fn decode(source: &'a str, boundary: u32, bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 1 + 1 + 4 + 4 + 1 + 1 + 4 + 4 {
            return None;
        }
        if bytes[0] != STATE_VERSION {
            return None;
        }
        let line_has_syntax = match bytes[1] {
            0 => false,
            1 => true,
            _ => return None,
        };
        let layout_depth = i32::from_le_bytes(bytes[2..6].try_into().ok()?);
        let indent_depth = u32::from_le_bytes(bytes[6..10].try_into().ok()?);
        let raw_done = match bytes[10] {
            0 => false,
            1 => true,
            _ => return None,
        };
        let eof_pending_newline = match bytes[11] {
            0 => false,
            1 => true,
            _ => return None,
        };
        let eof_pending_dedents = u32::from_le_bytes(bytes[12..16].try_into().ok()?);
        let raw_len = u32::from_le_bytes(bytes[16..20].try_into().ok()?) as usize;
        let raw_start = 20usize;
        let raw_end = raw_start.checked_add(raw_len)?;
        if bytes.len() != raw_end {
            return None;
        }
        let raw_bytes = &bytes[raw_start..raw_end];
        let raw = <PyLexer<'a> as IncrementalLexer<'a>>::resume(source, boundary, raw_bytes)?;
        let mut raw_snapshot = Vec::with_capacity(raw_bytes.len());
        raw_snapshot.extend_from_slice(raw_bytes);
        Some(Self {
            source,
            raw,
            layout: LayoutState {
                line_has_syntax,
                indent_depth,
                layout_depth,
            },
            raw_done,
            eof_pending_newline,
            eof_pending_dedents,
            raw_snapshot,
            raw_scratch: Vec::new(),
            examined: boundary,
        })
    }

    fn normalize_raw(&mut self, raw: LosslessToken) -> LosslessToken {
        if raw.is_trivia() && raw.kind == TOK_WHITESPACE {
            let text = raw.text(self.source);
            let starts_with_continuation = text.starts_with('\\');
            let has_line_break = text.bytes().any(|byte| byte == b'\n' || byte == b'\r');
            if starts_with_continuation || !has_line_break {
                return raw;
            }
            if self.layout.line_has_syntax && self.layout.layout_depth == 0 {
                self.layout.line_has_syntax = false;
                return LosslessToken::new(TOK_LAYOUT_NEWLINE, raw.span, TokenFlags::NONE);
            }
            return raw;
        }
        if raw.is_trivia() {
            return raw;
        }
        match raw.kind {
            TOK_INDENT => {
                self.layout.indent_depth = self.layout.indent_depth.saturating_add(1);
                return raw;
            }
            TOK_DEDENT => {
                self.layout.indent_depth = self.layout.indent_depth.saturating_sub(1);
                return raw;
            }
            TOK_PUNCT => match raw.text(self.source) {
                "(" | "[" | "{" => self.layout.layout_depth += 1,
                ")" | "]" | "}" => {
                    self.layout.layout_depth = (self.layout.layout_depth - 1).max(0);
                }
                _ => {}
            },
            _ => {}
        }
        self.layout.line_has_syntax = true;
        raw
    }

    fn next_step_internal(&mut self, mut state_out: Option<&mut Vec<u8>>) -> Option<LexStep> {
        let end = self.source.len() as u32;
        if !self.raw_done {
            self.raw_scratch.clear();
            if let Some(raw_step) =
                IncrementalLexer::next_token_into(&mut self.raw, &mut self.raw_scratch)
            {
                if let Some(out) = state_out.as_deref_mut() {
                    self.encode_state(&self.raw_scratch, out);
                }
                if self.examined < raw_step.horizon {
                    self.examined = raw_step.horizon;
                }
                let token = self.normalize_raw(raw_step.token);
                return Some(LexStep {
                    token,
                    boundary: raw_step.boundary,
                    horizon: raw_step.horizon,
                });
            }
            self.raw_done = true;
            self.raw_snapshot.clear();
            let _ = IncrementalLexer::final_state_into(&mut self.raw, &mut self.raw_snapshot, end);
            self.eof_pending_newline = self.layout.line_has_syntax;
            self.eof_pending_dedents = self.layout.indent_depth;
            if self.examined < end {
                self.examined = end;
            }
        }
        if self.eof_pending_newline {
            if let Some(out) = state_out.as_deref_mut() {
                self.encode_state(&self.raw_snapshot, out);
            }
            self.eof_pending_newline = false;
            self.layout.line_has_syntax = false;
            return Some(LexStep {
                token: LosslessToken::new(
                    TOK_LAYOUT_NEWLINE,
                    Span::new(end, end),
                    TokenFlags::SYNTHETIC,
                ),
                boundary: end,
                horizon: end,
            });
        }
        if self.eof_pending_dedents > 0 {
            if let Some(out) = state_out {
                self.encode_state(&self.raw_snapshot, out);
            }
            self.eof_pending_dedents -= 1;
            if self.eof_pending_dedents == 0 {
                self.layout.indent_depth = 0;
            }
            return Some(LexStep {
                token: LosslessToken::new(
                    TOK_DEDENT,
                    Span::new(end, end),
                    TokenFlags::SYNTHETIC | TokenFlags::LINE_BREAK_BEFORE,
                ),
                boundary: end,
                horizon: end,
            });
        }
        None
    }
}

impl<'a> IncrementalLexer<'a> for LayoutLexer<'a> {
    type State = ();

    fn new(source: &'a str) -> Self {
        LayoutLexer::new(source)
    }

    fn resume(source: &'a str, boundary: u32, state: &[u8]) -> Option<Self> {
        LayoutLexer::decode(source, boundary, state)
    }

    fn next_token_into(&mut self, state_out: &mut Vec<u8>) -> Option<LexStep> {
        self.next_step_internal(Some(state_out))
    }

    fn final_state_into(&mut self, state_out: &mut Vec<u8>, boundary: u32) -> u32 {
        if !self.raw_done {
            self.raw_done = true;
            self.raw_snapshot.clear();
            let _ =
                IncrementalLexer::final_state_into(&mut self.raw, &mut self.raw_snapshot, boundary);
            self.eof_pending_newline = self.layout.line_has_syntax;
            self.eof_pending_dedents = self.layout.indent_depth;
        }
        self.encode_state(&self.raw_snapshot, state_out);
        boundary
    }

    fn drain_diagnostics(&mut self, out: &mut Vec<crate::engine::diagnostics::CoreDiagnostic>) {
        IncrementalLexer::drain_diagnostics(&mut self.raw, out);
    }

    fn examined(&self) -> u32 {
        if self.raw_done {
            self.source.len() as u32
        } else {
            self.examined.max(IncrementalLexer::examined(&self.raw))
        }
    }

    fn encode_state(_state: &Self::State, _boundary: u32, _out: &mut Vec<u8>) {}
}

pub(super) fn normalize_tokens(source: &str) -> LexedSource {
    let mut lexer = LayoutLexer::new(source);
    let mut tokens = Vec::new();
    let mut diagnostics = Vec::new();
    while let Some(step) = lexer.next_step_internal(None) {
        tokens.push(step.token);
    }
    IncrementalLexer::drain_diagnostics(&mut lexer, &mut diagnostics);
    LexedSource {
        tokens,
        diagnostics,
    }
}

pub(super) fn build_document(source: &str) -> LexDocument {
    crate::engine::lex_incremental::build_lex_document::<LayoutLexer<'_>>(source)
        .unwrap_or_else(|_| LexDocument::without_checkpoints(normalize_tokens(source)))
}

pub(super) fn lex_incremental(
    old_source: &str,
    old: &LexDocument,
    edit: &crate::engine::source::Edit,
    new_source: &str,
) -> Result<crate::engine::lex_incremental::IncrementalLex, &'static str> {
    let _ = super::super::frontend();
    crate::engine::lex_incremental::incremental_lex_document::<LayoutLexer<'_>>(
        old_source, old, edit, new_source,
    )
}
