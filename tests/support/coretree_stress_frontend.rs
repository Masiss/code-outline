//! Synthetic-token Frontend fixture for generated CoreTree architecture stress tests.

#![cfg(feature = "grammar-dev")]

use code_outline::engine::budget::ParseBudget;

use code_outline::engine::frontend::{Frontend, ItemParse, ParsePlan};
use code_outline::engine::grammar::lr::{ParseTable, TableAlgorithm, build_table};
use code_outline::engine::grammar::semantics::coretree_binding::{
    GeneratedRecoveryPolicy, GrammarSchemaBinding, ProductionBehavior, ProductionBinding,
    RecoveryBinding, TerminalBinding,
};
use code_outline::engine::grammar::semantics::coretree_parser::{
    BoundEntryOutcome, BoundInputToken, parse_bound_entry, recover_unmapped_entry,
};
use code_outline::engine::grammar::{Grammar, parse_grammar};
use code_outline::engine::lex::{LexedSource, LosslessToken};
use code_outline::engine::lex_incremental::{
    IncrementalLex, LexCheckpoint, LexDocument, ReusedTokenSegment,
};
use code_outline::engine::schema::{
    Capabilities, FIRST_CUSTOM_TOKEN, LanguageSpec, NodeFlags, NodeKindSpec, TokenFlags,
    TokenKindSpec,
};

use code_outline::engine::source::Edit;

pub struct StressFrontend {
    grammar: Grammar,
    table: ParseTable,
    binding: GrammarSchemaBinding,
    spec: &'static LanguageSpec,
    trivia_kind: u16,
    error_token_kind: u16,
}

impl StressFrontend {
    pub fn build(source: &str) -> Self {
        let grammar = parse_grammar(source).expect("stress grammar parses");
        let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("stress table builds");
        let root_kind = 10 + grammar.start;
        let error_kind = 2;
        let mut node_kinds = vec![NodeKindSpec {
            id: error_kind,
            name: "error",
        }];
        for (index, name) in grammar.nonterminals.iter().enumerate() {
            node_kinds.push(NodeKindSpec {
                id: 10 + index as u16,
                name: Box::leak(name.clone().into_boxed_str()),
            });
        }
        let token_base = FIRST_CUSTOM_TOKEN;
        let mut token_kinds = grammar
            .terminals
            .iter()
            .enumerate()
            .map(|(index, name)| TokenKindSpec {
                id: token_base + index as u16,
                name: Box::leak(name.clone().into_boxed_str()),
                is_trivia: false,
            })
            .collect::<Vec<_>>();
        let trivia_kind = token_base + grammar.terminals.len() as u16;
        let error_token_kind = trivia_kind + 1;
        let missing_token_kind = error_token_kind + 1;
        token_kinds.extend([
            TokenKindSpec {
                id: trivia_kind,
                name: "WHITESPACE",
                is_trivia: true,
            },
            TokenKindSpec {
                id: error_token_kind,
                name: "ERROR_TOKEN",
                is_trivia: false,
            },
            TokenKindSpec {
                id: missing_token_kind,
                name: "MISSING_TOKEN",
                is_trivia: false,
            },
        ]);
        let node_kinds = Box::leak(node_kinds.into_boxed_slice());
        let token_kinds = Box::leak(token_kinds.into_boxed_slice());
        let id = Box::leak(format!("stress-{}", grammar.name).into_boxed_str());
        let name = Box::leak(format!("{} stress fixture", grammar.name).into_boxed_str());
        let spec = Box::leak(Box::new(LanguageSpec {
            id,
            name,
            schema_version: 1,
            grammar_schema_version: grammar.version,
            node_schema_version: 1,
            outline_projection_version: 0,
            facts_schema_version: 0,
            frontend_contract_version: 1,
            root_kind,
            error_kind,
            node_kinds,
            fields: &[],
            token_kinds,
            projection_cuts: &[],
            capabilities: Capabilities {
                full_syntax: true,
                incremental: true,
                ..Capabilities::default()
            },
            unsupported: &[],
        }));
        let terminals = grammar
            .terminals
            .iter()
            .enumerate()
            .map(|(index, _)| {
                Some(TerminalBinding {
                    token_kind: token_base + index as u16,
                    flags: TokenFlags::NONE,
                })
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
            spec,
            root_kind,
            terminals,
            productions,
            vec![NodeFlags::NONE; grammar.productions.len()],
            RecoveryBinding {
                error_node_kind: error_kind,
                error_node_flags: NodeFlags::ERROR,
                error_token_kind,
                error_token_flags: TokenFlags::ERROR,
                missing_token_kind,
                missing_token_flags: TokenFlags::MISSING,
            },
        )
        .expect("generic grammar/schema binding");
        let binding = if matches!(
            grammar.name.as_str(),
            "javascript_context_stress" | "js_subset"
        ) {
            let terminal_id = |name: &str| {
                grammar
                    .terminals
                    .iter()
                    .position(|terminal| terminal == name)
                    .map(|index| index as u16)
            };
            binding
                .with_recovery_policy(GeneratedRecoveryPolicy {
                    insertion_terminal: terminal_id("IDENT").expect("IDENT terminal"),
                    synchronization_terminals: ["SEMI", "LINE_TERMINATOR"]
                        .into_iter()
                        .filter_map(terminal_id)
                        .collect(),
                    report_sync_token_as_unexpected: false,
                    general_insertion: true,
                })
                .expect("bounded recovery policy")
        } else {
            binding
        };
        Self {
            grammar,
            table,
            binding,
            spec,
            trivia_kind,
            error_token_kind,
        }
    }

    fn terminal_id(&self, name: &str) -> Option<u16> {
        self.grammar
            .terminals
            .iter()
            .position(|terminal| terminal == name)
            .map(|index| index as u16)
    }

    fn item_end(&self, source: &str, tokens: &[LosslessToken], start: usize) -> usize {
        tokens
            .iter()
            .enumerate()
            .skip(start)
            .find(|(_, token)| token.is_trivia() && token.text(source).contains('\n'))
            .map_or(tokens.len(), |(index, _)| index)
    }

    fn map_item(&self, source: &str, tokens: &[LosslessToken]) -> Result<Vec<BoundInputToken>, ()> {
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
                let terminal = self.terminal_id(token.text(source)).ok_or(())?;
                Ok(BoundInputToken {
                    terminal: Some(terminal),
                    token,
                })
            })
            .collect()
    }
}

