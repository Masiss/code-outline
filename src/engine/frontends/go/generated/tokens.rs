//! Generated Go token mapping (fully table-driven from the language package).

use crate::engine::frontends::generated as shared;
use crate::engine::grammar::TerminalId;
use crate::engine::grammar::semantics::GeneratedArtifacts;
use crate::engine::grammar::semantics::coretree_parser::BoundInputToken;
use crate::engine::lex::LosslessToken;

pub(super) fn map_terminal(
    artifacts: &GeneratedArtifacts,
    token: LosslessToken,
    source: &str,
) -> Option<TerminalId> {
    shared::map_token_with(artifacts, token, source, |_, _| None)
}

pub(super) fn map_tokens_with(
    artifacts: &GeneratedArtifacts,
    source: &str,
    tokens: &[LosslessToken],
) -> Result<Vec<BoundInputToken>, ()> {
    shared::map_tokens_with(artifacts, source, tokens, |_, _| None)
}
