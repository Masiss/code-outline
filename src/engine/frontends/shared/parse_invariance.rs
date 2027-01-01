//! Parse-tree invariance checks for same-structure token edits.
//!
//! Green trees store token kinds/widths/flags and grammar node kinds, not
//! source text. A frontend may certify a spelling edit when token identity and
//! its mapped grammar terminal prove that the existing tree remains valid.

use crate::engine::lex::LosslessToken;
use crate::engine::schema::LanguageSpec;
use crate::engine::source::Edit;

#[cfg(feature = "grammar-dev")]
const STRUCTURAL_WORDS: &[&str] = &[
    "if", "else", "while", "for", "foreach", "return", "break", "continue", "do", "switch", "case",
    "default", "throw", "try", "catch", "finally", "loop", "match", "new", "await", "typeof",
    "sizeof", "move",
];

#[cfg(feature = "grammar-dev")]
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

#[cfg(feature = "grammar-dev")]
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

/// Procedural JS/TS/Python parse-invariance for trivia and literal spelling.
pub(crate) fn script_tokens_are_parse_invariant(
    spec: &LanguageSpec,
    old_source: &str,
    new_source: &str,
    old_tokens: &[LosslessToken],
    new_tokens: &[LosslessToken],
    edit: &Edit,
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
        match name {
            "number" => {}
            "string" => {
                let old_bytes = old_text.as_bytes();
                let new_bytes = new_text.as_bytes();
                if old_bytes.first() != new_bytes.first()
                    || !matches!(old_bytes.first(), Some(b'\'' | b'"'))
                {
                    return false;
                }
            }
            _ => return false,
        }
    }
    true
}

/// Cheap pre-lex gate: the edit lies inside one token whose spelling may be
/// parse-invariant. False negatives keep the in-place lexer fast path; false
/// positives are verified against the resulting token stream afterwards.
pub(crate) fn edit_inside_flexible_token(
    spec: &LanguageSpec,
    old_tokens: &[LosslessToken],
    edit: &Edit,
    allowed_kinds: &[&str],
) -> bool {
    let start = edit.start;
    let end = edit.end;
    let index = old_tokens.partition_point(|token| token.span.end <= start);
    let Some(token) = old_tokens.get(index) else {
        return false;
    };
    let contained = start >= token.span.start
        && end <= token.span.end
        && (start > token.span.start || start < end)
        && (end < token.span.end || start < end);
    if !contained {
        return false;
    }
    spec.token_name(token.kind)
        .is_some_and(|name| allowed_kinds.contains(&name))
}
