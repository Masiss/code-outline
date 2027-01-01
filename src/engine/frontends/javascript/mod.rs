//! JavaScript/TypeScript frontend over the canonical JS/TS scanner: lossless
//! tokenization, a sectioned full-syntax CST, and conservative recovery.

use crate::engine::budget::ParseBudget;
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind};
use crate::engine::events::{EventBuffer, event_buffer_to_green};
use crate::engine::frontend::{Frontend, ItemParse};
use crate::engine::frontends::common::BuiltNode;

mod core;
mod core_balanced;
pub(super) mod declarations;
mod declarations_classes;
mod declarations_nested;
mod declarations_stream;
mod declarations_types;
mod frontend;
#[cfg(feature = "grammar-dev")]
pub mod generated;
mod lexer;
pub(crate) mod outline_projection;
mod parser;
mod types;
use crate::engine::lex::{LexedSource, LosslessToken};
use crate::engine::parser_support::{GreenTrivia, PooledChildren, TokenCursor};
use crate::engine::schema::{
    Capabilities, FieldId, FieldSpec, LanguageSpec, NodeFlags, NodeKindId, NodeKindSpec,
    ProjectionCutKind, ProjectionCutSpec, TokenFlags, TokenKindId, TokenKindSpec,
};
use crate::engine::tree::{GreenChild, GreenNode, GreenToken};
use crate::span::Span;

// Node kinds
pub const PROGRAM: NodeKindId = 1;
pub const ERROR: NodeKindId = 2;
pub const IDENTIFIER: NodeKindId = 3;
pub const FUNCTION_DECLARATION: NodeKindId = 4;
pub const CLASS_DECLARATION: NodeKindId = 5;
pub const METHOD_DEFINITION: NodeKindId = 6;
pub const VARIABLE_DECLARATION: NodeKindId = 7;
pub const VARIABLE_DECLARATOR: NodeKindId = 8;
pub const IMPORT_STATEMENT: NodeKindId = 9;
pub const EXPORT_STATEMENT: NodeKindId = 10;
pub const EXPRESSION_STATEMENT: NodeKindId = 11;
pub const STATEMENT_BLOCK: NodeKindId = 12;
pub const FORMAL_PARAMETERS: NodeKindId = 13;
pub const RETURN_STATEMENT: NodeKindId = 14;
pub const THROW_STATEMENT: NodeKindId = 15;
pub const IF_STATEMENT: NodeKindId = 16;
pub const FOR_STATEMENT: NodeKindId = 17;
pub const WHILE_STATEMENT: NodeKindId = 18;
pub const SWITCH_STATEMENT: NodeKindId = 19;
pub const TRY_STATEMENT: NodeKindId = 20;
pub const CALL_EXPRESSION: NodeKindId = 21;
pub const MEMBER_EXPRESSION: NodeKindId = 22;
pub const BINARY_EXPRESSION: NodeKindId = 23;
pub const UNARY_EXPRESSION: NodeKindId = 24;
pub const ASSIGNMENT_EXPRESSION: NodeKindId = 25;
pub const ARROW_FUNCTION: NodeKindId = 26;
pub const OBJECT: NodeKindId = 27;
pub const ARRAY: NodeKindId = 28;
pub const PARENTHESIZED_EXPRESSION: NodeKindId = 29;
pub const STRING: NodeKindId = 30;
pub const NUMBER: NodeKindId = 31;
pub const CLASS_BODY: NodeKindId = 32;
pub const FIELD_DEFINITION: NodeKindId = 33;
pub const INTERFACE_DECLARATION: NodeKindId = 34;
pub const TYPE_ALIAS_DECLARATION: NodeKindId = 35;
pub const ENUM_DECLARATION: NodeKindId = 36;
pub const NAMESPACE_DECLARATION: NodeKindId = 37;
pub const JSX_ELEMENT: NodeKindId = 38;
pub const TEMPLATE_LITERAL: NodeKindId = 39;
pub const REGEX: NodeKindId = 40;
pub const OBJECT_PATTERN: NodeKindId = 41;
pub const ARRAY_PATTERN: NodeKindId = 42;
pub const SUBSCRIPT_EXPRESSION: NodeKindId = 43;
pub const CONDITIONAL_EXPRESSION: NodeKindId = 44;
pub const UPDATE_EXPRESSION: NodeKindId = 45;
pub const FUNCTION_EXPRESSION: NodeKindId = 46;
pub const CLASS_EXPRESSION: NodeKindId = 47;
pub const SPREAD_ELEMENT: NodeKindId = 48;
pub const PROPERTY: NodeKindId = 49;
pub const ARGUMENTS: NodeKindId = 50;
pub const FOR_HEADER: NodeKindId = 51;
pub const DECORATOR: NodeKindId = 52;
pub const LITERAL: NodeKindId = 53;
pub const TYPE_ANNOTATION: NodeKindId = 54;
pub const TYPE_PARAMETERS: NodeKindId = 55;
pub const DO_STATEMENT: NodeKindId = 56;
pub const LABELED_STATEMENT: NodeKindId = 57;
pub const NEW_EXPRESSION: NodeKindId = 58;
pub const DECORATED_DECLARATION: NodeKindId = 59;
pub const OPAQUE_REGION: NodeKindId = 60;
pub const YIELD_EXPRESSION: NodeKindId = 61;
// Grammar-package manifests currently use node ids through 90.
pub const TYPE_LITERAL: NodeKindId = 91;
pub const JSX_OPENING_ELEMENT: NodeKindId = JSX_ELEMENT;
pub const JSX_CLOSING_ELEMENT: NodeKindId = JSX_ELEMENT;
pub const JSX_ATTRIBUTE: NodeKindId = PROPERTY;
pub const JSX_TEXT: NodeKindId = LITERAL;
pub const JSX_EXPRESSION_CONTAINER: NodeKindId = PARENTHESIZED_EXPRESSION;

