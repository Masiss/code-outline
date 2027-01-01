use super::*;

mod lexer_state;
use crate::engine::js_lex::{Lexeme, LexemeKind, Scanner, ScannerState};
use crate::engine::lex_incremental::{IncrementalLexer, LexStep};

impl JsFrontend {
    pub(super) fn reuse_boundary_impl(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        after_raw: usize,
        _node: &GreenNode,
    ) -> bool {
        let Some(index) = tokens
            .get(after_raw..)
            .and_then(|slice| slice.iter().position(|token| !token.is_trivia()))
            .map(|offset| after_raw + offset)
        else {
            return true;
        };
        let next = tokens[index];
        let text = next.text(source);
        let previous = tokens[..after_raw]
            .iter()
            .rev()
            .find(|token| !token.is_trivia())
            .map(|token| token.text(source));
        if previous == Some("declare") {
            return false;
        }
        if next.kind == TOK_IDENT
            && matches!(
                text,
                "as" | "satisfies"
                    | "in"
                    | "instanceof"
                    | "else"
                    | "catch"
                    | "finally"
                    | "while"
                    | "extends"
                    | "implements"
                    | "from"
            )
        {
            return false;
        }
        if next.kind == TOK_PUNCT {
            return matches!(text, "{" | "}" | ")" | "]" | "@");
        }
        true
    }

    pub(super) fn tokenize_impl(&self, source: &str) -> LexedSource {
        let mut lexer = JsLexer::new(source);
        let mut tokens = Vec::new();
        let mut diagnostics = Vec::new();
        while let Some(step) = lexer.next_token_step() {
            tokens.push(step.token);
            lexer.drain_diagnostics(&mut diagnostics);
        }
        lexer.drain_diagnostics(&mut diagnostics);
        if self._typescript {
            for token in &mut tokens {
                if token.kind == TOK_TEMPLATE {
                    token.flags = TokenFlags(token.flags.0 & !TokenFlags::OPAQUE.0);
                }
            }
        }
        LexedSource {
            tokens,
            diagnostics,
        }
    }
}

fn scanner_flags(state: ScannerState) -> u8 {
    u8::from(state.can_start_regex)
        | (u8::from(state.can_start_jsx) << 1)
        | (u8::from(state.line_break) << 2)
}

fn lexeme_kind_tag(kind: LexemeKind) -> u8 {
    match kind {
        LexemeKind::Ident => 0,
        LexemeKind::Number => 1,
        LexemeKind::String => 2,
        LexemeKind::Template => 3,
        LexemeKind::Regex => 4,
        LexemeKind::Jsx => 5,
        LexemeKind::Comment => 6,
        LexemeKind::DocComment => 7,
        LexemeKind::Punct => 8,
        LexemeKind::Eof => 9,
    }
}

