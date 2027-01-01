//! JAVA subset language schema: node/field/token ids and projection
//! contracts shared with the generated declaration-subset runtime.

use crate::engine::frontends::decl_common::TOKEN_KINDS;
use crate::engine::schema::{
    Capabilities, FieldId, FieldSpec, LanguageSpec, NodeKindId, NodeKindSpec, ProjectionCutKind,
    ProjectionCutSpec,
};

pub const JAVA_COMPILATION_UNIT: NodeKindId = 1;
pub const JAVA_ERROR: NodeKindId = 2;
pub const JAVA_GENERATED_STATEMENTS: NodeKindId = 3;
pub const JAVA_GENERATED_LIST: NodeKindId = 4;
pub const JAVA_BLOCK: NodeKindId = 5;
pub const JAVA_PARENTHESIZED_EXPRESSION: NodeKindId = 6;
pub const JAVA_ARRAY_EXPRESSION: NodeKindId = 7;
pub const JAVA_PACKAGE_DECLARATION: NodeKindId = 8;
pub const JAVA_IMPORT_DECLARATION: NodeKindId = 9;
pub const JAVA_CLASS_DECLARATION: NodeKindId = 10;
pub const JAVA_INTERFACE_DECLARATION: NodeKindId = 11;
pub const JAVA_ENUM_DECLARATION: NodeKindId = 12;
pub const JAVA_RECORD_DECLARATION: NodeKindId = 13;
pub const JAVA_METHOD_DECLARATION: NodeKindId = 14;
pub const JAVA_FIELD_DECLARATION: NodeKindId = 15;
pub const JAVA_OPAQUE_REGION: NodeKindId = 16;
pub const JAVA_MODULE_DECLARATION: NodeKindId = 41;

pub const JAVA_CAST_EXPRESSION: NodeKindId = 42;

pub const JAVA_GENERIC_ARGUMENTS: NodeKindId = 43;

pub const JAVA_LAMBDA_EXPRESSION: NodeKindId = 44;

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

static NODE_KINDS: [NodeKindSpec; 44] = [
    n(JAVA_COMPILATION_UNIT, "compilation_unit"),
    n(JAVA_ERROR, "error"),
    n(JAVA_GENERATED_STATEMENTS, "generated_statements"),
    n(JAVA_GENERATED_LIST, "generated_list"),
    n(JAVA_BLOCK, "block"),
    n(JAVA_PARENTHESIZED_EXPRESSION, "parenthesized_expression"),
    n(JAVA_ARRAY_EXPRESSION, "array_expression"),
    n(JAVA_PACKAGE_DECLARATION, "package_declaration"),
    n(JAVA_IMPORT_DECLARATION, "import_declaration"),
    n(JAVA_CLASS_DECLARATION, "class_declaration"),
    n(JAVA_INTERFACE_DECLARATION, "interface_declaration"),
    n(JAVA_ENUM_DECLARATION, "enum_declaration"),
    n(JAVA_RECORD_DECLARATION, "record_declaration"),
    n(JAVA_METHOD_DECLARATION, "method_declaration"),
    n(JAVA_FIELD_DECLARATION, "field_declaration"),
    n(JAVA_OPAQUE_REGION, "opaque_region"),
    n(17, "if_statement"),
    n(18, "while_statement"),
    n(19, "for_statement"),
    n(20, "return_statement"),
    n(21, "throw_statement"),
    n(22, "break_statement"),
    n(23, "continue_statement"),
    n(24, "expression_statement"),
    n(25, "local_declaration"),
    n(26, "binary_expression"),
    n(27, "assignment_expression"),
    n(28, "unary_expression"),
    n(29, "call_expression"),
    n(30, "member_expression"),
    n(31, "index_expression"),
    n(32, "conditional_expression"),
    n(33, "identifier"),
    n(34, "number"),
    n(35, "string"),
    n(36, "do_statement"),
    n(37, "switch_statement"),
    n(38, "case_clause"),
    n(39, "try_statement"),
    n(40, "catch_clause"),
    n(JAVA_MODULE_DECLARATION, "module_declaration"),
    n(JAVA_CAST_EXPRESSION, "cast_expression"),
    n(JAVA_GENERIC_ARGUMENTS, "generic_arguments"),
    n(JAVA_LAMBDA_EXPRESSION, "lambda_expression"),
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
    id: std::borrow::Cow::Borrowed("java.function_body"),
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
    id: std::borrow::Cow::Borrowed("java"),
    name: std::borrow::Cow::Borrowed("java subset"),
    schema_version: 1,
    grammar_schema_version: 1,
    node_schema_version: 1,
    outline_projection_version: 1,
    facts_schema_version: 0,
    frontend_contract_version: 1,
    root_kind: JAVA_COMPILATION_UNIT,
    error_kind: JAVA_ERROR,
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
        std::borrow::Cow::Borrowed("java_subset_grammar_only"),
        std::borrow::Cow::Borrowed("full_expression_semantics_not_in_subset"),
        std::borrow::Cow::Borrowed("annotations_modifiers_are_explicit_trivia"),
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
