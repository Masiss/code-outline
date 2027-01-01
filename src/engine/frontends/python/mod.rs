//! Python frontend: lossless tokenizer with indentation tokens and a
//! sectioned recursive-descent CST/expression parser.

pub(crate) mod outline_projection;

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
        name: std::borrow::Cow::Borrowed("module"),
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
        id: FUNCTION_DEFINITION,
        name: std::borrow::Cow::Borrowed("function_definition"),
    },
    NodeKindSpec {
        id: CLASS_DEFINITION,
        name: std::borrow::Cow::Borrowed("class_definition"),
    },
    NodeKindSpec {
        id: DECORATED_DEFINITION,
        name: std::borrow::Cow::Borrowed("decorated_definition"),
    },
    NodeKindSpec {
        id: DECORATOR,
        name: std::borrow::Cow::Borrowed("decorator"),
    },
    NodeKindSpec {
        id: PARAMETERS,
        name: std::borrow::Cow::Borrowed("parameters"),
    },
    NodeKindSpec {
        id: BLOCK,
        name: std::borrow::Cow::Borrowed("block"),
    },
    NodeKindSpec {
        id: IMPORT_STATEMENT,
        name: std::borrow::Cow::Borrowed("import_statement"),
    },
    NodeKindSpec {
        id: IMPORT_FROM_STATEMENT,
        name: std::borrow::Cow::Borrowed("import_from_statement"),
    },
    NodeKindSpec {
        id: ASSIGNMENT,
        name: std::borrow::Cow::Borrowed("assignment"),
    },
    NodeKindSpec {
        id: AUGMENTED_ASSIGNMENT,
        name: std::borrow::Cow::Borrowed("augmented_assignment"),
    },
    NodeKindSpec {
        id: EXPRESSION_STATEMENT,
        name: std::borrow::Cow::Borrowed("expression_statement"),
    },
    NodeKindSpec {
        id: RETURN_STATEMENT,
        name: std::borrow::Cow::Borrowed("return_statement"),
    },
    NodeKindSpec {
        id: RAISE_STATEMENT,
        name: std::borrow::Cow::Borrowed("raise_statement"),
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
        id: WHILE_STATEMENT,
        name: std::borrow::Cow::Borrowed("while_statement"),
    },
    NodeKindSpec {
        id: WITH_STATEMENT,
        name: std::borrow::Cow::Borrowed("with_statement"),
    },
    NodeKindSpec {
        id: TRY_STATEMENT,
        name: std::borrow::Cow::Borrowed("try_statement"),
    },
    NodeKindSpec {
        id: EXCEPT_CLAUSE,
        name: std::borrow::Cow::Borrowed("except_clause"),
    },
    NodeKindSpec {
        id: ELSE_CLAUSE,
        name: std::borrow::Cow::Borrowed("else_clause"),
    },
    NodeKindSpec {
        id: FINALLY_CLAUSE,
        name: std::borrow::Cow::Borrowed("finally_clause"),
    },
    NodeKindSpec {
        id: CALL,
        name: std::borrow::Cow::Borrowed("call"),
    },
    NodeKindSpec {
        id: ATTRIBUTE,
        name: std::borrow::Cow::Borrowed("attribute"),
    },
    NodeKindSpec {
        id: SUBSCRIPT,
        name: std::borrow::Cow::Borrowed("subscript"),
    },
    NodeKindSpec {
        id: BINARY_OPERATOR,
        name: std::borrow::Cow::Borrowed("binary_operator"),
    },
    NodeKindSpec {
        id: UNARY_OPERATOR,
        name: std::borrow::Cow::Borrowed("unary_operator"),
    },
    NodeKindSpec {
        id: LAMBDA,
        name: std::borrow::Cow::Borrowed("lambda"),
    },
    NodeKindSpec {
        id: LIST,
        name: std::borrow::Cow::Borrowed("list"),
    },
    NodeKindSpec {
        id: TUPLE,
        name: std::borrow::Cow::Borrowed("tuple"),
    },
    NodeKindSpec {
        id: DICTIONARY,
        name: std::borrow::Cow::Borrowed("dictionary"),
    },
    NodeKindSpec {
        id: SET,
        name: std::borrow::Cow::Borrowed("set"),
    },
    NodeKindSpec {
        id: PARENTHESIZED_EXPRESSION,
        name: std::borrow::Cow::Borrowed("parenthesized_expression"),
    },
    NodeKindSpec {
        id: STRING,
        name: std::borrow::Cow::Borrowed("string"),
    },
    NodeKindSpec {
        id: NUMBER,
        name: std::borrow::Cow::Borrowed("number"),
    },
    NodeKindSpec {
        id: LITERAL,
        name: std::borrow::Cow::Borrowed("literal"),
    },
    NodeKindSpec {
        id: COMPREHENSION_CLAUSE,
        name: std::borrow::Cow::Borrowed("comprehension_clause"),
    },
    NodeKindSpec {
        id: LIST_COMPREHENSION,
        name: std::borrow::Cow::Borrowed("list_comprehension"),
    },
    NodeKindSpec {
        id: DICTIONARY_COMPREHENSION,
        name: std::borrow::Cow::Borrowed("dictionary_comprehension"),
    },
    NodeKindSpec {
        id: GENERATOR_EXPRESSION,
        name: std::borrow::Cow::Borrowed("generator_expression"),
    },
    NodeKindSpec {
        id: CONDITIONAL_EXPRESSION,
        name: std::borrow::Cow::Borrowed("conditional_expression"),
    },
    NodeKindSpec {
        id: AWAIT_EXPRESSION,
        name: std::borrow::Cow::Borrowed("await_expression"),
    },
    NodeKindSpec {
        id: ASSIGNMENT_EXPRESSION,
        name: std::borrow::Cow::Borrowed("assignment_expression"),
    },
    NodeKindSpec {
        id: KEYWORD_ARGUMENT,
        name: std::borrow::Cow::Borrowed("keyword_argument"),
    },
    NodeKindSpec {
        id: SLICE,
        name: std::borrow::Cow::Borrowed("slice"),
    },
    NodeKindSpec {
        id: TYPE_ANNOTATION,
        name: std::borrow::Cow::Borrowed("type_annotation"),
    },
    NodeKindSpec {
        id: SIMPLE_STATEMENT,
        name: std::borrow::Cow::Borrowed("simple_statement"),
    },
    NodeKindSpec {
        id: MATCH_STATEMENT,
        name: std::borrow::Cow::Borrowed("match_statement"),
    },
    NodeKindSpec {
        id: CASE_CLAUSE,
        name: std::borrow::Cow::Borrowed("case_clause"),
    },
    NodeKindSpec {
        id: PARAMETER,
        name: std::borrow::Cow::Borrowed("parameter"),
    },
    NodeKindSpec {
        id: UNION_TYPE,
        name: std::borrow::Cow::Borrowed("union_type"),
    },
    NodeKindSpec {
        id: PAIR,
        name: std::borrow::Cow::Borrowed("pair"),
    },
    NodeKindSpec {
        id: OPAQUE_REGION,
        name: std::borrow::Cow::Borrowed("opaque_region"),
    },
];

