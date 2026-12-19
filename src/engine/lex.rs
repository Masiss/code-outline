//! Lossless lexical protocol: checked spans covering source, trivia/synthetic
//! flags, parser-supplied goals/checkpoints, and examined-input accounting.

use crate::engine::diagnostics::CoreDiagnostic;
use crate::engine::schema::{
    TOKEN_EOF, TOKEN_ERROR, TOKEN_MISSING, TokenFlags, TokenKindId, TokenKindSpec,
};
use crate::span::Span;
use std::fmt;
use std::hash::Hash;

/// A token leaf in the lossless stream. Tokens never own source text; `span`
/// addresses the source revision they were produced from.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct LosslessToken {
    pub kind: TokenKindId,
    pub span: Span,
    pub flags: TokenFlags,
}

impl LosslessToken {
    #[must_use]
    pub const fn new(kind: TokenKindId, span: Span, flags: TokenFlags) -> Self {
        Self { kind, span, flags }
    }

    #[must_use]
    pub const fn width(self) -> u32 {
        self.span.len()
    }

    #[must_use]
    pub const fn is_synthetic(self) -> bool {
        self.flags.contains(TokenFlags::SYNTHETIC)
    }

    #[must_use]
    pub const fn is_missing(self) -> bool {
        self.flags.contains(TokenFlags::MISSING)
    }

    #[must_use]
    pub const fn is_error(self) -> bool {
        self.flags.contains(TokenFlags::ERROR)
    }

    #[must_use]
    pub const fn is_trivia(self) -> bool {
        self.flags.contains(TokenFlags::TRIVIA)
    }

    #[must_use]
    pub const fn is_synthetic_zero_width(self) -> bool {
        self.span.is_empty() && (self.is_synthetic() || self.is_missing())
    }

    #[must_use]
    pub fn text(self, source: &str) -> &str {
        source
            .get(self.span.start as usize..self.span.end as usize)
            .unwrap_or("")
    }
}

/// Output of a lossless tokenization pass.
#[derive(Clone, Debug, Default)]
pub struct LexedSource {
    pub tokens: Vec<LosslessToken>,
    pub diagnostics: Vec<CoreDiagnostic>,
}

/// Restartable lexical state contract. Frontends implement this over their
/// language-specific state; a checkpoint captures complete state plus byte
/// offset, and `examined` reports input inspected but not necessarily consumed.
pub trait LosslessLexer {
    type State: Clone + Eq + Hash;

    fn state(&self) -> Self::State;
    fn restore(&mut self, state: Self::State);
    fn checkpoint(&self) -> LexerCheckpoint<Self::State>;
    fn next_token(&mut self) -> Option<LosslessToken>;
    /// Bytes examined (including lookbehind/lookahead not consumed).
    fn examined(&self) -> u64;
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct LexerCheckpoint<S> {
    pub offset: u32,
    pub state: S,
}

impl<S> LexerCheckpoint<S> {
    #[must_use]
    pub const fn new(offset: u32, state: S) -> Self {
        Self { offset, state }
    }
}

/// Validate that tokens form a deterministic, lossless partition of `source`
/// for full-syntax streaming. Synthetic/missing tokens must have zero width
/// and sit inside source bounds; source-bearing leaves must cover each byte
/// exactly once in order and on UTF-8 boundaries.
pub fn validate_lossless_tokens(source: &str, tokens: &[LosslessToken]) -> Result<(), String> {
    if source.len() > u32::MAX as usize {
        return Err("source exceeds u32 range".to_owned());
    }
    let mut cursor = 0usize;
    let mut saw_non_synthetic = false;
    for (index, token) in tokens.iter().enumerate() {
        if token.span.start > token.span.end {
            return Err(format!("token {index} has inverted span {}", token.span));
        }
        if token.span.end as usize > source.len() {
            return Err(format!("token {index} out of bounds: {}", token.span));
        }
        if !source.is_char_boundary(token.span.start as usize)
            || !source.is_char_boundary(token.span.end as usize)
        {
            return Err(format!("token {index} splits UTF-8: {}", token.span));
        }
        if token.kind == TOKEN_MISSING || token.is_missing() || token.is_synthetic() {
            if token.width() != 0 {
                return Err(format!(
                    "synthetic/missing token {index} must be zero-width: {}",
                    token.span
                ));
            }
            if (token.span.start as usize) < cursor {
                return Err(format!(
                    "synthetic token {index} before current cursor: {}",
                    token.span
                ));
            }
            if token.span.start as usize > source.len() {
                return Err(format!("synthetic token {index} out of bounds"));
            }
            continue;
        }
        if matches!(token.kind, TOKEN_EOF | TOKEN_ERROR)
            && token.kind == TOKEN_EOF
            && token.width() != 0
        {
            return Err(format!("EOF token {index} must be zero-width"));
        }
        if token.span.start as usize != cursor {
            return Err(format!(
                "token {index} starts at {} but expected byte {cursor}",
                token.span.start
            ));
        }
        cursor = token.span.end as usize;
        saw_non_synthetic = true;
    }
    if cursor != source.len() {
        return Err(format!(
            "tokens cover {cursor} bytes but source has {} bytes",
            source.len()
        ));
    }
    if source.is_empty() && !saw_non_synthetic {
        return Ok(());
    }
    Ok(())
}

/// Restartable lexer adapter over a validated lossless token buffer. It
/// preserves the exact token tail across checkpoints/restores and lets core
/// callers exercise the restartable lexical protocol without coupling to a
/// frontend-specific scanner representation.
#[derive(Clone, Debug)]
pub struct BufferedLexer {
    tokens: Vec<LosslessToken>,
    pos: usize,
    source_len: u32,
}

impl BufferedLexer {
    #[must_use]
    pub fn new(tokens: Vec<LosslessToken>, source_len: usize) -> Self {
        Self {
            tokens,
            pos: 0,
            source_len: u32::try_from(source_len).unwrap_or(u32::MAX),
        }
    }

