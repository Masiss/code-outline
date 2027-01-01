//! One-shot parse entry points re-exported by `engine::frontend`.

use super::*;
use crate::engine::events::event_buffer_to_green;
use crate::engine::lex::validate_lossless_tokens;

/// One-shot tokenize + parse helper (no incremental reuse).
fn parse_module(
    frontend: &dyn Frontend,
    source: &str,
    plan: ParsePlan,
    limits: ParseLimits,
    candidates: &mut ReuseCandidates,
) -> Result<ParseOutcome, EngineError> {
    if !frontend.supports_plan(plan) {
        return Err(EngineError::UnsupportedPlan(plan.name()));
    }
    if source.len() > u32::MAX as usize || source.len() as u64 > limits.max_source_bytes {
        return Err(EngineError::SourceTooLarge);
    }
    let lexed = frontend.tokenize(source);
    validate_lossless_tokens(source, &lexed.tokens).map_err(EngineError::InvalidTokenStream)?;
    parse_lexed_module(
        frontend,
        source,
        plan,
        limits,
        &lexed,
        source.len() as u64,
        candidates,
    )
}

/// Parse a source unit with a registered frontend (one-shot, no reuse).
pub fn parse(
    frontend: &dyn Frontend,
    source: &str,
    plan: ParsePlan,
    limits: ParseLimits,
) -> Result<CoreParseResult, EngineError> {
    let mut empty = ReuseCandidates::new();
    parse_module(frontend, source, plan, limits, &mut empty).map(|outcome| outcome.result)
}

/// Parse with cooperative cancellation. A cancelled parse returns a result
/// with `ParseStatus::Cancelled`; callers must not treat it as complete.
pub fn parse_cancellable(
    frontend: &dyn Frontend,
    source: &str,
    plan: ParsePlan,
    limits: ParseLimits,
    cancel: &CancelToken,
) -> Result<CoreParseResult, EngineError> {
    let lexed = frontend.tokenize_document(source);
    validate_lossless_tokens(source, &lexed.lexed.tokens)
        .map_err(EngineError::InvalidTokenStream)?;
    let mut candidates = ReuseCandidates::new();
    let outcome = parse_lexed_module_with_state(
        frontend,
        source,
        plan,
        limits,
        &lexed.lexed,
        source.len() as u64,
        &mut candidates,
        None,
        Some(cancel.clone()),
        None,
    )?;
    Ok(outcome.result)
}

/// Helper for frontends: convert a transactional event buffer into a green root.
pub fn finish_single_node(
    buffer: &crate::engine::events::EventBuffer,
) -> Result<Arc<GreenNode>, String> {
    event_buffer_to_green(buffer)
}

pub(super) fn remaining_width(tokens: &[LosslessToken], from: usize) -> u32 {
    tokens.get(from..).map_or(0, |slice| {
        slice
            .iter()
            .fold(0u32, |sum, token| sum.saturating_add(token.width()))
    })
}

pub(super) fn consumed_width(tokens: &[LosslessToken], up_to: usize) -> u32 {
    // The lossless token stream is contiguous and validated before parsing;
    // the cumulative width at a token boundary is therefore the previous
    // token's end offset.
    let up_to = up_to.min(tokens.len());
    if up_to == 0 {
        0
    } else {
        tokens[up_to - 1].span.end
    }
}

