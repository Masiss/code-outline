//! Structural salvage for failed brace/semicolon top-level items.
//!
//! Generated whole-document parsing recovers invalid items as one opaque error
//! node. In block-structured languages a single unclosed construct (for example
//! a truncated namespace or function) can therefore hide every declaration
//! around it. This fallback keeps the lossless outer error envelope but
//! recursively parses the block body so complete declarations survive.

use super::simple_generated::{SimpleGeneratedLanguage, parse_item};
use crate::engine::budget::ParseBudget;
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind, ParseStatus};
use crate::engine::frontends::generated as token_mapping;
use crate::engine::grammar::semantics::coretree_parser::{
    BoundEntryOutcome, BoundInputToken, parse_bound_entry_fused_validated,
};
use crate::engine::lex::LosslessToken;
use crate::engine::parse_plan::ParsePlan;
use crate::engine::schema::{NodeFlags, TokenFlags};
use crate::engine::tree::{GreenChild, GreenNode, GreenToken};
use crate::span::Span;
use std::sync::Arc;

/// Attempt to salvage a failed whole-item parse by parsing its block body as
/// a nested item sequence. Returns `Ok(None)` when the item has no recoverable
/// block structure or recursive salvage cannot preserve exact coverage.
pub(super) fn salvage_failed_item<L: SimpleGeneratedLanguage>(
    source: &str,
    raw: &[LosslessToken],
    plan: ParsePlan,
    budget: &mut ParseBudget,
) -> Result<Option<BoundEntryOutcome>, &'static str> {
    if plan != ParsePlan::FullSyntax || raw.len() < 3 {
        return Ok(None);
    }
    let Some((open, _)) = block_open(source, raw) else {
        return Ok(None);
    };
    let body_start = open + 1;
    let body_end = matching_close(source, raw, body_start).unwrap_or(raw.len());
    if body_end <= body_start {
        return Ok(None);
    }
    // Mapping validation requires the same binding checks as ordinary entry
    // recovery; artifacts are already validated at package build time.
    let artifacts = L::artifacts();
    let binding = &artifacts.binding;
    if artifacts
        .spec
        .node_name(binding.recovery.error_node_kind)
        .is_none()
        || artifacts
            .spec
            .token_name(binding.recovery.error_token_kind)
            .is_none()
    {
        return Err("simple_recovery_binding_mismatch");
    }
    let mut children: Vec<GreenChild> = Vec::new();
    let header_end = raw
        .get(open)
        .map_or(0, |token| token.span.end)
        .saturating_sub(raw.first().map_or(0, |token| token.span.start));
    if header_end == 0 {
        return Ok(None);
    }
    for token in &raw[..=open] {
        children.push(error_token_child(*token, binding));
    }
    let body = &raw[body_start..body_end];
    let mut diagnostics = vec![CoreDiagnostic::new(
        DiagnosticKind::Recovery,
        Span::new(
            raw.first().map_or(0, |token| token.span.start),
            raw.get(open).map_or(0, |token| token.span.end),
        ),
    )];
    let mut index = 0usize;
    while index < body.len() {
        while index < body.len() && body[index].is_trivia() {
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
        let parsed = parse_item::<L>(source, body, index, ParsePlan::FullSyntax, budget)?;
        if parsed.next_token <= index || parsed.next_token > body.len() {
            return Ok(None);
        }
        let consumed = &body[index..parsed.next_token];
        let (node, parsed_status, parsed_diagnostics) = if parsed.status != ParseStatus::Complete
            && parsed.node.kind == binding.recovery.error_node_kind
            && let Some(node) = try_wrapped_recovery::<L>(source, consumed, budget)?
        {
            (node, ParseStatus::Complete, Vec::new())
        } else {
            (parsed.node, parsed.status, parsed.diagnostics)
        };
        diagnostics.extend(parsed_diagnostics);
        if parsed_status != ParseStatus::Complete {
            // The outer recovered envelope already records the item failure;
            // keep the aggregate result Recovered regardless of inner status.
        }
        children.push(GreenChild::Node { field: 0, node });
        index = parsed.next_token;
    }
    for token in &raw[body_end..] {
        children.push(error_token_child(*token, binding));
    }
    let width = children.iter().try_fold(0u32, |sum, child| {
        sum.checked_add(match child {
            GreenChild::Node { node, .. } => node.width,
            GreenChild::Token(token) => token.width,
        })
    });
    let Some(width) = width else {
        return Ok(None);
    };
    let expected = raw
        .iter()
        .try_fold(0u32, |sum, token| sum.checked_add(token.width()));
    if expected != Some(width) {
        return Ok(None);
    }
    let mut flags = binding.recovery.error_node_flags | NodeFlags::RECOVERED;
    if binding.entry_kind != artifacts.spec.root_kind {
        flags |= NodeFlags::TOP_ITEM;
    }
    let node = Arc::new(GreenNode {
        kind: binding.recovery.error_node_kind,
        width,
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

fn error_token_child(
    token: LosslessToken,
    binding: &crate::engine::grammar::semantics::coretree_binding::GrammarSchemaBinding,
) -> GreenChild {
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

/// Find the first top-level opening brace of a block item, ignoring a
/// top-level initializer `=` (which introduces a value brace, not a body).
fn block_open(source: &str, raw: &[LosslessToken]) -> Option<(usize, bool)> {
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut saw_assign = false;
    let mut unmatched_fallback = None;
    for (index, token) in raw.iter().enumerate() {
        if token.is_trivia() {
            continue;
        }
        match token_text(source, *token) {
            "(" => paren += 1,
            ")" => paren -= 1,
            "[" => bracket += 1,
            "]" => bracket -= 1,
            "=" if paren == 0 && bracket == 0 => saw_assign = true,
            "{" if bracket == 0 && !saw_assign => {
                if paren == 0 {
                    return Some((index, false));
                }
                if unmatched_fallback.is_none() {
                    unmatched_fallback = Some(index);
                }
            }
            _ => {}
        }
    }
    unmatched_fallback.map(|index| (index, true))
}

/// Locate the matching closing brace for a block body, if the item reached one
/// before EOF. Truncated items intentionally recover the unterminated body.
fn matching_close(source: &str, raw: &[LosslessToken], start: usize) -> Option<usize> {
    let mut depth = 1i32;
    for (offset, token) in raw[start..].iter().enumerate() {
        if token.is_trivia() {
            continue;
        }
        match token_text(source, *token) {
            "{" => depth += 1,
            "}" => {
                depth -= 1;
                if depth == 0 {
                    return Some(start + offset);
                }
            }
            _ => {}
        }
    }
    None
}

fn token_text(source: &str, token: LosslessToken) -> &str {
    &source[token.span.start as usize..token.span.end as usize]
}

/// Parse one failed member item inside a synthetic type wrapper, then return
/// its recovered payload with synthetic wrapper tokens removed.
pub(super) fn try_wrapped_recovery<L: SimpleGeneratedLanguage>(
    source: &str,
    raw: &[LosslessToken],
    budget: &mut ParseBudget,
) -> Result<Option<Arc<GreenNode>>, &'static str> {
    let Some((prefix, suffix)) = L::recovery_member_wrapper() else {
        return Ok(None);
    };
    let artifacts = L::artifacts();
    let start = raw.first().map_or(0, |token| token.span.start);
    let end = raw.last().map_or(start, |token| token.span.end);
    let raw_width = raw
        .iter()
        .try_fold(0u32, |sum, token| sum.checked_add(token.width()));
    let Some(raw_width) = raw_width else {
        return Ok(None);
    };
    let Ok(mut input) = synthetic_wrapper_tokens::<L>(prefix, start) else {
        return Ok(None);
    };
    let Ok(mapped) = token_mapping::map_tokens_with(artifacts, source, raw, |_, _| None) else {
        return Ok(None);
    };
    input.extend(mapped);
    let Ok(suffix_tokens) = synthetic_wrapper_tokens::<L>(suffix, end) else {
        return Ok(None);
    };
    input.extend(suffix_tokens);
    let outcome = parse_bound_entry_fused_validated(
        artifacts.validated_entry(),
        source,
        &input,
        budget,
        &artifacts.fused,
    )?;
    if outcome.status != ParseStatus::Complete
        || !outcome.diagnostics.is_empty()
        || outcome.ambiguity.is_some()
        || outcome.node.width != raw_width
    {
        return Ok(None);
    }
    let Some(wrapper) = outcome.node.children.iter().find_map(|child| match child {
        GreenChild::Node { node, .. } if node.width == raw_width => Some(node),
        _ => None,
    }) else {
        return Ok(None);
    };
    let payload: Vec<GreenChild> = wrapper
        .children
        .iter()
        .filter(|child| match child {
            GreenChild::Node { node, .. } => node.width > 0,
            GreenChild::Token(token) => token.width > 0,
        })
        .cloned()
        .collect();
    let payload_width = payload.iter().try_fold(0u32, |sum, child| {
        sum.checked_add(match child {
            GreenChild::Node { node, .. } => node.width,
            GreenChild::Token(token) => token.width,
        })
    });
    if payload_width != Some(raw_width)
        || !payload.iter().any(|c| matches!(c, GreenChild::Node { .. }))
    {
        return Ok(None);
    }
    if payload.len() == 1
        && let GreenChild::Node { node, .. } = &payload[0]
    {
        return Ok(Some(Arc::clone(node)));
    }
    let artifacts = L::artifacts();
    let binding = &artifacts.binding;
    let node = Arc::new(GreenNode::new(
        binding.recovery.error_node_kind,
        raw_width,
        binding.recovery.error_node_flags | NodeFlags::RECOVERED,
        payload,
    ));
    Ok(Some(node))
}

fn synthetic_wrapper_tokens<L: SimpleGeneratedLanguage>(
    wrapper: &str,
    position: u32,
) -> Result<Vec<BoundInputToken>, &'static str> {
    let artifacts = L::artifacts();
    let lexed = L::tokenize(wrapper);
    let mut out = Vec::new();
    for token in lexed.tokens {
        if token.is_trivia() {
            continue;
        }
        let text = &wrapper[token.span.start as usize..token.span.end as usize];
        let terminal = artifacts
            .terminal_map
            .lookup(token.kind, text)
            .ok_or("simple_recovery_wrapper_terminal")?;
        out.push(BoundInputToken {
            terminal: Some(terminal),
            token: LosslessToken::new(
                token.kind,
                Span::new(position, position),
                token.flags | TokenFlags::SYNTHETIC,
            ),
        });
    }
    Ok(out)
}

/// Complete unmatched delimiters with zero-width synthetic closing tokens and
/// retry the item parse. This mirrors error-recovery parsers that close open
/// constructs at EOF, preserving complete outer declarations around a
/// truncated tail. The synthesized closers are marked synthetic and the
/// outcome is always reported as recovered with a missing-token diagnostic.
pub(super) fn try_synthetic_closes<L: SimpleGeneratedLanguage>(
    source: &str,
    raw: &[LosslessToken],
    budget: &mut ParseBudget,
) -> Result<Option<BoundEntryOutcome>, &'static str> {
    let artifacts = L::artifacts();
    let Ok(Some(closes)) =
        super::recovery_tokens::unmatched_closing_tokens(artifacts, source, raw, L::tokenize)
    else {
        return Ok(None);
    };
    let Ok(mut input) = token_mapping::map_tokens_with(artifacts, source, raw, |_, _| None) else {
        return Ok(None);
    };
    input.extend(closes);
    let raw_width = raw
        .iter()
        .try_fold(0u32, |sum, token| sum.checked_add(token.width()));
    let Some(raw_width) = raw_width else {
        return Ok(None);
    };
    let end = raw.last().map_or(0, |token| token.span.end);
    let mut outcome = parse_bound_entry_fused_validated(
        artifacts.validated_entry(),
        source,
        &input,
        budget,
        &artifacts.fused,
    )?;
    if outcome.ambiguity.is_some()
        || outcome.node.width != raw_width
        || outcome.node.kind == artifacts.binding.recovery.error_node_kind
        || matches!(
            outcome.status,
            ParseStatus::Partial(_) | ParseStatus::Cancelled | ParseStatus::ResourceExceeded(_)
        )
    {
        return Ok(None);
    }
    if outcome.status == ParseStatus::Complete && outcome.diagnostics.is_empty() {
        outcome.status = ParseStatus::Recovered;
        outcome.diagnostics.push(CoreDiagnostic::new(
            DiagnosticKind::MissingToken,
            Span::new(end, end),
        ));
    }
    Ok(Some(outcome))
}

/// Shared finalization + recovery for fresh frontend and session item paths.
pub(super) fn finalize_with_recovery<L: SimpleGeneratedLanguage>(
    plan: ParsePlan,
    source: &str,
    raw: &[LosslessToken],
    budget: &mut ParseBudget,
    outcome: BoundEntryOutcome,
) -> Result<BoundEntryOutcome, &'static str> {
    let mut outcome = super::simple_generated::finalize_item::<L>(plan, outcome)?;
    if plan == ParsePlan::FullSyntax
        && outcome.status != ParseStatus::Complete
        && outcome.node.kind == L::artifacts().binding.recovery.error_node_kind
    {
        let unmatched_open = block_open(source, raw).is_some_and(|(_, fallback)| fallback);
        if unmatched_open
            && let Some(salvaged) = salvage_failed_item::<L>(source, raw, plan, budget)?
        {
            outcome = salvaged;
        } else if let Some(closed) = try_synthetic_closes::<L>(source, raw, budget)? {
            outcome = super::simple_generated::finalize_item::<L>(plan, closed)?;
        } else if let Some(salvaged) = salvage_failed_item::<L>(source, raw, plan, budget)? {
            outcome = salvaged;
        }
    }
    Ok(outcome)
}
