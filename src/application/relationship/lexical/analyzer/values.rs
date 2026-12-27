//! Assignment facts and flow-sensitive identifier argument classification.

use crate::application::relationship::types::{AssignmentFact, TypeKind, VariableFact};
use crate::application::types::{AppSymbolKind, ByteRange};
use crate::language::Language;

use super::super::token::{Token, TokenKind, TokenSlice};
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
    tokens: TokenSlice<'_>,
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
    let kind = literal_kind(first, source, language);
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
    tokens: TokenSlice<'_>,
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
        let name = source
            .get(binding.range.start as usize..binding.range.end as usize)
            .unwrap_or("");
        bindings_by_name
            .entry(name)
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
        let token = tokens.at(index);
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
            let own_name = source
                .get(own.range.start as usize..own.range.end as usize)
                .unwrap_or("");
            let reassigns_existing = bindings_by_name.get(own_name).is_some_and(|indices| {
                indices.iter().any(|&binding_index| {
                    let binding = &bindings[binding_index];
                    let binding_name = source
                        .get(binding.range.start as usize..binding.range.end as usize)
                        .unwrap_or("");
                    binding_name == own_name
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

struct TypeIndex {
    binding_variables: std::collections::HashMap<usize, TypeKind>,
    declaration_variables: std::collections::HashMap<usize, TypeKind>,
    binding_assignments: std::collections::HashMap<usize, Vec<(u32, TypeKind)>>,
    declaration_assignments: std::collections::HashMap<usize, Vec<(u32, TypeKind)>>,
}

impl TypeIndex {
    fn new(variables: &[VariableFact], assignments: &[AssignmentFact]) -> Self {
        let mut binding_variables = std::collections::HashMap::new();
        let mut declaration_variables = std::collections::HashMap::new();
        for fact in variables {
            let kind = if fact.initializer_kind.is_concrete_value() {
                fact.initializer_kind
            } else if fact.declared_type.is_concrete_value() {
                fact.declared_type
            } else {
                TypeKind::Unknown
            };
            if let Some(binding) = fact.binding {
                binding_variables.entry(binding as usize).or_insert(kind);
            }
            if let Some(declaration) = fact.declaration {
                declaration_variables
                    .entry(declaration as usize)
                    .or_insert(kind);
            }
        }
        let mut binding_assignments: std::collections::HashMap<usize, Vec<(u32, TypeKind)>> =
            std::collections::HashMap::new();
        let mut declaration_assignments: std::collections::HashMap<usize, Vec<(u32, TypeKind)>> =
            std::collections::HashMap::new();
        for fact in assignments {
            if let Some(binding) = fact.binding {
                binding_assignments
                    .entry(binding as usize)
                    .or_default()
                    .push((fact.target_range.start, fact.value_kind));
            }
            if let Some(declaration) = fact.declaration {
                declaration_assignments
                    .entry(declaration as usize)
                    .or_default()
                    .push((fact.target_range.start, fact.value_kind));
            }
        }
        for values in binding_assignments
            .values_mut()
            .chain(declaration_assignments.values_mut())
        {
            values.sort_by_key(|(start, _)| *start);
        }
        Self {
            binding_variables,
            declaration_variables,
            binding_assignments,
            declaration_assignments,
        }
    }

    fn latest(
        assignments: Option<&Vec<(u32, TypeKind)>>,
        position: u32,
        fallback: TypeKind,
    ) -> TypeKind {
        let Some(assignments) = assignments else {
            return fallback;
        };
        let index = assignments.partition_point(|(start, _)| *start < position);
        if index == 0 {
            fallback
        } else {
            assignments[index - 1].1
        }
    }

    fn binding_type(&self, binding: usize, position: u32) -> TypeKind {
        let fallback = self
            .binding_variables
            .get(&binding)
            .copied()
            .unwrap_or(TypeKind::Unknown);
        Self::latest(self.binding_assignments.get(&binding), position, fallback)
    }

    fn declaration_type(&self, declaration: usize, position: u32) -> TypeKind {
        let fallback = self
            .declaration_variables
            .get(&declaration)
            .copied()
            .unwrap_or(TypeKind::Unknown);
        Self::latest(
            self.declaration_assignments.get(&declaration),
            position,
            fallback,
        )
    }
}

fn declaration_for_position(
    by_name: &std::collections::HashMap<&str, Vec<usize>>,
    declarations: &[RelationshipDeclaration],
    name: &str,
    position: u32,
) -> Option<usize> {
    let indices = by_name.get(name)?;
    let index = indices.partition_point(|&index| declarations[index].name_range.start < position);
    index.checked_sub(1).map(|index| indices[index])
}

#[derive(Clone, Copy)]
struct ArgumentQuery<'a> {
    position: u32,
    name: &'a str,
    usage_index: usize,
    argument_index: usize,
}

pub(super) fn infer_argument_types(
    source: &str,
    tokens: TokenSlice<'_>,
    bindings: &[RawBinding],
    declarations: &[RelationshipDeclaration],
    variables: &[VariableFact],
    assignments: &[AssignmentFact],
    usages: &mut [RawUsage<'_>],
) {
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
    for indices in declarations_by_name.values_mut() {
        indices.sort_by_key(|&index| declarations[index].name_range.start);
    }
    let types = TypeIndex::new(variables, assignments);
    let mut queries = Vec::new();
    for (usage_index, usage) in usages.iter().enumerate() {
        if usage.argument_spans.is_empty() {
            continue;
        }
        let argument_count = usage.argument_count.unwrap_or(0) as usize;
        for (argument_index, span) in usage.argument_spans.iter().enumerate() {
            if argument_index >= argument_count
                || usage
                    .argument_literals
                    .get(argument_index)
                    .is_concrete_value()
            {
                continue;
            }
            let token_index = tokens.partition_point(|token| token.start < span.start);
            let Some(token) = tokens.get(token_index) else {
                continue;
            };
            if token.start != span.start || token.end != span.end || token.kind != TokenKind::Ident
            {
                continue;
            }
            queries.push(ArgumentQuery {
                position: token.start,
                name: token.text(source),
                usage_index,
                argument_index,
            });
        }
    }
    if queries.is_empty() {
        return;
    }
    queries.sort_by_key(|query| query.position);
    let mut binding_order: Vec<usize> = (0..bindings.len())
        .filter(|&index| {
            let binding = &bindings[index];
            binding.range.start.max(binding.scope_range.start) <= binding.scope_range.end
        })
        .collect();
    binding_order.sort_by_key(|&index| {
        let binding = &bindings[index];
        binding.range.start.max(binding.scope_range.start)
    });
    let mut active: std::collections::HashMap<
        &str,
        std::collections::BTreeSet<(u32, std::cmp::Reverse<usize>)>,
    > = std::collections::HashMap::new();
    let mut expiry: std::collections::BinaryHeap<std::cmp::Reverse<(u32, usize)>> =
        std::collections::BinaryHeap::new();
    let mut binding_cursor = 0usize;
    let mut results = Vec::with_capacity(queries.len());
    for query in queries {
        while binding_cursor < binding_order.len() {
            let binding_index = binding_order[binding_cursor];
            let binding = &bindings[binding_index];
            let start = binding.range.start.max(binding.scope_range.start);
            if start > query.position {
                break;
            }
            binding_cursor += 1;
            let span = binding
                .scope_range
                .end
                .saturating_sub(binding.scope_range.start);
            let binding_name = source
                .get(binding.range.start as usize..binding.range.end as usize)
                .unwrap_or("");
            active
                .entry(binding_name)
                .or_default()
                .insert((span, std::cmp::Reverse(binding_index)));
            expiry.push(std::cmp::Reverse((binding.scope_range.end, binding_index)));
        }
        while let Some(&std::cmp::Reverse((end, binding_index))) = expiry.peek() {
            if end >= query.position {
                break;
            }
            expiry.pop();
            let binding = &bindings[binding_index];
            let span = binding
                .scope_range
                .end
                .saturating_sub(binding.scope_range.start);
            let binding_name = source
                .get(binding.range.start as usize..binding.range.end as usize)
                .unwrap_or("");
            if let Some(set) = active.get_mut(binding_name) {
                set.remove(&(span, std::cmp::Reverse(binding_index)));
            }
        }
        let kind = if let Some(&(_, std::cmp::Reverse(binding_index))) =
            active.get(query.name).and_then(|set| set.iter().next())
        {
            types.binding_type(binding_index, query.position)
        } else if let Some(declaration) = declaration_for_position(
            &declarations_by_name,
            declarations,
            query.name,
            query.position.saturating_add(1),
        ) {
            types.declaration_type(declaration, query.position)
        } else {
            TypeKind::Unknown
        };
        results.push((query.usage_index, query.argument_index, kind));
    }
    for (usage_index, argument_index, kind) in results {
        if kind.is_concrete_value() {
            usages[usage_index]
                .argument_literals
                .set(argument_index, kind);
        }
    }
}
