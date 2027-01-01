//! CPP subset language schema: node/field/token ids and projection
//! contracts shared with the generated declaration-subset runtime.

use crate::engine::frontends::decl_common::TOKEN_KINDS;
use crate::engine::schema::{
    Capabilities, FieldId, FieldSpec, LanguageSpec, NodeKindId, NodeKindSpec, ProjectionCutKind,
    ProjectionCutSpec,
};

pub const CPP_TRANSLATION_UNIT: NodeKindId = 1;
pub const CPP_ERROR: NodeKindId = 2;
pub const CPP_GENERATED_STATEMENTS: NodeKindId = 3;
pub const CPP_GENERATED_LIST: NodeKindId = 4;
pub const CPP_BLOCK: NodeKindId = 5;
pub const CPP_PARENTHESIZED_EXPRESSION: NodeKindId = 6;
pub const CPP_ARRAY_EXPRESSION: NodeKindId = 7;
pub const CPP_STRUCT_SPECIFIER: NodeKindId = 8;
pub const CPP_UNION_SPECIFIER: NodeKindId = 9;
pub const CPP_ENUM_SPECIFIER: NodeKindId = 10;
pub const CPP_CLASS_SPECIFIER: NodeKindId = 11;
pub const CPP_NAMESPACE_DEFINITION: NodeKindId = 12;
pub const CPP_TEMPLATE_DECLARATION: NodeKindId = 13;
pub const CPP_USING_DECLARATION: NodeKindId = 14;
pub const CPP_ACCESS_SPECIFIER: NodeKindId = 15;
pub const CPP_FUNCTION_DEFINITION: NodeKindId = 16;
pub const CPP_FUNCTION_DECLARATION: NodeKindId = 17;
pub const CPP_DECLARATION: NodeKindId = 18;
pub const CPP_OPAQUE_REGION: NodeKindId = 19;

pub const CPP_CAST_EXPRESSION: NodeKindId = 44;

pub const CPP_GENERIC_ARGUMENTS: NodeKindId = 45;

pub const CPP_LAMBDA_EXPRESSION: NodeKindId = 46;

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

static NODE_KINDS: [NodeKindSpec; 46] = [
    n(CPP_TRANSLATION_UNIT, "translation_unit"),
    n(CPP_ERROR, "error"),
    n(CPP_GENERATED_STATEMENTS, "generated_statements"),
    n(CPP_GENERATED_LIST, "generated_list"),
    n(CPP_BLOCK, "block"),
    n(CPP_PARENTHESIZED_EXPRESSION, "parenthesized_expression"),
    n(CPP_ARRAY_EXPRESSION, "array_expression"),
    n(CPP_STRUCT_SPECIFIER, "struct_specifier"),
    n(CPP_UNION_SPECIFIER, "union_specifier"),
    n(CPP_ENUM_SPECIFIER, "enum_specifier"),
    n(CPP_CLASS_SPECIFIER, "class_specifier"),
    n(CPP_NAMESPACE_DEFINITION, "namespace_definition"),
    n(CPP_TEMPLATE_DECLARATION, "template_declaration"),
    n(CPP_USING_DECLARATION, "using_declaration"),
    n(CPP_ACCESS_SPECIFIER, "access_specifier"),
    n(CPP_FUNCTION_DEFINITION, "function_definition"),
    n(CPP_FUNCTION_DECLARATION, "function_declaration"),
    n(CPP_DECLARATION, "declaration"),
    n(CPP_OPAQUE_REGION, "opaque_region"),
    n(20, "if_statement"),
    n(21, "while_statement"),
    n(22, "for_statement"),
    n(23, "return_statement"),
    n(24, "throw_statement"),
    n(25, "break_statement"),
    n(26, "continue_statement"),
    n(27, "expression_statement"),
    n(28, "local_declaration"),
    n(29, "binary_expression"),
    n(30, "assignment_expression"),
    n(31, "unary_expression"),
    n(32, "call_expression"),
    n(33, "member_expression"),
    n(34, "index_expression"),
    n(35, "conditional_expression"),
    n(36, "identifier"),
    n(37, "number"),
    n(38, "string"),
    n(39, "do_statement"),
    n(40, "switch_statement"),
    n(41, "case_clause"),
    n(42, "try_statement"),
    n(43, "catch_clause"),
    n(CPP_CAST_EXPRESSION, "cast_expression"),
    n(CPP_GENERIC_ARGUMENTS, "generic_arguments"),
    n(CPP_LAMBDA_EXPRESSION, "lambda_expression"),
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
    id: std::borrow::Cow::Borrowed("cpp.function_body"),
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
    id: std::borrow::Cow::Borrowed("cpp"),
    name: std::borrow::Cow::Borrowed("cpp subset"),
    schema_version: 1,
    grammar_schema_version: 1,
    node_schema_version: 1,
    outline_projection_version: 1,
    facts_schema_version: 0,
    frontend_contract_version: 1,
    root_kind: CPP_TRANSLATION_UNIT,
    error_kind: CPP_ERROR,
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
        std::borrow::Cow::Borrowed("cpp_subset_grammar_only"),
        std::borrow::Cow::Borrowed("full_template_semantics_not_in_subset"),
        std::borrow::Cow::Borrowed("preprocessor_conditionals_not_in_subset"),
        std::borrow::Cow::Borrowed("operator_overload_and_macro_semantics_out_of_scope"),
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
