//! Second-language proof for the core generated-document path. This frontend
//! owns its language spec, lexer, grammar binding and node kinds; it does not
//! import or reuse any JavaScript frontend code. It consumes the shared
//! `parse_generated_document` core API and compares against canonical per-item
//! parsing across clean, recovered and malformed inputs.

use code_outline::engine::budget::ParseBudget;
use code_outline::engine::frontend::{Frontend, ParsePlan};
use code_outline::engine::grammar::lr::{ParseTable, TableAlgorithm, build_table};
use code_outline::engine::grammar::parse_grammar;
use code_outline::engine::grammar::research::runtime::compact_fused::FusedSemanticTables;
use code_outline::engine::grammar::semantics::coretree_binding::{
    GeneratedRecoveryPolicy, GrammarSchemaBinding, ProductionBehavior, ProductionBinding,
    RecoveryBinding, TerminalBinding,
};
use code_outline::engine::grammar::semantics::coretree_parser::{
    BoundEntryOutcome, BoundInputToken, parse_bound_entry,
};
use code_outline::engine::grammar::semantics::parse_generated_document;
use code_outline::engine::grammar::{SymbolId, TerminalId};
use code_outline::engine::lex::{LexedSource, LosslessToken};
use code_outline::engine::schema::{
    Capabilities, FieldId, FieldSpec, LanguageSpec, NodeFlags, NodeKindId, NodeKindSpec,
    TokenFlags, TokenKindId, TokenKindSpec,
};
use code_outline::engine::source::EngineSpan as Span;
use std::sync::OnceLock;

const PROGRAM: NodeKindId = 1;
const STATEMENT: NodeKindId = 2;
const IDENTIFIER: NodeKindId = 3;
const NUMBER: NodeKindId = 4;
const BINARY: NodeKindId = 5;
const ERROR: NodeKindId = 6;
const TINY_STATEMENTS: NodeKindId = 7;

const FIELD_VALUE: FieldId = 1;
const FIELD_LEFT: FieldId = 2;
const FIELD_RIGHT: FieldId = 3;

const TOK_IDENT: TokenKindId = 16;
const TOK_NUMBER: TokenKindId = 17;
const TOK_PLUS: TokenKindId = 18;
const TOK_SEMI: TokenKindId = 19;
const TOK_WS: TokenKindId = 20;
const TOK_COMMENT: TokenKindId = 21;
const TOK_ERROR: TokenKindId = 22;

const GRAMMAR_SOURCE: &str = "grammar tiny_calc version 1 start program\n\
    token IDENT\n\
    token NUMBER\n\
    token PLUS\n\
    token SEMI\n\
    token WS\n\
    token COMMENT\n\
    rule program : statements ;\n\
    rule statements : statements statement | %empty ;\n\
    rule statement : expression SEMI ;\n\
    rule expression : expression PLUS atom | atom ;\n\
    rule atom : IDENT | NUMBER ;\n";