fn kind_from_tag(tag: u8) -> Option<LexemeKind> {
    Some(match tag {
        0 => LexemeKind::Ident,
        1 => LexemeKind::Number,
        2 => LexemeKind::String,
        3 => LexemeKind::Template,
        4 => LexemeKind::Regex,
        5 => LexemeKind::Jsx,
        6 => LexemeKind::Comment,
        7 => LexemeKind::DocComment,
        8 => LexemeKind::Punct,
        _ => return None,
    })
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum JsPhase {
    Ready {
        scanner: ScannerState,
        pending_line_break: bool,
    },
    PendingLexeme {
        lexeme: Lexeme,
        scanner_after: ScannerState,
        pending_line_break: bool,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct JsLexState {
    cursor: u32,
    phase: JsPhase,
    /// Whether the source byte immediately before this token boundary is `@`.
    /// The repeated-at-sign diagnostic depends on it even though the scanner
    /// state itself does not, so encoded state equality must include it.
    previous_at: bool,
}

fn previous_is_at(source: &str, boundary: usize) -> bool {
    boundary > 0 && source.as_bytes().get(boundary - 1) == Some(&b'@')
}

impl JsLexState {
    fn initial() -> Self {
        Self {
            cursor: 0,
            phase: JsPhase::Ready {
                scanner: ScannerState {
                    offset: 0,
                    can_start_regex: true,
                    can_start_jsx: true,
                    line_break: false,
                    lookahead_horizon: 0,
                },
                pending_line_break: false,
            },
            previous_at: false,
        }
    }

    fn horizon(&self) -> u32 {
        match &self.phase {
            JsPhase::Ready { scanner, .. } => self
                .cursor
                .max(scanner.offset as u32)
                .max(scanner.lookahead_horizon as u32),
            JsPhase::PendingLexeme {
                lexeme,
                scanner_after,
                ..
            } => lexeme
                .span
                .end
                .max(scanner_after.offset as u32)
                .max(scanner_after.lookahead_horizon as u32),
        }
    }

    fn scanner_state(&self) -> ScannerState {
        match &self.phase {
            JsPhase::Ready { scanner, .. } => *scanner,
            JsPhase::PendingLexeme { scanner_after, .. } => *scanner_after,
        }
    }

    fn encode(&self, out: &mut Vec<u8>, boundary: u32) {
        lexer_state::encode(self, out, boundary);
    }

    fn decode(bytes: &[u8], boundary: u32) -> Option<Self> {
        lexer_state::decode(bytes, boundary)
    }
}

pub(super) struct JsLexedStep {
    pub(super) token: LosslessToken,
    state_before: JsLexState,
}

pub(super) struct JsLexer<'a> {
    source: &'a str,
    state: JsLexState,
    scanner: Scanner<'a>,
    diagnostics: Vec<CoreDiagnostic>,
}

impl<'a> JsLexer<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        let state = JsLexState::initial();
        let scanner = Scanner::new(source);
        Self {
            source,
            state,
            scanner,
            diagnostics: Vec::new(),
        }
    }

    pub(super) fn resume(source: &'a str, state: JsLexState) -> Self {
        let scanner = Scanner::resume(source, state.scanner_state());
        Self {
            source,
            state,
            scanner,
            diagnostics: Vec::new(),
        }
    }

    #[cfg(feature = "grammar-dev")]
    pub(super) fn start_expression(source: &'a str, offset: usize) -> Self {
        let state = JsLexState {
            cursor: offset as u32,
            phase: JsPhase::Ready {
                scanner: ScannerState {
                    offset,
                    can_start_regex: true,
                    can_start_jsx: true,
                    line_break: false,
                    lookahead_horizon: 0,
                },
                pending_line_break: false,
            },
            previous_at: previous_is_at(source, offset),
        };
        Self::resume(source, state)
    }

    pub(super) fn drain_diagnostics(&mut self, out: &mut Vec<CoreDiagnostic>) {
        out.append(&mut self.diagnostics);
    }

    pub(super) fn next_token_step(&mut self) -> Option<JsLexedStep> {
        match self.state.phase.clone() {
            JsPhase::PendingLexeme {
                lexeme,
                scanner_after,
                pending_line_break,
            } => {
                let state_before = self.state.clone();
                let start = lexeme.span.start as usize;
                let end = lexeme.span.end as usize;
                let token = match lexeme.kind {
                    LexemeKind::Comment | LexemeKind::DocComment => {
                        let mut flags = TokenFlags::TRIVIA;
                        if lexeme.kind == LexemeKind::DocComment {
                            flags |= TokenFlags::DOC;
                        }
                        let kind = if lexeme.kind == LexemeKind::DocComment {
                            TOK_DOC_COMMENT
                        } else {
                            TOK_COMMENT
                        };
                        let new_pending = pending_line_break
                            || self.source.get(start..end).is_some_and(has_line_break);
                        let cursor = lexeme.span.end.max(self.state.cursor);
                        self.state = JsLexState {
                            cursor,
                            phase: JsPhase::Ready {
                                scanner: scanner_after,
                                pending_line_break: new_pending,
                            },
                            previous_at: previous_is_at(self.source, cursor as usize),
                        };
                        LosslessToken::new(kind, lexeme.span, flags)
                    }
                    _ => {
                        let (kind, mut flags) = match lexeme.kind {
                            LexemeKind::Ident => (TOK_IDENT, TokenFlags::NONE),
                            LexemeKind::Number => (TOK_NUMBER, TokenFlags::NONE),
                            LexemeKind::String => (TOK_STRING, TokenFlags::NONE),
                            LexemeKind::Template => (TOK_TEMPLATE, TokenFlags::OPAQUE),
                            LexemeKind::Regex => (TOK_REGEX, TokenFlags::NONE),
                            LexemeKind::Jsx => (TOK_JSX, TokenFlags::OPAQUE),
                            LexemeKind::Punct => (TOK_PUNCT, TokenFlags::NONE),
                            _ => (TOK_COMMENT, TokenFlags::TRIVIA),
                        };
                        if pending_line_break {
                            flags |= TokenFlags::LINE_BREAK_BEFORE;
                        }
                        let cursor = lexeme.span.end.max(self.state.cursor);
                        self.state = JsLexState {
                            cursor,
                            phase: JsPhase::Ready {
                                scanner: scanner_after,
                                pending_line_break: false,
                            },
                            previous_at: previous_is_at(self.source, cursor as usize),
                        };
                        let token = LosslessToken::new(kind, lexeme.span, flags);
                        if kind == TOK_PUNCT
                            && self.source.get(start..end) == Some("@")
                            && start > 0
                            && self.source.as_bytes()[start - 1] == b'@'
                        {
                            self.diagnostics.push(CoreDiagnostic::new(
                                DiagnosticKind::UnexpectedToken,
                                lexeme.span,
                            ));
                        }
                        token
                    }
                };
                Some(JsLexedStep {
                    token,
                    state_before,
                })
            }
            JsPhase::Ready {
                pending_line_break, ..
            } => {
                let state_before = self.state.clone();
                let lexeme = self.scanner.next_lexeme();
                let scanner_after = self.scanner.state();
                let new_diagnostics = self.scanner.drain_diagnostics();
                for diagnostic in new_diagnostics {
                    self.diagnostics.push(CoreDiagnostic::new(
                        DiagnosticKind::Recovery,
                        diagnostic.span,
                    ));
                }
                match lexeme {
                    None => {
                        let cursor = self.state.cursor as usize;
                        if cursor < self.source.len() {
                            let end = self.source.len();
                            self.state = JsLexState {
                                cursor: end as u32,
                                phase: JsPhase::Ready {
                                    scanner: scanner_after,
                                    pending_line_break,
                                },
                                previous_at: previous_is_at(self.source, end),
                            };
                            Some(JsLexedStep {
                                token: LosslessToken::new(
                                    TOK_WHITESPACE,
                                    Span::new(cursor as u32, end as u32),
                                    TokenFlags::TRIVIA,
                                ),
                                state_before,
                            })
                        } else {
                            self.state = JsLexState {
                                cursor: self.state.cursor,
                                phase: JsPhase::Ready {
                                    scanner: scanner_after,
                                    pending_line_break,
                                },
                                previous_at: previous_is_at(
                                    self.source,
                                    self.state.cursor as usize,
                                ),
                            };
                            None
                        }
                    }
                    Some(lexeme) => {
                        let start = lexeme.span.start as usize;
                        let end = lexeme.span.end as usize;
                        let previous_cursor = self.state.cursor as usize;
                        if start > previous_cursor {
                            let gap = &self.source[previous_cursor..start];
                            let pending_after = pending_line_break || has_line_break(gap);
                            let token = LosslessToken::new(
                                TOK_WHITESPACE,
                                Span::new(previous_cursor as u32, start as u32),
                                TokenFlags::TRIVIA,
                            );
                            self.state = JsLexState {
                                cursor: previous_cursor as u32,
                                phase: JsPhase::PendingLexeme {
                                    lexeme,
                                    scanner_after,
                                    pending_line_break: pending_after,
                                },
                                previous_at: false,
                            };
                            Some(JsLexedStep {
                                token,
                                state_before,
                            })
                        } else {
                            let token = match lexeme.kind {
                                LexemeKind::Comment | LexemeKind::DocComment => {
                                    let mut flags = TokenFlags::TRIVIA;
                                    if lexeme.kind == LexemeKind::DocComment {
                                        flags |= TokenFlags::DOC;
                                    }
                                    let kind = if lexeme.kind == LexemeKind::DocComment {
                                        TOK_DOC_COMMENT
                                    } else {
                                        TOK_COMMENT
                                    };
                                    let new_pending = pending_line_break
                                        || self.source.get(start..end).is_some_and(has_line_break);
                                    let cursor = end.max(previous_cursor);
                                    self.state = JsLexState {
                                        cursor: cursor as u32,
                                        phase: JsPhase::Ready {
                                            scanner: scanner_after,
                                            pending_line_break: new_pending,
                                        },
                                        previous_at: previous_is_at(self.source, cursor),
                                    };
                                    LosslessToken::new(kind, lexeme.span, flags)
                                }
                                _ => {
                                    let (kind, mut flags) = match lexeme.kind {
                                        LexemeKind::Ident => (TOK_IDENT, TokenFlags::NONE),
                                        LexemeKind::Number => (TOK_NUMBER, TokenFlags::NONE),
                                        LexemeKind::String => (TOK_STRING, TokenFlags::NONE),
                                        LexemeKind::Template => (TOK_TEMPLATE, TokenFlags::OPAQUE),
                                        LexemeKind::Regex => (TOK_REGEX, TokenFlags::NONE),
                                        LexemeKind::Jsx => (TOK_JSX, TokenFlags::OPAQUE),
                                        LexemeKind::Punct => (TOK_PUNCT, TokenFlags::NONE),
                                        _ => (TOK_COMMENT, TokenFlags::TRIVIA),
                                    };
                                    if pending_line_break {
                                        flags |= TokenFlags::LINE_BREAK_BEFORE;
                                    }
                                    let cursor = end.max(previous_cursor);
                                    self.state = JsLexState {
                                        cursor: cursor as u32,
                                        phase: JsPhase::Ready {
                                            scanner: scanner_after,
                                            pending_line_break: false,
                                        },
                                        previous_at: previous_is_at(self.source, cursor),
                                    };
                                    let token = LosslessToken::new(kind, lexeme.span, flags);
                                    if kind == TOK_PUNCT
                                        && self.source.get(start..end) == Some("@")
                                        && start > 0
                                        && self.source.as_bytes()[start - 1] == b'@'
                                    {
                                        self.diagnostics.push(CoreDiagnostic::new(
                                            DiagnosticKind::UnexpectedToken,
                                            lexeme.span,
                                        ));
                                    }
                                    token
                                }
                            };
                            Some(JsLexedStep {
                                token,
                                state_before,
                            })
                        }
                    }
                }
            }
        }
    }
}

