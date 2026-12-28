//! Synthetic closing-delimiter completion shared by generated frontends.

use crate::engine::frontends::generated as token_mapping;
use crate::engine::grammar::semantics::GeneratedArtifacts;
use crate::engine::grammar::semantics::coretree_parser::BoundInputToken;
use crate::engine::lex::{LexedSource, LosslessToken};
use crate::engine::schema::TokenFlags;
use crate::span::Span;

/// Append zero-width synthetic closers for unmatched `(`/`[`/`{` delimiters
/// in `raw`. Returns `Ok(None)` when delimiters are balanced or mismatched.
pub(crate) fn unmatched_closing_tokens(
    artifacts: &GeneratedArtifacts,
    source: &str,
    raw: &[LosslessToken],
    tokenize: impl Fn(&str) -> LexedSource,
) -> Result<Option<Vec<BoundInputToken>>, ()> {
    let mut stack: Vec<&'static str> = Vec::new();
    for token in raw.iter().filter(|token| !token.is_trivia()) {
        let text = token.text(source);
        match text {
            "(" => stack.push(")"),
            "[" => stack.push("]"),
            "{" => stack.push("}"),
            ")" | "]" | "}" if stack.pop() != Some(text) => return Ok(None),
            _ => {}
        }
    }
    if stack.is_empty() {
        return Ok(None);
    }
    let end = raw.last().map_or(0, |token| token.span.end);
    let mut closes = Vec::with_capacity(stack.len());
    for close in stack.iter().rev().copied() {
        let lexed = tokenize(close);
        let Some(token) = lexed
            .tokens
            .iter()
            .copied()
            .find(|token| !token.is_trivia())
        else {
            return Err(());
        };
        let Some(terminal) = token_mapping::map_token_with(artifacts, token, close, |_, _| None)
        else {
            return Err(());
        };
        closes.push(BoundInputToken {
            terminal: Some(terminal),
            token: LosslessToken::new(
                token.kind,
                Span::new(end, end),
                token.flags | TokenFlags::SYNTHETIC,
            ),
        });
    }
    Ok(Some(closes))
}
