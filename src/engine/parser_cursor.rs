//! Lossless token cursor used by procedural frontend parsers.

use crate::engine::budget::ParseBudget;
use crate::engine::diagnostics::{DiagnosticKind, ParseStatus};
use crate::engine::events::{EventBuffer, EventCheckpoint};
use crate::engine::lex::LosslessToken;
use crate::engine::parser_support::GreenChildSink;
use crate::engine::schema::{TokenFlags, TokenKindId};
use crate::engine::tree::{GreenChild, GreenToken};
use crate::span::Span;

/// A cursor over lossless tokens (including trivia). It emits trivia into the
/// current open node lazily when the next syntax token is consumed, leaving
/// trailing trivia unconsumed for the module wrapper/root level.
#[derive(Clone, Debug)]
pub struct TokenCursor<'a> {
    source: &'a str,
    tokens: &'a [LosslessToken],
    pos: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct CursorCheckpoint {
    pub raw_pos: usize,
    pub events: EventCheckpoint,
}

impl<'a> TokenCursor<'a> {
    #[must_use]
    pub fn new(source: &'a str, tokens: &'a [LosslessToken], start: usize) -> Self {
        Self {
            source,
            tokens,
            pos: start,
        }
    }

    #[must_use]
    pub fn source(&self) -> &'a str {
        self.source
    }

    #[must_use]
    pub fn tokens(&self) -> &'a [LosslessToken] {
        self.tokens
    }

    #[must_use]
    pub fn source_pos(&self) -> usize {
        self.pos
    }

    /// Return the raw index of the next syntax token, skipping pending trivia.
    #[must_use]
    pub fn next_syntax_source_pos(&self) -> Option<usize> {
        self.next_syntax_index_from(self.pos)
    }

    /// Advance over `count` raw tokens that are represented by an already
    /// validated reused green subtree. No events are emitted for these tokens.
    pub fn skip_raw_tokens(&mut self, count: usize) -> bool {
        let Some(end) = self.pos.checked_add(count) else {
            return false;
        };
        if end > self.tokens.len() {
            return false;
        }
        self.pos = end;
        true
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.tokens.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pos >= self.tokens.len()
    }

    #[must_use]
    pub fn eof_span(&self) -> Span {
        let end = u32::try_from(self.source.len()).unwrap_or(u32::MAX);
        Span::new(end, end)
    }

    fn next_syntax_index_from(&self, from: usize) -> Option<usize> {
        let mut index = from;
        while let Some(token) = self.tokens.get(index) {
            if !token.is_trivia() {
                return Some(index);
            }
            index += 1;
        }
        None
    }

    #[must_use]
    pub fn peek_index(&self, n: usize) -> Option<usize> {
        let mut index = self.next_syntax_index_from(self.pos)?;
        let mut remaining = n;
        while remaining > 0 {
            index = self.next_syntax_index_from(index + 1)?;
            remaining -= 1;
        }
        Some(index)
    }

    #[must_use]
    pub fn peek(&self, n: usize) -> Option<LosslessToken> {
        self.peek_index(n)
            .and_then(|index| self.tokens.get(index).copied())
    }

    #[must_use]
    pub fn peek_text(&self, n: usize) -> Option<&'a str> {
        let token = self.peek(n)?;
        self.source
            .get(token.span.start as usize..token.span.end as usize)
    }

    #[must_use]
    pub fn at_eof(&self) -> bool {
        self.next_syntax_index_from(self.pos).is_none()
    }

    #[must_use]
    pub fn at_text(&self, text: &str) -> bool {
        self.peek_text(0) == Some(text)
    }

    #[must_use]
    pub fn at_text_n(&self, n: usize, text: &str) -> bool {
        self.peek_text(n) == Some(text)
    }

    #[must_use]
    pub fn at_kind(&self, kind: u16) -> bool {
        self.peek(0).is_some_and(|token| token.kind == kind)
    }

    #[must_use]
    pub fn line_break_before(&self) -> bool {
        self.peek(0)
            .is_some_and(|token| token.flags.contains(TokenFlags::LINE_BREAK_BEFORE))
    }

    #[must_use]
    pub fn current_span(&self) -> Span {
        self.next_syntax_index_from(self.pos)
            .and_then(|index| self.tokens.get(index))
            .map_or_else(|| self.eof_span(), |token| token.span)
    }

    #[must_use]
    pub fn token_text(&self, token: LosslessToken) -> &'a str {
        self.source
            .get(token.span.start as usize..token.span.end as usize)
            .unwrap_or("")
    }

    #[must_use]
    pub fn span_between(&self, start_token: usize, end_token: usize) -> Span {
        let end_token = end_token.min(self.tokens.len());
        let start = self
            .tokens
            .get(start_token)
            .map_or(0, |token| token.span.start);
        let end = if end_token > start_token {
            self.tokens
                .get(end_token - 1)
                .map_or(start, |token| token.span.end)
        } else {
            start
        };
        Span::new(start, end.max(start))
    }

    #[must_use]
    pub fn width_between(&self, start_token: usize, end_token: usize) -> u32 {
        let end_token = end_token.min(self.tokens.len());
        self.tokens
            .get(start_token.min(end_token)..end_token)
            .map_or(0, |slice| {
                slice
                    .iter()
                    .fold(0u32, |sum, token| sum.saturating_add(token.width()))
            })
    }

    /// Checkpoint cursor and event/diagnostic stream for speculative parsing.
    #[must_use]
    pub fn checkpoint(&self, buffer: &EventBuffer) -> CursorCheckpoint {
        CursorCheckpoint {
            raw_pos: self.pos,
            events: buffer.checkpoint(),
        }
    }

    pub fn restore(&mut self, checkpoint: CursorCheckpoint, buffer: &mut EventBuffer) {
        self.pos = checkpoint.raw_pos;
        buffer.rollback(checkpoint.events);
    }

    /// Emit pending trivia up to the next syntax token without consuming the
    /// syntax token. Does nothing when only trailing trivia remains.
    fn flush_trivia_before_syntax(&mut self, buffer: &mut EventBuffer) -> bool {
        let Some(next_syntax) = self.next_syntax_index_from(self.pos) else {
            return false;
        };
        while self.pos < next_syntax {
            let token = self.tokens[self.pos];
            buffer.token(token.kind, token.width(), token.flags);
            self.pos += 1;
        }
        true
    }

    /// Flush pending trivia up to the next syntax token into the current open
    /// node without consuming the syntax token. Leaves trailing trivia for the
    /// module wrapper. Returns false if the token budget is exhausted.
    pub fn flush_trivia(&mut self, buffer: &mut EventBuffer, budget: &mut ParseBudget) -> bool {
        let Some(syntax_index) = self.next_syntax_index_from(self.pos) else {
            return true;
        };
        if syntax_index == self.pos {
            return true;
        }
        if !budget.tokens((syntax_index - self.pos) as u64) {
            return false;
        }
        while self.pos < syntax_index {
            let token = self.tokens[self.pos];
            buffer.token(token.kind, token.width(), token.flags);
            self.pos += 1;
        }
        true
    }

    /// Consume and emit the next syntax token (plus pending trivia).
    pub fn consume(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<LosslessToken> {
        let syntax_index = self.next_syntax_index_from(self.pos)?;
        if !budget.step() || !budget.tokens((syntax_index - self.pos + 1) as u64) {
            return None;
        }
        let _ = self.flush_trivia_before_syntax(buffer);
        let token = self.tokens[self.pos];
        buffer.token(token.kind, token.width(), token.flags);
        self.pos += 1;
        Some(token)
    }

    /// Consume and emit the next syntax token, clearing the opaque flag for
    /// one frontend-specific token kind (used when a surface token is accepted
    /// as a supported literal rather than an unsupported opaque region).
    pub fn consume_clearing_opaque_kind(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        kind: TokenKindId,
    ) -> Option<LosslessToken> {
        let syntax_index = self.next_syntax_index_from(self.pos)?;
        if !budget.step() || !budget.tokens((syntax_index - self.pos + 1) as u64) {
            return None;
        }
        let _ = self.flush_trivia_before_syntax(buffer);
        let token = self.tokens[self.pos];
        let mut flags = token.flags;
        if token.kind == kind {
            flags = TokenFlags(flags.0 & !TokenFlags::OPAQUE.0);
        }
        buffer.token(token.kind, token.width(), flags);
        self.pos += 1;
        Some(token)
    }

    /// Consume the next syntax token and any pending trivia without building
    /// green child values. Used by summary parsing of discarded subtrees.
    pub fn consume_discard(&mut self, budget: &mut ParseBudget) -> Option<LosslessToken> {
        let syntax_index = self.next_syntax_index_from(self.pos)?;
        if !budget.step() || !budget.tokens((syntax_index - self.pos + 1) as u64) {
            return None;
        }
        self.pos = syntax_index + 1;
        Some(self.tokens[syntax_index])
    }

    /// Atomically consume the next syntax token and any pending trivia,
    /// returning trivia tokens plus the syntax token as green leaves. Used by
    /// direct expression-tree builders that do not use an EventBuffer.
    /// Consume the next syntax token and append pending trivia directly as
    /// green children into `out`. Avoids intermediate token vectors used by
    /// direct expression-tree builders.
    pub fn consume_green_children<S: GreenChildSink>(
        &mut self,
        out: &mut S,
        budget: &mut ParseBudget,
    ) -> Option<LosslessToken> {
        let syntax_index = self.next_syntax_index_from(self.pos)?;
        if !budget.step() || !budget.tokens((syntax_index - self.pos + 1) as u64) {
            return None;
        }
        while self.pos < syntax_index {
            let token = self.tokens[self.pos];
            out.push_green(GreenChild::Token(GreenToken::new(
                token.kind,
                token.width(),
                token.flags,
            )));
            self.pos += 1;
        }
        let token = self.tokens[self.pos];
        self.pos += 1;
        Some(token)
    }

    /// Atomically consume the next syntax token and any pending trivia,
    /// returning trivia tokens plus the syntax token as green leaves. Used by
    /// direct expression-tree builders that do not use an EventBuffer.
    pub fn next_green(
        &mut self,
        budget: &mut ParseBudget,
    ) -> Option<(Vec<crate::engine::tree::GreenToken>, LosslessToken)> {
        let syntax_index = self.next_syntax_index_from(self.pos)?;
        if !budget.step() || !budget.tokens((syntax_index - self.pos + 1) as u64) {
            return None;
        }
        let mut trivia = Vec::with_capacity(syntax_index - self.pos);
        while self.pos < syntax_index {
            let token = self.tokens[self.pos];
            trivia.push(crate::engine::tree::GreenToken::new(
                token.kind,
                token.width(),
                token.flags,
            ));
            self.pos += 1;
        }
        let token = self.tokens[self.pos];
        self.pos += 1;
        Some((trivia, token))
    }

    /// Consume the next syntax token only if its text matches; otherwise none.
    pub fn eat_text(
        &mut self,
        text: &str,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> bool {
        self.at_text(text) && self.consume(buffer, budget).is_some()
    }

    pub fn eat_any(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
    ) -> Option<LosslessToken> {
        self.consume(buffer, budget)
    }

    /// Emit a zero-width missing token into the current node.
    pub fn emit_missing(
        &self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        kind: u16,
        flags: TokenFlags,
    ) {
        let _ = budget.step();
        buffer.token(kind, 0, flags | TokenFlags::MISSING);
    }

    /// Queue a diagnostic into the event buffer.
    ///
    /// Slot charging and suppression are owned by the module driver when it
    /// collects the frontend's returned [`ItemParse::diagnostics`], so the
    /// shared cursor helper does not consume a slot a second time. The budget
    /// parameter is retained for source compatibility with existing callers.
    pub fn emit_diagnostic(
        &self,
        buffer: &mut EventBuffer,
        _budget: &mut ParseBudget,
        kind: DiagnosticKind,
        span: Span,
    ) {
        buffer.diagnostic(kind, span);
    }

    /// Emit an error node around a single token (discarding token text into an
    /// error leaf with its original kind/flags so losslessness is preserved).
    pub fn consume_error_token(
        &mut self,
        buffer: &mut EventBuffer,
        budget: &mut ParseBudget,
        error_kind: u16,
    ) -> bool {
        if self.at_eof() {
            return false;
        }
        let start = self.current_span();
        if !budget.recovery_attempt() || !budget.step() {
            return false;
        }
        buffer.start_node(error_kind, 0, crate::engine::schema::NodeFlags::ERROR);
        let consumed = self.consume(buffer, budget);
        if consumed.is_some() {
            buffer.finish_node();
            self.emit_diagnostic(buffer, budget, DiagnosticKind::UnexpectedToken, start);
            budget.mark_recovered();
            true
        } else {
            // Cursor could not consume due to budget exhaustion; close the open
            // node with the remaining unconsumed token as an error leaf is
            // handled by the module wrapper. Roll back via caller checkpoint.
            buffer.finish_node();
            false
        }
    }

    /// Mark current buffer status recovered for frontend recovery.
    pub fn mark_recovered(buffer: &mut EventBuffer, budget: &mut ParseBudget) {
        budget.mark_recovered();
        buffer.mark_status(ParseStatus::Recovered);
    }

    /// Number of syntax tokens remaining (excluding trivia).
    #[must_use]
    pub fn remaining_syntax_count(&self) -> usize {
        let mut count = 0usize;
        let mut index = self.pos;
        while let Some(token) = self.tokens.get(index) {
            if !token.is_trivia() {
                count += 1;
            }
            index += 1;
        }
        count
    }
}
