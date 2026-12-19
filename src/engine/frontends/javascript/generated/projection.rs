//! Explicit selective Surface/Outline projection cuts for generated JS.
//!
//! Function declarations and class method bodies are declared `js.function_body`
//! projection cuts. For non-full plans this module collapses each balanced body
//! interior to one synthetic trivia range before LR execution, so the generated
//! parser executes only headers and outer statements, while the shared tree
//! rewrite replaces each cut body with an OPAQUE_REGION node whose direct
//! children are the original source tokens (including braces and untouched
//! interior lexemes). Language-specific brace discovery stays here; the generic
//! token-range and tree projection mechanics live in `engine::projection`.

use super::*;
use crate::engine::projection::{
    collapse_token_ranges, project_cut_fields_pruned_with_token_ranges,
    project_cut_fields_with_token_ranges,
};
use crate::span::Span;

type ProjectionInput = (Vec<BoundInputToken>, Vec<(usize, usize)>);

pub(super) fn projected_input(
    artifacts: &GeneratedArtifacts,
    source: &str,
    tokens: &[LosslessToken],
    cuts: &[(usize, usize)],
) -> Result<ProjectionInput, &'static str> {
    if cuts.is_empty() {
        return map_tokens_with(artifacts, source, tokens)
            .map(|input| (input, Vec::new()))
            .map_err(|()| "generated_projection_token_mapping");
    }
    let collapsed = collapse_token_ranges(tokens, cuts, TOK_WHITESPACE);
    map_tokens_with(artifacts, source, &collapsed)
        .map(|input| (input, cuts.to_vec()))
        .map_err(|()| "generated_projection_token_mapping")
}

fn is_js_cut(parent: NodeKindId, field: FieldId) -> bool {
    matches!(parent, FUNCTION_DECLARATION | METHOD_DEFINITION) && field == FIELD_BODY
}

pub(super) fn apply_projection_with_tokens(
    plan: ParsePlan,
    node: Arc<GreenNode>,
    source_tokens: &[LosslessToken],
    cut_tokens: &[(usize, usize)],
) -> Result<Arc<GreenNode>, &'static str> {
    if plan == ParsePlan::FullSyntax {
        return Ok(node);
    }
    let base = source_tokens.first().map_or(0, |token| token.span.start);
    project_cut_fields_with_token_ranges(
        &node,
        base,
        0,
        source_tokens,
        OPAQUE_REGION,
        &is_js_cut,
        cut_tokens,
    )
}

pub(super) fn apply_projection_with_tokens_pruned(
    plan: ParsePlan,
    node: Arc<GreenNode>,
    source_tokens: &[LosslessToken],
    cut_spans: &[Span],
    cut_tokens: &[(usize, usize)],
) -> Result<Arc<GreenNode>, &'static str> {
    if plan == ParsePlan::FullSyntax {
        return Ok(node);
    }
    let base = source_tokens.first().map_or(0, |token| token.span.start);
    project_cut_fields_pruned_with_token_ranges(
        &node,
        base,
        0,
        source_tokens,
        OPAQUE_REGION,
        &is_js_cut,
        cut_spans,
        cut_tokens,
    )
}
