//! Parse-tree invariance checks for same-structure token edits.
//!
//! Green trees store token kinds/widths/flags and grammar node kinds, not
//! source text. An edit that preserves every token's span, kind, flags and
//! mapped grammar terminal (allowing only trivia text or identifier/number/
//! string/character spellings to change) therefore has an identical tree.

use crate::engine::lex::LosslessToken;
use crate::engine::schema::LanguageSpec;
use crate::engine::source::Edit;

const STRUCTURAL_WORDS: &[&str] = &[
    "if", "else", "while", "for", "foreach", "return", "break", "continue", "do", "switch", "case",
    "default", "throw", "try", "catch", "finally", "loop", "match", "new", "await", "typeof",
    "sizeof", "move",
];

const FLEXIBLE_TOKEN_KINDS: &[&str] = &[
    "ident",
    "number",
    "string",
    "char",
    "rune",
    "raw_string",
    "regex",
    "template",
];

pub(crate) fn tokens_are_parse_invariant(
    spec: &LanguageSpec,
    old_source: &str,
    new_source: &str,
    old_tokens: &[LosslessToken],
    new_tokens: &[LosslessToken],
    edit: &Edit,
    map_terminal: impl Fn(LosslessToken, &str) -> Option<u16>,
) -> bool {
    if old_tokens.len() != new_tokens.len()
        || edit.end.saturating_sub(edit.start) as usize != edit.replacement.len()
    {
        return false;
    }
    for (old, new) in old_tokens.iter().zip(new_tokens.iter()) {
        if old.width() != new.width()
            || old.kind != new.kind
            || old.flags != new.flags
            || old.span != new.span
        {
            return false;
        }
        if old.span.end <= edit.start || old.span.start >= edit.end {
            continue;
        }
        let old_text = old.text(old_source);
        let new_text = new.text(new_source);
        if old_text == new_text {
            continue;
        }
        if old.is_trivia() || spec.is_trivia_token(old.kind) {
            continue;
        }
        let Some(name) = spec.token_name(old.kind) else {
            return false;
        };
        if !FLEXIBLE_TOKEN_KINDS.contains(&name) {
            return false;
        }
        if name == "ident"
            && (STRUCTURAL_WORDS.contains(&old_text) || STRUCTURAL_WORDS.contains(&new_text))
        {
            return false;
        }
        if map_terminal(*old, old_source) != map_terminal(*new, new_source) {
            return false;
        }
    }
    true
}