    fn current_offset(&self) -> u32 {
        self.tokens
            .get(self.pos)
            .map_or(self.source_len, |token| token.span.start)
    }
}

impl LosslessLexer for BufferedLexer {
    type State = usize;

    fn state(&self) -> Self::State {
        self.pos
    }

    fn restore(&mut self, state: Self::State) {
        self.pos = state.min(self.tokens.len());
    }

    fn checkpoint(&self) -> LexerCheckpoint<Self::State> {
        LexerCheckpoint::new(self.current_offset(), self.pos)
    }

    fn next_token(&mut self) -> Option<LosslessToken> {
        let token = *self.tokens.get(self.pos)?;
        self.pos += 1;
        Some(token)
    }

    fn examined(&self) -> u64 {
        u64::from(self.current_offset())
    }
}

/// Trivia classification helper for language specs.
pub fn is_trivia_kind(specs: &[TokenKindSpec], kind: TokenKindId) -> bool {
    specs
        .iter()
        .find(|spec| spec.id == kind)
        .is_some_and(|spec| spec.is_trivia)
}

/// Format a token stream compactly for deterministic diagnostics/tests.
#[must_use]
pub fn token_debug_string(source: &str, token: LosslessToken) -> String {
    format!(
        "kind={} span={} flags={:?} text={:?}",
        token.kind,
        token.span,
        token.flags,
        token.text(source)
    )
}

impl fmt::Display for LosslessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Token(kind={}, span={}, flags={:?})",
            self.kind, self.span, self.flags
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lossless_partition_validation_accepts_contiguous_tokens_and_trivia() {
        let source = "a  b";
        let tokens = [
            LosslessToken::new(16, Span::new(0, 1), TokenFlags::NONE),
            LosslessToken::new(17, Span::new(1, 3), TokenFlags::TRIVIA),
            LosslessToken::new(16, Span::new(3, 4), TokenFlags::NONE),
        ];
        assert_eq!(validate_lossless_tokens(source, &tokens), Ok(()));
    }

    #[test]
    fn lossless_partition_validation_rejects_gaps_overlaps_and_bad_synthetic() {
        let source = "abcd";
        let gap = [
            LosslessToken::new(16, Span::new(0, 1), TokenFlags::NONE),
            LosslessToken::new(16, Span::new(2, 4), TokenFlags::NONE),
        ];
        assert!(validate_lossless_tokens(source, &gap).is_err());
        let overlap = [
            LosslessToken::new(16, Span::new(0, 2), TokenFlags::NONE),
            LosslessToken::new(16, Span::new(1, 4), TokenFlags::NONE),
        ];
        assert!(validate_lossless_tokens(source, &overlap).is_err());
        let bad_synth = [LosslessToken::new(
            16,
            Span::new(0, 1),
            TokenFlags::SYNTHETIC,
        )];
        assert!(validate_lossless_tokens(source, &bad_synth).is_err());
        let synthetic_ok = [
            LosslessToken::new(16, Span::new(0, 2), TokenFlags::NONE),
            LosslessToken::new(18, Span::new(2, 2), TokenFlags::SYNTHETIC),
            LosslessToken::new(16, Span::new(2, 4), TokenFlags::NONE),
        ];
        assert_eq!(validate_lossless_tokens(source, &synthetic_ok), Ok(()));
    }

    #[test]
    fn restartable_lexer_checkpoint_restores_identical_tail() {
        struct ToyLexer<'a> {
            source: &'a str,
            offset: usize,
        }
        impl LosslessLexer for ToyLexer<'_> {
            type State = usize;
            fn state(&self) -> Self::State {
                self.offset
            }
            fn restore(&mut self, state: Self::State) {
                self.offset = state;
            }
            fn checkpoint(&self) -> LexerCheckpoint<Self::State> {
                LexerCheckpoint::new(self.offset as u32, self.offset)
            }
            fn next_token(&mut self) -> Option<LosslessToken> {
                if self.offset >= self.source.len() {
                    return None;
                }
                let start = self.offset;
                self.offset += 1;
                Some(LosslessToken::new(
                    16,
                    Span::new(start as u32, self.offset as u32),
                    TokenFlags::NONE,
                ))
            }
            fn examined(&self) -> u64 {
                self.offset as u64
            }
        }
        let mut lexer = ToyLexer {
            source: "abcd",
            offset: 0,
        };
        let _ = lexer.next_token();
        let checkpoint = lexer.checkpoint();
        let tail1: Vec<_> = std::iter::from_fn(|| lexer.next_token()).collect();
        lexer.restore(checkpoint.state);
        let tail2: Vec<_> = std::iter::from_fn(|| lexer.next_token()).collect();
        assert_eq!(tail1, tail2);
        assert_eq!(checkpoint.offset, 1);
    }
}
