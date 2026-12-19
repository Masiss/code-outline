//! Language-local IDs shared by the lexer, event producer and queries.
use code_outline::engine::schema::*;

macro_rules! nodes {
    ($($name:ident = $id:literal),+) => {
        $(pub const $name: NodeKindId = $id;)+
        const NODES: &[NodeKindSpec] = &[$(NodeKindSpec { id: $name, name: stringify!($name) }),+];
    };
}

nodes!(
    MODULE = 1,
    ERROR = 2,
    BINDING = 3,
    FUNCTION = 4,
    BLOCK = 5,
    IF = 6,
    RETURN = 7,
    SUM = 8,
    PRODUCT = 9,
    NAME = 10,
    INTEGER = 11,
    GROUP = 12
);

pub const DECLARED_NAME: FieldId = 1;
pub const PARAMETER: FieldId = 2;
pub const VALUE: FieldId = 3;
pub const BODY: FieldId = 4;

macro_rules! tokens {
    ($($name:ident = $id:literal),+) => {
        $(pub const $name: TokenKindId = $id;)+
        const TOKENS: &[TokenKindSpec] = &[$(TokenKindSpec {
            id: $name, name: stringify!($name), is_trivia: matches!($name, SPACE | COMMENT),
        }),+];
    };
}

tokens!(
    SPACE = 16,
    COMMENT = 17,
    IDENT = 18,
    NUMBER = 19,
    LET = 20,
    FN = 21,
    IF_KW = 22,
    RETURN_KW = 23,
    ASSIGN = 24,
    SEMI = 25,
    PLUS = 26,
    STAR = 27,
    LPAREN = 28,
    RPAREN = 29,
    LBRACE = 30,
    RBRACE = 31
);

pub static SPEC: LanguageSpec = LanguageSpec {
    id: "sprig",
    name: "Sprig",
    schema_version: 1,
    grammar_schema_version: 1,
    node_schema_version: 1,
    frontend_contract_version: 1,
    outline_projection_version: 0,
    facts_schema_version: 0,
    root_kind: MODULE,
    error_kind: ERROR,
    node_kinds: NODES,
    token_kinds: TOKENS,
    fields: &[
        FieldSpec {
            id: DECLARED_NAME,
            name: "declared_name",
        },
        FieldSpec {
            id: PARAMETER,
            name: "parameter",
        },
        FieldSpec {
            id: VALUE,
            name: "value",
        },
        FieldSpec {
            id: BODY,
            name: "body",
        },
    ],
    projection_cuts: &[],
    capabilities: Capabilities {
        full_syntax: true,
        surface_syntax: false,
        incremental: true,
        queries: true,
        recovery: true,
        outline_projection: false,
        facts_projection: false,
    },
    unsupported: &["surface", "outline", "syntax facts", "semantic analysis"],
};
