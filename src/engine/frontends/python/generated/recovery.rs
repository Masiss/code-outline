//! Structural salvage for failed generated Python items.

use super::*;
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind, ParseStatus};
use crate::engine::frontends::python::{TOK_DEDENT, TOK_INDENT};
use crate::engine::schema::NodeFlags;
use crate::engine::tree::GreenToken;
use crate::span::Span;

pub(super) fn finalize_with_recovery(
    plan: ParsePlan,
    source: &str,
    raw: &[LosslessToken],
    budget: &mut ParseBudget,
    outcome: BoundEntryOutcome,
) -> Result<BoundEntryOutcome, &'static str> {
    let mut outcome = super::finalize_item(plan, outcome)?;
    if plan == ParsePlan::FullSyntax
        && outcome.status != ParseStatus::Complete
        && outcome.node.kind == artifacts().binding.recovery.error_node_kind
        && let Some(salvaged) = salvage_failed_item(source, raw, budget)?
    {
        outcome = salvaged;
    }
    Ok(outcome)
}

/// Recover a failed class/definition item by parsing its suite body as nested
/// items, preserving complete methods/members while keeping an opaque error
/// envelope around the failed header.
pub(super) fn salvage_failed_item(
    source: &str,
    raw: &[LosslessToken],
    budget: &mut ParseBudget,
) -> Result<Option<BoundEntryOutcome>, &'static str> {
    let Some(open) = raw.iter().position(|token| token.kind == TOK_INDENT) else {
        return Ok(None);
    };
    let mut depth = 1i32;
    let mut close = None;
    for (index, token) in raw.iter().enumerate().skip(open + 1) {
        if token.kind == TOK_INDENT {
            depth += 1;
        } else if token.kind == TOK_DEDENT {
            depth -= 1;
            if depth == 0 {
                close = Some(index);
                break;
            }
        }
    }
    let close = close.unwrap_or(raw.len());
    if close <= open + 1 {
        return Ok(None);
    }
    let artifacts = artifacts();
    let binding = &artifacts.binding;
    let Some(first) = raw.first() else {
        return Ok(None);
    };
    let Some(last) = raw.last() else {
        return Ok(None);
    };
    let declaration_kind = raw
        .iter()
        .filter(|token| !token.is_trivia() && !matches!(token.kind, TOK_INDENT | TOK_DEDENT))
        .map(|token| token.text(source))
        .find(|text| !text.is_empty())
        .and_then(|text| match text {
            "def" | "async" => Some(artifacts.node_kind("function_definition")),
            "class" => Some(artifacts.node_kind("class_definition")),
            _ => None,
        });
    let mut children: Vec<GreenChild> = Vec::new();
    for token in &raw[..=open] {
        children.push(error_token(*token, binding));
    }
    let body = &raw[open + 1..close];
    let mut diagnostics = vec![CoreDiagnostic::new(
        DiagnosticKind::Recovery,
        Span::new(first.span.start, last.span.end),
    )];
    let mut index = 0usize;
    while index < body.len() {
        while index < body.len()
            && (body[index].is_trivia() || matches!(body[index].kind, TOK_INDENT | TOK_DEDENT))
        {
            let token = body[index];
            children.push(GreenChild::Token(GreenToken::new(
                token.kind,
                token.width(),
                token.flags,
            )));
            index += 1;
        }
        if index >= body.len() {
            break;
        }
        let parsed =
            GENERATED_PY_FRONTEND.parse_item(source, body, index, ParsePlan::FullSyntax, budget)?;
        if parsed.next_token <= index || parsed.next_token > body.len() {
            return Ok(None);
        }
        diagnostics.extend(parsed.diagnostics);
        children.push(GreenChild::Node {
            field: 0,
            node: parsed.node,
        });
        index = parsed.next_token;
    }
    for token in &raw[close..] {
        children.push(error_token(*token, binding));
    }
    let width = children.iter().try_fold(0u32, |sum, child| {
        sum.checked_add(match child {
            GreenChild::Node { node, .. } => node.width,
            GreenChild::Token(token) => token.width,
        })
    });
    let expected = raw
        .iter()
        .try_fold(0u32, |sum, token| sum.checked_add(token.width()));
    if width != expected {
        return Ok(None);
    }
    let mut flags = if declaration_kind.is_some() {
        NodeFlags::RECOVERED
    } else {
        binding.recovery.error_node_flags | NodeFlags::RECOVERED
    };
    if binding.entry_kind != artifacts.spec.root_kind {
        flags |= NodeFlags::TOP_ITEM;
    }
    let node = Arc::new(GreenNode {
        kind: declaration_kind.unwrap_or(binding.recovery.error_node_kind),
        width: width.unwrap_or(0),
        token_count: children.iter().fold(0u32, |sum, child| match child {
            GreenChild::Node { node, .. } => sum.saturating_add(node.token_count),
            GreenChild::Token(_) => sum.saturating_add(1),
        }),
        flags,
        children: children.into(),
    });
    Ok(Some(BoundEntryOutcome {
        node,
        ambiguity: None,
        status: ParseStatus::Recovered,
        diagnostics,
    }))
}

fn error_token(token: LosslessToken, binding: &GrammarSchemaBinding) -> GreenChild {
    let (kind, flags) = if token.is_trivia() {
        (token.kind, token.flags)
    } else {
        (
            binding.recovery.error_token_kind,
            token.flags | binding.recovery.error_token_flags,
        )
    };
    GreenChild::Token(GreenToken::new(kind, token.width(), flags))
}
