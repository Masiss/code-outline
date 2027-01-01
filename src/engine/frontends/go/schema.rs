//! Go subset language schema: node/field/token ids and projection contracts.

use crate::engine::schema::{
    Capabilities, FieldId, FieldSpec, LanguageSpec, NodeKindId, NodeKindSpec, ProjectionCutKind,
    ProjectionCutSpec, TokenKindId, TokenKindSpec,
};

pub const PROGRAM: NodeKindId = 1;
pub const ERROR: NodeKindId = 2;
pub const IDENTIFIER: NodeKindId = 3;
pub const PACKAGE_CLAUSE: NodeKindId = 4;
pub const IMPORT_DECLARATION: NodeKindId = 5;
pub const IMPORT_SPEC: NodeKindId = 6;
pub const FUNCTION_DECLARATION: NodeKindId = 7;
pub const METHOD_DECLARATION: NodeKindId = 8;
pub const PARAMETER: NodeKindId = 9;
pub const TYPE_DECLARATION: NodeKindId = 10;
pub const TYPE_SPEC: NodeKindId = 11;
pub const STRUCT_TYPE: NodeKindId = 12;
pub const INTERFACE_TYPE: NodeKindId = 13;
pub const FIELD_DECLARATION: NodeKindId = 14;
pub const METHOD_ELEM: NodeKindId = 15;
pub const VAR_DECLARATION: NodeKindId = 16;
pub const VAR_SPEC: NodeKindId = 17;
pub const CONST_DECLARATION: NodeKindId = 18;
pub const CONST_SPEC: NodeKindId = 19;
pub const BLOCK: NodeKindId = 20;
pub const EXPRESSION_STATEMENT: NodeKindId = 21;
pub const SHORT_VAR_DECLARATION: NodeKindId = 22;
pub const ASSIGNMENT_STATEMENT: NodeKindId = 23;
pub const INC_DEC_STATEMENT: NodeKindId = 24;
pub const RETURN_STATEMENT: NodeKindId = 25;
pub const IF_STATEMENT: NodeKindId = 26;
pub const FOR_STATEMENT: NodeKindId = 27;
pub const RANGE_CLAUSE: NodeKindId = 28;
pub const SWITCH_STATEMENT: NodeKindId = 29;
pub const EXPRESSION_CASE: NodeKindId = 30;
pub const DEFAULT_CASE: NodeKindId = 31;
pub const BREAK_STATEMENT: NodeKindId = 32;
pub const CONTINUE_STATEMENT: NodeKindId = 33;
pub const FALLTHROUGH_STATEMENT: NodeKindId = 34;
pub const GO_STATEMENT: NodeKindId = 35;
pub const DEFER_STATEMENT: NodeKindId = 36;
pub const CALL_EXPRESSION: NodeKindId = 37;
pub const SELECTOR_EXPRESSION: NodeKindId = 38;
pub const INDEX_EXPRESSION: NodeKindId = 39;
pub const COMPOSITE_LITERAL: NodeKindId = 40;
pub const KEYED_ELEMENT: NodeKindId = 41;
pub const BINARY_EXPRESSION: NodeKindId = 42;
pub const UNARY_EXPRESSION: NodeKindId = 43;
pub const PARENTHESIZED_EXPRESSION: NodeKindId = 44;
pub const NUMBER: NodeKindId = 45;
pub const STRING: NodeKindId = 46;
pub const RUNE: NodeKindId = 47;
pub const LITERAL: NodeKindId = 48;
pub const FUNCTION_TYPE: NodeKindId = 49;
pub const MAP_TYPE: NodeKindId = 50;
pub const SLICE_TYPE: NodeKindId = 51;
pub const POINTER_TYPE: NodeKindId = 52;
pub const ARRAY_TYPE: NodeKindId = 53;
pub const FUNCTION_LITERAL: NodeKindId = 54;
pub const OPAQUE_REGION: NodeKindId = 55;

