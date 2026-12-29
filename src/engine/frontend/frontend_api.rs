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
