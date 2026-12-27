//! Python frontend: lossless tokenizer with indentation tokens and a
//! sectioned recursive-descent CST/expression parser.

use crate::engine::budget::ParseBudget;
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind};
use crate::engine::events::{EventBuffer, event_buffer_to_green};
use crate::engine::frontend::{Frontend, ItemParse};
use crate::engine::frontends::common::BuiltNode;

mod core;
mod declarations;
#[cfg(feature = "grammar-dev")]
pub mod generated;
mod lexer;
mod parser;
mod strings;

use crate::engine::lex::{LexedSource, LosslessToken};
use crate::engine::parser_support::{GreenTrivia, PooledChildren, TokenCursor};
use crate::engine::schema::{
    Capabilities, FieldId, FieldSpec, LanguageSpec, NodeFlags, NodeKindId, NodeKindSpec,
    ProjectionCutKind, ProjectionCutSpec, TokenFlags, TokenKindId, TokenKindSpec,
};
use crate::engine::tree::{GreenChild, GreenNode, GreenToken};
use crate::span::Span;

// Nodes
pub const MODULE: NodeKindId = 1;
pub const ERROR: NodeKindId = 2;
pub const IDENTIFIER: NodeKindId = 3;
pub const FUNCTION_DEFINITION: NodeKindId = 4;
pub const CLASS_DEFINITION: NodeKindId = 5;
pub const DECORATED_DEFINITION: NodeKindId = 6;
pub const DECORATOR: NodeKindId = 7;
pub const PARAMETERS: NodeKindId = 8;
pub const BLOCK: NodeKindId = 9;
pub const IMPORT_STATEMENT: NodeKindId = 10;
pub const IMPORT_FROM_STATEMENT: NodeKindId = 11;
pub const ASSIGNMENT: NodeKindId = 12;
pub const AUGMENTED_ASSIGNMENT: NodeKindId = 13;
pub const EXPRESSION_STATEMENT: NodeKindId = 14;
pub const RETURN_STATEMENT: NodeKindId = 15;
pub const RAISE_STATEMENT: NodeKindId = 16;
pub const IF_STATEMENT: NodeKindId = 17;
pub const FOR_STATEMENT: NodeKindId = 18;
pub const WHILE_STATEMENT: NodeKindId = 19;
pub const WITH_STATEMENT: NodeKindId = 20;
pub const TRY_STATEMENT: NodeKindId = 21;
pub const EXCEPT_CLAUSE: NodeKindId = 22;
pub const ELSE_CLAUSE: NodeKindId = 23;
pub const FINALLY_CLAUSE: NodeKindId = 24;
pub const CALL: NodeKindId = 25;
pub const ATTRIBUTE: NodeKindId = 26;
pub const SUBSCRIPT: NodeKindId = 27;
pub const BINARY_OPERATOR: NodeKindId = 28;
pub const UNARY_OPERATOR: NodeKindId = 29;
pub const LAMBDA: NodeKindId = 30;
pub const LIST: NodeKindId = 31;
pub const TUPLE: NodeKindId = 32;
pub const DICTIONARY: NodeKindId = 33;
pub const SET: NodeKindId = 34;
pub const PARENTHESIZED_EXPRESSION: NodeKindId = 35;
pub const STRING: NodeKindId = 36;
pub const NUMBER: NodeKindId = 37;
pub const LITERAL: NodeKindId = 38;
pub const COMPREHENSION_CLAUSE: NodeKindId = 39;
pub const LIST_COMPREHENSION: NodeKindId = 40;
pub const DICTIONARY_COMPREHENSION: NodeKindId = 41;
pub const GENERATOR_EXPRESSION: NodeKindId = 42;
pub const CONDITIONAL_EXPRESSION: NodeKindId = 43;
pub const AWAIT_EXPRESSION: NodeKindId = 44;
pub const ASSIGNMENT_EXPRESSION: NodeKindId = 45;
pub const KEYWORD_ARGUMENT: NodeKindId = 46;
pub const SLICE: NodeKindId = 47;
pub const TYPE_ANNOTATION: NodeKindId = 48;
pub const SIMPLE_STATEMENT: NodeKindId = 49;
pub const MATCH_STATEMENT: NodeKindId = 50;
pub const CASE_CLAUSE: NodeKindId = 51;
pub const PARAMETER: NodeKindId = 52;
pub const UNION_TYPE: NodeKindId = 53;
pub const PAIR: NodeKindId = 54;
pub const OPAQUE_REGION: NodeKindId = 55;