// Fields
pub const FIELD_NAME: FieldId = 1;
pub const FIELD_BODY: FieldId = 2;
pub const FIELD_PARAMETERS: FieldId = 3;
pub const FIELD_CALLEE: FieldId = 4;
pub const FIELD_PROPERTY: FieldId = 5;
pub const FIELD_LEFT: FieldId = 6;
pub const FIELD_RIGHT: FieldId = 7;
pub const FIELD_OPERATOR: FieldId = 8;
pub const FIELD_OBJECT: FieldId = 9;
pub const FIELD_ARGUMENTS: FieldId = 10;
pub const FIELD_VALUE: FieldId = 11;
pub const FIELD_SOURCE: FieldId = 12;
pub const FIELD_CONDITION: FieldId = 13;
pub const FIELD_CONSEQUENT: FieldId = 14;
pub const FIELD_ALTERNATIVE: FieldId = 15;
pub const FIELD_SUPERCLASS: FieldId = 16;
pub const FIELD_DECORATOR: FieldId = 17;
pub const FIELD_INDEX: FieldId = 18;
pub const FIELD_KEY: FieldId = 19;
pub const FIELD_TYPE: FieldId = 20;
pub const FIELD_HANDLER: FieldId = 21;
pub const FIELD_FINALIZER: FieldId = 22;

// Token kinds
pub const TOK_IDENT: TokenKindId = 16;
pub const TOK_NUMBER: TokenKindId = 17;
pub const TOK_STRING: TokenKindId = 18;
pub const TOK_TEMPLATE: TokenKindId = 19;
pub const TOK_REGEX: TokenKindId = 20;
pub const TOK_JSX: TokenKindId = 21;
pub const TOK_PUNCT: TokenKindId = 22;
pub const TOK_COMMENT: TokenKindId = 23;
pub const TOK_DOC_COMMENT: TokenKindId = 24;
pub const TOK_WHITESPACE: TokenKindId = 25;

