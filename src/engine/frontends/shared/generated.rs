//! Shared token-mapping helpers for generated grammar frontends.

use crate::engine::grammar::TerminalId;
use crate::engine::grammar::semantics::GeneratedArtifacts;
use crate::engine::grammar::semantics::coretree_parser::BoundInputToken;
use crate::engine::lex::LosslessToken;
use crate::engine::schema::TokenFlags;

/// Map one syntax token through a language special-case hook, then through the
/// package terminal table (exact literal, then token-kind default).
pub(crate) fn map_token_with<F>(
    artifacts: &GeneratedArtifacts,
    token: LosslessToken,
    source: &str,
    mut special: F,
) -> Option<TerminalId>
where
    F: FnMut(LosslessToken, &str) -> Option<TerminalId>,
{
    if let Some(terminal) = special(token, source) {
        return Some(terminal);
    }
    artifacts
        .terminal_map
        .lookup(token.kind, token.text(source))
}

/// Map a full token slice to bound parser input. Trivia tokens stay unmapped;
/// unmappable syntax tokens use the package fallback with an error flag.
pub(crate) fn map_tokens_with<F>(
    artifacts: &GeneratedArtifacts,
    source: &str,
    tokens: &[LosslessToken],
    mut special: F,
) -> Result<Vec<BoundInputToken>, ()>
where
    F: FnMut(LosslessToken, &str) -> Option<TerminalId>,
{
    let mut mapped = Vec::with_capacity(tokens.len());
    for token in tokens.iter().copied() {
        if token.is_trivia() {
            mapped.push(BoundInputToken {
                terminal: None,
                token,
            });
            continue;
        }
        let mut token = token;
        let terminal = match map_token_with(artifacts, token, source, &mut special) {
            Some(terminal) => terminal,
            None => {
                let terminal = artifacts.terminal_map.fallback(token.kind).ok_or(())?;
                token.flags |= TokenFlags::ERROR;
                terminal
            }
        };
        mapped.push(BoundInputToken {
            terminal: Some(terminal),
            token,
        });
    }
    Ok(mapped)
}
