#![cfg(feature = "grammar-dev")]

use code_outline::engine::budget::{ParseBudget, ParseLimits};
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::events::{EventBuffer, event_buffer_to_green};
use code_outline::engine::frontend::{Frontend, ItemParse, ParsePlan, parse};
use code_outline::engine::frontends::javascript as js;
use code_outline::engine::grammar::lr::{ParseTable, TableAlgorithm, build_table};
use code_outline::engine::grammar::parse_grammar;
use code_outline::engine::grammar::research::runtime::compact_fused::FusedSemanticTables;
use code_outline::engine::grammar::semantics::CoreTreeConstructionProfile;
use code_outline::engine::grammar::semantics::coretree_binding::{
    GrammarSchemaBinding, ProductionBehavior, ProductionBinding, RecoveryBinding, TerminalBinding,
};
use code_outline::engine::grammar::semantics::coretree_parser::{
    BoundAmbiguityResolver, BoundEntryOutcome, BoundInputToken, parse_bound_entry,
    parse_bound_entry_fused, parse_bound_entry_profiled, parse_bound_entry_with_resolver,
    recover_unmapped_entry,
};
use code_outline::engine::grammar::{Grammar, SymbolId};
use code_outline::engine::lex::{LexedSource, LosslessToken};
use code_outline::engine::lex_incremental::{IncrementalLex, LexDocument};
use code_outline::engine::schema::{LanguageSpec, NodeFlags, TokenFlags};
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::engine::tree::{CoreTree, GreenChild, GreenNode};
use std::sync::OnceLock;

const GRAMMAR_SOURCE: &str = "grammar js_expr_frontend version 1 start statement\n\
    token IDENT\n\
    token NUMBER\n\
    token PLUS\n\
    token SEMI\n\
    token WS\n\
    token COMMENT\n\
    token DOC_COMMENT\n\
    rule statement : expression SEMI ;\n\
    rule expression : expression PLUS atom | atom ;\n\
    rule atom : IDENT | NUMBER ;\n";

const AMBIGUOUS_GRAMMAR_SOURCE: &str = "grammar js_expr_ambiguous version 1 start statement\n\
    token IDENT\n\
    token NUMBER\n\
    token PLUS\n\
    token SEMI\n\
    token WS\n\
    token COMMENT\n\
    token DOC_COMMENT\n\
    rule statement : expression SEMI ;\n\
    rule expression glr : expression PLUS expression | atom ;\n\
    rule atom : IDENT | NUMBER ;\n";

struct GeneratedExprFrontend {
    base: &'static dyn Frontend,
    grammar: Grammar,
    table: ParseTable,
    binding: GrammarSchemaBinding,
}