static JS_NODE_KINDS: [NodeKindSpec; 62] = [
    NodeKindSpec {
        id: PROGRAM,
        name: "program",
    },
    NodeKindSpec {
        id: ERROR,
        name: "error",
    },
    NodeKindSpec {
        id: IDENTIFIER,
        name: "identifier",
    },
    NodeKindSpec {
        id: FUNCTION_DECLARATION,
        name: "function_declaration",
    },
    NodeKindSpec {
        id: CLASS_DECLARATION,
        name: "class_declaration",
    },
    NodeKindSpec {
        id: METHOD_DEFINITION,
        name: "method_definition",
    },
    NodeKindSpec {
        id: VARIABLE_DECLARATION,
        name: "variable_declaration",
    },
    NodeKindSpec {
        id: VARIABLE_DECLARATOR,
        name: "variable_declarator",
    },
    NodeKindSpec {
        id: IMPORT_STATEMENT,
        name: "import_statement",
    },
    NodeKindSpec {
        id: EXPORT_STATEMENT,
        name: "export_statement",
    },
    NodeKindSpec {
        id: EXPRESSION_STATEMENT,
        name: "expression_statement",
    },
    NodeKindSpec {
        id: STATEMENT_BLOCK,
        name: "statement_block",
    },
    NodeKindSpec {
        id: FORMAL_PARAMETERS,
        name: "formal_parameters",
    },
    NodeKindSpec {
        id: RETURN_STATEMENT,
        name: "return_statement",
    },
    NodeKindSpec {
        id: THROW_STATEMENT,
        name: "throw_statement",
    },
    NodeKindSpec {
        id: IF_STATEMENT,
        name: "if_statement",
    },
    NodeKindSpec {
        id: FOR_STATEMENT,
        name: "for_statement",
    },
    NodeKindSpec {
        id: WHILE_STATEMENT,
        name: "while_statement",
    },
    NodeKindSpec {
        id: SWITCH_STATEMENT,
        name: "switch_statement",
    },
    NodeKindSpec {
        id: TRY_STATEMENT,
        name: "try_statement",
    },
    NodeKindSpec {
        id: CALL_EXPRESSION,
        name: "call_expression",
    },
    NodeKindSpec {
        id: MEMBER_EXPRESSION,
        name: "member_expression",
    },
    NodeKindSpec {
        id: BINARY_EXPRESSION,
        name: "binary_expression",
    },
    NodeKindSpec {
        id: UNARY_EXPRESSION,
        name: "unary_expression",
    },
    NodeKindSpec {
        id: ASSIGNMENT_EXPRESSION,
        name: "assignment_expression",
    },
    NodeKindSpec {
        id: ARROW_FUNCTION,
        name: "arrow_function",
    },
    NodeKindSpec {
        id: OBJECT,
        name: "object",
    },
    NodeKindSpec {
        id: ARRAY,
        name: "array",
    },
    NodeKindSpec {
        id: PARENTHESIZED_EXPRESSION,
        name: "parenthesized_expression",
    },
    NodeKindSpec {
        id: STRING,
        name: "string",
    },
    NodeKindSpec {
        id: NUMBER,
        name: "number",
    },
    NodeKindSpec {
        id: CLASS_BODY,
        name: "class_body",
    },
    NodeKindSpec {
        id: FIELD_DEFINITION,
        name: "field_definition",
    },
    NodeKindSpec {
        id: INTERFACE_DECLARATION,
        name: "interface_declaration",
    },
    NodeKindSpec {
        id: TYPE_ALIAS_DECLARATION,
        name: "type_alias_declaration",
    },
    NodeKindSpec {
        id: ENUM_DECLARATION,
        name: "enum_declaration",
    },
    NodeKindSpec {
        id: NAMESPACE_DECLARATION,
        name: "namespace_declaration",
    },
    NodeKindSpec {
        id: JSX_ELEMENT,
        name: "jsx_element",
    },
    NodeKindSpec {
        id: TEMPLATE_LITERAL,
        name: "template_literal",
    },
    NodeKindSpec {
        id: REGEX,
        name: "regex",
    },
    NodeKindSpec {
        id: OBJECT_PATTERN,
        name: "object_pattern",
    },
    NodeKindSpec {
        id: ARRAY_PATTERN,
        name: "array_pattern",
    },
    NodeKindSpec {
        id: SUBSCRIPT_EXPRESSION,
        name: "subscript_expression",
    },
    NodeKindSpec {
        id: CONDITIONAL_EXPRESSION,
        name: "conditional_expression",
    },
    NodeKindSpec {
        id: UPDATE_EXPRESSION,
        name: "update_expression",
    },
    NodeKindSpec {
        id: FUNCTION_EXPRESSION,
        name: "function_expression",
    },
    NodeKindSpec {
        id: CLASS_EXPRESSION,
        name: "class_expression",
    },
    NodeKindSpec {
        id: SPREAD_ELEMENT,
        name: "spread_element",
    },
    NodeKindSpec {
        id: PROPERTY,
        name: "property",
    },
    NodeKindSpec {
        id: ARGUMENTS,
        name: "arguments",
    },
    NodeKindSpec {
        id: FOR_HEADER,
        name: "for_header",
    },
    NodeKindSpec {
        id: DECORATOR,
        name: "decorator",
    },
    NodeKindSpec {
        id: LITERAL,
        name: "literal",
    },
    NodeKindSpec {
        id: TYPE_ANNOTATION,
        name: "type_annotation",
    },
    NodeKindSpec {
        id: TYPE_PARAMETERS,
        name: "type_parameters",
    },
    NodeKindSpec {
        id: DO_STATEMENT,
        name: "do_statement",
    },
    NodeKindSpec {
        id: LABELED_STATEMENT,
        name: "labeled_statement",
    },
    NodeKindSpec {
        id: NEW_EXPRESSION,
        name: "new_expression",
    },
    NodeKindSpec {
        id: DECORATED_DECLARATION,
        name: "decorated_declaration",
    },
    NodeKindSpec {
        id: OPAQUE_REGION,
        name: "opaque_region",
    },
    NodeKindSpec {
        id: YIELD_EXPRESSION,
        name: "yield_expression",
    },
    NodeKindSpec {
        id: TYPE_LITERAL,
        name: "type_literal",
    },
];

