//! Parser-state-aware automatic semicolon insertion for generated grammars.

use super::coretree_binding::GrammarSchemaBinding;
use crate::engine::grammar::TerminalId;
use crate::engine::grammar::lr::ParseTable;
use crate::engine::grammar::package::AutomaticSemicolonSpec;
use crate::engine::schema::TokenFlags;
use crate::engine::tree::GreenToken;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PreDispatch {
    None,
    Insert,
    Reject,
}

pub(super) fn before_dispatch(
    policy: Option<&AutomaticSemicolonSpec>,
    table: &ParseTable,
    state: u32,
    previous_terminal: Option<TerminalId>,
    current: Option<(TerminalId, crate::engine::lex::LosslessToken)>,
) -> PreDispatch {
    let Some(policy) = policy else {
        return PreDispatch::None;
    };
    let Some((current_terminal, token)) = current else {
        return PreDispatch::None;
    };
    if !token.flags.contains(TokenFlags::LINE_BREAK_BEFORE) {
        return PreDispatch::None;
    }

    if previous_terminal.is_some_and(|terminal| policy.forbidden_after.contains(&terminal))
        || policy.forbidden_before.contains(&current_terminal)
    {
        return PreDispatch::Reject;
    }

    let semicolon_action = table.action_code(state, policy.terminal) != 0;
    if previous_terminal.is_some_and(|terminal| policy.restricted_after.contains(&terminal)) {
        return if semicolon_action {
            PreDispatch::Insert
        } else {
            PreDispatch::Reject
        };
    }
    if policy.restricted_before.contains(&current_terminal) && semicolon_action {
        return PreDispatch::Insert;
    }
    PreDispatch::None
}

pub(super) struct Lookahead<'a> {
    pub(super) raw_terminal: TerminalId,
    pub(super) eof_terminal: TerminalId,
    pub(super) source: &'a str,
    pub(super) current: Option<(TerminalId, crate::engine::lex::LosslessToken)>,
}

pub(super) fn should_insert_after_no_action(
    policy: Option<&AutomaticSemicolonSpec>,
    table: &ParseTable,
    state: u32,
    previous_terminal: Option<TerminalId>,
    lookahead: Lookahead<'_>,
) -> bool {
    let Some(policy) = policy else {
        return false;
    };
    if previous_terminal.is_some_and(|terminal| policy.non_terminating_after.contains(&terminal))
        || previous_terminal == Some(policy.terminal)
        || lookahead.raw_terminal == policy.terminal
        || table.action_code(state, policy.terminal) == 0
    {
        return false;
    }
    match lookahead.current {
        None => lookahead.raw_terminal == lookahead.eof_terminal,
        Some((terminal, token)) => {
            terminal != policy.terminal
                && (token.flags.contains(TokenFlags::LINE_BREAK_BEFORE)
                    || token.text(lookahead.source) == "}"
                    || token.is_synthetic())
        }
    }
}

pub(super) fn synthetic_semicolon(
    policy: Option<&AutomaticSemicolonSpec>,
    binding: &GrammarSchemaBinding,
) -> Option<GreenToken> {
    let policy = policy?;
    let token = binding.terminal(policy.terminal)?;
    Some(GreenToken::new(token.token_kind, 0, TokenFlags::SYNTHETIC))
}
