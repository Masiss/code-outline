//! Assignment facts and flow-sensitive identifier argument classification.

use crate::application::relationship::types::{AssignmentFact, TypeKind, VariableFact};
use crate::application::types::{AppSymbolKind, ByteRange};
use crate::language::Language;

use super::super::token::{Token, TokenKind};
use super::{RawBinding, RawUsage, RelationshipDeclaration};

const MAX_ASSIGNMENTS: usize = 2048;

fn literal_kind(token: Token, source: &str, language: Language) -> TypeKind {
    match token.kind {
        TokenKind::String => {
            let text = token.text(source);
            let char_quote = text.starts_with('\'') || (text.contains('\'') && !text.contains('"'));
            if char_quote {
                match language {
                    Language::Go => TypeKind::Number,
                    Language::Python
                    | Language::JavaScript
                    | Language::TypeScript
                    | Language::Vue
                    | Language::Svelte => TypeKind::String,
                    _ => TypeKind::Unknown,
                }
            } else {
                TypeKind::String
            }
        }
        TokenKind::Number => TypeKind::Number,
        TokenKind::Ident => match token.text(source) {
            "true" | "false" | "True" | "False" => TypeKind::Bool,
            _ => TypeKind::Unknown,
        },
        _ => TypeKind::Unknown,
    }
}

fn value_at(
    tokens: &[Token],
    source: &str,
    language: Language,
    index: usize,
) -> Option<(ByteRange, TypeKind)> {
    let first = tokens.get(index)?;
    if first.kind == TokenKind::Punct
        && matches!(first.text(source), "-" | "+")
        && let Some(number) = tokens.get(index + 1)
        && number.kind == TokenKind::Number
    {
        return Some((
            ByteRange {
                start: first.start,
                end: number.end,
            },
            TypeKind::Number,
        ));
    }
    let kind = literal_kind(*first, source, language);
    Some((
        ByteRange {
            start: first.start,
            end: first.end,
        },
        kind,
    ))
}

