//! Rust subset language schema: node/field/token ids and projection contracts.

use crate::engine::schema::{
    Capabilities, FieldId, FieldSpec, LanguageSpec, NodeKindId, NodeKindSpec, ProjectionCutKind,
    ProjectionCutSpec, TokenKindId, TokenKindSpec,
};

pub const RUST_PROGRAM: NodeKindId = 1;
pub const RUST_ERROR: NodeKindId = 2;
pub const RUST_GENERATED_STATEMENTS: NodeKindId = 3;
pub const RUST_MACRO_INVOCATION: NodeKindId = 4;
pub const RUST_USE_DECLARATION: NodeKindId = 5;
pub const RUST_SCOPED_USE_LIST: NodeKindId = 6;
pub const RUST_USE_LIST: NodeKindId = 7;
pub const RUST_MOD_ITEM: NodeKindId = 8;
pub const RUST_FUNCTION_ITEM: NodeKindId = 9;
pub const RUST_GENERIC_PARAMETERS: NodeKindId = 10;
pub const RUST_GENERATED_LIST: NodeKindId = 11;
pub const RUST_TYPE_PARAMETER: NodeKindId = 12;
pub const RUST_LIFETIME: NodeKindId = 13;
pub const RUST_CONST_PARAMETER: NodeKindId = 14;
pub const RUST_TYPE_BOUNDS: NodeKindId = 15;
pub const RUST_GENERATED_BOUNDS: NodeKindId = 16;
pub const RUST_DYN_TYPE: NodeKindId = 17;
pub const RUST_PARAMETERS: NodeKindId = 18;
pub const RUST_SELF_PARAMETER: NodeKindId = 19;
pub const RUST_PARAMETER: NodeKindId = 20;
pub const RUST_RETURN_TYPE: NodeKindId = 21;
pub const RUST_WHERE_CLAUSE: NodeKindId = 22;
pub const RUST_GENERATED_PREDICATES: NodeKindId = 23;
pub const RUST_WHERE_PREDICATE: NodeKindId = 24;
pub const RUST_STRUCT_ITEM: NodeKindId = 25;
pub const RUST_GENERATED_FIELDS: NodeKindId = 26;
pub const RUST_FIELD_DECLARATION: NodeKindId = 27;
pub const RUST_ENUM_ITEM: NodeKindId = 28;
pub const RUST_ENUM_VARIANT: NodeKindId = 29;
pub const RUST_TRAIT_ITEM: NodeKindId = 30;
pub const RUST_FUNCTION_SIGNATURE: NodeKindId = 31;
pub const RUST_TYPE_ITEM: NodeKindId = 32;
pub const RUST_IMPL_ITEM: NodeKindId = 33;
pub const RUST_CONST_ITEM: NodeKindId = 34;
pub const RUST_STATIC_ITEM: NodeKindId = 35;
pub const RUST_EXTERN_BLOCK: NodeKindId = 36;
pub const RUST_BLOCK: NodeKindId = 37;
pub const RUST_LET_DECLARATION: NodeKindId = 38;
pub const RUST_REFERENCE_PATTERN: NodeKindId = 39;
pub const RUST_TUPLE_PATTERN: NodeKindId = 40;
pub const RUST_NUMBER: NodeKindId = 41;
pub const RUST_STRING: NodeKindId = 42;
pub const RUST_TUPLE_STRUCT_PATTERN: NodeKindId = 43;
pub const RUST_STRUCT_PATTERN: NodeKindId = 44;
pub const RUST_OR_PATTERN: NodeKindId = 45;
pub const RUST_RETURN_EXPRESSION: NodeKindId = 46;
pub const RUST_BREAK_EXPRESSION: NodeKindId = 47;
pub const RUST_CONTINUE_EXPRESSION: NodeKindId = 48;
pub const RUST_EXPRESSION_STATEMENT: NodeKindId = 49;
pub const RUST_IF_EXPRESSION: NodeKindId = 50;
pub const RUST_GENERATED_ELSE: NodeKindId = 51;
pub const RUST_WHILE_EXPRESSION: NodeKindId = 52;
pub const RUST_FOR_EXPRESSION: NodeKindId = 53;
pub const RUST_LOOP_EXPRESSION: NodeKindId = 54;
pub const RUST_MATCH_EXPRESSION: NodeKindId = 55;
pub const RUST_GENERATED_ARMS: NodeKindId = 56;
pub const RUST_MATCH_ARM: NodeKindId = 57;
pub const RUST_GENERATED_GUARD: NodeKindId = 58;
pub const RUST_ASSIGNMENT_EXPRESSION: NodeKindId = 59;
pub const RUST_RANGE_EXPRESSION: NodeKindId = 60;
pub const RUST_BINARY_EXPRESSION: NodeKindId = 61;
pub const RUST_UNARY_EXPRESSION: NodeKindId = 62;
pub const RUST_REFERENCE_EXPRESSION: NodeKindId = 63;
pub const RUST_CALL_EXPRESSION: NodeKindId = 64;
pub const RUST_FIELD_EXPRESSION: NodeKindId = 65;
pub const RUST_METHOD_CALL_EXPRESSION: NodeKindId = 66;
pub const RUST_AWAIT_EXPRESSION: NodeKindId = 67;
pub const RUST_INDEX_EXPRESSION: NodeKindId = 68;
pub const RUST_TRY_EXPRESSION: NodeKindId = 69;
pub const RUST_TYPE_CAST: NodeKindId = 70;
pub const RUST_ARGUMENTS: NodeKindId = 71;
pub const RUST_CHAR: NodeKindId = 72;
pub const RUST_LITERAL: NodeKindId = 73;
pub const RUST_IDENTIFIER: NodeKindId = 74;
pub const RUST_STRUCT_EXPRESSION: NodeKindId = 75;
pub const RUST_TUPLE_EXPRESSION: NodeKindId = 76;
pub const RUST_ARRAY_EXPRESSION: NodeKindId = 77;
pub const RUST_CLOSURE_EXPRESSION: NodeKindId = 78;
pub const RUST_FIELD_INITIALIZER: NodeKindId = 79;
pub const RUST_SPREAD_ELEMENT: NodeKindId = 80;
pub const RUST_REFERENCE_TYPE: NodeKindId = 81;
pub const RUST_POINTER_TYPE: NodeKindId = 82;
pub const RUST_SLICE_TYPE: NodeKindId = 83;
pub const RUST_ARRAY_TYPE: NodeKindId = 84;
pub const RUST_TUPLE_TYPE: NodeKindId = 85;
pub const RUST_NEVER_TYPE: NodeKindId = 86;
pub const RUST_SCOPED_IDENTIFIER: NodeKindId = 87;
pub const RUST_GENERIC_ARGUMENTS: NodeKindId = 88;
pub const RUST_OPAQUE_REGION: NodeKindId = 89;