pub const FIELD_NAME: FieldId = 1;
pub const FIELD_BODY: FieldId = 2;
pub const FIELD_PARAMETERS: FieldId = 3;
pub const FIELD_RECEIVER: FieldId = 4;
pub const FIELD_VALUE: FieldId = 5;
pub const FIELD_CONDITION: FieldId = 6;
pub const FIELD_ALTERNATIVE: FieldId = 7;
pub const FIELD_LEFT: FieldId = 8;
pub const FIELD_RIGHT: FieldId = 9;
pub const FIELD_OPERATOR: FieldId = 10;
pub const FIELD_FUNCTION: FieldId = 11;
pub const FIELD_ARGUMENTS: FieldId = 12;
pub const FIELD_OBJECT: FieldId = 13;
pub const FIELD_FIELD: FieldId = 14;
pub const FIELD_INDEX: FieldId = 15;
pub const FIELD_TYPE: FieldId = 16;
pub const FIELD_INIT: FieldId = 17;
pub const FIELD_POST: FieldId = 18;
pub const FIELD_KEY: FieldId = 19;
pub const FIELD_PATH: FieldId = 20;
pub const FIELD_ALIAS: FieldId = 21;
pub const FIELD_ITERABLE: FieldId = 22;
pub const FIELD_TARGET: FieldId = 23;
pub const FIELD_ELEMENTS: FieldId = 24;
pub const FIELD_RESULT: FieldId = 25;
pub const FIELD_LENGTH: FieldId = 26;

pub const TOK_IDENT: TokenKindId = 16;
pub const TOK_KEYWORD: TokenKindId = 17;
pub const TOK_NUMBER: TokenKindId = 18;
pub const TOK_STRING: TokenKindId = 19;
pub const TOK_RUNE: TokenKindId = 20;
pub const TOK_PUNCT: TokenKindId = 21;
pub const TOK_COMMENT: TokenKindId = 22;
pub const TOK_WHITESPACE: TokenKindId = 23;
pub const TOK_SEMI: TokenKindId = 24;

