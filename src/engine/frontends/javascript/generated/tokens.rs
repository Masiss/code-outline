//! Generated JavaScript special token mapping (template segments).

use super::super::TOK_TEMPLATE;
use crate::engine::frontends::generated as shared;
use crate::engine::grammar::TerminalId;
use crate::engine::grammar::semantics::GeneratedArtifacts;
use crate::engine::grammar::semantics::coretree_parser::BoundInputToken;
use crate::engine::lex::LosslessToken;

fn special_terminal(
    artifacts: &GeneratedArtifacts,
    token: LosslessToken,
    source: &str,
) -> Option<TerminalId> {
    if token.kind != TOK_TEMPLATE {
        return None;
    }
    let text = token.text(source);
    let name = if text.starts_with('`') && text.ends_with("${") {
        "TEMPLATE_HEAD"
    } else if text.starts_with('}') && text.ends_with("${") {
        "TEMPLATE_MIDDLE"
    } else if text.starts_with('}') && text.ends_with('`') {
        "TEMPLATE_TAIL"
    } else {
        "TEMPLATE"
    };
    artifacts.terminal_ids.get(name).copied()
}

pub(super) fn map_terminal(
    artifacts: &GeneratedArtifacts,
    token: LosslessToken,
    source: &str,
) -> Option<TerminalId> {
    shared::map_token_with(artifacts, token, source, |token, source| {
        special_terminal(artifacts, token, source)
    })
}

pub(super) fn map_tokens_with(
    artifacts: &GeneratedArtifacts,
    source: &str,
    tokens: &[LosslessToken],
) -> Result<Vec<BoundInputToken>, ()> {
    shared::map_tokens_with(artifacts, source, tokens, |token, source| {
        special_terminal(artifacts, token, source)
    })
}