static PY_FIELDS: [FieldSpec; 23] = [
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
        id: FIELD_BASES,
        name: std::borrow::Cow::Borrowed("bases"),
    },
    FieldSpec {
        id: FIELD_VALUE,
        name: std::borrow::Cow::Borrowed("value"),
    },
    FieldSpec {
        id: FIELD_TARGET,
        name: std::borrow::Cow::Borrowed("target"),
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
        id: FIELD_ATTRIBUTE,
        name: std::borrow::Cow::Borrowed("attribute"),
    },
    FieldSpec {
        id: FIELD_INDEX,
        name: std::borrow::Cow::Borrowed("index"),
    },
    FieldSpec {
        id: FIELD_CONDITION,
        name: std::borrow::Cow::Borrowed("condition"),
    },
    FieldSpec {
        id: FIELD_CONSEQUENT,
        name: std::borrow::Cow::Borrowed("consequent"),
    },
    FieldSpec {
        id: FIELD_ALTERNATIVE,
        name: std::borrow::Cow::Borrowed("alternative"),
    },
    FieldSpec {
        id: FIELD_ITERABLE,
        name: std::borrow::Cow::Borrowed("iterable"),
    },
    FieldSpec {
        id: FIELD_DECORATOR,
        name: std::borrow::Cow::Borrowed("decorator"),
    },
    FieldSpec {
        id: FIELD_ALIAS,
        name: std::borrow::Cow::Borrowed("alias"),
    },
    FieldSpec {
        id: FIELD_SOURCE,
        name: std::borrow::Cow::Borrowed("source"),
    },
    FieldSpec {
        id: FIELD_KEY,
        name: std::borrow::Cow::Borrowed("key"),
    },
    FieldSpec {
        id: FIELD_TYPE,
        name: std::borrow::Cow::Borrowed("type"),
    },
];

