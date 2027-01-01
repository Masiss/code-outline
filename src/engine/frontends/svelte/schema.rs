//! Svelte component document-level schema over shared mixed-language token kinds.

use crate::engine::frontends::component::tokens::TOKEN_KINDS;
use crate::engine::schema::{
    Capabilities, FieldSpec, LanguageSpec, NodeKindId, NodeKindSpec, ProjectionCutKind,
    ProjectionCutSpec,
};

pub const SVELTE_DOCUMENT: NodeKindId = 1;

static NODE_KINDS: [NodeKindSpec; 5] = [
    n(1, "svelte_document"),
    n(2, "error"),
    n(3, "template_element"),
    n(4, "script_element"),
    n(5, "style_element"),
];

static FIELDS: [FieldSpec; 0] = [];

static PROJECTION_CUTS: [ProjectionCutSpec; 1] = [ProjectionCutSpec {
    id: std::borrow::Cow::Borrowed("svelte.embedded_body"),
    kind: ProjectionCutKind::Defer,
    observable_summary: std::borrow::Cow::Borrowed(""),
    entry_context: std::borrow::Cow::Borrowed(
        "after a script/style open tag at embedded payload start",
    ),
    exit_context: std::borrow::Cow::Borrowed("before the matching close tag token"),
    failure_behavior: std::borrow::Cow::Borrowed(
        "mark embedded payload opaque in Surface/Outline with explicit region descriptor",
    ),
}];

pub static SPEC: LanguageSpec = LanguageSpec {
    id: std::borrow::Cow::Borrowed("svelte"),
    name: std::borrow::Cow::Borrowed("Svelte component"),
    schema_version: 1,
    grammar_schema_version: 1,
    node_schema_version: 1,
    outline_projection_version: 1,
    facts_schema_version: 0,
    frontend_contract_version: 1,
    root_kind: SVELTE_DOCUMENT,
    error_kind: 2,
    node_kinds: std::borrow::Cow::Borrowed(&NODE_KINDS),
    fields: std::borrow::Cow::Borrowed(&FIELDS),
    token_kinds: std::borrow::Cow::Borrowed(&TOKEN_KINDS),
    projection_cuts: std::borrow::Cow::Borrowed(&PROJECTION_CUTS),
    capabilities: Capabilities {
        full_syntax: true,
        surface_syntax: true,
        incremental: true,
        queries: true,
        recovery: true,
        outline_projection: true,
        facts_projection: false,
    },
    unsupported: std::borrow::Cow::Borrowed(&[std::borrow::Cow::Borrowed(
        "embedded_script_languages_limited_to_javascript_and_typescript",
    )]),
};

const fn n(id: NodeKindId, name: &'static str) -> NodeKindSpec {
    NodeKindSpec {
        id,
        name: std::borrow::Cow::Borrowed(name),
    }
}