impl GeneratedExprFrontend {
    fn build(grammar_source: &str) -> Self {
        let base = js::frontend();
        let spec = base.spec();
        let grammar = parse_grammar(grammar_source).expect("test grammar");
        let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("test table");
        let terminals = grammar
            .terminals
            .iter()
            .map(|name| {
                let (token_kind, flags) = match name.as_str() {
                    "IDENT" => (js::TOK_IDENT, TokenFlags::NONE),
                    "NUMBER" => (js::TOK_NUMBER, TokenFlags::NONE),
                    "PLUS" | "SEMI" => (js::TOK_PUNCT, TokenFlags::NONE),
                    "WS" => (js::TOK_WHITESPACE, TokenFlags::TRIVIA),
                    "COMMENT" => (js::TOK_COMMENT, TokenFlags::TRIVIA),
                    "DOC_COMMENT" => (js::TOK_DOC_COMMENT, TokenFlags::TRIVIA),
                    _ => panic!("unmapped test terminal {name}"),
                };
                Some(TerminalBinding { token_kind, flags })
            })
            .collect();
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
                    ("statement", ["expression", "SEMI"]) => ProductionBehavior::Node {
                        kind: js::EXPRESSION_STATEMENT,
                        fields: vec![js::FIELD_VALUE, 0],
                    },
                    ("expression", ["expression", "PLUS", "atom"])
                    | ("expression", ["expression", "PLUS", "expression"]) => {
                        ProductionBehavior::Node {
                            kind: js::BINARY_EXPRESSION,
                            fields: vec![js::FIELD_LEFT, 0, js::FIELD_RIGHT],
                        }
                    }
                    ("expression", ["atom"]) => ProductionBehavior::Transparent,
                    ("atom", ["IDENT"]) => ProductionBehavior::Node {
                        kind: js::IDENTIFIER,
                        fields: vec![0],
                    },
                    ("atom", ["NUMBER"]) => ProductionBehavior::Node {
                        kind: js::NUMBER,
                        fields: vec![0],
                    },
                    _ => panic!("unmapped test production {lhs} -> {rhs:?}"),
                };
                ProductionBinding { behavior }
            })
            .collect::<Vec<_>>();
        let production_flags = grammar
            .productions
            .iter()
            .map(|production| {
                if grammar.nonterminals[production.lhs as usize] == "statement" {
                    NodeFlags::TOP_ITEM
                } else {
                    NodeFlags::NONE
                }
            })
            .collect();
        let binding = GrammarSchemaBinding::bind_entry_with_flags(
            &grammar,
            &table,
            spec,
            js::EXPRESSION_STATEMENT,
            terminals,
            productions,
            production_flags,
            RecoveryBinding {
                error_node_kind: js::ERROR,
                error_node_flags: NodeFlags::ERROR,
                error_token_kind: js::TOK_PUNCT,
                error_token_flags: TokenFlags::ERROR,
                missing_token_kind: js::TOK_PUNCT,
                missing_token_flags: TokenFlags::MISSING,
            },
        )
        .expect("entry binding");
        Self {
            base,
            grammar,
            table,
            binding,
        }
    }

    fn raw_item_end(&self, source: &str, tokens: &[LosslessToken], start: usize) -> Option<usize> {
        tokens
            .iter()
            .enumerate()
            .skip(start)
            .find(|(_, token)| !token.is_trivia() && token.text(source) == ";")
            .map(|(index, _)| index + 1)
    }

    fn map_item_tokens(
        &self,
        source: &str,
        tokens: &[LosslessToken],
    ) -> Result<Vec<BoundInputToken>, &'static str> {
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
                let name = match (token.kind, token.text(source)) {
                    (js::TOK_IDENT, _) => "IDENT",
                    (js::TOK_NUMBER, _) => "NUMBER",
                    (js::TOK_PUNCT, "+") => "PLUS",
                    (js::TOK_PUNCT, ";") => "SEMI",
                    _ => return Err("generated_subset_unsupported_token"),
                };
                Ok(BoundInputToken {
                    terminal: Some(
                        self.grammar
                            .terminal_id(name)
                            .ok_or("generated_terminal_missing")?,
                    ),
                    token,
                })
            })
            .collect()
    }
}

impl Frontend for GeneratedExprFrontend {
    fn spec(&self) -> &'static LanguageSpec {
        self.base.spec()
    }

    fn tokenize(&self, source: &str) -> LexedSource {
        self.base.tokenize(source)
    }

    fn tokenize_document(&self, source: &str) -> LexDocument {
        self.base.tokenize_document(source)
    }

    fn lex_incremental(
        &self,
        old_source: &str,
        old: &LexDocument,
        edit: &Edit,
        new_source: &str,
    ) -> Result<IncrementalLex, &'static str> {
        self.base.lex_incremental(old_source, old, edit, new_source)
    }

    fn supports_plan(&self, plan: ParsePlan) -> bool {
        plan == ParsePlan::FullSyntax
    }

    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        _plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        let end = self
            .raw_item_end(source, tokens, start)
            .ok_or("generated_subset_requires_semicolon")?;
        let item_tokens = &tokens[start..end];
        let outcome: BoundEntryOutcome = match self.map_item_tokens(source, item_tokens) {
            Ok(mapped) => parse_bound_entry(
                &self.table,
                &self.binding,
                self.spec(),
                source,
                &mapped,
                budget,
            )?,
            Err(_) => {
                let unmapped = item_tokens
                    .iter()
                    .copied()
                    .map(|token| BoundInputToken {
                        terminal: None,
                        token,
                    })
                    .collect::<Vec<_>>();
                recover_unmapped_entry(&self.binding, self.spec(), &unmapped, budget)?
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

    fn item_trees_are_trivia_normalized(&self) -> bool {
        true
    }

    fn reuse_boundary_safe(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        after_raw: usize,
        node: &GreenNode,
    ) -> bool {
        node.is_clean_top_item()
            && after_raw > 0
            && tokens
                .get(after_raw - 1)
                .is_some_and(|token| token.kind == js::TOK_PUNCT && token.text(source) == ";")
    }
}

static GENERATED: OnceLock<GeneratedExprFrontend> = OnceLock::new();
static AMBIGUOUS: OnceLock<GeneratedExprFrontend> = OnceLock::new();

fn generated() -> &'static GeneratedExprFrontend {
    GENERATED.get_or_init(|| GeneratedExprFrontend::build(GRAMMAR_SOURCE))
}

