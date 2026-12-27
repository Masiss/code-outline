//! Conservative nullable member-access facts for explicitly nullable bindings.

use crate::application::relationship::types::{
    NullableAccessFact, RelationshipDeclaration, VariableFact,
};
use crate::application::types::{AppSymbolKind, ByteRange};
use crate::language::Language;

use super::super::token::{TokenKind, TokenSlice};
use super::{RawBinding, RawUsage};

const MAX_NULLABLE_ACCESSES: usize = 512;

fn binding_for_receiver(
    source: &str,
    bindings: &[RawBinding],
    name: &str,
    position: u32,
) -> Option<usize> {
    let mut best: Option<(usize, u32)> = None;
    for (index, binding) in bindings.iter().enumerate() {
        if source.get(binding.range.start as usize..binding.range.end as usize) != Some(name)
            || binding.range.start > position
            || binding.scope_range.start > position
            || binding.scope_range.end < position
        {
            continue;
        }
        let span = binding
            .scope_range
            .end
            .saturating_sub(binding.scope_range.start);
        if best.is_none_or(|(_, best_span)| span <= best_span) {
            best = Some((index, span));
        }
    }
    best.map(|(index, _)| index)
}

fn function_token_bounds(
    tokens: TokenSlice<'_>,
    declarations: &[RelationshipDeclaration],
    position: u32,
) -> (usize, usize) {
    let function = declarations
        .iter()
        .filter(|declaration| {
            declaration.kind == AppSymbolKind::Function
                && declaration.range.start <= position
                && declaration.range.end >= position
        })
        .min_by_key(|declaration| {
            declaration
                .range
                .end
                .saturating_sub(declaration.range.start)
        });
    if let Some(function) = function {
        let start = tokens.partition_point(|token| token.start < function.range.start);
        let end = tokens.partition_point(|token| token.start < function.range.end);
        (start, end.min(tokens.len()))
    } else {
        (0, tokens.len())
    }
}

fn guarded_before(
    tokens: TokenSlice<'_>,
    source: &str,
    name: &str,
    index: usize,
    function_start: usize,
) -> bool {
    // Current-statement logical/conditional operators involving the binding.
    let mut statement_start = function_start;
    for cursor in (function_start..index).rev() {
        let token = tokens.at(cursor);
        if token.kind == TokenKind::Punct && matches!(token.text(source), ";" | "{" | "}") {
            statement_start = cursor + 1;
            break;
        }
    }
    for token in tokens.slice(statement_start..index).iter() {
        if token.kind == TokenKind::Punct
            && matches!(token.text(source), "?" | "&&" | "||" | "??")
            && tokens
                .slice(statement_start..index)
                .iter()
                .any(|candidate| {
                    candidate.kind == TokenKind::Ident && candidate.text(source) == name
                })
        {
            return true;
        }
    }
    // Conservative: any earlier conditional/assertion mentioning the binding
    // may have narrowed it or exited early.
    let mut cursor = function_start;
    while cursor < index {
        let token = tokens.at(cursor);
        if token.kind == TokenKind::Ident && matches!(token.text(source), "if" | "while" | "assert")
        {
            let window_end = (cursor + 64).min(index);
            if tokens
                .slice(cursor + 1..window_end)
                .iter()
                .any(|candidate| {
                    candidate.kind == TokenKind::Ident && candidate.text(source) == name
                })
            {
                return true;
            }
        }
        cursor += 1;
    }
    false
}

pub(super) fn collect_nullable_accesses(
    source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    bindings: &[RawBinding],
    variables: &[VariableFact],
    declarations: &[RelationshipDeclaration],
    _usages: &[RawUsage<'_>],
) -> (Vec<NullableAccessFact>, bool) {
    if !matches!(
        language,
        Language::TypeScript | Language::Vue | Language::Svelte | Language::Python
    ) {
        return (Vec::new(), false);
    }
    let mut facts = Vec::new();
    let mut truncated = false;
    for index in 0..tokens.len().saturating_sub(2) {
        let receiver = tokens.at(index);
        if receiver.kind != TokenKind::Ident {
            continue;
        }
        let dot = tokens.at(index + 1);
        let member = tokens.at(index + 2);
        if dot.kind != TokenKind::Punct
            || dot.text(source) != "."
            || member.kind != TokenKind::Ident
        {
            continue;
        }
        if index > 0 {
            let previous = tokens.at(index - 1);
            if previous.kind == TokenKind::Punct
                && matches!(previous.text(source), "." | "::" | "?")
            {
                continue;
            }
        }
        let name = receiver.text(source);
        let Some(binding) = binding_for_receiver(source, bindings, name, receiver.start) else {
            continue;
        };
        let binding_id = u32::try_from(binding).unwrap_or(u32::MAX);
        let Some(fact) = variables
            .iter()
            .find(|fact| fact.binding == Some(binding_id) && fact.nullable)
        else {
            continue;
        };
        if fact.declared_type == crate::application::relationship::types::TypeKind::Unknown {
            continue;
        }
        if facts.len() >= MAX_NULLABLE_ACCESSES {
            truncated = true;
            break;
        }
        let (function_start, _) = function_token_bounds(tokens, declarations, receiver.start);
        if guarded_before(tokens, source, name, index, function_start) {
            continue;
        }
        facts.push(NullableAccessFact {
            binding: Some(binding_id),
            name: name.to_owned(),
            member: member.text(source).to_owned(),
            range: ByteRange {
                start: receiver.start,
                end: member.end,
            },
        });
    }
    (facts, truncated)
}
