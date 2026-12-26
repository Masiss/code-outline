use super::strings::{scan_string, string_prefix_len};
use super::*;
use crate::engine::lex_incremental::{IncrementalLexer, LexStep};

impl PyFrontend {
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
        // Indentation layout tokens change trailing trivia ownership of the
        // preceding item; reuse would not match fresh structural boundaries.
        if matches!(next.kind, super::TOK_INDENT | super::TOK_DEDENT) {
            return false;
        }
        let text = next.text(source);
        if matches!(text, "elif" | "else" | "except" | "finally" | "case") {
            return false;
        }
        if next.kind == super::TOK_PUNCT && text != "@" {
            // Punctuation at a line start may continue/repair a malformed
            // previous statement; only a decorator is a safe item boundary.
            return false;
        }
        if next.flags.contains(TokenFlags::LINE_BREAK_BEFORE) {
            return true;
        }
        false
    }

    pub(super) fn tokenize_impl(&self, source: &str) -> LexedSource {
        let mut lexer = PyLexer::new_for_tokenize(source);
        let mut tokens = Vec::new();
        let mut diagnostics = Vec::new();
        while let Some(step) = lexer.next_token_step() {
            tokens.push(step.token);
        }
        lexer.drain_diagnostics(&mut diagnostics);
        LexedSource {
            tokens,
            diagnostics,
        }
    }
}

const INLINE_INDENTS: usize = 16;

#[derive(Clone, Debug)]
struct IndentStack {
    inline: [u32; INLINE_INDENTS],
    len: usize,
    overflow: Option<Vec<u32>>,
}

impl PartialEq for IndentStack {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len()
            && if let (Some(left), Some(right)) = (&self.overflow, &other.overflow) {
                left == right
            } else if let Some(left) = &self.overflow {
                left.iter().copied().eq(other.values())
            } else if let Some(right) = &other.overflow {
                self.values().eq(right.iter().copied())
            } else {
                self.inline[..self.len] == other.inline[..other.len]
            }
    }
}

impl Eq for IndentStack {}

impl IndentStack {
    fn new() -> Self {
        Self {
            inline: [0; INLINE_INDENTS],
            len: 0,
            overflow: None,
        }
    }

    fn with_zero() -> Self {
        let mut stack = Self::new();
        stack.push(0);
        stack
    }

    fn len(&self) -> usize {
        self.overflow.as_ref().map_or(self.len, Vec::len)
    }

    fn last(&self) -> Option<&u32> {
        if let Some(overflow) = &self.overflow {
            overflow.last()
        } else if self.len > 0 {
            Some(&self.inline[self.len - 1])
        } else {
            None
        }
    }