fn binding_for_assignment(
    by_name: &std::collections::HashMap<&str, Vec<usize>>,
    bindings: &[RawBinding],
    name: &str,
    position: u32,
) -> Option<usize> {
    let mut best: Option<(usize, u32)> = None;
    let indices = by_name.get(name)?;
    for &index in indices {
        let binding = &bindings[index];
        if binding.range.start >= position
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

fn declaration_for_assignment(
    by_name: &std::collections::HashMap<&str, Vec<usize>>,
    declarations: &[RelationshipDeclaration],
    name: &str,
    position: u32,
) -> Option<usize> {
    let mut best: Option<(usize, u32)> = None;
    let indices = by_name.get(name)?;
    for &index in indices {
        let declaration = &declarations[index];
        if declaration.name_range.start < position
            && best.is_none_or(|(_, start)| declaration.name_range.start >= start)
        {
            best = Some((index, declaration.name_range.start));
        }
    }
    best.map(|(index, _)| index)
}

pub(super) fn collect_assignments(
    source: &str,
    language: Language,
    tokens: &[Token],
    bindings: &[RawBinding],
    declarations: &[RelationshipDeclaration],
    cancel: Option<&crate::engine::cancel::CancelToken>,
) -> (Vec<AssignmentFact>, bool) {
    let mut by_token: std::collections::HashMap<(u32, u32), usize> =
        std::collections::HashMap::with_capacity(bindings.len());
    let mut bindings_by_name: std::collections::HashMap<&str, Vec<usize>> =
        std::collections::HashMap::new();
    for (binding_index, binding) in bindings.iter().enumerate() {
        by_token.insert((binding.range.start, binding.range.end), binding_index);
        bindings_by_name
            .entry(binding.name.as_str())
            .or_default()
            .push(binding_index);
    }
    let mut declarations_by_name: std::collections::HashMap<&str, Vec<usize>> =
        std::collections::HashMap::new();
    for (declaration_index, declaration) in declarations.iter().enumerate() {
        if declaration.kind == AppSymbolKind::Value {
            declarations_by_name
                .entry(declaration.name.as_str())
                .or_default()
                .push(declaration_index);
        }
    }
    let mut facts = Vec::new();
    let mut truncated = false;
    for index in 0..tokens.len() {
        if index & 1023 == 0 && cancel.is_some_and(crate::engine::cancel::CancelToken::is_cancelled)
        {
            break;
        }
        let token = tokens[index];
        if token.kind != TokenKind::Ident {
            continue;
        }
        if !tokens
            .get(index + 1)
            .is_some_and(|next| next.kind == TokenKind::Punct && next.text(source) == "=")
        {
            continue;
        }
        if tokens.get(index + 1).is_some_and(|next| {
            next.kind == TokenKind::Punct && matches!(next.text(source), "==" | "=>")
        }) {
            continue;
        }
        // Member/field assignments are not simple local reassignments.
        if let Some(previous) = index.checked_sub(1).and_then(|i| tokens.get(i))
            && previous.kind == TokenKind::Punct
            && matches!(previous.text(source), "." | "::" | "->" | "?.")
        {
            continue;
        }
        // A binding declared at this exact token is normally an initializer
        // (handled by variable facts). Python's analyzer also creates a Local
        // binding for reassignment to an existing parameter/local; treat that
        // same-scope case as an assignment to the earlier binding.
        if let Some(&own_index) = by_token.get(&(token.start, token.end)) {
            let own = &bindings[own_index];
            let reassigns_existing =
                bindings_by_name
                    .get(own.name.as_str())
                    .is_some_and(|indices| {
                        indices.iter().any(|&binding_index| {
                            let binding = &bindings[binding_index];
                            binding.name == own.name
                                && binding.range.start < token.start
                                && binding.scope_range == own.scope_range
                        })
                    });
            if !reassigns_existing {
                continue;
            }
        }
        let name = token.text(source);
        if name.len() > 256 {
            continue;
        }
        let binding = binding_for_assignment(&bindings_by_name, bindings, name, token.start);
        let declaration = if binding.is_none() {
            declaration_for_assignment(&declarations_by_name, declarations, name, token.start)
        } else {
            None
        };
        if binding.is_none() && declaration.is_none() {
            continue;
        }
        if facts.len() >= MAX_ASSIGNMENTS {
            truncated = true;
            break;
        }
        let Some((value_range, value_kind)) = value_at(tokens, source, language, index + 2) else {
            continue;
        };
        facts.push(AssignmentFact {
            binding: binding.map(|value| u32::try_from(value).unwrap_or(u32::MAX)),
            declaration: declaration.map(|value| u32::try_from(value).unwrap_or(u32::MAX)),
            name: name.to_owned(),
            target_range: ByteRange {
                start: token.start,
                end: token.end,
            },
            value_range,
            value_kind,
        });
    }
    (facts, truncated)
}

fn binding_type_at(
    binding: usize,
    position: u32,
    variables: &[VariableFact],
    assignments: &[AssignmentFact],
) -> TypeKind {
    let binding_id = u32::try_from(binding).unwrap_or(u32::MAX);
    if let Some(latest) = assignments
        .iter()
        .filter(|fact| fact.binding == Some(binding_id) && fact.target_range.start < position)
        .max_by_key(|fact| fact.target_range.start)
    {
        return latest.value_kind;
    }
    let Some(fact) = variables
        .iter()
        .find(|fact| fact.binding == Some(binding_id))
    else {
        return TypeKind::Unknown;
    };
    if fact.initializer_kind.is_concrete_value() {
        fact.initializer_kind
    } else if fact.declared_type.is_concrete_value() {
        fact.declared_type
    } else {
        TypeKind::Unknown
    }
}

fn declaration_type_at(
    declaration: usize,
    position: u32,
    variables: &[VariableFact],
    assignments: &[AssignmentFact],
) -> TypeKind {
    let declaration_id = u32::try_from(declaration).unwrap_or(u32::MAX);
    if let Some(latest) = assignments
        .iter()
        .filter(|fact| {
            fact.declaration == Some(declaration_id) && fact.target_range.start < position
        })
        .max_by_key(|fact| fact.target_range.start)
    {
        return latest.value_kind;
    }
    let Some(fact) = variables
        .iter()
        .find(|fact| fact.declaration == Some(declaration_id))
    else {
        return TypeKind::Unknown;
    };
    if fact.initializer_kind.is_concrete_value() {
        fact.initializer_kind
    } else if fact.declared_type.is_concrete_value() {
        fact.declared_type
    } else {
        TypeKind::Unknown
    }
}

fn identifier_in_scope(
    by_name: &std::collections::HashMap<&str, Vec<usize>>,
    bindings: &[RawBinding],
    name: &str,
    position: u32,
) -> Option<usize> {
    let mut best: Option<(usize, u32)> = None;
    let indices = by_name.get(name)?;
    for &index in indices {
        let binding = &bindings[index];
        if binding.range.start > position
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

pub(super) fn infer_argument_types(
    source: &str,
    tokens: &[Token],
    bindings: &[RawBinding],
    declarations: &[RelationshipDeclaration],
    variables: &[VariableFact],
    assignments: &[AssignmentFact],
    usages: &mut [RawUsage<'_>],
) {
    let mut bindings_by_name: std::collections::HashMap<&str, Vec<usize>> =
        std::collections::HashMap::new();
    for (binding_index, binding) in bindings.iter().enumerate() {
        bindings_by_name
            .entry(binding.name.as_str())
            .or_default()
            .push(binding_index);
    }
    let mut declarations_by_name: std::collections::HashMap<&str, Vec<usize>> =
        std::collections::HashMap::new();
    for (declaration_index, declaration) in declarations.iter().enumerate() {
        if declaration.kind == AppSymbolKind::Value {
            declarations_by_name
                .entry(declaration.name.as_str())
                .or_default()
                .push(declaration_index);
        }
    }
    for usage in usages {
        if usage.argument_spans.is_empty() {
            continue;
        }
        let argument_count = usage.argument_count.unwrap_or(0) as usize;
        for (index, span) in usage.argument_spans.iter().enumerate() {
            if index >= argument_count || usage.argument_literals.get(index).is_concrete_value() {
                continue;
            }
            let token_index = tokens.partition_point(|token| token.start < span.start);
            let Some(token) = tokens.get(token_index).copied() else {
                continue;
            };
            if token.start != span.start || token.end != span.end || token.kind != TokenKind::Ident
            {
                continue;
            }
            let name = token.text(source);
            let kind = if let Some(binding) =
                identifier_in_scope(&bindings_by_name, bindings, name, token.start)
            {
                binding_type_at(binding, token.start, variables, assignments)
            } else if let Some(declaration) = declaration_for_assignment(
                &declarations_by_name,
                declarations,
                name,
                token.start.saturating_add(1),
            ) {
                declaration_type_at(declaration, token.start, variables, assignments)
            } else {
                TypeKind::Unknown
            };
            if kind.is_concrete_value() {
                usage.argument_literals.set(index, kind);
            }
        }
    }
}