impl Frontend for StressFrontend {
    fn spec(&self) -> &'static LanguageSpec {
        self.spec
    }

    fn reuse_boundary_safe(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        after_raw: usize,
        _node: &code_outline::engine::tree::GreenNode,
    ) -> bool {
        tokens
            .get(after_raw)
            .is_some_and(|token| token.is_trivia() && token.text(source).contains('\n'))
            || after_raw == tokens.len()
    }

    fn tokenize(&self, source: &str) -> LexedSource {
        let mut tokens = Vec::new();
        let bytes = source.as_bytes();
        let mut offset = 0;
        while offset < bytes.len() {
            let start = offset;
            let trivia = bytes[offset].is_ascii_whitespace();
            offset += 1;
            while offset < bytes.len() && bytes[offset].is_ascii_whitespace() == trivia {
                offset += 1;
            }
            if !trivia {
                while offset < bytes.len()
                    && !bytes[offset].is_ascii_whitespace()
                    && (bytes[offset].is_ascii_alphanumeric() || bytes[offset] == b'_')
                {
                    offset += 1;
                }
            }
            let span = code_outline::engine::source::EngineSpan::new(start as u32, offset as u32);
            let text = &source[start..offset];
            let (kind, flags) = if trivia {
                (self.trivia_kind, TokenFlags::TRIVIA)
            } else if let Some(terminal) = self.terminal_id(text) {
                (
                    self.binding.terminal(terminal).unwrap().token_kind,
                    TokenFlags::NONE,
                )
            } else {
                (self.error_token_kind, TokenFlags::ERROR)
            };
            tokens.push(LosslessToken::new(kind, span, flags));
        }
        LexedSource {
            tokens,
            diagnostics: Vec::new(),
        }
    }

    fn tokenize_document(&self, source: &str) -> LexDocument {
        checkpoint_document(self.tokenize(source))
    }

    fn lex_incremental(
        &self,
        old_source: &str,
        old: &LexDocument,
        edit: &Edit,
        new_source: &str,
    ) -> Result<IncrementalLex, &'static str> {
        let document = self.tokenize_document(new_source);
        let old_tokens = &old.lexed.tokens;
        let new_tokens = &document.lexed.tokens;
        let mut prefix = 0usize;
        while prefix < old_tokens.len().min(new_tokens.len())
            && old_tokens[prefix].span.end <= edit.start
            && new_tokens[prefix].span.end <= edit.start
            && same_token(
                old_source,
                old_tokens[prefix],
                new_source,
                new_tokens[prefix],
            )
        {
            prefix += 1;
        }
        let old_suffix_start = edit.end;
        let new_suffix_start = edit.start + edit.replacement.len() as u32;
        let mut suffix = 0usize;
        while suffix < old_tokens.len().saturating_sub(prefix)
            && suffix < new_tokens.len().saturating_sub(prefix)
        {
            let old_index = old_tokens.len() - suffix - 1;
            let new_index = new_tokens.len() - suffix - 1;
            let old_token = old_tokens[old_index];
            let new_token = new_tokens[new_index];
            if old_token.span.start < old_suffix_start
                || new_token.span.start < new_suffix_start
                || !same_token(old_source, old_token, new_source, new_token)
            {
                break;
            }
            suffix += 1;
        }
        let mut reused_segments = Vec::new();
        if prefix > 0 {
            reused_segments.push(ReusedTokenSegment {
                old_start: 0,
                old_end: prefix,
                new_start: 0,
                new_end: prefix,
                span_delta: 0,
            });
        }
        if suffix > 0 {
            let old_start = old_tokens.len() - suffix;
            let new_start = new_tokens.len() - suffix;
            let delta = i64::from(new_tokens[new_start].span.start)
                - i64::from(old_tokens[old_start].span.start);
            reused_segments.push(ReusedTokenSegment {
                old_start,
                old_end: old_tokens.len(),
                new_start,
                new_end: new_tokens.len(),
                span_delta: delta,
            });
        }
        Ok(IncrementalLex {
            document,
            bytes_scanned: new_source.len() as u64,
            reused_prefix_tokens: prefix as u64,
            reused_tail_tokens: suffix as u64,
            reused_segments,
            converged: true,
        })
    }

    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        _plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        let end = self.item_end(source, tokens, start);
        let raw = &tokens[start..end];
        let outcome: BoundEntryOutcome = match self.map_item(source, raw) {
            Ok(input) => parse_bound_entry(
                &self.table,
                &self.binding,
                self.spec,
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
                recover_unmapped_entry(&self.binding, self.spec, &input, budget)?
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

fn checkpoint_document(lexed: LexedSource) -> LexDocument {
    let mut checkpoints = Vec::with_capacity(lexed.tokens.len() + 1);
    checkpoints.push(LexCheckpoint {
        byte_offset: 0,
        horizon: 0,
        state_start: 0,
        state_len: 0,
        diagnostic_marker: 0,
    });
    for token in &lexed.tokens {
        checkpoints.push(LexCheckpoint {
            byte_offset: token.span.end,
            horizon: token.span.end,
            state_start: 0,
            state_len: 0,
            diagnostic_marker: 0,
        });
    }
    LexDocument {
        lexed,
        checkpoints,
        states: Vec::new(),
    }
}

fn same_token(old_source: &str, old: LosslessToken, new_source: &str, new: LosslessToken) -> bool {
    old.kind == new.kind && old.flags == new.flags && old.text(old_source) == new.text(new_source)
}

pub const STRESS_CASES: [(&str, &str, &[&str], &[&str]); 6] = [
    (
        "rust",
        include_str!("../../grammars/stress/rust_stress.gr"),
        &["FN", "IDENT", "LPAREN", "RPAREN", "LBRACE", "RBRACE"],
        &[
            "FN", "IDENT", "LPAREN", "RPAREN", "LBRACE", "PLUS", "RBRACE",
        ],
    ),
    (
        "c",
        include_str!("../../grammars/stress/c_stress.gr"),
        &["INT", "IDENT", "SEMI"],
        &["INT", "ASSIGN", "SEMI"],
    ),
    (
        "cpp",
        include_str!("../../grammars/stress/cpp_stress.gr"),
        &["INT", "IDENT", "SEMI"],
        &["INT", "ASSIGN", "SEMI"],
    ),
    (
        "csharp",
        include_str!("../../grammars/stress/csharp_stress.gr"),
        &["CLASS", "IDENT", "LBRACE", "RBRACE"],
        &["CLASS", "IDENT", "LBRACE", "RETURN", "RBRACE"],
    ),
    (
        "javascript-context",
        include_str!("../../grammars/stress/javascript_context.gr"),
        &["LET", "IDENT", "ASSIGN", "NUMBER", "SEMI"],
        &["LET", "LBRACKET", "IDENT", "RBRACKET", "ASSIGN", "SEMI"],
    ),
    (
        "javascript-full-subset",
        include_str!("../../grammars/js_subset.gr"),
        &["LET", "IDENT", "ASSIGN", "NUMBER", "SEMI"],
        &["LET", "IDENT", "ASSIGN", "SEMI"],
    ),
];

pub fn canonical_line(names: &[&str]) -> String {
    names.join(" ")
}
