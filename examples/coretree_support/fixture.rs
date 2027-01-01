//! Shared tiny fixture for CoreTree feasibility examples (grammar-dev only).

#![allow(dead_code)]

use code_outline::engine::grammar::lr::{ParseTable, TableAlgorithm, build_table};
use code_outline::engine::grammar::semantics::coretree_binding::{
    GrammarSchemaBinding, ProductionBehavior, ProductionBinding, RecoveryBinding, TerminalBinding,
};
use code_outline::engine::grammar::{Grammar, SymbolId, parse_grammar};
use code_outline::engine::schema::{
    Capabilities, FieldSpec, LanguageSpec, NodeFlags, NodeKindSpec, TokenFlags, TokenKindSpec,
};
use code_outline::engine::tree::{CoreTree, WalkItem};

pub const GRAMMAR_SOURCE: &str = "grammar coretree_fx version 1 start root\n\
    token NUMBER\n\
    token PLUS\n\
    token LPAREN\n\
    token RPAREN\n\
    token WS\n\
    rule root : expr ;\n\
    rule expr : expr PLUS atom | atom ;\n\
    rule atom : NUMBER | LPAREN expr RPAREN ;\n";

const NODE_KINDS: &[NodeKindSpec] = &[
    NodeKindSpec {
        id: 1,
        name: std::borrow::Cow::Borrowed("root"),
    },
    NodeKindSpec {
        id: 2,
        name: std::borrow::Cow::Borrowed("error"),
    },
    NodeKindSpec {
        id: 3,
        name: std::borrow::Cow::Borrowed("binary"),
    },
    NodeKindSpec {
        id: 4,
        name: std::borrow::Cow::Borrowed("number"),
    },
    NodeKindSpec {
        id: 5,
        name: std::borrow::Cow::Borrowed("group"),
    },
];
const FIELDS: &[FieldSpec] = &[
    FieldSpec {
        id: 1,
        name: std::borrow::Cow::Borrowed("left"),
    },
    FieldSpec {
        id: 2,
        name: std::borrow::Cow::Borrowed("right"),
    },
];
const TOKEN_KINDS: &[TokenKindSpec] = &[
    TokenKindSpec {
        id: 16,
        name: std::borrow::Cow::Borrowed("number"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: 17,
        name: std::borrow::Cow::Borrowed("plus"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: 18,
        name: std::borrow::Cow::Borrowed("lparen"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: 19,
        name: std::borrow::Cow::Borrowed("rparen"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: 20,
        name: std::borrow::Cow::Borrowed("whitespace"),
        is_trivia: true,
    },
];
pub const SPEC: LanguageSpec = LanguageSpec {
    id: std::borrow::Cow::Borrowed("coretree_feasibility_fx"),
    name: std::borrow::Cow::Borrowed("CoreTree feasibility fixture"),
    schema_version: 1,
    grammar_schema_version: 1,
    node_schema_version: 1,
    outline_projection_version: 0,
    facts_schema_version: 0,
    frontend_contract_version: 1,
    root_kind: 1,
    error_kind: 2,
    node_kinds: std::borrow::Cow::Borrowed(NODE_KINDS),
    fields: std::borrow::Cow::Borrowed(FIELDS),
    token_kinds: std::borrow::Cow::Borrowed(TOKEN_KINDS),
    projection_cuts: std::borrow::Cow::Borrowed(&[]),
    capabilities: Capabilities {
        full_syntax: false,
        surface_syntax: false,
        incremental: false,
        queries: false,
        recovery: true,
        outline_projection: false,
        facts_projection: false,
    },
    unsupported: std::borrow::Cow::Borrowed(&[]),
};

pub struct Fixture {
    pub grammar: Grammar,
    pub table: ParseTable,
    pub binding: GrammarSchemaBinding,
}

pub fn build() -> Fixture {
    let grammar = parse_grammar(GRAMMAR_SOURCE).expect("fixture grammar");
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("fixture table");
    let terminal_binding = |name: &str| -> TerminalBinding {
        match name {
            "NUMBER" => TerminalBinding {
                token_kind: 16,
                flags: TokenFlags::NONE,
            },
            "PLUS" => TerminalBinding {
                token_kind: 17,
                flags: TokenFlags::NONE,
            },
            "LPAREN" => TerminalBinding {
                token_kind: 18,
                flags: TokenFlags::NONE,
            },
            "RPAREN" => TerminalBinding {
                token_kind: 19,
                flags: TokenFlags::NONE,
            },
            "WS" => TerminalBinding {
                token_kind: 20,
                flags: TokenFlags::TRIVIA,
            },
            other => panic!("unmapped terminal {other}"),
        }
    };
    let terminals: Vec<Option<TerminalBinding>> = grammar
        .terminals
        .iter()
        .map(|name| Some(terminal_binding(name)))
        .collect();
    let symbol_name = |symbol: SymbolId| -> String {
        match symbol {
            SymbolId::Terminal(id) => grammar.terminals[id as usize].clone(),
            SymbolId::Nonterminal(id) => grammar.nonterminals[id as usize].clone(),
        }
    };
    let productions: Vec<ProductionBinding> = grammar
        .productions
        .iter()
        .map(|production| {
            let lhs = grammar.nonterminals[production.lhs as usize].as_str();
            let rhs: Vec<String> = production.rhs.iter().map(|&s| symbol_name(s)).collect();
            let rhs_refs: Vec<&str> = rhs.iter().map(String::as_str).collect();
            let behavior = match (lhs, rhs_refs.as_slice()) {
                ("root", ["expr"]) => ProductionBehavior::Node {
                    kind: 1,
                    fields: vec![0],
                },
                ("expr", ["expr", "PLUS", "atom"]) => ProductionBehavior::Node {
                    kind: 3,
                    fields: vec![1, 0, 2],
                },
                ("expr", ["atom"]) => ProductionBehavior::Transparent,
                ("atom", ["NUMBER"]) => ProductionBehavior::Node {
                    kind: 4,
                    fields: vec![0],
                },
                ("atom", ["LPAREN", "expr", "RPAREN"]) => ProductionBehavior::Node {
                    kind: 5,
                    fields: vec![0, 1, 0],
                },
                other => panic!("unmapped production {other:?}"),
            };
            ProductionBinding { behavior }
        })
        .collect();
    let recovery = RecoveryBinding {
        error_node_kind: 2,
        error_node_flags: NodeFlags::ERROR,
        error_token_kind: 17,
        error_token_flags: TokenFlags::ERROR,
        missing_token_kind: 16,
        missing_token_flags: TokenFlags::MISSING,
    };
    let binding =
        GrammarSchemaBinding::bind(&grammar, &table, &SPEC, terminals, productions, recovery)
            .expect("binding compatibility");
    Fixture {
        grammar,
        table,
        binding,
    }
}

pub fn count_nodes(tree: &CoreTree) -> usize {
    tree.walk()
        .filter(|item| matches!(item, WalkItem::Node { .. }))
        .count()
}
pub fn count_tokens(tree: &CoreTree) -> usize {
    tree.walk()
        .filter(|item| matches!(item, WalkItem::Token { .. }))
        .count()
}
pub fn tree_signature(tree: &CoreTree) -> String {
    let mut out = String::new();
    for item in tree.walk() {
        match item {
            WalkItem::Node {
                depth,
                field,
                kind,
                flags,
                span,
                ..
            } => out.push_str(&format!(
                "{}N({kind},{field},{},{},{})",
                ".".repeat(depth),
                flags.0,
                span.start,
                span.end
            )),
            WalkItem::Token {
                depth,
                field,
                kind,
                flags,
                span,
                ..
            } => out.push_str(&format!(
                "{}T({kind},{field},{},{},{})",
                ".".repeat(depth),
                flags.0,
                span.start,
                span.end
            )),
        }
    }
    out
}