    fn values(&self) -> impl Iterator<Item = u32> + '_ {
        if let Some(overflow) = &self.overflow {
            overflow.iter().copied()
        } else {
            self.inline[..self.len].iter().copied()
        }
    }

    fn push(&mut self, value: u32) {
        if let Some(overflow) = &mut self.overflow {
            overflow.push(value);
            return;
        }
        if self.len < INLINE_INDENTS {
            self.inline[self.len] = value;
            self.len += 1;
            return;
        }
        let mut overflow = Vec::with_capacity(self.len * 2);
        overflow.extend_from_slice(&self.inline[..self.len]);
        overflow.push(value);
        self.overflow = Some(overflow);
    }

    fn pop(&mut self) -> Option<u32> {
        if let Some(overflow) = &mut self.overflow {
            let popped = overflow.pop();
            if overflow.len() <= INLINE_INDENTS {
                let mut inline = [0u32; INLINE_INDENTS];
                let len = overflow.len();
                inline[..len].copy_from_slice(overflow);
                self.inline = inline;
                self.len = len;
                self.overflow = None;
            }
            return popped;
        }
        if self.len == 0 {
            None
        } else {
            self.len -= 1;
            Some(self.inline[self.len])
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct PyLexState {
    pos: u32,
    at_line_start: bool,
    depth: i32,
    indents: IndentStack,
    pending_newline: bool,
    pending_indent: Option<u32>,
    uneven_indent: bool,
}

impl PyLexState {
    fn initial() -> Self {
        Self {
            pos: 0,
            at_line_start: true,
            depth: 0,
            indents: IndentStack::with_zero(),
            pending_newline: false,
            pending_indent: None,
            uneven_indent: false,
        }
    }

    fn encode(&self, out: &mut Vec<u8>) {
        use crate::engine::frontends::shared::varint::{encode_i32, encode_u32};
        out.clear();
        let mut flags = u8::from(self.at_line_start);
        flags |= u8::from(self.pending_newline) << 1;
        flags |= u8::from(self.pending_indent.is_some()) << 2;
        flags |= u8::from(self.uneven_indent) << 3;
        flags |= 0x80;
        out.push(flags);
        encode_i32(out, self.depth);
        if let Some(col) = self.pending_indent {
            encode_u32(out, col);
        }
        let len = u16::try_from(self.indents.len()).unwrap_or(u16::MAX);
        encode_u32(out, u32::from(len));
        for indent in self.indents.values().take(len as usize) {
            encode_u32(out, indent);
        }
    }

    fn decode(bytes: &[u8], boundary: u32) -> Option<Self> {
        use crate::engine::frontends::shared::varint::{decode_i32, decode_u32};
        let flags = *bytes.first()?;
        if flags & 0x80 == 0 || flags & 0x70 != 0 {
            return None;
        }
        let mut position = 1usize;
        let depth = decode_i32(bytes, &mut position)?;
        let pending_indent = if flags & 4 != 0 {
            Some(decode_u32(bytes, &mut position)?)
        } else {
            None
        };
        let len = decode_u32(bytes, &mut position)? as usize;
        if len == 0 || len > u16::MAX as usize {
            return None;
        }
        let mut indents = IndentStack::new();
        for _ in 0..len {
            indents.push(decode_u32(bytes, &mut position)?);
        }
        if position != bytes.len() {
            return None;
        }
        Some(Self {
            pos: boundary,
            at_line_start: flags & 1 != 0,
            depth,
            indents,
            pending_newline: flags & 2 != 0,
            pending_indent,
            uneven_indent: flags & 8 != 0,
        })
    }
}

pub(super) struct PyLexedStep {
    token: LosslessToken,
    horizon: u32,
}

pub(super) struct PyLexer<'a> {
    source: &'a str,
    state: PyLexState,
    diagnostics: Vec<CoreDiagnostic>,
    examined: u32,
    line_start_resume: Option<(PyLexState, u32)>,
    capture_state: bool,
    step_state_before: Option<PyLexState>,
}

impl<'a> PyLexer<'a> {
    pub(super) fn new(source: &'a str) -> Self {
        Self {
            source,
            state: PyLexState::initial(),
            diagnostics: Vec::new(),
            examined: 0,
            line_start_resume: None,
            capture_state: true,
            step_state_before: None,
        }
    }

    pub(super) fn new_for_tokenize(source: &'a str) -> Self {
        Self {
            source,
            state: PyLexState::initial(),
            diagnostics: Vec::new(),
            examined: 0,
            line_start_resume: None,
            capture_state: false,
            step_state_before: None,
        }
    }

    pub(super) fn resume(source: &'a str, state: PyLexState) -> Self {
        let examined = state.pos;
        Self {
            source,
            state,
            diagnostics: Vec::new(),
            examined,
            line_start_resume: None,
            capture_state: true,
            step_state_before: None,
        }
    }

    #[cfg(feature = "grammar-dev")]
    pub(super) fn start_at(source: &'a str, offset: usize) -> Self {
        let state = PyLexState {
            pos: offset as u32,
            at_line_start: false,
            depth: 1,
            indents: IndentStack::with_zero(),
            pending_newline: false,
            pending_indent: None,
            uneven_indent: false,
        };
        Self::resume(source, state)
    }

    fn snapshot_state(&self) -> Option<PyLexState> {
        self.capture_state.then(|| self.state.clone())
    }

    pub(super) fn drain_diagnostics(&mut self, out: &mut Vec<CoreDiagnostic>) {
        out.append(&mut self.diagnostics);
    }

    fn finish_step(
        &mut self,
        token: LosslessToken,
        mut horizon: u32,
        state_before: Option<PyLexState>,
    ) -> PyLexedStep {
        let mut state_before = state_before;
        if let Some((state, line_horizon)) = self.line_start_resume.take() {
            state_before = Some(state);
            horizon = line_horizon;
        }
        if state_before.is_some() {
            self.step_state_before = state_before;
        }
        PyLexedStep { token, horizon }
    }

    pub(super) fn next_token_step(&mut self) -> Option<PyLexedStep> {
        let bytes = self.source.as_bytes();
        let len = bytes.len();
        loop {
            let pos = self.state.pos as usize;
            if self.examined < pos as u32 {
                self.examined = pos as u32;
            }
            if let Some(col) = self.state.pending_indent {
                let ws_end = pos;
                let lookahead = (ws_end + usize::from(ws_end < len)).min(len) as u32;
                if self.examined < lookahead {
                    self.examined = lookahead;
                }
                let blank_or_comment =
                    ws_end >= len || matches!(bytes[ws_end], b'\n' | b'\r' | b'#');
                if blank_or_comment {
                    self.state.pending_indent = None;
                    self.state.uneven_indent = false;
                    continue;
                }
                let state_before = self.snapshot_state();
                let horizon = self.examined;
                let current = self.state.indents.last().copied().unwrap_or(0);
                if col > current {
                    self.state.indents.push(col);
                    self.state.pending_indent = None;
                    self.state.uneven_indent = false;
                    return Some(self.finish_step(
                        LosslessToken::new(
                            TOK_INDENT,
                            Span::new(ws_end as u32, ws_end as u32),
                            TokenFlags::SYNTHETIC | TokenFlags::LINE_BREAK_BEFORE,
                        ),
                        horizon,
                        state_before,
                    ));
                } else if col < current {
                    self.state.indents.pop();
                    let new_current = self.state.indents.last().copied().unwrap_or(0);
                    if new_current < col {
                        self.diagnostics.push(CoreDiagnostic::new(
                            DiagnosticKind::Recovery,
                            Span::new(ws_end as u32, ws_end as u32),
                        ));
                        self.state.uneven_indent = true;
                    } else if new_current == col {
                        self.state.pending_indent = None;
                        self.state.uneven_indent = false;
                    }
                    return Some(self.finish_step(
                        LosslessToken::new(
                            TOK_DEDENT,
                            Span::new(ws_end as u32, ws_end as u32),
                            TokenFlags::SYNTHETIC | TokenFlags::LINE_BREAK_BEFORE,
                        ),
                        horizon,
                        state_before,
                    ));
                } else {
                    self.state.pending_indent = None;
                    self.state.uneven_indent = false;
                    continue;
                }
            }
            if self.state.at_line_start && self.state.depth == 0 {
                if pos >= len {
                    return None;
                }
                let ws_start = pos;
                let mut col = 0usize;
                let mut index = pos;
                while index < len {
                    match bytes[index] {
                        b' ' => {
                            col += 1;
                            index += 1;
                        }
                        b'\t' => {
                            col = (col / 8 + 1) * 8;
                            index += 1;
                        }
                        b'\x0c' => {
                            col = 0;
                            index += 1;
                        }
                        _ => break,
                    }
                }
                let ws_end = index;
                let line_state = self.snapshot_state();
                let line_horizon = u32::try_from(ws_start).unwrap_or(u32::MAX);
                let lookahead = (ws_end + usize::from(ws_end < len)).min(len) as u32;
                if self.examined < lookahead {
                    self.examined = lookahead;
                }
                self.state.pos = ws_end as u32;
                self.state.at_line_start = false;
                self.state.pending_indent = Some(u32::try_from(col).unwrap_or(u32::MAX));
                if ws_end > ws_start {
                    return Some(self.finish_step(
                        LosslessToken::new(
                            TOK_WHITESPACE,
                            Span::new(ws_start as u32, ws_end as u32),
                            TokenFlags::TRIVIA,
                        ),
                        line_horizon,
                        line_state,
                    ));
                }
                self.line_start_resume = line_state.map(|state| (state, line_horizon));
                continue;
            }
            if pos >= len {
                return None;
            }
            let byte = bytes[pos];
            if matches!(byte, b' ' | b'\t' | b'\x0c') {
                let state_before = self.snapshot_state();
                let horizon = self.examined;
                let start = pos;
                let mut end = pos;
                while end < len && matches!(bytes[end], b' ' | b'\t' | b'\x0c') {
                    end += 1;
                }
                self.state.pos = end as u32;
                return Some(self.finish_step(
                    LosslessToken::new(
                        TOK_WHITESPACE,
                        Span::new(start as u32, end as u32),
                        TokenFlags::TRIVIA,
                    ),
                    horizon,
                    state_before,
                ));
            }
            if matches!(byte, b'\n' | b'\r') {
                let state_before = self.snapshot_state();
                let horizon = self.examined;
                let start = pos;
                let end = if byte == b'\r' && bytes.get(pos + 1) == Some(&b'\n') {
                    pos + 2
                } else {
                    pos + 1
                };
                self.state.pos = end as u32;
                if self.state.depth == 0 {
                    self.state.pending_newline = true;
                    self.state.at_line_start = true;
                }
                return Some(self.finish_step(
                    LosslessToken::new(
                        TOK_WHITESPACE,
                        Span::new(start as u32, end as u32),
                        TokenFlags::TRIVIA,
                    ),
                    horizon,
                    state_before,
                ));
            }
            if byte == b'\\' {
                let mut index = pos + 1;
                if bytes.get(index) == Some(&b'\r') && bytes.get(index + 1) == Some(&b'\n') {
                    index += 2;
                } else if matches!(bytes.get(index), Some(b'\n' | b'\r')) {
                    index += 1;
                } else {
                    let state_before = self.snapshot_state();
                    let horizon = self.examined;
                    self.diagnostics.push(CoreDiagnostic::new(
                        DiagnosticKind::UnexpectedToken,
                        Span::new(pos as u32, (pos + 1).min(len) as u32),
                    ));
                    self.state.pos = (pos + 1) as u32;
                    return Some(self.finish_step(
                        LosslessToken::new(
                            crate::engine::schema::TOKEN_ERROR,
                            Span::new(pos as u32, (pos + 1) as u32),
                            TokenFlags::ERROR,
                        ),
                        horizon,
                        state_before,
                    ));
                }
                let state_before = self.snapshot_state();
                let horizon = self.examined;
                let start = pos;
                self.state.pos = index as u32;
                return Some(self.finish_step(
                    LosslessToken::new(
                        TOK_WHITESPACE,
                        Span::new(start as u32, index as u32),
                        TokenFlags::TRIVIA,
                    ),
                    horizon,
                    state_before,
                ));
            }
            if byte == b'#' {
                let state_before = self.snapshot_state();
                let horizon = self.examined;
                let start = pos;
                let mut end = pos;
                while end < len && !matches!(bytes[end], b'\n' | b'\r') {
                    end += 1;
                }
                self.state.pos = end as u32;
                return Some(self.finish_step(
                    LosslessToken::new(
                        TOK_COMMENT,
                        Span::new(start as u32, end as u32),
                        TokenFlags::TRIVIA,
                    ),
                    horizon,
                    state_before,
                ));
            }
            if let Some(prefix) = string_prefix_len(bytes, pos) {
                let state_before = self.snapshot_state();
                let horizon = self.examined;
                let start = pos;
                let (end, closed) = scan_string(self.source, pos, prefix);
                let end = end.max(pos + 1);
                self.state.pos = end as u32;
                if !closed {
                    self.diagnostics.push(CoreDiagnostic::new(
                        DiagnosticKind::UnclosedDelimiter,
                        Span::new(start as u32, end as u32),
                    ));
                }
                let mut flags = TokenFlags::NONE;
                if self.state.pending_newline {
                    flags |= TokenFlags::LINE_BREAK_BEFORE;
                    self.state.pending_newline = false;
                }
                return Some(self.finish_step(
                    LosslessToken::new(TOK_STRING, Span::new(start as u32, end as u32), flags),
                    horizon,
                    state_before,
                ));
            }
            let ch = self.source[pos..].chars().next().unwrap_or('\0');
            if byte.is_ascii_digit()
                || (byte == b'.' && bytes.get(pos + 1).is_some_and(u8::is_ascii_digit))
            {
                let state_before = self.snapshot_state();
                let horizon = self.examined;
                let start = pos;
                let end = scan_number(self.source, pos).max(pos + 1);
                self.state.pos = end as u32;
                let mut flags = TokenFlags::NONE;
                if self.state.pending_newline {
                    flags |= TokenFlags::LINE_BREAK_BEFORE;
                    self.state.pending_newline = false;
                }
                return Some(self.finish_step(
                    LosslessToken::new(TOK_NUMBER, Span::new(start as u32, end as u32), flags),
                    horizon,
                    state_before,
                ));
            }
            if is_ident_start(ch) {
                let state_before = self.snapshot_state();
                let horizon = self.examined;
                let start = pos;
                let mut end = pos + ch.len_utf8();
                while end < len {
                    let next = match self.source[end..].chars().next() {
                        Some(c) => c,
                        None => break,
                    };
                    if is_ident_continue(next) {
                        end += next.len_utf8();
                    } else {
                        break;
                    }
                }
                let text = &self.source[start..end];
                let kind = if is_keyword(text) {
                    TOK_KEYWORD
                } else {
                    TOK_IDENT
                };
                self.state.pos = end as u32;
                let mut flags = TokenFlags::NONE;
                if self.state.pending_newline {
                    flags |= TokenFlags::LINE_BREAK_BEFORE;
                    self.state.pending_newline = false;
                }
                return Some(self.finish_step(
                    LosslessToken::new(kind, Span::new(start as u32, end as u32), flags),
                    horizon,
                    state_before,
                ));
            }
            let mut matched = None;
            for op in PY_OPERATORS {
                if self.source[pos..].starts_with(op) {
                    matched = Some(*op);
                    break;
                }
            }
            if let Some(op) = matched {
                let state_before = self.snapshot_state();
                let horizon = self.examined;
                let start = pos;
                let end = pos + op.len();
                self.state.pos = end as u32;
                let mut flags = TokenFlags::NONE;
                if self.state.pending_newline {
                    flags |= TokenFlags::LINE_BREAK_BEFORE;
                    self.state.pending_newline = false;
                }
                return Some(self.finish_step(
                    LosslessToken::new(TOK_PUNCT, Span::new(start as u32, end as u32), flags),
                    horizon,
                    state_before,
                ));
            }
            if matches!(
                byte,
                b'(' | b'['
                    | b'{'
                    | b')'
                    | b']'
                    | b'}'
                    | b':'
                    | b','
                    | b'.'
                    | b';'
                    | b'@'
                    | b'='
                    | b'+'
                    | b'-'
                    | b'*'
                    | b'/'
                    | b'%'
                    | b'&'
                    | b'|'
                    | b'^'
                    | b'~'
                    | b'<'
                    | b'>'
            ) {
                let state_before = self.snapshot_state();
                let horizon = self.examined;
                let start = pos;
                match byte {
                    b'(' | b'[' | b'{' => self.state.depth += 1,
                    b')' | b']' | b'}' => self.state.depth = (self.state.depth - 1).max(0),
                    _ => {}
                }
                self.state.pos = (pos + 1) as u32;
                let mut flags = TokenFlags::NONE;
                if self.state.pending_newline {
                    flags |= TokenFlags::LINE_BREAK_BEFORE;
                    self.state.pending_newline = false;
                }
                return Some(self.finish_step(
                    LosslessToken::new(
                        TOK_PUNCT,
                        Span::new(start as u32, (start + 1) as u32),
                        flags,
                    ),
                    horizon,
                    state_before,
                ));
            }
            let state_before = self.snapshot_state();
            let horizon = self.examined;
            let start = pos;
            let end = pos + ch.len_utf8();
            self.state.pos = end as u32;
            self.diagnostics.push(CoreDiagnostic::new(
                DiagnosticKind::LexicalError,
                Span::new(start as u32, end as u32),
            ));
            let mut flags = TokenFlags::ERROR;
            if self.state.pending_newline {
                flags |= TokenFlags::LINE_BREAK_BEFORE;
                self.state.pending_newline = false;
            }
            return Some(self.finish_step(
                LosslessToken::new(
                    crate::engine::schema::TOKEN_ERROR,
                    Span::new(start as u32, end as u32),
                    flags,
                ),
                horizon,
                state_before,
            ));
        }
    }
}

impl<'a> IncrementalLexer<'a> for PyLexer<'a> {
    type State = PyLexState;

    fn new(source: &'a str) -> Self {
        PyLexer::new(source)
    }

    fn resume(source: &'a str, boundary: u32, state: &[u8]) -> Option<Self> {
        let state = PyLexState::decode(state, boundary)?;
        Some(PyLexer::resume(source, state))
    }

    fn next_token_into(&mut self, state_out: &mut Vec<u8>) -> Option<LexStep> {
        let step = self.next_token_step()?;
        let state_before = self.step_state_before.take()?;
        state_before.encode(state_out);
        let boundary = state_before.pos;
        Some(LexStep {
            token: step.token,
            boundary,
            horizon: step.horizon,
        })
    }

    fn final_state_into(&mut self, state_out: &mut Vec<u8>, boundary: u32) -> u32 {
        self.state.encode(state_out);
        boundary
    }

    fn drain_diagnostics(&mut self, out: &mut Vec<CoreDiagnostic>) {
        PyLexer::drain_diagnostics(self, out);
    }

    fn examined(&self) -> u32 {
        self.state.pos
    }

    fn encode_state(state: &Self::State, _boundary: u32, out: &mut Vec<u8>) {
        state.encode(out);
    }
}
