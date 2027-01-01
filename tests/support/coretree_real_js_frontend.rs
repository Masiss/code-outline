//! Real-source JS lexer adapter for the generated CoreTree architecture tests.

use code_outline::engine::budget::ParseBudget;
use code_outline::engine::frontend::{Frontend, ItemParse};
use code_outline::engine::frontends::javascript as js;
use code_outline::engine::grammar::Grammar;
use code_outline::engine::grammar::lr::{ParseTable, TableAlgorithm, build_table};
use code_outline::engine::grammar::parse_grammar;
use code_outline::engine::grammar::semantics::CoreTreeConstructionProfile;
use code_outline::engine::grammar::semantics::coretree_binding::{
    GeneratedRecoveryPolicy, GrammarSchemaBinding, ProductionBehavior, ProductionBinding,
    RecoveryBinding, TerminalBinding,
};
use code_outline::engine::grammar::semantics::coretree_checkpoint_session::{
    GeneratedEntryAdapter, GeneratedEntrySessionState,
};
use code_outline::engine::grammar::semantics::coretree_parser::{
    BoundEntryOutcome, BoundInputToken, parse_bound_entry, parse_bound_entry_profiled,
    recover_unmapped_entry,
};
use code_outline::engine::lex::{LexedSource, LosslessToken};
use code_outline::engine::lex_incremental::{IncrementalLex, LexDocument};
use code_outline::engine::schema::{
    Capabilities, LanguageSpec, NodeFlags, NodeKindSpec, TOKEN_ERROR, TOKEN_MISSING, TokenFlags,
    TokenKindSpec,
};
use code_outline::engine::source::Edit;
use std::sync::Arc;

pub struct GeneratedJsSubsetFrontend {
    grammar: Grammar,
    table: ParseTable,
    binding: GrammarSchemaBinding,
    spec: LanguageSpec,
}

#[derive(Clone)]
pub struct GeneratedJsEntryAdapter {
    grammar: Grammar,
    table: ParseTable,
    binding: GrammarSchemaBinding,
    spec: LanguageSpec,
}

impl GeneratedEntryAdapter for GeneratedJsEntryAdapter {
    fn table(&self) -> &ParseTable {
        &self.table
    }

    fn binding(&self) -> &GrammarSchemaBinding {
        &self.binding
    }

    fn spec(&self) -> &LanguageSpec {
        &self.spec
    }

    fn raw_item_end(&self, source: &str, tokens: &[LosslessToken], start: usize) -> usize {
        raw_item_end_at(source, tokens, start)
    }

    fn map_tokens(
        &self,
        source: &str,
        tokens: &[LosslessToken],
    ) -> Result<Vec<BoundInputToken>, ()> {
        map_tokens_with(&self.grammar, source, tokens)
    }
}

impl GeneratedJsSubsetFrontend {
    pub fn new() -> Self {
        Self::from_grammar(include_str!("../../grammars/js_subset.gr"))
    }