pub const FIELD_VALUE: FieldId = 1;
pub const FIELD_PATH: FieldId = 2;
pub const FIELD_ALIAS: FieldId = 3;
pub const FIELD_NAME: FieldId = 4;
pub const FIELD_BODY: FieldId = 5;
pub const FIELD_GENERICS: FieldId = 6;
pub const FIELD_PARAMETERS: FieldId = 7;
pub const FIELD_RESULT: FieldId = 8;
pub const FIELD_TYPE: FieldId = 9;
pub const FIELD_PREDICATES: FieldId = 10;
pub const FIELD_FIELDS: FieldId = 11;
pub const FIELD_PATTERN: FieldId = 12;
pub const FIELD_LEFT: FieldId = 13;
pub const FIELD_RIGHT: FieldId = 14;
pub const FIELD_LABEL: FieldId = 15;
pub const FIELD_CONDITION: FieldId = 16;
pub const FIELD_CONSEQUENT: FieldId = 17;
pub const FIELD_ALTERNATIVE: FieldId = 18;
pub const FIELD_ITERABLE: FieldId = 19;
pub const FIELD_OPERATOR: FieldId = 20;
pub const FIELD_FUNCTION: FieldId = 21;
pub const FIELD_ARGUMENTS: FieldId = 22;
pub const FIELD_FIELD: FieldId = 23;
pub const FIELD_INDEX: FieldId = 24;
pub const FIELD_LENGTH: FieldId = 25;
pub const FIELD_IDENTIFIER: FieldId = 26;

pub const TOK_IDENT: TokenKindId = 16;
pub const TOK_KEYWORD: TokenKindId = 17;
pub const TOK_NUMBER: TokenKindId = 18;
pub const TOK_STRING: TokenKindId = 19;
pub const TOK_CHAR: TokenKindId = 20;
pub const TOK_LIFETIME: TokenKindId = 21;
pub const TOK_PUNCT: TokenKindId = 22;
pub const TOK_MACRO: TokenKindId = 23;
pub const TOK_ATTRIBUTE: TokenKindId = 24;
pub const TOK_MODIFIER: TokenKindId = 25;
pub const TOK_COMMENT: TokenKindId = 26;
pub const TOK_WHITESPACE: TokenKindId = 27;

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