/// TypeScript scanner adapter: shares the JS scanner while treating a
/// template literal as a single lossless surface token rather than an
/// unsupported opaque token.
pub(super) struct TsLexer<'a> {
    inner: JsLexer<'a>,
}

impl<'a> TsLexer<'a> {
    fn new(source: &'a str) -> Self {
        Self {
            inner: JsLexer::new(source),
        }
    }

    fn without_template_opaque(mut step: LexStep) -> LexStep {
        if step.token.kind == TOK_TEMPLATE {
            step.token.flags = TokenFlags(step.token.flags.0 & !TokenFlags::OPAQUE.0);
        }
        step
    }
}

impl<'a> IncrementalLexer<'a> for TsLexer<'a> {
    type State = JsLexState;
    fn new(source: &'a str) -> Self {
        Self::new(source)
    }
    fn resume(source: &'a str, boundary: u32, state: &[u8]) -> Option<Self> {
        let decoded = JsLexState::decode(state, boundary)?;
        Some(Self {
            inner: JsLexer::resume(source, decoded),
        })
    }
    fn next_token_into(&mut self, state_out: &mut Vec<u8>) -> Option<LexStep> {
        let step = self.inner.next_token_into(state_out)?;
        Some(Self::without_template_opaque(step))
    }
    fn final_state_into(&mut self, state_out: &mut Vec<u8>, boundary: u32) -> u32 {
        self.inner.final_state_into(state_out, boundary)
    }
    fn drain_diagnostics(&mut self, out: &mut Vec<CoreDiagnostic>) {
        self.inner.drain_diagnostics(out);
    }
    fn examined(&self) -> u32 {
        self.inner.examined()
    }
    fn encode_state(state: &Self::State, boundary: u32, out: &mut Vec<u8>) {
        state.encode(out, boundary);
    }
}

