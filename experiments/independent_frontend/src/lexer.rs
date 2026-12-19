use crate::spec::*;
use code_outline::engine::{
    diagnostics::{CoreDiagnostic, DiagnosticKind},
    lex::{LexedSource, LosslessToken},
    lex_incremental::{IncrementalLexer, LexStep},
    schema::{TOKEN_ERROR, TokenFlags},
    source::EngineSpan,
};

pub(crate) struct Scanner<'a> {
    source: &'a str,
    offset: usize,
    examined: usize,
    error: Option<CoreDiagnostic>,
}

impl<'a> Scanner<'a> {
    pub(crate) fn scan(source: &'a str) -> LexedSource {
        // The infallible trait has no size error. Leave rejection to the
        // engine's stream validator rather than truncating byte positions.
        if source.len() > u32::MAX as usize {
            return LexedSource::default();
        }
        let mut lexer = Self::new(source);
        let mut result = LexedSource::default();
        let mut state = Vec::new();
        while let Some(step) = lexer.next_token_into(&mut state) {
            result.tokens.push(step.token);
            lexer.drain_diagnostics(&mut result.diagnostics);
        }
        result
    }

    fn take_while(&mut self, keep: impl Fn(char) -> bool) {
        for ch in self.source[self.offset..].chars() {
            self.examined = self.offset + ch.len_utf8();
            if !keep(ch) {
                break;
            }
            self.offset = self.examined;
        }
    }
}

// No lexical modes: comments are whole tokens. The horizon includes the
// character examined to terminate the preceding maximal-munch token.
impl<'a> IncrementalLexer<'a> for Scanner<'a> {
    type State = ();

    fn new(source: &'a str) -> Self {
        Self {
            source,
            offset: 0,
            examined: 0,
            error: None,
        }
    }

    fn resume(source: &'a str, boundary: u32, state: &[u8]) -> Option<Self> {
        let offset = boundary as usize;
        (state.is_empty() && source.is_char_boundary(offset)).then_some(Self {
            source,
            offset,
            examined: offset,
            error: None,
        })
    }

    fn next_token_into(&mut self, state: &mut Vec<u8>) -> Option<LexStep> {
        state.clear();
        let start = self.offset;
        let horizon = self.examined();
        let first = self.source[start..].chars().next()?;
        self.offset += first.len_utf8();
        self.examined = self.offset;
        let kind = match first {
            '#' => {
                self.take_while(|c| !matches!(c, '\r' | '\n'));
                COMMENT
            }
            c if c.is_whitespace() => {
                self.take_while(char::is_whitespace);
                SPACE
            }
            '0'..='9' => {
                self.take_while(|c| c.is_ascii_digit());
                NUMBER
            }
            c if c == '_' || c.is_alphabetic() => {
                self.take_while(|c| c == '_' || c.is_alphanumeric());
                match &self.source[start..self.offset] {
                    "let" => LET,
                    "fn" => FN,
                    "if" => IF_KW,
                    "return" => RETURN_KW,
                    _ => IDENT,
                }
            }
            '=' => ASSIGN,
            ';' => SEMI,
            '+' => PLUS,
            '*' => STAR,
            '(' => LPAREN,
            ')' => RPAREN,
            '{' => LBRACE,
            '}' => RBRACE,
            _ => TOKEN_ERROR,
        };
        let span = EngineSpan::new(start as u32, self.offset as u32);
        let flags = match kind {
            SPACE | COMMENT => TokenFlags::TRIVIA,
            TOKEN_ERROR => {
                self.error = Some(CoreDiagnostic::new(DiagnosticKind::LexicalError, span));
                TokenFlags::ERROR
            }
            _ => TokenFlags::NONE,
        };
        Some(LexStep {
            boundary: span.start,
            horizon,
            token: LosslessToken::new(kind, span, flags),
        })
    }

    fn final_state_into(&mut self, state: &mut Vec<u8>, boundary: u32) -> u32 {
        state.clear();
        boundary
    }

    fn drain_diagnostics(&mut self, out: &mut Vec<CoreDiagnostic>) {
        out.extend(self.error.take());
    }

    fn examined(&self) -> u32 {
        self.examined as u32
    }

    fn encode_state(_: &(), _: u32, out: &mut Vec<u8>) {
        out.clear();
    }
}