static NODE_KINDS: [NodeKindSpec; 55] = [
    NodeKindSpec {
        id: PROGRAM,
        name: std::borrow::Cow::Borrowed("program"),
    },
    NodeKindSpec {
        id: ERROR,
        name: std::borrow::Cow::Borrowed("error"),
    },
    NodeKindSpec {
        id: IDENTIFIER,
        name: std::borrow::Cow::Borrowed("identifier"),
    },
    NodeKindSpec {
        id: PACKAGE_CLAUSE,
        name: std::borrow::Cow::Borrowed("package_clause"),
    },
    NodeKindSpec {
        id: IMPORT_DECLARATION,
        name: std::borrow::Cow::Borrowed("import_declaration"),
    },
    NodeKindSpec {
        id: IMPORT_SPEC,
        name: std::borrow::Cow::Borrowed("import_spec"),
    },
    NodeKindSpec {
        id: FUNCTION_DECLARATION,
        name: std::borrow::Cow::Borrowed("function_declaration"),
    },
    NodeKindSpec {
        id: METHOD_DECLARATION,
        name: std::borrow::Cow::Borrowed("method_declaration"),
    },
    NodeKindSpec {
        id: PARAMETER,
        name: std::borrow::Cow::Borrowed("parameter"),
    },
    NodeKindSpec {
        id: TYPE_DECLARATION,
        name: std::borrow::Cow::Borrowed("type_declaration"),
    },
    NodeKindSpec {
        id: TYPE_SPEC,
        name: std::borrow::Cow::Borrowed("type_spec"),
    },
    NodeKindSpec {
        id: STRUCT_TYPE,
        name: std::borrow::Cow::Borrowed("struct_type"),
    },
    NodeKindSpec {
        id: INTERFACE_TYPE,
        name: std::borrow::Cow::Borrowed("interface_type"),
    },
    NodeKindSpec {
        id: FIELD_DECLARATION,
        name: std::borrow::Cow::Borrowed("field_declaration"),
    },
    NodeKindSpec {
        id: METHOD_ELEM,
        name: std::borrow::Cow::Borrowed("method_elem"),
    },
    NodeKindSpec {
        id: VAR_DECLARATION,
        name: std::borrow::Cow::Borrowed("var_declaration"),
    },
    NodeKindSpec {
        id: VAR_SPEC,
        name: std::borrow::Cow::Borrowed("var_spec"),
    },
    NodeKindSpec {
        id: CONST_DECLARATION,
        name: std::borrow::Cow::Borrowed("const_declaration"),
    },
    NodeKindSpec {
        id: CONST_SPEC,
        name: std::borrow::Cow::Borrowed("const_spec"),
    },
    NodeKindSpec {
        id: BLOCK,
        name: std::borrow::Cow::Borrowed("block"),
    },
    NodeKindSpec {
        id: EXPRESSION_STATEMENT,
        name: std::borrow::Cow::Borrowed("expression_statement"),
    },
    NodeKindSpec {
        id: SHORT_VAR_DECLARATION,
        name: std::borrow::Cow::Borrowed("short_var_declaration"),
    },
    NodeKindSpec {
        id: ASSIGNMENT_STATEMENT,
        name: std::borrow::Cow::Borrowed("assignment_statement"),
    },
    NodeKindSpec {
        id: INC_DEC_STATEMENT,
        name: std::borrow::Cow::Borrowed("inc_dec_statement"),
    },
    NodeKindSpec {
        id: RETURN_STATEMENT,
        name: std::borrow::Cow::Borrowed("return_statement"),
    },
    NodeKindSpec {
        id: IF_STATEMENT,
        name: std::borrow::Cow::Borrowed("if_statement"),
    },
    NodeKindSpec {
        id: FOR_STATEMENT,
        name: std::borrow::Cow::Borrowed("for_statement"),
    },
    NodeKindSpec {
        id: RANGE_CLAUSE,
        name: std::borrow::Cow::Borrowed("range_clause"),
    },
    NodeKindSpec {
        id: SWITCH_STATEMENT,
        name: std::borrow::Cow::Borrowed("switch_statement"),
    },
    NodeKindSpec {
        id: EXPRESSION_CASE,
        name: std::borrow::Cow::Borrowed("expression_case"),
    },
    NodeKindSpec {
        id: DEFAULT_CASE,
        name: std::borrow::Cow::Borrowed("default_case"),
    },
    NodeKindSpec {
        id: BREAK_STATEMENT,
        name: std::borrow::Cow::Borrowed("break_statement"),
    },
    NodeKindSpec {
        id: CONTINUE_STATEMENT,
        name: std::borrow::Cow::Borrowed("continue_statement"),
    },
    NodeKindSpec {
        id: FALLTHROUGH_STATEMENT,
        name: std::borrow::Cow::Borrowed("fallthrough_statement"),
    },
    NodeKindSpec {
        id: GO_STATEMENT,
        name: std::borrow::Cow::Borrowed("go_statement"),
    },
    NodeKindSpec {
        id: DEFER_STATEMENT,
        name: std::borrow::Cow::Borrowed("defer_statement"),
    },
    NodeKindSpec {
        id: CALL_EXPRESSION,
        name: std::borrow::Cow::Borrowed("call_expression"),
    },
    NodeKindSpec {
        id: SELECTOR_EXPRESSION,
        name: std::borrow::Cow::Borrowed("selector_expression"),
    },
    NodeKindSpec {
        id: INDEX_EXPRESSION,
        name: std::borrow::Cow::Borrowed("index_expression"),
    },
    NodeKindSpec {
        id: COMPOSITE_LITERAL,
        name: std::borrow::Cow::Borrowed("composite_literal"),
    },
    NodeKindSpec {
        id: KEYED_ELEMENT,
        name: std::borrow::Cow::Borrowed("keyed_element"),
    },
    NodeKindSpec {
        id: BINARY_EXPRESSION,
        name: std::borrow::Cow::Borrowed("binary_expression"),
    },
    NodeKindSpec {
        id: UNARY_EXPRESSION,
        name: std::borrow::Cow::Borrowed("unary_expression"),
    },
    NodeKindSpec {
        id: PARENTHESIZED_EXPRESSION,
        name: std::borrow::Cow::Borrowed("parenthesized_expression"),
    },
    NodeKindSpec {
        id: NUMBER,
        name: std::borrow::Cow::Borrowed("number"),
    },
    NodeKindSpec {
        id: STRING,
        name: std::borrow::Cow::Borrowed("string"),
    },
    NodeKindSpec {
        id: RUNE,
        name: std::borrow::Cow::Borrowed("rune"),
    },
    NodeKindSpec {
        id: LITERAL,
        name: std::borrow::Cow::Borrowed("literal"),
    },
    NodeKindSpec {
        id: FUNCTION_TYPE,
        name: std::borrow::Cow::Borrowed("function_type"),
    },
    NodeKindSpec {
        id: MAP_TYPE,
        name: std::borrow::Cow::Borrowed("map_type"),
    },
    NodeKindSpec {
        id: SLICE_TYPE,
        name: std::borrow::Cow::Borrowed("slice_type"),
    },
    NodeKindSpec {
        id: POINTER_TYPE,
        name: std::borrow::Cow::Borrowed("pointer_type"),
    },
    NodeKindSpec {
        id: ARRAY_TYPE,
        name: std::borrow::Cow::Borrowed("array_type"),
    },
    NodeKindSpec {
        id: FUNCTION_LITERAL,
        name: std::borrow::Cow::Borrowed("function_literal"),
    },
    NodeKindSpec {
        id: OPAQUE_REGION,
        name: std::borrow::Cow::Borrowed("opaque_region"),
    },
];