impl<'a> IncrementalLexer<'a> for JsLexer<'a> {
    type State = JsLexState;

    fn new(source: &'a str) -> Self {
        JsLexer::new(source)
    }

    fn resume(source: &'a str, boundary: u32, state: &[u8]) -> Option<Self> {
        let state = JsLexState::decode(state, boundary)?;
        Some(JsLexer::resume(source, state))
    }

    fn next_token_into(&mut self, state_out: &mut Vec<u8>) -> Option<LexStep> {
        let step = self.next_token_step()?;
        let boundary = step.token.span.start;
        step.state_before.encode(state_out, boundary);
        let horizon = step.state_before.horizon();
        Some(LexStep {
            token: step.token,
            boundary,
            horizon,
        })
    }

    fn final_state_into(&mut self, state_out: &mut Vec<u8>, boundary: u32) -> u32 {
        self.state.encode(state_out, boundary);
        boundary
    }

    fn drain_diagnostics(&mut self, out: &mut Vec<CoreDiagnostic>) {
        JsLexer::drain_diagnostics(self, out);
    }

    fn examined(&self) -> u32 {
        self.scanner.state().offset as u32
    }

    fn encode_state(state: &Self::State, boundary: u32, out: &mut Vec<u8>) {
        state.encode(out, boundary);
    }
}