static JS_FIELDS: [FieldSpec; 22] = [
    FieldSpec {
        id: FIELD_NAME,
        name: "name",
    },
    FieldSpec {
        id: FIELD_BODY,
        name: "body",
    },
    FieldSpec {
        id: FIELD_PARAMETERS,
        name: "parameters",
    },
    FieldSpec {
        id: FIELD_CALLEE,
        name: "callee",
    },
    FieldSpec {
        id: FIELD_PROPERTY,
        name: "property",
    },
    FieldSpec {
        id: FIELD_LEFT,
        name: "left",
    },
    FieldSpec {
        id: FIELD_RIGHT,
        name: "right",
    },
    FieldSpec {
        id: FIELD_OPERATOR,
        name: "operator",
    },
    FieldSpec {
        id: FIELD_OBJECT,
        name: "object",
    },
    FieldSpec {
        id: FIELD_ARGUMENTS,
        name: "arguments",
    },
    FieldSpec {
        id: FIELD_VALUE,
        name: "value",
    },
    FieldSpec {
        id: FIELD_SOURCE,
        name: "source",
    },
    FieldSpec {
        id: FIELD_CONDITION,
        name: "condition",
    },
    FieldSpec {
        id: FIELD_CONSEQUENT,
        name: "consequent",
    },
    FieldSpec {
        id: FIELD_ALTERNATIVE,
        name: "alternative",
    },
    FieldSpec {
        id: FIELD_SUPERCLASS,
        name: "superclass",
    },
    FieldSpec {
        id: FIELD_DECORATOR,
        name: "decorator",
    },
    FieldSpec {
        id: FIELD_INDEX,
        name: "index",
    },
    FieldSpec {
        id: FIELD_KEY,
        name: "key",
    },
    FieldSpec {
        id: FIELD_TYPE,
        name: "type",
    },
    FieldSpec {
        id: FIELD_HANDLER,
        name: "handler",
    },
    FieldSpec {
        id: FIELD_FINALIZER,
        name: "finalizer",
    },
];