static NODE_KINDS: [NodeKindSpec; 7] = [
    NodeKindSpec {
        id: PROGRAM,
        name: std::borrow::Cow::Borrowed("TinyProgram"),
    },
    NodeKindSpec {
        id: STATEMENT,
        name: std::borrow::Cow::Borrowed("TinyStatement"),
    },
    NodeKindSpec {
        id: IDENTIFIER,
        name: std::borrow::Cow::Borrowed("TinyIdentifier"),
    },
    NodeKindSpec {
        id: NUMBER,
        name: std::borrow::Cow::Borrowed("TinyNumber"),
    },
    NodeKindSpec {
        id: BINARY,
        name: std::borrow::Cow::Borrowed("TinyBinary"),
    },
    NodeKindSpec {
        id: ERROR,
        name: std::borrow::Cow::Borrowed("TinyError"),
    },
    NodeKindSpec {
        id: TINY_STATEMENTS,
        name: std::borrow::Cow::Borrowed("TinyStatements"),
    },
];
static FIELDS: [FieldSpec; 3] = [
    FieldSpec {
        id: FIELD_VALUE,
        name: std::borrow::Cow::Borrowed("value"),
    },
    FieldSpec {
        id: FIELD_LEFT,
        name: std::borrow::Cow::Borrowed("left"),
    },
    FieldSpec {
        id: FIELD_RIGHT,
        name: std::borrow::Cow::Borrowed("right"),
    },
];
static TOKEN_KINDS: [TokenKindSpec; 7] = [
    TokenKindSpec {
        id: TOK_IDENT,
        name: std::borrow::Cow::Borrowed("ident"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_NUMBER,
        name: std::borrow::Cow::Borrowed("number"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_PLUS,
        name: std::borrow::Cow::Borrowed("plus"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_SEMI,
        name: std::borrow::Cow::Borrowed("semi"),
        is_trivia: false,
    },
    TokenKindSpec {
        id: TOK_WS,
        name: std::borrow::Cow::Borrowed("ws"),
        is_trivia: true,
    },
    TokenKindSpec {
        id: TOK_COMMENT,
        name: std::borrow::Cow::Borrowed("comment"),
        is_trivia: true,
    },
    TokenKindSpec {
        id: TOK_ERROR,
        name: std::borrow::Cow::Borrowed("bad"),
        is_trivia: false,
    },
];
pub static SPEC: LanguageSpec = LanguageSpec {
    id: std::borrow::Cow::Borrowed("tiny-calc"),
    name: std::borrow::Cow::Borrowed("TinyCalc"),
    schema_version: 1,
    grammar_schema_version: 1,
    node_schema_version: 1,
    outline_projection_version: 0,
    facts_schema_version: 0,
    frontend_contract_version: 1,
    root_kind: PROGRAM,
    error_kind: ERROR,
    node_kinds: std::borrow::Cow::Borrowed(&NODE_KINDS),
    fields: std::borrow::Cow::Borrowed(&FIELDS),
    token_kinds: std::borrow::Cow::Borrowed(&TOKEN_KINDS),
    projection_cuts: std::borrow::Cow::Borrowed(&[]),
    capabilities: Capabilities {
        full_syntax: true,
        surface_syntax: false,
        incremental: false,
        queries: false,
        recovery: true,
        outline_projection: false,
        facts_projection: false,
    },
    unsupported: std::borrow::Cow::Borrowed(&[]),
};

struct Terminals {
    ident: TerminalId,
    number: TerminalId,
    plus: TerminalId,
    semi: TerminalId,
}

struct TinyArtifacts {
    table: ParseTable,
    fused: FusedSemanticTables,
    binding: GrammarSchemaBinding,
    terminals: Terminals,
}

static ARTIFACTS: OnceLock<TinyArtifacts> = OnceLock::new();

fn artifacts() -> &'static TinyArtifacts {
    ARTIFACTS.get_or_init(|| {
        let grammar = parse_grammar(GRAMMAR_SOURCE).expect("tiny grammar");
        let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("tiny lalr table");
        let terminals = Terminals {
            ident: terminal_id(&grammar, "IDENT"),
            number: terminal_id(&grammar, "NUMBER"),
            plus: terminal_id(&grammar, "PLUS"),
            semi: terminal_id(&grammar, "SEMI"),
        };
        let terminals_binding = grammar
            .terminals
            .iter()
            .map(|name| {
                let (token_kind, flags) = match name.as_str() {
                    "IDENT" => (TOK_IDENT, TokenFlags::NONE),
                    "NUMBER" => (TOK_NUMBER, TokenFlags::NONE),
                    "PLUS" => (TOK_PLUS, TokenFlags::NONE),
                    "SEMI" => (TOK_SEMI, TokenFlags::NONE),
                    "WS" => (TOK_WS, TokenFlags::TRIVIA),
                    "COMMENT" => (TOK_COMMENT, TokenFlags::TRIVIA),
                    other => panic!("unmapped tiny terminal {other}"),
                };
                Some(TerminalBinding { token_kind, flags })
            })
            .collect::<Vec<_>>();
        let productions = grammar
            .productions
            .iter()
            .map(|production| {
                let lhs = &grammar.nonterminals[production.lhs as usize];
                let rhs = production
                    .rhs
                    .iter()
                    .map(|&symbol| match symbol {
                        SymbolId::Terminal(id) => grammar.terminals[id as usize].as_str(),
                        SymbolId::Nonterminal(id) => grammar.nonterminals[id as usize].as_str(),
                    })
                    .collect::<Vec<_>>();
                let behavior = match (lhs.as_str(), rhs.as_slice()) {
                    ("program", ["statements"]) => ProductionBehavior::Node {
                        kind: PROGRAM,
                        fields: vec![0],
                    },
                    ("statements", ["statements", "statement"]) => ProductionBehavior::Node {
                        kind: TINY_STATEMENTS,
                        fields: vec![0, 0],
                    },
                    ("statements", []) => ProductionBehavior::Node {
                        kind: TINY_STATEMENTS,
                        fields: Vec::new(),
                    },
                    ("statement", ["expression", "SEMI"]) => ProductionBehavior::Node {
                        kind: STATEMENT,
                        fields: vec![FIELD_VALUE, 0],
                    },
                    ("expression", ["expression", "PLUS", "atom"]) => ProductionBehavior::Node {
                        kind: BINARY,
                        fields: vec![FIELD_LEFT, 0, FIELD_RIGHT],
                    },
                    ("expression", ["atom"]) => ProductionBehavior::Transparent,
                    ("atom", ["IDENT"]) => ProductionBehavior::Node {
                        kind: IDENTIFIER,
                        fields: vec![0],
                    },
                    ("atom", ["NUMBER"]) => ProductionBehavior::Node {
                        kind: NUMBER,
                        fields: vec![0],
                    },
                    _ => panic!("unmapped tiny production {lhs} -> {rhs:?}"),
                };
                ProductionBinding { behavior }
            })
            .collect::<Vec<_>>();
        let production_flags = vec![NodeFlags::NONE; grammar.productions.len()];
        let binding = GrammarSchemaBinding::bind_entry_with_flags(
            &grammar,
            &table,
            &SPEC,
            PROGRAM,
            terminals_binding,
            productions,
            production_flags,
            RecoveryBinding {
                error_node_kind: ERROR,
                error_node_flags: NodeFlags::ERROR,
                error_token_kind: TOK_ERROR,
                error_token_flags: TokenFlags::ERROR,
                missing_token_kind: TOK_IDENT,
                missing_token_flags: TokenFlags::MISSING,
            },
        )
        .expect("tiny binding")
        .with_recovery_policy(GeneratedRecoveryPolicy {
            insertion_terminal: terminals.ident,
            synchronization_terminals: vec![terminals.semi],
            report_sync_token_as_unexpected: true,
            general_insertion: true,
        })
        .expect("tiny recovery policy")
        .with_flattened_sequence_kinds(&[TINY_STATEMENTS]);
        let fused = FusedSemanticTables::build(&table);
        assert!(fused.supported() && fused.structure_valid());
        TinyArtifacts {
            table,
            fused,
            binding,
            terminals,
        }
    })
}

fn terminal_id(grammar: &code_outline::engine::grammar::Grammar, name: &str) -> TerminalId {
    grammar
        .terminal_id(name)
        .unwrap_or_else(|| panic!("missing terminal {name}"))
}

pub fn lex(source: &str) -> LexedSource {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0usize;
    while index < bytes.len() {
        let start = index;
        let byte = bytes[index];
        let (kind, flags) = if byte.is_ascii_whitespace() {
            while index < bytes.len() && bytes[index].is_ascii_whitespace() {
                index += 1;
            }
            (TOK_WS, TokenFlags::TRIVIA)
        } else if byte == b'/' && bytes.get(index + 1) == Some(&b'/') {
            index += 2;
            while index < bytes.len() && bytes[index] != b'\n' {
                index += 1;
            }
            (TOK_COMMENT, TokenFlags::TRIVIA)
        } else if byte.is_ascii_alphabetic() || byte == b'_' {
            index += 1;
            while index < bytes.len()
                && (bytes[index].is_ascii_alphanumeric() || bytes[index] == b'_')
            {
                index += 1;
            }
            (TOK_IDENT, TokenFlags::NONE)
        } else if byte.is_ascii_digit() {
            index += 1;
            while index < bytes.len() && bytes[index].is_ascii_digit() {
                index += 1;
            }
            (TOK_NUMBER, TokenFlags::NONE)
        } else if byte == b'+' {
            index += 1;
            (TOK_PLUS, TokenFlags::NONE)
        } else if byte == b';' {
            index += 1;
            (TOK_SEMI, TokenFlags::NONE)
        } else {
            let width = source[index..].chars().next().map_or(1, char::len_utf8);
            index += width;
            (TOK_ERROR, TokenFlags::ERROR)
        };
        tokens.push(LosslessToken::new(
            kind,
            Span::new(start as u32, index as u32),
            flags,
        ));
    }
    LexedSource {
        tokens,
        diagnostics: Vec::new(),
    }
}

fn map_terminal(token: LosslessToken) -> Option<TerminalId> {
    let terminals = &artifacts().terminals;
    match token.kind {
        TOK_IDENT => Some(terminals.ident),
        TOK_NUMBER => Some(terminals.number),
        TOK_PLUS => Some(terminals.plus),
        TOK_SEMI => Some(terminals.semi),
        _ => None,
    }
}

#[derive(Clone, Copy)]
pub struct TinyFrontend;

fn raw_item_end(tokens: &[LosslessToken], start: usize) -> Option<usize> {
    tokens
        .iter()
        .enumerate()
        .skip(start)
        .find(|(_, token)| !token.is_trivia() && token.kind == TOK_SEMI)
        .map(|(index, _)| index + 1)
}

fn parse_top_item_canonical(
    source: &str,
    tokens: &[LosslessToken],
    start: usize,
    budget: &mut ParseBudget,
) -> Result<code_outline::engine::frontend::ItemParse, &'static str> {
    let artifacts = artifacts();
    let end = raw_item_end(tokens, start).ok_or("tiny_requires_semicolon")?;
    let input = tokens[start..end]
        .iter()
        .copied()
        .map(|token| BoundInputToken {
            terminal: map_terminal(token),
            token,
        })
        .collect::<Vec<_>>();
    let mut outcome: BoundEntryOutcome = parse_bound_entry(
        &artifacts.table,
        &artifacts.binding,
        &SPEC,
        source,
        &input,
        budget,
    )?;
    outcome.node = unwrap_item_node(outcome.node);
    Ok(code_outline::engine::frontend::ItemParse {
        node: outcome.node,
        next_token: end,
        diagnostics: outcome.diagnostics,
        ambiguity_forests: outcome.ambiguity.into_iter().collect(),
        status: outcome.status,
    })
}

fn unwrap_item_node(
    mut node: std::sync::Arc<code_outline::engine::tree::GreenNode>,
) -> std::sync::Arc<code_outline::engine::tree::GreenNode> {
    use code_outline::engine::tree::GreenChild;
    loop {
        if matches!(node.kind, PROGRAM | TINY_STATEMENTS)
            && node.children.len() == 1
            && let GreenChild::Node {
                field: 0,
                node: child,
            } = &node.children[0]
        {
            node = std::sync::Arc::clone(child);
            continue;
        }
        return node;
    }
}

impl Frontend for TinyFrontend {
    fn spec(&self) -> &LanguageSpec {
        &SPEC
    }

    fn tokenize(&self, source: &str) -> LexedSource {
        lex(source)
    }

    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        _plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<code_outline::engine::frontend::ItemParse, &'static str> {
        parse_top_item_canonical(source, tokens, start, budget)
    }

    fn parse_document(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Option<Result<code_outline::engine::frontend::DocumentParse, &'static str>> {
        let artifacts = artifacts();
        parse_generated_document(
            &artifacts.table,
            &artifacts.binding,
            &SPEC,
            source,
            tokens,
            plan,
            budget,
            &artifacts.fused,
            map_terminal,
        )
    }
}

