//! C# subset language schema: node/field/token ids and projection contracts.

use crate::engine::schema::{
    Capabilities, FieldId, FieldSpec, LanguageSpec, NodeKindId, NodeKindSpec, ProjectionCutKind,
    ProjectionCutSpec, TokenKindId, TokenKindSpec,
};

pub const CSHARP_PROGRAM: NodeKindId = 1;
pub const CSHARP_ERROR: NodeKindId = 2;
pub const CSHARP_GENERATED_STATEMENTS: NodeKindId = 3;
pub const CSHARP_GENERATED_LIST: NodeKindId = 4;
pub const CSHARP_BLOCK: NodeKindId = 5;
pub const CSHARP_PARENTHESIZED_EXPRESSION: NodeKindId = 6;
pub const CSHARP_ARRAY_EXPRESSION: NodeKindId = 7;
pub const CSHARP_USING_DIRECTIVE: NodeKindId = 8;
pub const CSHARP_NAMESPACE_DECLARATION: NodeKindId = 9;
pub const CSHARP_CLASS_DECLARATION: NodeKindId = 10;
pub const CSHARP_STRUCT_DECLARATION: NodeKindId = 11;
pub const CSHARP_INTERFACE_DECLARATION: NodeKindId = 12;
pub const CSHARP_ENUM_DECLARATION: NodeKindId = 13;
pub const CSHARP_RECORD_DECLARATION: NodeKindId = 14;
pub const CSHARP_DELEGATE_DECLARATION: NodeKindId = 15;
pub const CSHARP_METHOD_DECLARATION: NodeKindId = 16;
pub const CSHARP_PROPERTY_DECLARATION: NodeKindId = 17;
pub const CSHARP_FIELD_DECLARATION: NodeKindId = 18;
pub const CSHARP_OPAQUE_REGION: NodeKindId = 19;

pub const TOK_IDENT: TokenKindId = 16;
pub const TOK_KEYWORD: TokenKindId = 17;
pub const TOK_NUMBER: TokenKindId = 18;
pub const TOK_STRING: TokenKindId = 19;
pub const TOK_CHAR: TokenKindId = 20;
pub const TOK_PUNCT: TokenKindId = 21;
pub const TOK_ATTRIBUTE: TokenKindId = 22;
pub const TOK_DIRECTIVE: TokenKindId = 23;
pub const TOK_COMMENT: TokenKindId = 24;
pub const TOK_WHITESPACE: TokenKindId = 25;
pub const TOK_MODIFIER: TokenKindId = 26;

pub const CSHARP_CAST_EXPRESSION: NodeKindId = 44;

pub const CSHARP_GENERIC_ARGUMENTS: NodeKindId = 45;

pub const CSHARP_LAMBDA_EXPRESSION: NodeKindId = 46;

pub const FIELD_NAME: FieldId = 1;
pub const FIELD_TYPE: FieldId = 2;
pub const FIELD_BODY: FieldId = 3;
pub const FIELD_VALUE: FieldId = 4;
pub const FIELD_PARAMETERS: FieldId = 5;
pub const FIELD_PATH: FieldId = 6;

static NODE_KINDS: [NodeKindSpec; 46] = [
    n(CSHARP_PROGRAM, "program"),
    n(CSHARP_ERROR, "error"),
    n(CSHARP_GENERATED_STATEMENTS, "generated_statements"),
    n(CSHARP_GENERATED_LIST, "generated_list"),
    n(CSHARP_BLOCK, "block"),
    n(CSHARP_PARENTHESIZED_EXPRESSION, "parenthesized_expression"),
    n(CSHARP_ARRAY_EXPRESSION, "array_expression"),
    n(CSHARP_USING_DIRECTIVE, "using_directive"),
    n(CSHARP_NAMESPACE_DECLARATION, "namespace_declaration"),
    n(CSHARP_CLASS_DECLARATION, "class_declaration"),
    n(CSHARP_STRUCT_DECLARATION, "struct_declaration"),
    n(CSHARP_INTERFACE_DECLARATION, "interface_declaration"),
    n(CSHARP_ENUM_DECLARATION, "enum_declaration"),
    n(CSHARP_RECORD_DECLARATION, "record_declaration"),
    n(CSHARP_DELEGATE_DECLARATION, "delegate_declaration"),
    n(CSHARP_METHOD_DECLARATION, "method_declaration"),
    n(CSHARP_PROPERTY_DECLARATION, "property_declaration"),
    n(CSHARP_FIELD_DECLARATION, "field_declaration"),
    n(CSHARP_OPAQUE_REGION, "opaque_region"),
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
    n(CSHARP_CAST_EXPRESSION, "cast_expression"),
    n(CSHARP_GENERIC_ARGUMENTS, "generic_arguments"),
    n(CSHARP_LAMBDA_EXPRESSION, "lambda_expression"),
];

static FIELDS: [FieldSpec; 6] = [
    f(FIELD_NAME, "name"),
    f(FIELD_TYPE, "type"),
    f(FIELD_BODY, "body"),
    f(FIELD_VALUE, "value"),
    f(FIELD_PARAMETERS, "parameters"),
    f(FIELD_PATH, "path"),
];

static TOKEN_KINDS: [TokenKindSpec; 11] = [
    t(TOK_IDENT, "ident", false),
    t(TOK_KEYWORD, "keyword", false),
    t(TOK_NUMBER, "number", false),
    t(TOK_STRING, "string", false),
    t(TOK_CHAR, "char", false),
    t(TOK_PUNCT, "punct", false),
    t(TOK_ATTRIBUTE, "attribute", true),
    t(TOK_DIRECTIVE, "directive", true),
    t(TOK_COMMENT, "comment", true),
    t(TOK_WHITESPACE, "whitespace", true),
    t(TOK_MODIFIER, "modifier", true),
];

static PROJECTION_CUTS: [ProjectionCutSpec; 1] = [ProjectionCutSpec {
    id: std::borrow::Cow::Borrowed("csharp.method_body"),
    kind: ProjectionCutKind::Defer,
    observable_summary: std::borrow::Cow::Borrowed(""),
    entry_context: std::borrow::Cow::Borrowed(
        "after method/constructor/accessor signature at opening brace",
    ),
    exit_context: std::borrow::Cow::Borrowed(
        "matching closing brace token consumed as opaque region",
    ),
    failure_behavior: std::borrow::Cow::Borrowed(
        "widen to full syntax when brace recovery is uncertain",
    ),
}];

pub static SPEC: LanguageSpec = LanguageSpec {
    id: std::borrow::Cow::Borrowed("csharp"),
    name: std::borrow::Cow::Borrowed("C# subset"),
    schema_version: 1,
    grammar_schema_version: 1,
    node_schema_version: 1,
    outline_projection_version: 1,
    facts_schema_version: 0,
    frontend_contract_version: 1,
    root_kind: CSHARP_PROGRAM,
    error_kind: CSHARP_ERROR,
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
        std::borrow::Cow::Borrowed("csharp_subset_grammar_only"),
        std::borrow::Cow::Borrowed("full_expression_semantics_not_in_subset"),
        std::borrow::Cow::Borrowed("preprocessor_conditionals_not_in_subset"),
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
const fn t(id: TokenKindId, name: &'static str, is_trivia: bool) -> TokenKindSpec {
    TokenKindSpec {
        id,
        name: std::borrow::Cow::Borrowed(name),
        is_trivia,
    }
}
