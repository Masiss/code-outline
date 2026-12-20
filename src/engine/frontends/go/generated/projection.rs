//! Selective Surface/Outline projection cuts for generated Go.

use super::tokens;
use super::*;
use crate::engine::projection::{
    collapse_token_ranges, project_cut_fields_pruned_with_token_ranges,
    project_cut_fields_with_token_ranges,
};
use crate::engine::schema::{FieldId, NodeKindId};
use crate::span::Span;

type ProjectionInput = (Vec<BoundInputToken>, Vec<(usize, usize)>);

pub(super) fn projected_input(
    artifacts: &GeneratedArtifacts,
    source: &str,
    tokens: &[LosslessToken],
    cuts: &[(usize, usize)],
) -> Result<ProjectionInput, &'static str> {
    if cuts.is_empty() {
        return tokens::map_tokens_with(artifacts, source, tokens)
            .map(|input| (input, Vec::new()))
            .map_err(|()| "generated_projection_token_mapping");
    }
    let collapsed = collapse_token_ranges(tokens, cuts, super::super::TOK_WHITESPACE);
    tokens::map_tokens_with(artifacts, source, &collapsed)
        .map(|input| (input, cuts.to_vec()))
        .map_err(|()| "generated_projection_token_mapping")
}

fn is_go_cut(parent: NodeKindId, field: FieldId) -> bool {
    matches!(parent, FUNCTION_DECLARATION | METHOD_DECLARATION) && field == FIELD_BODY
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
        &is_go_cut,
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
        &is_go_cut,
        cut_spans,
        cut_tokens,
    )
}