static FIELDS: [FieldSpec; 26] = [
    FieldSpec {
        id: FIELD_NAME,
        name: std::borrow::Cow::Borrowed("name"),
    },
    FieldSpec {
        id: FIELD_BODY,
        name: std::borrow::Cow::Borrowed("body"),
    },
    FieldSpec {
        id: FIELD_PARAMETERS,
        name: std::borrow::Cow::Borrowed("parameters"),
    },
    FieldSpec {
        id: FIELD_RECEIVER,
        name: std::borrow::Cow::Borrowed("receiver"),
    },
    FieldSpec {
        id: FIELD_VALUE,
        name: std::borrow::Cow::Borrowed("value"),
    },
    FieldSpec {
        id: FIELD_CONDITION,
        name: std::borrow::Cow::Borrowed("condition"),
    },
    FieldSpec {
        id: FIELD_ALTERNATIVE,
        name: std::borrow::Cow::Borrowed("alternative"),
    },
    FieldSpec {
        id: FIELD_LEFT,
        name: std::borrow::Cow::Borrowed("left"),
    },
    FieldSpec {
        id: FIELD_RIGHT,
        name: std::borrow::Cow::Borrowed("right"),
    },
    FieldSpec {
        id: FIELD_OPERATOR,
        name: std::borrow::Cow::Borrowed("operator"),
    },
    FieldSpec {
        id: FIELD_FUNCTION,
        name: std::borrow::Cow::Borrowed("function"),
    },
    FieldSpec {
        id: FIELD_ARGUMENTS,
        name: std::borrow::Cow::Borrowed("arguments"),
    },
    FieldSpec {
        id: FIELD_OBJECT,
        name: std::borrow::Cow::Borrowed("object"),
    },
    FieldSpec {
        id: FIELD_FIELD,
        name: std::borrow::Cow::Borrowed("field"),
    },
    FieldSpec {
        id: FIELD_INDEX,
        name: std::borrow::Cow::Borrowed("index"),
    },
    FieldSpec {
        id: FIELD_TYPE,
        name: std::borrow::Cow::Borrowed("type"),
    },
    FieldSpec {
        id: FIELD_INIT,
        name: std::borrow::Cow::Borrowed("init"),
    },
    FieldSpec {
        id: FIELD_POST,
        name: std::borrow::Cow::Borrowed("post"),
    },
    FieldSpec {
        id: FIELD_KEY,
        name: std::borrow::Cow::Borrowed("key"),
    },
    FieldSpec {
        id: FIELD_PATH,
        name: std::borrow::Cow::Borrowed("path"),
    },
    FieldSpec {
        id: FIELD_ALIAS,
        name: std::borrow::Cow::Borrowed("alias"),
    },
    FieldSpec {
        id: FIELD_ITERABLE,
        name: std::borrow::Cow::Borrowed("iterable"),
    },
    FieldSpec {
        id: FIELD_TARGET,
        name: std::borrow::Cow::Borrowed("target"),
    },
    FieldSpec {
        id: FIELD_ELEMENTS,
        name: std::borrow::Cow::Borrowed("elements"),
    },
    FieldSpec {
        id: FIELD_RESULT,
        name: std::borrow::Cow::Borrowed("result"),
    },
    FieldSpec {
        id: FIELD_LENGTH,
        name: std::borrow::Cow::Borrowed("length"),
    },
];

