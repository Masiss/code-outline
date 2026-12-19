//! Explicit selective Surface/Outline projection cuts for generated Python.
//!
//! Python layout is structural: `def` suites are declared `py.function_suite`
//! cuts and collapsed to opaque regions; `class` suites are declared
//! `py.class_suite` descend-selective cuts where member `def`/`class`
//! statements remain parsed while other class-body statements are dropped to
//! opaque trivia and every retained function suite is collapsed. Control-flow
//! suites are never cut (only nested def/class suites inside them are
//! projected). Language-specific indentation cut discovery lives here; token
//! range collapse and tree OPAQUE_REGION rewrite are shared with generated JS
//! in `engine::projection`.

use super::*;
use crate::engine::frontends::python::{
    FIELD_BODY, FUNCTION_DEFINITION, OPAQUE_REGION, TOK_WHITESPACE,
};
use crate::engine::projection::{
    collapse_token_ranges, project_cut_fields_pruned_with_token_ranges,
    project_cut_fields_with_token_ranges,
};
use crate::engine::schema::{FieldId, NodeKindId};
use crate::span::Span;

type ProjectionInput = (Vec<BoundInputToken>, Vec<(usize, usize)>);

pub(super) fn projected_input(
    source: &str,
    tokens: &[LosslessToken],
    cuts: &[(usize, usize)],
) -> Result<ProjectionInput, &'static str> {
    if cuts.is_empty() {
        return map_tokens_with(source, tokens)
            .map(|input| (input, Vec::new()))
            .map_err(|()| "generated_projection_token_mapping");
    }
    let collapsed = collapse_token_ranges(tokens, cuts, TOK_WHITESPACE);
    map_tokens_with(source, &collapsed)
        .map(|input| (input, cuts.to_vec()))
        .map_err(|()| "generated_projection_token_mapping")
}

fn is_function_body(parent: NodeKindId, field: FieldId) -> bool {
    parent == FUNCTION_DEFINITION && field == FIELD_BODY
}

pub(super) fn apply_projection(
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
        &is_function_body,
        cut_tokens,
    )
}

pub(super) fn apply_projection_pruned(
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
        &is_function_body,
        cut_spans,
        cut_tokens,
    )
}