    pub fn from_grammar(grammar_source: &str) -> Self {
        let grammar = parse_grammar(grammar_source).expect("JS architecture grammar parses");
        let table = build_table(&grammar, TableAlgorithm::Lalr1)
            .expect("checked-in JS grammar builds a deterministic table");
        let root_kind = 10 + grammar.start;
        let error_kind = 2;
        let mut node_kinds = vec![NodeKindSpec {
            id: error_kind,
            name: std::borrow::Cow::Borrowed("error"),
        }];
        node_kinds.extend(
            grammar
                .nonterminals
                .iter()
                .enumerate()
                .map(|(index, name)| NodeKindSpec {
                    id: 10 + index as u16,
                    name: std::borrow::Cow::Owned(name.clone()),
                }),
        );
        let mut token_kinds = js::frontend().spec().token_kinds.to_vec();
        token_kinds.extend([
            TokenKindSpec {
                id: TOKEN_ERROR,
                name: std::borrow::Cow::Borrowed("error"),
                is_trivia: false,
            },
            TokenKindSpec {
                id: TOKEN_MISSING,
                name: std::borrow::Cow::Borrowed("missing"),
                is_trivia: false,
            },
        ]);
        let spec = LanguageSpec {
            id: std::borrow::Cow::Owned(format!("generated-{}", grammar.name)),
            name: std::borrow::Cow::Borrowed("Generated JavaScript grammar test frontend"),
            schema_version: 1,
            grammar_schema_version: grammar.version,
            node_schema_version: 1,
            outline_projection_version: 0,
            facts_schema_version: 0,
            frontend_contract_version: 1,
            root_kind,
            error_kind,
            node_kinds: std::borrow::Cow::Owned(node_kinds),
            fields: std::borrow::Cow::Borrowed(&[]),
            token_kinds: std::borrow::Cow::Owned(token_kinds),
            projection_cuts: std::borrow::Cow::Borrowed(&[]),
            capabilities: Capabilities {
                full_syntax: true,
                incremental: true,
                ..Capabilities::default()
            },
            unsupported: std::borrow::Cow::Borrowed(&[]),
        };
        let terminals = grammar
            .terminals
            .iter()
            .map(|terminal| {
                let (token_kind, flags) = terminal_binding(terminal);
                Some(TerminalBinding { token_kind, flags })
            })
            .collect();
        let productions = grammar
            .productions
            .iter()
            .map(|production| ProductionBinding {
                behavior: ProductionBehavior::Node {
                    kind: 10 + production.lhs,
                    fields: vec![0; production.rhs.len()],
                },
            })
            .collect();
        let binding = GrammarSchemaBinding::bind_entry_with_flags(
            &grammar,
            &table,
            &spec,
            root_kind,
            terminals,
            productions,
            vec![NodeFlags::NONE; grammar.productions.len()],
            RecoveryBinding {
                error_node_kind: error_kind,
                error_node_flags: NodeFlags::ERROR,
                error_token_kind: TOKEN_ERROR,
                error_token_flags: TokenFlags::ERROR,
                missing_token_kind: TOKEN_MISSING,
                missing_token_flags: TokenFlags::MISSING,
            },
        )
        .expect("JS generated grammar/schema binding")
        .with_recovery_policy(GeneratedRecoveryPolicy {
            insertion_terminal: terminal_id(&grammar, "IDENT"),
            synchronization_terminals: vec![terminal_id(&grammar, "SEMI")],
            report_sync_token_as_unexpected: true,
            general_insertion: true,
        })
        .expect("bounded JS missing-expression policy");
        Self {
            grammar,
            table,
            binding,
            spec,
        }
    }

    fn raw_item_end(&self, source: &str, tokens: &[LosslessToken], start: usize) -> usize {
        raw_item_end_at(source, tokens, start)
    }

    pub fn parse_tokens_profiled(
        &self,
        source: &str,
        input: &[BoundInputToken],
        budget: &mut ParseBudget,
        profile: &mut CoreTreeConstructionProfile,
    ) -> Result<BoundEntryOutcome, &'static str> {
        parse_bound_entry_profiled(
            &self.table,
            &self.binding,
            &self.spec,
            source,
            input,
            budget,
            profile,
        )
    }

    pub fn table(&self) -> &ParseTable {
        &self.table
    }

    pub fn terminal_id(&self, name: &str) -> Option<u16> {
        self.grammar
            .terminals
            .iter()
            .position(|terminal| terminal == name)
            .and_then(|index| u16::try_from(index).ok())
    }

    pub fn binding(&self) -> &GrammarSchemaBinding {
        &self.binding
    }

    pub fn map_tokens(
        &self,
        source: &str,
        tokens: &[LosslessToken],
    ) -> Result<Vec<BoundInputToken>, ()> {
        map_tokens_with(&self.grammar, source, tokens)
    }
}

impl Frontend for GeneratedJsSubsetFrontend {
    fn spec(&self) -> &LanguageSpec {
        &self.spec
    }

    fn tokenize(&self, source: &str) -> LexedSource {
        js::frontend().tokenize(source)
    }

    fn tokenize_document(&self, source: &str) -> LexDocument {
        js::frontend().tokenize_document(source)
    }

    fn lex_incremental(
        &self,
        old_source: &str,
        old: &LexDocument,
        edit: &Edit,
        new_source: &str,
    ) -> Result<IncrementalLex, &'static str> {
        js::frontend().lex_incremental(old_source, old, edit, new_source)
    }

    fn reuse_boundary_safe(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        after_raw: usize,
        _node: &code_outline::engine::tree::GreenNode,
    ) -> bool {
        if after_raw == tokens.len() {
            return true;
        }
        match tokens
            .get(after_raw.wrapping_sub(1))
            .map(|token| token.text(source))
        {
            Some(";") => true,
            Some("}") => !tokens
                .iter()
                .skip(after_raw)
                .find(|token| !token.is_trivia())
                .is_some_and(|token| token.text(source) == "else"),
            _ => false,
        }
    }

    fn open_session_state(
        &self,
    ) -> Option<Box<dyn code_outline::engine::session_state::SessionParseState>> {
        let adapter = Arc::new(GeneratedJsEntryAdapter {
            grammar: self.grammar.clone(),
            table: self.table.clone(),
            binding: self.binding.clone(),
            spec: self.spec.clone(),
        });
        Some(Box::new(GeneratedEntrySessionState::new(adapter)))
    }

    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        _plan: code_outline::engine::frontend::ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        let end = self.raw_item_end(source, tokens, start);
        let raw = &tokens[start..end];
        let outcome: BoundEntryOutcome = match self.map_tokens(source, raw) {
            Ok(input) => parse_bound_entry(
                &self.table,
                &self.binding,
                &self.spec,
                source,
                &input,
                budget,
            )?,
            Err(()) => {
                let input = raw
                    .iter()
                    .copied()
                    .map(|token| BoundInputToken {
                        terminal: None,
                        token,
                    })
                    .collect::<Vec<_>>();
                recover_unmapped_entry(&self.binding, &self.spec, &input, budget)?
            }
        };
        Ok(ItemParse {
            node: outcome.node,
            next_token: end,
            diagnostics: outcome.diagnostics,
            ambiguity_forests: outcome.ambiguity.into_iter().collect(),
            status: outcome.status,
        })
    }
}