// Fields
pub const FIELD_NAME: FieldId = 1;
pub const FIELD_BODY: FieldId = 2;
pub const FIELD_PARAMETERS: FieldId = 3;
pub const FIELD_BASES: FieldId = 4;
pub const FIELD_VALUE: FieldId = 5;
pub const FIELD_TARGET: FieldId = 6;
pub const FIELD_LEFT: FieldId = 7;
pub const FIELD_RIGHT: FieldId = 8;
pub const FIELD_OPERATOR: FieldId = 9;
pub const FIELD_FUNCTION: FieldId = 10;
pub const FIELD_ARGUMENTS: FieldId = 11;
pub const FIELD_OBJECT: FieldId = 12;
pub const FIELD_ATTRIBUTE: FieldId = 13;
pub const FIELD_INDEX: FieldId = 14;
pub const FIELD_CONDITION: FieldId = 15;
pub const FIELD_CONSEQUENT: FieldId = 16;
pub const FIELD_ALTERNATIVE: FieldId = 17;
pub const FIELD_ITERABLE: FieldId = 18;
pub const FIELD_DECORATOR: FieldId = 19;
pub const FIELD_ALIAS: FieldId = 20;
pub const FIELD_SOURCE: FieldId = 21;
pub const FIELD_KEY: FieldId = 22;
pub const FIELD_TYPE: FieldId = 23;

// Tokens
pub const TOK_IDENT: TokenKindId = 16;
pub const TOK_KEYWORD: TokenKindId = 17;
pub const TOK_NUMBER: TokenKindId = 18;
pub const TOK_STRING: TokenKindId = 19;
pub const TOK_PUNCT: TokenKindId = 20;
pub const TOK_COMMENT: TokenKindId = 21;
pub const TOK_WHITESPACE: TokenKindId = 22;
pub const TOK_INDENT: TokenKindId = 23;
pub const TOK_DEDENT: TokenKindId = 24;