static NODE_KINDS: [NodeKindSpec; 89] = [
    n(RUST_PROGRAM, "program"),
    n(RUST_ERROR, "error"),
    n(RUST_GENERATED_STATEMENTS, "generated_statements"),
    n(RUST_MACRO_INVOCATION, "macro_invocation"),
    n(RUST_USE_DECLARATION, "use_declaration"),
    n(RUST_SCOPED_USE_LIST, "scoped_use_list"),
    n(RUST_USE_LIST, "use_list"),
    n(RUST_MOD_ITEM, "mod_item"),
    n(RUST_FUNCTION_ITEM, "function_item"),
    n(RUST_GENERIC_PARAMETERS, "generic_parameters"),
    n(RUST_GENERATED_LIST, "generated_list"),
    n(RUST_TYPE_PARAMETER, "type_parameter"),
    n(RUST_LIFETIME, "lifetime"),
    n(RUST_CONST_PARAMETER, "const_parameter"),
    n(RUST_TYPE_BOUNDS, "type_bounds"),
    n(RUST_GENERATED_BOUNDS, "generated_bounds"),
    n(RUST_DYN_TYPE, "dyn_type"),
    n(RUST_PARAMETERS, "parameters"),
    n(RUST_SELF_PARAMETER, "self_parameter"),
    n(RUST_PARAMETER, "parameter"),
    n(RUST_RETURN_TYPE, "return_type"),
    n(RUST_WHERE_CLAUSE, "where_clause"),
    n(RUST_GENERATED_PREDICATES, "generated_predicates"),
    n(RUST_WHERE_PREDICATE, "where_predicate"),
    n(RUST_STRUCT_ITEM, "struct_item"),
    n(RUST_GENERATED_FIELDS, "generated_fields"),
    n(RUST_FIELD_DECLARATION, "field_declaration"),
    n(RUST_ENUM_ITEM, "enum_item"),
    n(RUST_ENUM_VARIANT, "enum_variant"),
    n(RUST_TRAIT_ITEM, "trait_item"),
    n(RUST_FUNCTION_SIGNATURE, "function_signature"),
    n(RUST_TYPE_ITEM, "type_item"),
    n(RUST_IMPL_ITEM, "impl_item"),
    n(RUST_CONST_ITEM, "const_item"),
    n(RUST_STATIC_ITEM, "static_item"),
    n(RUST_EXTERN_BLOCK, "extern_block"),
    n(RUST_BLOCK, "block"),
    n(RUST_LET_DECLARATION, "let_declaration"),
    n(RUST_REFERENCE_PATTERN, "reference_pattern"),
    n(RUST_TUPLE_PATTERN, "tuple_pattern"),
    n(RUST_NUMBER, "number"),
    n(RUST_STRING, "string"),
    n(RUST_TUPLE_STRUCT_PATTERN, "tuple_struct_pattern"),
    n(RUST_STRUCT_PATTERN, "struct_pattern"),
    n(RUST_OR_PATTERN, "or_pattern"),
    n(RUST_RETURN_EXPRESSION, "return_expression"),
    n(RUST_BREAK_EXPRESSION, "break_expression"),
    n(RUST_CONTINUE_EXPRESSION, "continue_expression"),
    n(RUST_EXPRESSION_STATEMENT, "expression_statement"),
    n(RUST_IF_EXPRESSION, "if_expression"),
    n(RUST_GENERATED_ELSE, "generated_else"),
    n(RUST_WHILE_EXPRESSION, "while_expression"),
    n(RUST_FOR_EXPRESSION, "for_expression"),
    n(RUST_LOOP_EXPRESSION, "loop_expression"),
    n(RUST_MATCH_EXPRESSION, "match_expression"),
    n(RUST_GENERATED_ARMS, "generated_arms"),
    n(RUST_MATCH_ARM, "match_arm"),
    n(RUST_GENERATED_GUARD, "generated_guard"),
    n(RUST_ASSIGNMENT_EXPRESSION, "assignment_expression"),
    n(RUST_RANGE_EXPRESSION, "range_expression"),
    n(RUST_BINARY_EXPRESSION, "binary_expression"),
    n(RUST_UNARY_EXPRESSION, "unary_expression"),
    n(RUST_REFERENCE_EXPRESSION, "reference_expression"),
    n(RUST_CALL_EXPRESSION, "call_expression"),
    n(RUST_FIELD_EXPRESSION, "field_expression"),
    n(RUST_METHOD_CALL_EXPRESSION, "method_call_expression"),
    n(RUST_AWAIT_EXPRESSION, "await_expression"),
    n(RUST_INDEX_EXPRESSION, "index_expression"),
    n(RUST_TRY_EXPRESSION, "try_expression"),
    n(RUST_TYPE_CAST, "type_cast"),
    n(RUST_ARGUMENTS, "arguments"),
    n(RUST_CHAR, "char"),
    n(RUST_LITERAL, "literal"),
    n(RUST_IDENTIFIER, "identifier"),
    n(RUST_STRUCT_EXPRESSION, "struct_expression"),
    n(RUST_TUPLE_EXPRESSION, "tuple_expression"),
    n(RUST_ARRAY_EXPRESSION, "array_expression"),
    n(RUST_CLOSURE_EXPRESSION, "closure_expression"),
    n(RUST_FIELD_INITIALIZER, "field_initializer"),
    n(RUST_SPREAD_ELEMENT, "spread_element"),
    n(RUST_REFERENCE_TYPE, "reference_type"),
    n(RUST_POINTER_TYPE, "pointer_type"),
    n(RUST_SLICE_TYPE, "slice_type"),
    n(RUST_ARRAY_TYPE, "array_type"),
    n(RUST_TUPLE_TYPE, "tuple_type"),
    n(RUST_NEVER_TYPE, "never_type"),
    n(RUST_SCOPED_IDENTIFIER, "scoped_identifier"),
    n(RUST_GENERIC_ARGUMENTS, "generic_arguments"),
    n(RUST_OPAQUE_REGION, "opaque_region"),
];