/// Parse a module from a prepared lossless token stream, reusing validated
/// top-level and interior statement candidates from a previous tree. Full
/// parse is the same driver with an empty candidate map, so incremental
/// results remain structurally identical to a fresh full parse.
pub(crate) fn parse_lexed_module(
    frontend: &dyn Frontend,
    source: &str,
    plan: ParsePlan,
    limits: ParseLimits,
    lexed: &LexedSource,
    bytes_lexed: u64,
    candidates: &mut ReuseCandidates,
) -> Result<ParseOutcome, EngineError> {
    parse_lexed_module_with_state(
        frontend,
        source,
        plan,
        limits,
        lexed,
        bytes_lexed,
        candidates,
        None,
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn parse_lexed_module_with_state(
    frontend: &dyn Frontend,
    source: &str,
    plan: ParsePlan,
    limits: ParseLimits,
    lexed: &LexedSource,
    bytes_lexed: u64,
    candidates: &mut ReuseCandidates,
    mut state: Option<&mut (dyn crate::engine::session_state::SessionParseState + '_)>,
    cancel: Option<CancelToken>,
    structural_cache: Option<
        std::sync::Arc<std::sync::Mutex<crate::engine::budget::StructuralBlockCache>>,
    >,
) -> Result<ParseOutcome, EngineError> {
    let _event_buffer_scope = crate::engine::events::EventBufferPoolGuard::new();
    let spec = frontend.spec();
    if !frontend.supports_plan(plan) {
        return Err(EngineError::UnsupportedPlan(plan.name()));
    }
    if source.len() > u32::MAX as usize || source.len() as u64 > limits.max_source_bytes {
        return Err(EngineError::SourceTooLarge);
    }
    let mut budget = ParseBudget::new_with_cancel(limits, source.len(), cancel);
    if let Some(cache) = structural_cache {
        budget.set_structural_block_cache(cache);
    }
    budget.inspect(source.len() as u64);
    budget.record_lex_bytes(bytes_lexed);

    let mut diagnostics = Vec::new();
    let mut ambiguity_forests = Vec::new();
    for diag in &lexed.diagnostics {
        if !budget.recovery_attempt() {
            break;
        }
        if budget.diagnostic_slot() {
            diagnostics.push(*diag);
        }
    }

    let tokens = &lexed.tokens;
    let mut root_children: Vec<GreenChild> = Vec::new();
    let mut index = 0usize;
    let mut status = if lexed.diagnostics.is_empty() {
        ParseStatus::Complete
    } else {
        ParseStatus::Recovered
    };

    let fast_document = crate::engine::document::try_fast_document(
        |speculative| frontend.parse_document(source, tokens, plan, speculative),
        tokens,
        state.is_none() && candidates.is_empty() && lexed.diagnostics.is_empty(),
        &mut budget,
    );
    if let Some(document) = fast_document {
        root_children = document.children;
        diagnostics.extend(document.diagnostics);
        ambiguity_forests = document.ambiguity_forests;
        status = status.combine(document.status);
        index = document.resume_token.unwrap_or(tokens.len());
    }
    while index < tokens.len() {
        // Emit leading/trailing trivia at module level.
        while index < tokens.len()
            && (tokens[index].is_trivia() || frontend.is_item_boundary_layout_token(tokens[index]))
        {
            if !budget.token(0) {
                break;
            }
            let token = tokens[index];
            budget.record_reparsed_bytes(u64::from(token.width()));
            root_children.push(GreenChild::Token(crate::engine::tree::GreenToken::new(
                token.kind,
                token.width(),
                token.flags,
            )));
            index += 1;
        }
        if budget.is_halted() {
            status = status.combine(budget.status());
            break;
        }
        if index >= tokens.len() {
            break;
        }

        // Try a validated top-level reuse candidate at this raw token index.
        if let Some(candidate) = candidates.take(ReuseUnitKind::TopItem, index) {
            let descriptor = candidate.descriptor;
            if descriptor.new_token_start == index
                && descriptor.token_count > 0
                && descriptor.token_count <= tokens.len().saturating_sub(index)
            {
                budget.record_reuse(
                    1,
                    u64::from(candidate.node.width),
                    descriptor.token_count as u64,
                );
                root_children.push(GreenChild::Node {
                    field: 0,
                    node: candidate.node,
                });
                index += descriptor.token_count;
                continue;
            }
        }

        // Parse one fresh top-level item.
        let item_start = index;
        let reused_bytes_before = budget.reused_bytes();
        let reused_tokens_before = budget.reused_tokens();
        let item = if let Some(state) = state.as_deref_mut() {
            state.parse_top_item(source, tokens, index, plan, &mut budget, candidates)
        } else {
            frontend.parse_top_item_with_reuse(source, tokens, index, plan, &mut budget, candidates)
        };
        match item {
            Ok(parsed) => {
                let next = parsed.next_token;
                if next <= item_start || next > tokens.len() {
                    // Defensive progress guard: cover one token as an error item.
                    let token = tokens[item_start];
                    let span = token.span;
                    let err_node = Arc::new(GreenNode::new(
                        spec.error_kind,
                        token.width(),
                        NodeFlags::ERROR | NodeFlags::TOP_ITEM,
                        vec![GreenChild::Token(crate::engine::tree::GreenToken::new(
                            token.kind,
                            token.width(),
                            token.flags,
                        ))]
                        .into_boxed_slice(),
                    ));
                    root_children.push(GreenChild::Node {
                        field: 0,
                        node: err_node,
                    });
                    if budget.diagnostic_slot() {
                        diagnostics.push(CoreDiagnostic::new(DiagnosticKind::Recovery, span));
                    }
                    budget.mark_recovered();
                    status = status.combine(ParseStatus::Recovered);
                    budget.record_reparsed_tokens(1);
                    index = item_start + 1;
                    continue;
                }
                let item_tokens = (next - item_start) as u64;
                let interior_reused_tokens =
                    budget.reused_tokens().saturating_sub(reused_tokens_before);
                budget.record_reparsed_tokens(item_tokens.saturating_sub(interior_reused_tokens));
                let item_bytes = u64::from(
                    consumed_width(tokens, next).saturating_sub(consumed_width(tokens, item_start)),
                );
                let interior_reused = budget.reused_bytes().saturating_sub(reused_bytes_before);
                budget.record_reparsed_bytes(item_bytes.saturating_sub(interior_reused));
                let (prefix, normalized) = if frontend.item_trees_are_trivia_normalized() {
                    split_root_leading(&parsed.node)
                } else {
                    hoist_node(&parsed.node)
                };
                let node = apply_item_status_flags(mark_top_item(normalized), parsed.status);
                if node.width != consumed_width(tokens, next) - consumed_width(tokens, item_start) {
                    // Parser failed to account for all tokens it advanced over.
                    let width = consumed_width(tokens, next)
                        .saturating_sub(consumed_width(tokens, item_start));
                    let span = Span::new(
                        tokens[item_start].span.start,
                        tokens[item_start].span.start.saturating_add(width),
                    );
                    // Preserve source coverage even if parser node width drifted.
                    let children: Vec<GreenChild> = tokens[item_start..next]
                        .iter()
                        .map(|token| {
                            GreenChild::Token(crate::engine::tree::GreenToken::new(
                                token.kind,
                                token.width(),
                                token.flags,
                            ))
                        })
                        .collect();
                    let fixed = Arc::new(GreenNode::new(
                        spec.error_kind,
                        width,
                        NodeFlags::ERROR | NodeFlags::TOP_ITEM | NodeFlags::PARTIAL,
                        children.into_boxed_slice(),
                    ));
                    root_children.push(GreenChild::Node {
                        field: 0,
                        node: fixed,
                    });
                    if budget.diagnostic_slot() {
                        diagnostics.push(CoreDiagnostic::new(DiagnosticKind::Recovery, span));
                    }
                    for diag in parsed.diagnostics {
                        if budget.diagnostic_slot() {
                            diagnostics.push(diag);
                        }
                    }
                    status = status.combine(ParseStatus::Partial("item_width_mismatch"));
                } else {
                    for forest in parsed.ambiguity_forests {
                        forest
                            .validate(source, spec)
                            .map_err(EngineError::Invariant)?;
                        ambiguity_forests.push(forest);
                    }
                    prefix.extend_into(&mut root_children);
                    root_children.push(GreenChild::Node { field: 0, node });
                    for diag in parsed.diagnostics {
                        if budget.diagnostic_slot() {
                            diagnostics.push(diag);
                        }
                    }
                }
                status = status.combine(parsed.status);
                index = next;
                if budget.is_halted()
                    || matches!(
                        status,
                        ParseStatus::ResourceExceeded(_) | ParseStatus::Cancelled
                    )
                {
                    break;
                }
            }
            Err(reason) => {
                if budget.is_halted()
                    || matches!(
                        budget.status(),
                        ParseStatus::ResourceExceeded(_)
                            | ParseStatus::Partial(_)
                            | ParseStatus::Cancelled
                    )
                {
                    status = status.combine(budget.status());
                } else {
                    status = status.combine(ParseStatus::Partial(reason));
                }
                break;
            }
        }
    }

    // Cover any remaining tokens with one error leaf (lossless remainder).
    if index < tokens.len() {
        let width = remaining_width(tokens, index);
        let start = tokens.get(index).map_or_else(
            || u32::try_from(source.len()).unwrap_or(u32::MAX),
            |t| t.span.start,
        );
        let mut flags = TokenFlags::ERROR;
        if width == 0 {
            flags |= TokenFlags::SYNTHETIC;
        }
        root_children.push(GreenChild::Token(crate::engine::tree::GreenToken::new(
            TOKEN_ERROR,
            width,
            flags,
        )));
        if budget.diagnostic_slot() {
            diagnostics.push(CoreDiagnostic::new(
                DiagnosticKind::Recovery,
                Span::new(start, start.saturating_add(width)),
            ));
        }
        status = status.combine(ParseStatus::Partial("remaining_tokens_covered"));
    }

    normalize_diagnostics(&mut diagnostics, limits.max_diagnostics as usize);
    let root_width = root_children
        .iter()
        .fold(0u32, |sum, child| sum.saturating_add(child.width()));
    let mut root_flags = NodeFlags::NONE;
    match status {
        ParseStatus::Complete => {}
        ParseStatus::Recovered => root_flags |= NodeFlags::RECOVERED,
        ParseStatus::Partial(_) => root_flags |= NodeFlags::PARTIAL,
        ParseStatus::Cancelled => root_flags |= NodeFlags::PARTIAL,
        ParseStatus::ResourceExceeded(_) => root_flags |= NodeFlags::PARTIAL | NodeFlags::ERROR,
        ParseStatus::Unsupported(_) => root_flags |= NodeFlags::PARTIAL,
    }
    let root = Arc::new(GreenNode::new(
        spec.root_kind,
        root_width,
        root_flags,
        root_children.into_boxed_slice(),
    ));
    let tree = CoreTree::new(root);
    let mut opaque_raw: Vec<crate::engine::tree::TreeOpaqueRegion> = Vec::new();
    if cfg!(debug_assertions) || !frontend.guarantees_tree_invariants() {
        match tree.validate_parse_invariants(source, spec, &mut opaque_raw) {
            Err(crate::engine::tree::ParseTreeValidationError::Lossless(error)) => {
                debug_assert!(!error.is_empty(), "lossless fallback needs a reason");
                // Emergency lossless fallback: one error leaf covering the source.
                let width = u32::try_from(source.len()).unwrap_or(u32::MAX);
                let error_root = Arc::new(GreenNode::new(
                    spec.root_kind,
                    width,
                    NodeFlags::PARTIAL | NodeFlags::ERROR,
                    vec![GreenChild::Token(crate::engine::tree::GreenToken::new(
                        TOKEN_ERROR,
                        width,
                        TokenFlags::ERROR,
                    ))]
                    .into_boxed_slice(),
                ));
                status = status.combine(ParseStatus::Partial("lossless_fallback"));
                diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::Recovery,
                    Span::new(0, width),
                ));
                normalize_diagnostics(&mut diagnostics, limits.max_diagnostics as usize);
                return Ok(ParseOutcome {
                    result: CoreParseResult {
                        language_id: spec.id.clone(),
                        plan,
                        tree: CoreTree::new(error_root),
                        diagnostics,
                        ambiguity_forests: Vec::new(),
                        opaque_regions: Vec::new(),
                        source_map: vec![SourceSegment::identity(width)],
                        status,
                        work: budget.counters(),
                    },
                });
            }
            Err(crate::engine::tree::ParseTreeValidationError::Schema(error)) => {
                return Err(EngineError::Invariant(error));
            }
            Ok(()) => {}
        }
    } else if frontend.may_produce_opaque_regions_with_tokens(plan, tokens) {
        tree.collect_opaque_regions_only(&mut opaque_raw);
    }
    let opaque_regions = opaque_raw
        .into_iter()
        .map(|region| OpaqueRegion {
            span: region.span,
            kind: match region.kind {
                crate::engine::tree::TreeOpaqueKind::ProjectionCut => {
                    OpaqueRegionKind::ProjectionCut
                }
                crate::engine::tree::TreeOpaqueKind::OpaqueToken => OpaqueRegionKind::OpaqueToken,
                crate::engine::tree::TreeOpaqueKind::ExcludedGap => OpaqueRegionKind::ExcludedGap,
            },
            reason: match region.kind {
                crate::engine::tree::TreeOpaqueKind::ProjectionCut => "opaque_projection_region",
                crate::engine::tree::TreeOpaqueKind::OpaqueToken => "opaque_token",
                crate::engine::tree::TreeOpaqueKind::ExcludedGap => "excluded_gap",
            },
        })
        .collect::<Vec<OpaqueRegion>>();
    if matches!(plan, ParsePlan::FullSyntax)
        && opaque_regions
            .iter()
            .any(|region| region.kind == OpaqueRegionKind::OpaqueToken)
    {
        status = status.combine(ParseStatus::Partial("opaque_unsupported_syntax"));
    }
    Ok(ParseOutcome {
        result: CoreParseResult {
            language_id: spec.id.clone(),
            plan,
            tree,
            diagnostics,
            ambiguity_forests,
            opaque_regions,
            source_map: vec![SourceSegment::identity(root_width)],
            status,
            work: budget.counters(),
        },
    })
}