static PY_NODE_KINDS: [NodeKindSpec; 55] = [
    NodeKindSpec {
        id: MODULE,
        name: "module",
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
        id: FUNCTION_DEFINITION,
        name: "function_definition",
    },
    NodeKindSpec {
        id: CLASS_DEFINITION,
        name: "class_definition",
    },
    NodeKindSpec {
        id: DECORATED_DEFINITION,
        name: "decorated_definition",
    },
    NodeKindSpec {
        id: DECORATOR,
        name: "decorator",
    },
    NodeKindSpec {
        id: PARAMETERS,
        name: "parameters",
    },
    NodeKindSpec {
        id: BLOCK,
        name: "block",
    },
    NodeKindSpec {
        id: IMPORT_STATEMENT,
        name: "import_statement",
    },
    NodeKindSpec {
        id: IMPORT_FROM_STATEMENT,
        name: "import_from_statement",
    },
    NodeKindSpec {
        id: ASSIGNMENT,
        name: "assignment",
    },
    NodeKindSpec {
        id: AUGMENTED_ASSIGNMENT,
        name: "augmented_assignment",
    },
    NodeKindSpec {
        id: EXPRESSION_STATEMENT,
        name: "expression_statement",
    },
    NodeKindSpec {
        id: RETURN_STATEMENT,
        name: "return_statement",
    },
    NodeKindSpec {
        id: RAISE_STATEMENT,
        name: "raise_statement",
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
        id: WITH_STATEMENT,
        name: "with_statement",
    },
    NodeKindSpec {
        id: TRY_STATEMENT,
        name: "try_statement",
    },
    NodeKindSpec {
        id: EXCEPT_CLAUSE,
        name: "except_clause",
    },
    NodeKindSpec {
        id: ELSE_CLAUSE,
        name: "else_clause",
    },
    NodeKindSpec {
        id: FINALLY_CLAUSE,
        name: "finally_clause",
    },
    NodeKindSpec {
        id: CALL,
        name: "call",
    },
    NodeKindSpec {
        id: ATTRIBUTE,
        name: "attribute",
    },
    NodeKindSpec {
        id: SUBSCRIPT,
        name: "subscript",
    },
    NodeKindSpec {
        id: BINARY_OPERATOR,
        name: "binary_operator",
    },
    NodeKindSpec {
        id: UNARY_OPERATOR,
        name: "unary_operator",
    },
    NodeKindSpec {
        id: LAMBDA,
        name: "lambda",
    },
    NodeKindSpec {
        id: LIST,
        name: "list",
    },
    NodeKindSpec {
        id: TUPLE,
        name: "tuple",
    },
    NodeKindSpec {
        id: DICTIONARY,
        name: "dictionary",
    },
    NodeKindSpec {
        id: SET,
        name: "set",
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
        id: LITERAL,
        name: "literal",
    },
    NodeKindSpec {
        id: COMPREHENSION_CLAUSE,
        name: "comprehension_clause",
    },
    NodeKindSpec {
        id: LIST_COMPREHENSION,
        name: "list_comprehension",
    },
    NodeKindSpec {
        id: DICTIONARY_COMPREHENSION,
        name: "dictionary_comprehension",
    },
    NodeKindSpec {
        id: GENERATOR_EXPRESSION,
        name: "generator_expression",
    },
    NodeKindSpec {
        id: CONDITIONAL_EXPRESSION,
        name: "conditional_expression",
    },
    NodeKindSpec {
        id: AWAIT_EXPRESSION,
        name: "await_expression",
    },
    NodeKindSpec {
        id: ASSIGNMENT_EXPRESSION,
        name: "assignment_expression",
    },
    NodeKindSpec {
        id: KEYWORD_ARGUMENT,
        name: "keyword_argument",
    },
    NodeKindSpec {
        id: SLICE,
        name: "slice",
    },
    NodeKindSpec {
        id: TYPE_ANNOTATION,
        name: "type_annotation",
    },
    NodeKindSpec {
        id: SIMPLE_STATEMENT,
        name: "simple_statement",
    },
    NodeKindSpec {
        id: MATCH_STATEMENT,
        name: "match_statement",
    },
    NodeKindSpec {
        id: CASE_CLAUSE,
        name: "case_clause",
    },
    NodeKindSpec {
        id: PARAMETER,
        name: "parameter",
    },
    NodeKindSpec {
        id: UNION_TYPE,
        name: "union_type",
    },
    NodeKindSpec {
        id: PAIR,
        name: "pair",
    },
    NodeKindSpec {
        id: OPAQUE_REGION,
        name: "opaque_region",
    },
];

static PY_FIELDS: [FieldSpec; 23] = [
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
        id: FIELD_BASES,
        name: "bases",
    },
    FieldSpec {
        id: FIELD_VALUE,
        name: "value",
    },
    FieldSpec {
        id: FIELD_TARGET,
        name: "target",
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
        id: FIELD_FUNCTION,
        name: "function",
    },
    FieldSpec {
        id: FIELD_ARGUMENTS,
        name: "arguments",
    },
    FieldSpec {
        id: FIELD_OBJECT,
        name: "object",
    },
    FieldSpec {
        id: FIELD_ATTRIBUTE,
        name: "attribute",
    },
    FieldSpec {
        id: FIELD_INDEX,
        name: "index",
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
        id: FIELD_ITERABLE,
        name: "iterable",
    },
    FieldSpec {
        id: FIELD_DECORATOR,
        name: "decorator",
    },
    FieldSpec {
        id: FIELD_ALIAS,
        name: "alias",
    },
    FieldSpec {
        id: FIELD_SOURCE,
        name: "source",
    },
    FieldSpec {
        id: FIELD_KEY,
        name: "key",
    },
    FieldSpec {
        id: FIELD_TYPE,
        name: "type",
    },
];