static JS_TOKENS: [TokenKindSpec; 10] = [
    TokenKindSpec {
        id: TOK_IDENT,
        name: "ident",
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_NUMBER,
        name: "number",
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_STRING,
        name: "string",
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_TEMPLATE,
        name: "template",
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_REGEX,
        name: "regex",
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_JSX,
        name: "jsx",
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_PUNCT,
        name: "punct",
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_COMMENT,
        name: "comment",
        is_trivia: true,
    },
    TokenKindSpec {
        id: TOK_DOC_COMMENT,
        name: "doc_comment",
        is_trivia: true,
    },
    TokenKindSpec {
        id: TOK_WHITESPACE,
        name: "whitespace",
        is_trivia: true,
    },
];

static JS_PROJECTION_CUTS: [ProjectionCutSpec; 2] = [
    ProjectionCutSpec {
        id: "js.function_body",
        kind: ProjectionCutKind::Defer,
        observable_summary: "",
        entry_context: "after function/method signature at opening brace",
        exit_context: "matching closing brace token consumed; opaque region",
        failure_behavior: "widen to full syntax when delimiter recovery is uncertain",
    },
    ProjectionCutSpec {
        id: "js.class_body",
        kind: ProjectionCutKind::DescendSelective,
        observable_summary: "class members and signatures recognized; method bodies opaque",
        entry_context: "after class heritage clause at opening brace",
        exit_context: "matching closing brace token consumed",
        failure_behavior: "widen to full syntax parse for the enclosing item",
    },
];

static JS_SPEC: LanguageSpec = LanguageSpec {
    id: "javascript",
    name: "JavaScript",
    schema_version: 1,
    grammar_schema_version: 1,
    node_schema_version: 2,
    outline_projection_version: 1,
    facts_schema_version: 1,
    frontend_contract_version: 1,
    root_kind: PROGRAM,
    error_kind: ERROR,
    node_kinds: &JS_NODE_KINDS,
    fields: &JS_FIELDS,
    token_kinds: &JS_TOKENS,
    projection_cuts: &JS_PROJECTION_CUTS,
    capabilities: Capabilities {
        full_syntax: true,
        surface_syntax: true,
        incremental: true,
        queries: true,
        recovery: true,
        outline_projection: true,
        facts_projection: false,
    },
    unsupported: &[
        "jsx_internal_syntax",
        "template_component_syntax",
        "full_ts_type_system",
    ],
};

static TS_SPEC: LanguageSpec = LanguageSpec {
    id: "typescript",
    name: "TypeScript",
    schema_version: 1,
    grammar_schema_version: 1,
    node_schema_version: 2,
    outline_projection_version: 1,
    facts_schema_version: 1,
    frontend_contract_version: 1,
    root_kind: PROGRAM,
    error_kind: ERROR,
    node_kinds: &JS_NODE_KINDS,
    fields: &JS_FIELDS,
    token_kinds: &JS_TOKENS,
    projection_cuts: &JS_PROJECTION_CUTS,
    capabilities: Capabilities {
        full_syntax: true,
        surface_syntax: true,
        incremental: true,
        queries: true,
        recovery: true,
        outline_projection: true,
        facts_projection: false,
    },
    unsupported: &[
        "jsx_internal_syntax",
        "template_component_syntax",
        "full_ts_type_system",
    ],
};

pub struct JsFrontend {
    spec: &'static LanguageSpec,
    _typescript: bool,
}

static JS_FRONTEND: JsFrontend = JsFrontend {
    spec: &JS_SPEC,
    _typescript: false,
};
static TS_FRONTEND: JsFrontend = JsFrontend {
    spec: &TS_SPEC,
    _typescript: true,
};

#[must_use]
pub fn frontend() -> &'static dyn Frontend {
    &JS_FRONTEND
}

#[must_use]
pub fn typescript_frontend() -> &'static dyn Frontend {
    &TS_FRONTEND
}

fn has_line_break(text: &str) -> bool {
    text.bytes().any(|byte| matches!(byte, b'\n' | b'\r'))
}