#[derive(Clone, Copy)]
pub struct CanonicalTiny(pub TinyFrontend);

impl Frontend for CanonicalTiny {
    fn spec(&self) -> &LanguageSpec {
        &SPEC
    }

    fn tokenize(&self, source: &str) -> LexedSource {
        lex(source)
    }

    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        _plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<code_outline::engine::frontend::ItemParse, &'static str> {
        parse_top_item_canonical(source, tokens, start, budget)
    }
}

pub fn green_trees_equal(
    left: &code_outline::engine::tree::GreenNode,
    right: &code_outline::engine::tree::GreenNode,
) -> bool {
    use code_outline::engine::tree::GreenChild;
    let mut pending = vec![(left, right)];
    while let Some((left, right)) = pending.pop() {
        if left.kind != right.kind
            || left.width != right.width
            || left.token_count != right.token_count
            || left.flags != right.flags
            || left.children.len() != right.children.len()
        {
            return false;
        }
        for (left_child, right_child) in left.children.iter().zip(right.children.iter()) {
            match (left_child, right_child) {
                (GreenChild::Token(left), GreenChild::Token(right)) if left == right => {}
                (
                    GreenChild::Node {
                        field: left_field,
                        node: left_node,
                    },
                    GreenChild::Node {
                        field: right_field,
                        node: right_node,
                    },
                ) if left_field == right_field => pending.push((left_node, right_node)),
                _ => return false,
            }
        }
    }
    true
}