static PY_TOKENS: [TokenKindSpec; 9] = [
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
        id: TOK_INDENT,
        name: std::borrow::Cow::Borrowed("indent"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_DEDENT,
        name: std::borrow::Cow::Borrowed("dedent"),
        is_trivia: false,
    },
];

static PY_PROJECTION_CUTS: [ProjectionCutSpec; 2] = [
    ProjectionCutSpec {
        id: std::borrow::Cow::Borrowed("py.function_suite"),
        kind: ProjectionCutKind::Defer,
        observable_summary: std::borrow::Cow::Borrowed(""),
        entry_context: std::borrow::Cow::Borrowed("after colon of a def statement"),
        exit_context: std::borrow::Cow::Borrowed(
            "matching indent suite and dedent consumed as opaque region",
        ),
        failure_behavior: std::borrow::Cow::Borrowed(
            "widen to full syntax when indentation/dedent recovery is uncertain",
        ),
    },
    ProjectionCutSpec {
        id: std::borrow::Cow::Borrowed("py.class_suite"),
        kind: ProjectionCutKind::DescendSelective,
        observable_summary: std::borrow::Cow::Borrowed(
            "class member defs/classes recognized; their suites opaque",
        ),
        entry_context: std::borrow::Cow::Borrowed("after colon of a class statement"),
        exit_context: std::borrow::Cow::Borrowed("class dedent consumed"),
        failure_behavior: std::borrow::Cow::Borrowed(
            "widen to full syntax parse for the enclosing class",
        ),
    },
];

static PY_SPEC: LanguageSpec = LanguageSpec {
    id: std::borrow::Cow::Borrowed("python"),
    name: std::borrow::Cow::Borrowed("Python"),
    schema_version: 1,
    grammar_schema_version: 1,
    node_schema_version: 1,
    outline_projection_version: 1,
    facts_schema_version: 1,
    frontend_contract_version: 1,
    root_kind: MODULE,
    error_kind: ERROR,
    node_kinds: std::borrow::Cow::Borrowed(&PY_NODE_KINDS),
    fields: std::borrow::Cow::Borrowed(&PY_FIELDS),
    token_kinds: std::borrow::Cow::Borrowed(&PY_TOKENS),
    projection_cuts: std::borrow::Cow::Borrowed(&PY_PROJECTION_CUTS),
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
        std::borrow::Cow::Borrowed("soft_keyword_grammar"),
        std::borrow::Cow::Borrowed("pep_695_type_parameters"),
        std::borrow::Cow::Borrowed("pattern_matching_exhaustiveness"),
    ]),
};

pub struct PyFrontend;
static PY_FRONTEND: PyFrontend = PyFrontend;

#[must_use]
pub fn frontend() -> &'static dyn Frontend {
    &PY_FRONTEND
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