static PY_TOKENS: [TokenKindSpec; 9] = [
    TokenKindSpec {
        id: TOK_IDENT,
        name: "ident",
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_KEYWORD,
        name: "keyword",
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
        id: TOK_WHITESPACE,
        name: "whitespace",
        is_trivia: true,
    },
    TokenKindSpec {
        id: TOK_INDENT,
        name: "indent",
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_DEDENT,
        name: "dedent",
        is_trivia: false,
    },
];

static PY_PROJECTION_CUTS: [ProjectionCutSpec; 2] = [
    ProjectionCutSpec {
        id: "py.function_suite",
        kind: ProjectionCutKind::Defer,
        observable_summary: "",
        entry_context: "after colon of a def statement",
        exit_context: "matching indent suite and dedent consumed as opaque region",
        failure_behavior: "widen to full syntax when indentation/dedent recovery is uncertain",
    },
    ProjectionCutSpec {
        id: "py.class_suite",
        kind: ProjectionCutKind::DescendSelective,
        observable_summary: "class member defs/classes recognized; their suites opaque",
        entry_context: "after colon of a class statement",
        exit_context: "class dedent consumed",
        failure_behavior: "widen to full syntax parse for the enclosing class",
    },
];

static PY_SPEC: LanguageSpec = LanguageSpec {
    id: "python",
    name: "Python",
    schema_version: 1,
    grammar_schema_version: 1,
    node_schema_version: 1,
    outline_projection_version: 1,
    facts_schema_version: 1,
    frontend_contract_version: 1,
    root_kind: MODULE,
    error_kind: ERROR,
    node_kinds: &PY_NODE_KINDS,
    fields: &PY_FIELDS,
    token_kinds: &PY_TOKENS,
    projection_cuts: &PY_PROJECTION_CUTS,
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
        "soft_keyword_grammar",
        "pep_695_type_parameters",
        "pattern_matching_exhaustiveness",
    ],
};

pub struct PyFrontend;
static PY_FRONTEND: PyFrontend = PyFrontend;

#[must_use]
pub fn frontend() -> &'static dyn Frontend {
    &PY_FRONTEND
}

pub(super) fn py_spec_ref() -> &'static LanguageSpec {
    &PY_SPEC
}

const PY_KEYWORDS: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield", "match", "case", "type",
];

fn is_ident_start(ch: char) -> bool {
    ch == '_' || ch.is_alphabetic() || ch as u32 >= 0x80
}

fn is_ident_continue(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric() || ch as u32 >= 0x80
}

fn is_keyword(text: &str) -> bool {
    PY_KEYWORDS.contains(&text)
}

fn scan_number(source: &str, start: usize) -> usize {
    let bytes = source.as_bytes();
    let mut index = start;
    if bytes.get(index) == Some(&b'0')
        && matches!(
            bytes.get(index + 1),
            Some(b'x' | b'X' | b'b' | b'B' | b'o' | b'O')
        )
    {
        index += 2;
        while index < bytes.len() && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
        {
            index += 1;
        }
        return index;
    }
    while index < bytes.len() && (bytes[index].is_ascii_digit() || bytes[index] == b'_') {
        index += 1;
    }
    if bytes.get(index) == Some(&b'.') && bytes.get(index + 1) != Some(&b'.') {
        index += 1;
        while index < bytes.len() && (bytes[index].is_ascii_digit() || bytes[index] == b'_') {
            index += 1;
        }
    }
    if matches!(bytes.get(index), Some(b'e' | b'E')) {
        let save = index;
        index += 1;
        if matches!(bytes.get(index), Some(b'+' | b'-')) {
            index += 1;
        }
        let digits_start = index;
        while index < bytes.len() && (bytes[index].is_ascii_digit() || bytes[index] == b'_') {
            index += 1;
        }
        if index == digits_start {
            index = save;
        }
    }
    if matches!(bytes.get(index), Some(b'j' | b'J')) {
        index += 1;
    }
    index
}

const PY_OPERATORS: &[&str] = &[
    "**=", "//=", ">>=", "<<=", "...", ":=", "==", "!=", "<=", ">=", "->", "+=", "-=", "*=", "/=",
    "%=", "&=", "|=", "^=", "@=", "**", "//", "<<", ">>",
];
