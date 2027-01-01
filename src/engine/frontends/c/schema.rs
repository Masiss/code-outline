//! C subset language schema: node/field/token ids and projection
//! contracts shared with the generated declaration-subset runtime.

use crate::engine::frontends::decl_common::TOKEN_KINDS;
use crate::engine::schema::{
    Capabilities, FieldId, FieldSpec, LanguageSpec, NodeKindId, NodeKindSpec, ProjectionCutKind,
    ProjectionCutSpec,
};

pub const C_TRANSLATION_UNIT: NodeKindId = 1;
pub const C_ERROR: NodeKindId = 2;
pub const C_GENERATED_STATEMENTS: NodeKindId = 3;
pub const C_GENERATED_LIST: NodeKindId = 4;
pub const C_BLOCK: NodeKindId = 5;
pub const C_PARENTHESIZED_EXPRESSION: NodeKindId = 6;
pub const C_ARRAY_EXPRESSION: NodeKindId = 7;
pub const C_STRUCT_SPECIFIER: NodeKindId = 8;
pub const C_UNION_SPECIFIER: NodeKindId = 9;
pub const C_ENUM_SPECIFIER: NodeKindId = 10;
pub const C_FUNCTION_DEFINITION: NodeKindId = 11;
pub const C_FUNCTION_DECLARATION: NodeKindId = 12;
pub const C_DECLARATION: NodeKindId = 13;
pub const C_OPAQUE_REGION: NodeKindId = 14;

pub const C_CAST_EXPRESSION: NodeKindId = 39;

pub const FIELD_NAME: FieldId = 1;
pub const FIELD_TYPE: FieldId = 2;
pub const FIELD_BODY: FieldId = 3;
pub const FIELD_VALUE: FieldId = 4;
pub const FIELD_PARAMETERS: FieldId = 5;
pub const FIELD_PATH: FieldId = 6;

pub use crate::engine::frontends::decl_common::{
    TOK_CHAR, TOK_COMMENT, TOK_DIRECTIVE, TOK_IDENT, TOK_KEYWORD, TOK_MODIFIER, TOK_NUMBER,
    TOK_PUNCT, TOK_STRING, TOK_WHITESPACE,
};

static NODE_KINDS: [NodeKindSpec; 39] = [
    n(C_TRANSLATION_UNIT, "translation_unit"),
    n(C_ERROR, "error"),
    n(C_GENERATED_STATEMENTS, "generated_statements"),
    n(C_GENERATED_LIST, "generated_list"),
    n(C_BLOCK, "block"),
    n(C_PARENTHESIZED_EXPRESSION, "parenthesized_expression"),
    n(C_ARRAY_EXPRESSION, "array_expression"),
    n(C_STRUCT_SPECIFIER, "struct_specifier"),
    n(C_UNION_SPECIFIER, "union_specifier"),
    n(C_ENUM_SPECIFIER, "enum_specifier"),
    n(C_FUNCTION_DEFINITION, "function_definition"),
    n(C_FUNCTION_DECLARATION, "function_declaration"),
    n(C_DECLARATION, "declaration"),
    n(C_OPAQUE_REGION, "opaque_region"),
    n(15, "if_statement"),
    n(16, "while_statement"),
    n(17, "for_statement"),
    n(18, "return_statement"),
    n(19, "throw_statement"),
    n(20, "break_statement"),
    n(21, "continue_statement"),
    n(22, "expression_statement"),
    n(23, "local_declaration"),
    n(24, "binary_expression"),
    n(25, "assignment_expression"),
    n(26, "unary_expression"),
    n(27, "call_expression"),
    n(28, "member_expression"),
    n(29, "index_expression"),
    n(30, "conditional_expression"),
    n(31, "identifier"),
    n(32, "number"),
    n(33, "string"),
    n(34, "do_statement"),
    n(35, "switch_statement"),
    n(36, "case_clause"),
    n(37, "try_statement"),
    n(38, "catch_clause"),
    n(C_CAST_EXPRESSION, "cast_expression"),
];

static FIELDS: [FieldSpec; 6] = [
    f(FIELD_NAME, "name"),
    f(FIELD_TYPE, "type"),
    f(FIELD_BODY, "body"),
    f(FIELD_VALUE, "value"),
    f(FIELD_PARAMETERS, "parameters"),
    f(FIELD_PATH, "path"),
];

static PROJECTION_CUTS: [ProjectionCutSpec; 1] = [ProjectionCutSpec {
    id: std::borrow::Cow::Borrowed("c.function_body"),
    kind: ProjectionCutKind::Defer,
    observable_summary: std::borrow::Cow::Borrowed(""),
    entry_context: std::borrow::Cow::Borrowed("after function/method signature at opening brace"),
    exit_context: std::borrow::Cow::Borrowed(
        "matching closing brace token consumed as opaque region",
    ),
    failure_behavior: std::borrow::Cow::Borrowed(
        "widen to full syntax when brace recovery is uncertain",
    ),
}];

pub static SPEC: LanguageSpec = LanguageSpec {
    id: std::borrow::Cow::Borrowed("c"),
    name: std::borrow::Cow::Borrowed("c subset"),
    schema_version: 1,
    grammar_schema_version: 1,
    node_schema_version: 1,
    outline_projection_version: 1,
    facts_schema_version: 0,
    frontend_contract_version: 1,
    root_kind: C_TRANSLATION_UNIT,
    error_kind: C_ERROR,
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
    unsupported: std::borrow::Cow::Borrowed(&[
        std::borrow::Cow::Borrowed("c_subset_grammar_only"),
        std::borrow::Cow::Borrowed("full_expression_semantics_not_in_subset"),
        std::borrow::Cow::Borrowed("preprocessor_conditionals_not_in_subset"),
        std::borrow::Cow::Borrowed("typedef_names_modeled_as_declarations_not_type_nodes"),
    ]),
};

const fn n(id: NodeKindId, name: &'static str) -> NodeKindSpec {
    NodeKindSpec {
        id,
        name: std::borrow::Cow::Borrowed(name),
    }
}
const fn f(id: FieldId, name: &'static str) -> FieldSpec {
    FieldSpec {
        id,
        name: std::borrow::Cow::Borrowed(name),
    }
}