fn raw_item_end_at(source: &str, tokens: &[LosslessToken], start: usize) -> usize {
    let first = tokens[start].text(source);
    let block_declaration = matches!(first, "function" | "class");
    let mut depth = 0i32;
    for (index, token) in tokens.iter().enumerate().skip(start) {
        if token.is_trivia() {
            continue;
        }
        match token.text(source) {
            "(" | "[" | "{" => depth += 1,
            ")" | "]" | "}" => {
                depth -= 1;
                if token.text(source) == "}" && depth == 0 && block_declaration {
                    return index + 1;
                }
            }
            ";" if depth == 0 => return index + 1,
            _ => {}
        }
    }
    tokens.len()
}

fn map_tokens_with(
    grammar: &Grammar,
    source: &str,
    tokens: &[LosslessToken],
) -> Result<Vec<BoundInputToken>, ()> {
    tokens
        .iter()
        .copied()
        .map(|token| {
            if token.is_trivia() {
                return Ok(BoundInputToken {
                    terminal: None,
                    token,
                });
            }
            let terminal = map_terminal(grammar, token, source).ok_or(())?;
            Ok(BoundInputToken {
                terminal: Some(terminal),
                token,
            })
        })
        .collect()
}

fn terminal_binding(name: &str) -> (u16, TokenFlags) {
    match name {
        "IDENT" | "TRUE" | "FALSE" | "NULL" | "THIS" | "VAR" | "LET" | "CONST" | "FUNCTION"
        | "RETURN" | "IF" | "ELSE" | "WHILE" | "CLASS" | "EXTENDS" | "NEW" => {
            (js::TOK_IDENT, TokenFlags::NONE)
        }
        "NUMBER" => (js::TOK_NUMBER, TokenFlags::NONE),
        "STRING" => (js::TOK_STRING, TokenFlags::NONE),
        _ => (js::TOK_PUNCT, TokenFlags::NONE),
    }
}

fn terminal_id(grammar: &Grammar, name: &str) -> u16 {
    grammar
        .terminals
        .iter()
        .position(|terminal| terminal == name)
        .expect("terminal in checked-in JS grammar") as u16
}

fn map_terminal(grammar: &Grammar, token: LosslessToken, source: &str) -> Option<u16> {
    let text = token.text(source);
    let terminal_name = match token.kind {
        js::TOK_IDENT => match text {
            "true" => "TRUE",
            "false" => "FALSE",
            "null" => "NULL",
            "this" => "THIS",
            "var" => "VAR",
            "let" => "LET",
            "const" => "CONST",
            "function" => "FUNCTION",
            "return" => "RETURN",
            "if" => "IF",
            "else" => "ELSE",
            "while" => "WHILE",
            "class" => "CLASS",
            "extends" => "EXTENDS",
            "new" => "NEW",
            _ => "IDENT",
        },
        js::TOK_NUMBER => "NUMBER",
        js::TOK_STRING => "STRING",
        js::TOK_PUNCT => match text {
            "(" => "LPAREN",
            ")" => "RPAREN",
            "{" => "LBRACE",
            "}" => "RBRACE",
            "[" => "LBRACKET",
            "]" => "RBRACKET",
            ";" => "SEMI",
            "," => "COMMA",
            "." => "DOT",
            ":" => "COLON",
            "=" => "ASSIGN",
            "+" => "PLUS",
            "-" => "MINUS",
            "*" => "STAR",
            "/" => "SLASH",
            "%" => "PERCENT",
            "!" => "BANG",
            "==" | "===" => "EQ",
            "!=" | "!==" => "NEQ",
            "<" => "LT",
            ">" => "GT",
            "<=" => "LE",
            ">=" => "GE",
            "&&" => "AND_AND",
            "||" => "OR_OR",
            _ => return None,
        },
        _ => return None,
    };
    grammar
        .terminals
        .iter()
        .position(|terminal| terminal == terminal_name)
        .map(|index| index as u16)
}