fn ambiguous() -> &'static GeneratedExprFrontend {
    AMBIGUOUS.get_or_init(|| GeneratedExprFrontend::build(AMBIGUOUS_GRAMMAR_SOURCE))
}

fn emit_node(node: &GreenNode, field: u16, events: &mut EventBuffer) {
    events.start_node(node.kind, field, node.flags);
    for child in node.children.iter() {
        match child {
            GreenChild::Node { field, node } => emit_node(node, *field, events),
            GreenChild::Token(token) => events.token(token.kind, token.width, token.flags),
        }
    }
    events.finish_node();
}

fn assert_same_tree(left: &CoreTree, right: &CoreTree) {
    assert_eq!(left.structural_dump(), right.structural_dump());
}

struct LastAlternative;

impl BoundAmbiguityResolver for LastAlternative {
    fn select(&self, forest: &code_outline::engine::tree::AmbiguityForest) -> Option<usize> {
        forest.alternatives.len().checked_sub(1)
    }
}

#[test]
fn generated_lr_entry_flows_through_frontend_events_and_incremental_reuse() {
    let source = "alpha /* left */ + 2;\nbeta + 3;\n";
    let candidate = parse(
        generated(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("generated Frontend parse");
    let reference = parse(
        js::frontend(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("production JS parse");
    assert_eq!(candidate.status, ParseStatus::Complete);
    assert_eq!(reference.status, ParseStatus::Complete);
    assert_same_tree(&candidate.tree, &reference.tree);
    candidate.tree.validate_lossless(source).unwrap();
    candidate.tree.validate_schema(generated().spec()).unwrap();

    let mut events = EventBuffer::new();
    emit_node(&candidate.tree.root, 0, &mut events);
    let event_tree = CoreTree::new(event_buffer_to_green(&events).unwrap());
    assert_same_tree(&candidate.tree, &event_tree);

    let mut session = IncrementalSession::open(
        generated(),
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let old = session.snapshot();
    let old_first = match &old.tree.root.children[0] {
        GreenChild::Node { node, .. } => std::sync::Arc::clone(node),
        child => panic!("expected first item node, got width {}", child.width()),
    };
    let edit_at = session.source().as_ref().find("beta + 3").unwrap() as u32 + 7;
    let edited = session
        .apply_edit(Edit::new(edit_at, edit_at + 1, "4"))
        .expect("incremental generated edit");
    assert_eq!(edited.status, ParseStatus::Complete);
    assert!(edited.work.reused_nodes > 0, "expected prefix item reuse");
    assert!(std::sync::Arc::ptr_eq(
        &old_first,
        match &edited.tree.root.children[0] {
            GreenChild::Node { node, .. } => node,
            child => panic!("expected first item node, got width {}", child.width()),
        }
    ));
    let fresh = parse(
        generated(),
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_same_tree(&edited.tree, &fresh.tree);
}

#[test]
fn unsupported_and_malformed_generated_syntax_fails_closed_losslessly() {
    for source in ["alpha * beta;\n", "alpha + ;\n"] {
        let result = parse(
            generated(),
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(result.status, ParseStatus::Recovered);
        result.tree.validate_lossless(source).unwrap();
    }
}

#[test]
fn generated_glr_returns_explicit_ambiguity_and_enforces_branch_cap() {
    let source = "alpha + beta + gamma;\n";
    let result = parse(
        ambiguous(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(
        result.status,
        ParseStatus::Partial("ambiguous_generated_parse")
    );
    assert_eq!(
        result.diagnostics[0].kind,
        code_outline::engine::diagnostics::DiagnosticKind::Ambiguity
    );
    assert_eq!(result.ambiguity_forests.len(), 1);
    let forest = &result.ambiguity_forests[0];
    assert!(forest.alternatives.len() >= 2);
    assert_eq!(forest.selected, None);
    let item_width = source.find('\n').unwrap() as u32;
    assert_eq!(
        forest.span,
        code_outline::engine::source::EngineSpan::new(0, item_width)
    );
    assert!(
        forest
            .alternatives
            .iter()
            .all(|alternative| alternative.width == item_width)
    );
    result.tree.validate_lossless(source).unwrap();

    let frontend = ambiguous();
    let lexed = frontend.tokenize(source);
    let item_end = frontend
        .raw_item_end(source, &lexed.tokens, 0)
        .expect("semicolon item boundary");
    let mapped = frontend
        .map_item_tokens(source, &lexed.tokens[..item_end])
        .expect("all ambiguity tokens map");
    let mut budget = ParseBudget::new(ParseLimits::default(), source.len());
    let resolved = parse_bound_entry_with_resolver(
        &frontend.table,
        &frontend.binding,
        frontend.spec(),
        source,
        &mapped,
        &mut budget,
        Some(&LastAlternative),
    )
    .unwrap();
    assert_eq!(resolved.status, ParseStatus::Complete);
    let selected_forest = resolved.ambiguity.expect("resolver preserves forest");
    assert_eq!(
        selected_forest.selected,
        Some(selected_forest.alternatives.len() - 1)
    );
    assert!(std::sync::Arc::ptr_eq(
        &resolved.node,
        selected_forest.selected_node().unwrap()
    ));

    let limits = ParseLimits {
        max_glr_branches: 1,
        ..ParseLimits::default()
    };
    let limited = parse(ambiguous(), source, ParsePlan::FullSyntax, limits).unwrap();
    assert_eq!(
        limited.status,
        ParseStatus::ResourceExceeded("max_glr_branches")
    );
    limited.tree.validate_lossless(source).unwrap();
}

#[test]
fn generated_recovery_covers_bad_item_and_resumes_at_next_boundary() {
    let source = "alpha + ;\nbeta + 3;\n";
    let result = parse(
        generated(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, ParseStatus::Recovered);
    assert!(
        result.diagnostics.iter().any(|diag| {
            diag.kind == code_outline::engine::diagnostics::DiagnosticKind::Recovery
        })
    );
    result.tree.validate_lossless(source).unwrap();
    let item_kinds = result
        .tree
        .root
        .children
        .iter()
        .filter_map(|child| match child {
            GreenChild::Node { node, .. } => Some(node.kind),
            GreenChild::Token(_) => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(item_kinds[0], js::ERROR);
    assert_eq!(item_kinds[1], js::EXPRESSION_STATEMENT);

    let limits = ParseLimits {
        max_recovery_attempts: 0,
        ..ParseLimits::default()
    };
    let limited = parse(generated(), source, ParsePlan::FullSyntax, limits).unwrap();
    assert_eq!(
        limited.status,
        ParseStatus::ResourceExceeded("max_recovery_attempts")
    );
    limited.tree.validate_lossless(source).unwrap();
}

#[test]
fn generated_entry_obeys_the_core_step_budget() {
    let source = "alpha + 2;\n";
    let limits = ParseLimits {
        max_steps: 1,
        ..ParseLimits::default()
    };
    let result = parse(generated(), source, ParsePlan::FullSyntax, limits).unwrap();
    assert_eq!(result.status, ParseStatus::ResourceExceeded("max_steps"));
    result.tree.validate_lossless(source).unwrap();

    let limits = ParseLimits {
        max_depth: 1,
        ..ParseLimits::default()
    };
    let result = parse(generated(), source, ParsePlan::FullSyntax, limits).unwrap();
    assert_eq!(result.status, ParseStatus::ResourceExceeded("max_depth"));
    result.tree.validate_lossless(source).unwrap();
}

#[test]
fn generated_frontend_long_edit_history_reclaims_old_snapshots() {
    let item_count = 24usize;
    let mut source = String::new();
    for index in 0..item_count {
        source.push_str(&format!("value{index} + 0;\n"));
    }
    let mut session = IncrementalSession::open(
        generated(),
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let marker = format!("value{} + 0", item_count - 1);
    let mut old_roots = Vec::new();
    let mut old_sources = Vec::new();

    for _ in 0..64 {
        let snapshot = session.snapshot();
        old_roots.push(std::sync::Arc::downgrade(&snapshot.tree.root));
        old_sources.push(std::sync::Arc::downgrade(&snapshot.source));
        let current = session.source().as_ref().to_owned();
        let plain = format!("{marker};");
        let (edit_start, edit_end, replacement) = if let Some(at) = current.find(&plain) {
            let pos = at + marker.len();
            (pos as u32, pos as u32, " + 0")
        } else {
            let extended = format!("{marker} + 0;");
            let at = current.find(&extended).expect("extended trailing marker");
            let pos = at + marker.len();
            (pos as u32, (pos + 4) as u32, "")
        };
        let result = session
            .apply_edit(Edit::new(edit_start, edit_end, replacement))
            .expect("generated incremental edit");
        assert_eq!(result.status, ParseStatus::Complete);
        assert!(result.work.reused_nodes >= (item_count - 1) as u64);
        let fresh = parse(
            generated(),
            session.source().as_ref(),
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("fresh generated parse");
        assert_same_tree(&result.tree, &fresh.tree);
        drop(snapshot);
        assert!(old_roots.last().unwrap().upgrade().is_none());
        assert!(old_sources.last().unwrap().upgrade().is_none());
    }
    assert!(old_roots.iter().all(|weak| weak.upgrade().is_none()));
    assert!(old_sources.iter().all(|weak| weak.upgrade().is_none()));
}

#[test]
fn generated_coretree_fused_dispatch_matches_reference_with_semantic_work() {
    let frontend = js::generated::GeneratedJsFrontend::new();
    let source = "function add(a, b) { return a + b; }\nconst answer = add(20, 22);\n";
    let lexed = frontend.tokenize(source);
    let input = frontend
        .map_tokens(source, &lexed.tokens)
        .expect("mapped tokens");

    let mut reference_budget = ParseBudget::new(ParseLimits::default(), source.len());
    let mut reference_profile = CoreTreeConstructionProfile::default();
    let reference = parse_bound_entry_profiled(
        frontend.table(),
        frontend.binding(),
        frontend.spec(),
        source,
        &input,
        &mut reference_budget,
        &mut reference_profile,
    )
    .expect("reference semantic parse");

    let mut fused_budget = ParseBudget::new(ParseLimits::default(), source.len());
    let mut fused_profile = CoreTreeConstructionProfile::default();
    let fused = frontend
        .parse_tokens_profiled(source, &input, &mut fused_budget, &mut fused_profile)
        .expect("fused semantic parse");

    assert_eq!(fused.status, reference.status);
    assert_eq!(fused.diagnostics, reference.diagnostics);
    assert_eq!(
        format!("{:#?}", fused.node),
        format!("{:#?}", reference.node)
    );
    assert_eq!(fused.node.width as usize, source.len());
    assert_eq!(fused_budget.counters(), reference_budget.counters());
    assert_eq!(
        fused_profile.logical_actions,
        reference_profile.logical_actions
    );
    assert_eq!(
        fused_profile.used_productions,
        reference_profile.used_productions
    );
    assert!(
        fused_profile.physical_dispatches < reference_profile.physical_dispatches,
        "fused physical dispatches {} must beat reference {}",
        fused_profile.physical_dispatches,
        reference_profile.physical_dispatches
    );
    assert!(fused_profile.logical_actions > 0);
    assert!(fused_profile.physical_dispatches > 0);
    assert!(
        fused_profile.fused_batches > 0,
        "expected fused semantic dispatch"
    );
    assert!(fused_profile.fused_actions >= fused_profile.fused_batches * 2);
    assert!(fused_profile.logical_actions >= fused_profile.fused_actions);
}

#[test]
fn generated_coretree_fused_dispatch_preserves_resource_limits_and_recovery() {
    let frontend = js::generated::GeneratedJsFrontend::new();
    for source in [
        "function add(a, b) { return a + b; }\nconst answer = add(20, 22);\n",
        "const = ;\nlet recovered = 1;\n",
    ] {
        let lexed = frontend.tokenize(source);
        let input = frontend
            .map_tokens(source, &lexed.tokens)
            .expect("mapped tokens");
        for max_steps in (0..48).chain([10_000]) {
            let limits = ParseLimits {
                max_steps,
                ..ParseLimits::default()
            };
            let mut reference_budget = ParseBudget::new(limits, source.len());
            let reference = parse_bound_entry(
                frontend.table(),
                frontend.binding(),
                frontend.spec(),
                source,
                &input,
                &mut reference_budget,
            );
            let mut fused_budget = ParseBudget::new(limits, source.len());
            let fused = frontend.parse_tokens_profiled(
                source,
                &input,
                &mut fused_budget,
                &mut CoreTreeConstructionProfile::default(),
            );
            assert_eq!(
                reference.as_ref().map(|result| result.status),
                fused.as_ref().map(|result| result.status)
            );
            assert_eq!(
                reference.as_ref().map(|result| &result.diagnostics),
                fused.as_ref().map(|result| &result.diagnostics)
            );
            assert_eq!(
                reference
                    .as_ref()
                    .map(|result| format!("{:#?}", result.node)),
                fused.as_ref().map(|result| format!("{:#?}", result.node))
            );
            assert_eq!(reference_budget.counters(), fused_budget.counters());
        }
    }
}

#[test]
fn fused_coretree_conflicts_handoff_to_glr_at_the_current_state() {
    let frontend = ambiguous();
    let source = "1 + 2 + 3;";
    let tokens = frontend.base.tokenize(source);
    let input = frontend
        .map_item_tokens(source, &tokens.tokens)
        .expect("mapped ambiguous expression");
    let fused_tables = FusedSemanticTables::build(&frontend.table);
    assert!(fused_tables.supported());

    for max_glr_branches in [1, 2, 16] {
        let limits = ParseLimits {
            max_glr_branches,
            ..ParseLimits::default()
        };
        let mut reference_budget = ParseBudget::new(limits, source.len());
        let reference = parse_bound_entry(
            &frontend.table,
            &frontend.binding,
            frontend.base.spec(),
            source,
            &input,
            &mut reference_budget,
        );
        let mut fused_budget = ParseBudget::new(limits, source.len());
        let fused = parse_bound_entry_fused(
            &frontend.table,
            &frontend.binding,
            frontend.base.spec(),
            source,
            &input,
            &mut fused_budget,
            &fused_tables,
        );

        if max_glr_branches == 1 {
            assert_eq!(*reference.as_ref().unwrap_err(), "max_glr_branches");
            assert_eq!(*fused.as_ref().unwrap_err(), "max_glr_branches");
        } else {
            let reference = reference.expect("reference GLR parse");
            let fused = fused.expect("fused GLR parse");
            assert_eq!(
                reference.status,
                ParseStatus::Partial("ambiguous_generated_parse")
            );
            assert_eq!(fused.status, reference.status);
            assert_eq!(fused.diagnostics, reference.diagnostics);
            assert_eq!(
                format!("{:#?}", fused.node),
                format!("{:#?}", reference.node)
            );
            assert_eq!(
                format!("{:#?}", fused.ambiguity),
                format!("{:#?}", reference.ambiguity)
            );
        }
        assert_eq!(fused_budget.counters(), reference_budget.counters());
    }
}