static TOKEN_KINDS: [TokenKindSpec; 9] = [
    TokenKindSpec {
        id: TOK_IDENT,
        name: std::borrow::Cow::Borrowed("ident"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_KEYWORD,
        name: std::borrow::Cow::Borrowed("keyword"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_NUMBER,
        name: std::borrow::Cow::Borrowed("number"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_STRING,
        name: std::borrow::Cow::Borrowed("string"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_RUNE,
        name: std::borrow::Cow::Borrowed("rune"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_PUNCT,
        name: std::borrow::Cow::Borrowed("punct"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_COMMENT,
        name: std::borrow::Cow::Borrowed("comment"),
        is_trivia: true,
    },
    TokenKindSpec {
        id: TOK_WHITESPACE,
        name: std::borrow::Cow::Borrowed("whitespace"),
        is_trivia: true,
    },
    TokenKindSpec {
        id: TOK_SEMI,
        name: std::borrow::Cow::Borrowed("semi"),
        is_trivia: false,
    },
];

static PROJECTION_CUTS: [ProjectionCutSpec; 1] = [ProjectionCutSpec {
    id: std::borrow::Cow::Borrowed("go.function_body"),
    kind: ProjectionCutKind::Defer,
    observable_summary: std::borrow::Cow::Borrowed(""),
    entry_context: std::borrow::Cow::Borrowed(
        "after function or method signature at opening brace",
    ),
    exit_context: std::borrow::Cow::Borrowed(
        "matching closing brace token consumed as opaque region",
    ),
    failure_behavior: std::borrow::Cow::Borrowed(
        "widen to full syntax when brace recovery is uncertain",
    ),
}];

pub static SPEC: LanguageSpec = LanguageSpec {
    id: std::borrow::Cow::Borrowed("go"),
    name: std::borrow::Cow::Borrowed("Go"),
    schema_version: 1,
    grammar_schema_version: 1,
    node_schema_version: 1,
    outline_projection_version: 1,
    facts_schema_version: 0,
    frontend_contract_version: 1,
    root_kind: PROGRAM,
    error_kind: ERROR,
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
        std::borrow::Cow::Borrowed("go_subset_grammar_only"),
        std::borrow::Cow::Borrowed("generics_not_in_subset"),
        std::borrow::Cow::Borrowed("channels_select_not_in_subset"),
    ]),
};