static FIELDS: [FieldSpec; 26] = [
    f(FIELD_VALUE, "value"),
    f(FIELD_PATH, "path"),
    f(FIELD_ALIAS, "alias"),
    f(FIELD_NAME, "name"),
    f(FIELD_BODY, "body"),
    f(FIELD_GENERICS, "generics"),
    f(FIELD_PARAMETERS, "parameters"),
    f(FIELD_RESULT, "result"),
    f(FIELD_TYPE, "type"),
    f(FIELD_PREDICATES, "predicates"),
    f(FIELD_FIELDS, "fields"),
    f(FIELD_PATTERN, "pattern"),
    f(FIELD_LEFT, "left"),
    f(FIELD_RIGHT, "right"),
    f(FIELD_LABEL, "label"),
    f(FIELD_CONDITION, "condition"),
    f(FIELD_CONSEQUENT, "consequent"),
    f(FIELD_ALTERNATIVE, "alternative"),
    f(FIELD_ITERABLE, "iterable"),
    f(FIELD_OPERATOR, "operator"),
    f(FIELD_FUNCTION, "function"),
    f(FIELD_ARGUMENTS, "arguments"),
    f(FIELD_FIELD, "field"),
    f(FIELD_INDEX, "index"),
    f(FIELD_LENGTH, "length"),
    f(FIELD_IDENTIFIER, "identifier"),
];

static TOKEN_KINDS: [TokenKindSpec; 12] = [
    t(TOK_IDENT, "ident", false),
    t(TOK_KEYWORD, "keyword", false),
    t(TOK_NUMBER, "number", false),
    t(TOK_STRING, "string", false),
    t(TOK_CHAR, "char", false),
    t(TOK_LIFETIME, "lifetime", false),
    t(TOK_PUNCT, "punct", false),
    t(TOK_MACRO, "macro", false),
    t(TOK_ATTRIBUTE, "attribute", true),
    t(TOK_MODIFIER, "modifier", true),
    t(TOK_COMMENT, "comment", true),
    t(TOK_WHITESPACE, "whitespace", true),
];

static PROJECTION_CUTS: [ProjectionCutSpec; 1] = [ProjectionCutSpec {
    id: std::borrow::Cow::Borrowed("rust.function_body"),
    kind: ProjectionCutKind::Defer,
    observable_summary: std::borrow::Cow::Borrowed(""),
    entry_context: std::borrow::Cow::Borrowed("after function/item signature at opening brace"),
    exit_context: std::borrow::Cow::Borrowed(
        "matching closing brace token consumed as opaque region",
    ),
    failure_behavior: std::borrow::Cow::Borrowed(
        "widen to full syntax when brace recovery is uncertain",
    ),
}];

pub static SPEC: LanguageSpec = LanguageSpec {
    id: std::borrow::Cow::Borrowed("rust"),
    name: std::borrow::Cow::Borrowed("Rust subset"),
    schema_version: 1,
    grammar_schema_version: 1,
    node_schema_version: 1,
    outline_projection_version: 1,
    facts_schema_version: 0,
    frontend_contract_version: 1,
    root_kind: RUST_PROGRAM,
    error_kind: RUST_ERROR,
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
        std::borrow::Cow::Borrowed("rust_subset_grammar_only"),
        std::borrow::Cow::Borrowed("full_macro_expansion_not_in_subset"),
        std::borrow::Cow::Borrowed("trait_associated_items_partial_not_in_subset"),
    ]),
};
