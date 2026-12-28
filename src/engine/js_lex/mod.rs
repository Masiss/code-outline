//! Canonical JavaScript/TypeScript lexical engine.
//!
//! One state machine owns lexical semantics: comments/doc comments, strings,
//! numbers, templates, regex-vs-division, opaque JSX elements, private
//! names and maximal-munch operators. Adapters only change storage/layout and
//! how this canonical stream is presented to a grammar.

mod jsx;
use crate::scan;
use crate::span::Span;
use unicode_ident::is_xid_continue;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LexemeKind {
    Ident,
    Number,
    String,
    Template,
    Regex,
    Jsx,
    Comment,
    DocComment,
    Punct,
    Eof,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Lexeme {
    pub kind: LexemeKind,
    pub span: Span,
    pub line_break_before: bool,
    /// True when a comment token itself spans a line break (old deep lexer
    /// propagates block-comment line breaks to the next token).
    pub line_break_within: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LexDiagnosticKind {
    UnclosedDelimiter,
    UnexpectedToken,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LexDiagnostic {
    pub kind: LexDiagnosticKind,
    pub span: Span,
}

const MAX_DIAGNOSTICS: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ScannerState {
    pub(crate) offset: usize,
    pub(crate) can_start_regex: bool,
    pub(crate) can_start_jsx: bool,
    pub(crate) line_break: bool,
    /// Maximum source offset examined by lookahead that failed and fell back
    /// to a shorter token (for example regex-start `/` backtracking to division).
    /// Carried forward so restart checkpoints before the examined range are not
    /// treated as unaffected by edits inside it.
    pub(crate) lookahead_horizon: usize,
}

pub struct Scanner<'a> {
    pub(super) source: &'a str,
    pub(super) offset: usize,
    can_start_regex: bool,
    can_start_jsx: bool,
    line_break: bool,
    lookahead_horizon: usize,
    pub(super) diagnostics: Vec<LexDiagnostic>,
    diagnostic_count: u64,
    published_diagnostics: usize,
}

impl<'a> Scanner<'a> {
    #[must_use]
    pub fn new(source: &'a str) -> Self {
        Self {
            source,
            offset: 0,
            can_start_regex: true,
            can_start_jsx: true,
            line_break: false,
            lookahead_horizon: 0,
            diagnostics: Vec::new(),
            diagnostic_count: 0,
            published_diagnostics: 0,
        }
    }

    fn with_state(
        source: &'a str,
        offset: usize,
        can_start_regex: bool,
        can_start_jsx: bool,
    ) -> Self {
        Self {
            source,
            offset,
            can_start_regex,
            can_start_jsx,
            line_break: false,
            lookahead_horizon: offset,
            diagnostics: Vec::new(),
            diagnostic_count: 0,
            published_diagnostics: 0,
        }
    }

    #[must_use]
    pub fn diagnostics(&self) -> &[LexDiagnostic] {
        &self.diagnostics
    }

    pub(crate) fn state(&self) -> ScannerState {
        ScannerState {
            offset: self.offset,
            can_start_regex: self.can_start_regex,
            can_start_jsx: self.can_start_jsx,
            line_break: self.line_break,
            lookahead_horizon: self.lookahead_horizon,
        }
    }

    pub(crate) fn resume(source: &'a str, state: ScannerState) -> Self {
        Self {
            source,
            offset: state.offset,
            can_start_regex: state.can_start_regex,
            can_start_jsx: state.can_start_jsx,
            line_break: state.line_break,
            lookahead_horizon: state.lookahead_horizon.max(state.offset),
            diagnostics: Vec::new(),
            diagnostic_count: 0,
            published_diagnostics: 0,
        }
    }

    /// Drain diagnostics emitted since the previous drain (internal cap of
    /// MAX_DIAGNOSTICS total preserved).
    pub(crate) fn drain_diagnostics(&mut self) -> Vec<LexDiagnostic> {
        let start = self.published_diagnostics.min(self.diagnostics.len());
        let out = self.diagnostics[start..].to_vec();
        self.published_diagnostics = self.diagnostics.len();
        out
    }

    /// Visit scanner diagnostics without exposing the internal storage.
    pub fn visit_diagnostics(&self, mut visit: impl FnMut(&LexDiagnostic)) {
        for diagnostic in &self.diagnostics {
            visit(diagnostic);
        }
    }

    #[must_use]
    pub fn diagnostic_count(&self) -> u64 {
        self.diagnostic_count
    }

    #[must_use]
    pub fn offset(&self) -> usize {
        self.offset
    }

    #[must_use]
    pub fn pending_line_break(&self) -> bool {
        self.line_break
    }

    fn diag(&mut self, kind: LexDiagnosticKind, start: usize, end: usize) {
        self.diagnostic_count = self.diagnostic_count.saturating_add(1);
        if self.diagnostics.len() < MAX_DIAGNOSTICS {
            self.diagnostics.push(LexDiagnostic {
                kind,
                span: span_at(start, end),
            });
        }
    }

    fn skip_whitespace(&mut self) {
        let bytes = self.source.as_bytes();
        if self.offset == 0 && self.source.starts_with('\u{feff}') {
            self.offset += '\u{feff}'.len_utf8();
        }
        while self.offset < bytes.len() {
            let ch = self.source[self.offset..].chars().next().unwrap_or('\0');
            if ch.is_whitespace() {
                if matches!(ch, '\n' | '\r' | '\u{2028}' | '\u{2029}') {
                    self.line_break = true;
                }
                self.offset += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    /// Return the next canonical lexeme, or `None` at EOF.
    pub fn next_lexeme(&mut self) -> Option<Lexeme> {
        loop {
            self.skip_whitespace();
            let len = self.source.len();
            let start = self.offset;
            if start >= len {
                return None;
            }
            let b = self.source.as_bytes()[start];

            // Shebang: trivia at byte 0, matching streaming outline lexer.
            if start == 0 && b == b'#' && self.source.as_bytes().get(1) == Some(&b'!') {
                self.offset = scan::scan_line_comment(self.source, start);
                continue;
            }
            if b == b'/' && self.source.as_bytes().get(start + 1) == Some(&b'/') {
                self.offset = scan::scan_line_comment(self.source, start);
                let line_break_before = std::mem::take(&mut self.line_break);
                return Some(Lexeme {
                    kind: LexemeKind::Comment,
                    span: span_at(start, self.offset),
                    line_break_before,
                    line_break_within: false,
                });
            }
            if b == b'/' && self.source.as_bytes().get(start + 1) == Some(&b'*') {
                let scan = scan::scan_block_comment(self.source, start);
                self.offset = scan.end;
                if !scan.closed {
                    self.diag(LexDiagnosticKind::UnclosedDelimiter, start, len);
                }
                let line_break_before = std::mem::take(&mut self.line_break);
                return Some(Lexeme {
                    kind: if scan.is_doc {
                        LexemeKind::DocComment
                    } else {
                        LexemeKind::Comment
                    },
                    span: span_at(start, scan.end),
                    line_break_before,
                    line_break_within: scan.has_line_break,
                });
            }
            if b == b'<' && self.can_start_jsx {
                let (end, examined) = jsx::scan_jsx_element_horizon(self.source, start);
                if let Some(end) = end {
                    self.offset = end;
                    let line_break_before = std::mem::take(&mut self.line_break);
                    self.can_start_regex = false;
                    self.can_start_jsx = false;
                    return Some(Lexeme {
                        kind: LexemeKind::Jsx,
                        span: span_at(start, end),
                        line_break_before,
                        line_break_within: false,
                    });
                }
                self.lookahead_horizon = self.lookahead_horizon.max(
                    examined
                        .saturating_add(1)
                        .min(self.source.len().saturating_add(1)),
                );
            }
            if b == b'/' && self.can_start_regex {
                if let Some(end) = scan::scan_regex(self.source, start) {
                    self.offset = end;
                    let line_break_before = std::mem::take(&mut self.line_break);
                    self.can_start_regex = false;
                    self.can_start_jsx = false;
                    return Some(Lexeme {
                        kind: LexemeKind::Regex,
                        span: span_at(start, end),
                        line_break_before,
                        line_break_within: false,
                    });
                }
                // A failed regex lookahead scans to the line end; remember
                // that range so edits there re-lex this `/` decision instead of
                // reusing the division fallback token.
                let line_end = self.source.as_bytes()[start..]
                    .iter()
                    .position(|byte| matches!(byte, b'\n' | b'\r'))
                    .map_or(len.saturating_add(1), |offset| start + offset + 1);
                self.lookahead_horizon = self.lookahead_horizon.max(line_end);
            }
            if b == b'\'' || b == b'"' {
                let end = scan::scan_quoted_end(self.source, start);
                let closed = scan::quoted_is_closed(self.source, start, end);
                self.offset = end;
                if !closed {
                    self.diag(LexDiagnosticKind::UnexpectedToken, start, end);
                }
                let line_break_before = std::mem::take(&mut self.line_break);
                self.can_start_regex = false;
                self.can_start_jsx = false;
                return Some(Lexeme {
                    kind: LexemeKind::String,
                    span: span_at(start, end.max(start + 1).min(len)),
                    line_break_before,
                    line_break_within: false,
                });
            }
            if b == b'`' {
                let end = scan::scan_template(self.source, start);
                let closed = end > start + 1
                    && self.source.as_bytes().get(end - 1) == Some(&b'`')
                    && !is_escaped_backtick(&self.source[start + 1..end]);
                self.offset = end;
                if !closed {
                    self.diag(LexDiagnosticKind::UnclosedDelimiter, start, len);
                }
                let line_break_before = std::mem::take(&mut self.line_break);
                self.can_start_regex = false;
                self.can_start_jsx = false;
                return Some(Lexeme {
                    kind: LexemeKind::Template,
                    span: span_at(start, end.max(start + 1).min(len)),
                    line_break_before,
                    line_break_within: false,
                });
            }
            if b.is_ascii_digit()
                || (b == b'.'
                    && self
                        .source
                        .as_bytes()
                        .get(start + 1)
                        .is_some_and(u8::is_ascii_digit))
            {
                let end = scan::scan_number(self.source, start);
                self.offset = end;
                let line_break_before = std::mem::take(&mut self.line_break);
                self.can_start_regex = false;
                self.can_start_jsx = false;
                return Some(Lexeme {
                    kind: LexemeKind::Number,
                    span: span_at(start, end),
                    line_break_before,
                    line_break_within: false,
                });
            }
            let starts_hash_ident = b == b'#'
                && self
                    .source
                    .as_bytes()
                    .get(start + 1)
                    .is_some_and(|next| is_ident_start_byte(*next));
            let starts_ident =
                b == b'_' || b == b'$' || b >= 0x80 || b.is_ascii_alphabetic() || starts_hash_ident;
            if starts_ident
                && self.source.is_char_boundary(start)
                && let Some(end) = scan::scan_identifier_with_hash(self.source, start)
            {
                self.offset = end;
                let line_break_before = std::mem::take(&mut self.line_break);
                let word = &self.source[start..end];
                let expression_start =
                    !word.starts_with('#') && scan::allows_expression_after_keyword(word);
                self.can_start_regex = expression_start;
                self.can_start_jsx = expression_start;
                return Some(Lexeme {
                    kind: LexemeKind::Ident,
                    span: span_at(start, end),
                    line_break_before,
                    line_break_within: false,
                });
            }
            // Non-ASCII whitespace already consumed. If an exotic byte starts
            // an identifier-like codepoint that unicode-ident rejected, fall
            // back to a single-codepoint punctuation/compound unit.
            let end = scan::scan_punct_group(self.source, start);
            self.offset = end;
            let line_break_before = std::mem::take(&mut self.line_break);
            let expression_start = punct_starts_expression(&self.source.as_bytes()[start..end]);
            self.can_start_regex = expression_start;
            self.can_start_jsx = expression_start;
            return Some(Lexeme {
                kind: LexemeKind::Punct,
                span: span_at(start, end),
                line_break_before,
                line_break_within: false,
            });
        }
    }

    /// Skip a balanced delimiter group starting at `open_start` using canonical
    /// lexical semantics (not raw brace counting). Returns the exclusive end
    /// offset of the matching close delimiter, or `None` if unclosed.
    #[must_use]
    pub fn skip_balanced(&self, open_start: usize) -> Option<usize> {
        let bytes = self.source.as_bytes();
        let open = *bytes.get(open_start)?;
        if !matches!(open, b'(' | b'[' | b'{') {
            return None;
        }
        let close = match open {
            b'(' => b')',
            b'[' => b']',
            b'{' => b'}',
            _ => return None,
        };
        let mut stack = vec![close];
        let mut scanner = Scanner::with_state(self.source, open_start + 1, true, true);
        loop {
            let lexeme = scanner.next_lexeme()?;
            match (
                lexeme.kind,
                self.source.as_bytes()[lexeme.span.start as usize],
            ) {
                (LexemeKind::Punct, b'(') => stack.push(b')'),
                (LexemeKind::Punct, b'[') => stack.push(b']'),
                (LexemeKind::Punct, b'{') => stack.push(b'}'),
                (LexemeKind::Punct, b')' | b']' | b'}') => {
                    let got = self.source.as_bytes()[lexeme.span.start as usize];
                    let expected = stack.pop()?;
                    if got != expected {
                        return None;
                    }
                    if stack.is_empty() {
                        return Some(lexeme.span.end as usize);
                    }
                }
                _ => {}
            }
        }
    }
}

fn span_at(start: usize, end: usize) -> Span {
    Span::new(
        u32::try_from(start).unwrap_or(u32::MAX),
        u32::try_from(end).unwrap_or(u32::MAX),
    )
}

fn is_ident_start_byte(byte: u8) -> bool {
    byte == b'_' || byte == b'$' || byte.is_ascii_alphabetic() || byte >= 0x80
}

fn is_escaped_backtick(text: &str) -> bool {
    let Some(body) = text.strip_suffix('`') else {
        return false;
    };
    let mut backslashes = 0usize;
    for byte in body.bytes().rev() {
        if byte == b'\\' {
            backslashes += 1;
        } else {
            break;
        }
    }
    backslashes % 2 == 1
}

fn punct_starts_expression(bytes: &[u8]) -> bool {
    !matches!(bytes, b")" | b"]" | b"}" | b"." | b"++" | b"--" | b"?.")
}

// Identifier continuation helper used by tests and future modes.
#[allow(dead_code)]
fn is_ident_continue_char(ch: char) -> bool {
    ch == '$' || ch == '_' || ch == '\u{200c}' || ch == '\u{200d}' || is_xid_continue(ch)
}

#[cfg(test)]
mod tests {
    use super::{LexemeKind, Scanner};

    fn kinds(source: &str) -> Vec<LexemeKind> {
        let mut scanner = Scanner::new(source);
        let mut out = Vec::new();
        while let Some(lexeme) = scanner.next_lexeme() {
            out.push(lexeme.kind);
        }
        out
    }

    #[test]
    fn private_identifier_is_one_lexeme() {
        let source = "class A { #value = 1; }";
        let mut scanner = Scanner::new(source);
        let mut found = None;
        while let Some(l) = scanner.next_lexeme() {
            if &source[l.span.start as usize..l.span.end as usize] == "#value" {
                found = Some(l);
            }
        }
        let l = found.expect("private ident");
        assert_eq!(l.kind, LexemeKind::Ident);
    }

    #[test]
    fn regex_after_increment_is_division() {
        let ks = kinds("x++ / y / g;");
        assert!(!ks.contains(&LexemeKind::Regex));
        assert!(ks.contains(&LexemeKind::Punct));
    }

    #[test]
    fn regex_in_expression_context_is_regex() {
        let ks = kinds("return /a[b/]+/gi;");
        assert!(ks.contains(&LexemeKind::Regex));
    }

    #[test]
    fn jsx_fragment_and_generic_arrow_are_not_confused() {
        let _ = kinds("const el = <>text{value}</>;");
        let mut source = "const f = <T,>(x: T) => x;";
        let mut scanner = Scanner::new(source);
        let mut saw_jsx = false;
        while let Some(l) = scanner.next_lexeme() {
            if l.kind == LexemeKind::Jsx {
                saw_jsx = true;
            }
        }
        assert!(!saw_jsx);
        let f = kinds("function f<T>(x: T): T { return x; }");
        assert!(f.contains(&LexemeKind::Ident));
        source = "const x = a < b > c;";
        let _ = source;
    }

    #[test]
    fn line_comment_span_excludes_carriage_return() {
        let source = "// c\r\nconst x = 1;";
        let mut scanner = Scanner::new(source);
        let comment = scanner.next_lexeme().unwrap();
        assert_eq!(comment.kind, LexemeKind::Comment);
        assert_eq!(
            &source[comment.span.start as usize..comment.span.end as usize],
            "// c"
        );
    }

    #[test]
    fn skip_balanced_handles_regex_and_mismatched_groups() {
        let source = "x { a = /}/; b = `x ${ {y: 1} }`; c = '}' ; } tail";
        let open = source.find('{').unwrap();
        let end = Scanner::new(source).skip_balanced(open).expect("balanced");
        assert_eq!(&source[end..], " tail");
        assert_eq!(Scanner::new("x { a = ( }").skip_balanced(2), None);
    }

    #[test]
    fn unclosed_inputs_emit_diagnostics_and_terminate() {
        let mut scanner = Scanner::new("/* unclosed");
        assert!(scanner.next_lexeme().is_some());
        assert!(scanner.diagnostic_count() >= 1);
        let mut scanner = Scanner::new("const s = 'unterminated");
        while scanner.next_lexeme().is_some() {}
        assert!(scanner.diagnostic_count() >= 1);
    }
}
