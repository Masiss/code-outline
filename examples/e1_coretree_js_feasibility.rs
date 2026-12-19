//! Stage 3 feasibility probe: bind a small generated JavaScript grammar to the
//! real JavaScript LanguageSpec and build CoreTree nodes directly on reductions.

#[cfg(feature = "grammar-dev")]
#[allow(dead_code)]
#[path = "core_perf_probe/alloc.rs"]
mod alloc;

#[cfg(feature = "grammar-dev")]
fn main() -> std::process::ExitCode {
    use code_outline::engine::api::{Engine, ParseRequest};
    use code_outline::engine::frontends::javascript as js;
    use code_outline::engine::grammar::lr::{
        Action, CONFLICT_ACTION_CODE, ParseTable, TableAlgorithm, build_table,
    };
    use code_outline::engine::grammar::parse_grammar;
    use code_outline::engine::grammar::research::runtime::{
        LrLimits, LrStatus, RuntimeToken, parse_lr,
    };
    use code_outline::engine::grammar::semantics::coretree_binding::{
        GrammarSchemaBinding, ProductionBehavior, ProductionBinding, RecoveryBinding,
        TerminalBinding,
    };
    use code_outline::engine::grammar::{Grammar, SymbolId};
    use code_outline::engine::lex::LosslessToken;
    use code_outline::engine::schema::{LanguageSpec, NodeFlags, TokenFlags};
    use code_outline::engine::source::EngineSpan as Span;
    use code_outline::engine::tree::{CoreTree, GreenChild, GreenNode, GreenToken, WalkItem};
    use std::sync::Arc;
    use std::time::Instant;

    const SOURCE: &str = "alpha /* left */ + 2 + beta; // tail\n";
    const GRAMMAR_SOURCE: &str = "grammar js_expr_stage3 version 1 start program\n\
        token IDENT\n\
        token NUMBER\n\
        token PLUS\n\
        token SEMI\n\
        token WS\n\
        token COMMENT\n\
        token DOC_COMMENT\n\
        rule program : statement ;\n\
        rule statement : expression SEMI ;\n\
        rule expression : expression PLUS atom | atom ;\n\
        rule atom : IDENT | NUMBER ;\n";

    #[derive(Clone, Copy)]
    struct Lexeme {
        terminal: Option<u16>,
        kind: u16,
        flags: TokenFlags,
        span: Span,
    }
    #[derive(Clone)]
    struct Value {
        child: GreenChild,
        leading: Vec<GreenChild>,
    }
    struct Frame {
        state: u32,
        value: Option<Value>,
    }
    struct DirectResult {
        tree: CoreTree,
        steps: u64,
        shifts: u64,
        reductions: u64,
        transparent_reductions: u64,
        node_child_entries: u64,
        max_pending_trivia: usize,
    }

    fn symbol_name(grammar: &Grammar, symbol: SymbolId) -> String {
        match symbol {
            SymbolId::Terminal(id) => grammar.terminals[id as usize].clone(),
            SymbolId::Nonterminal(id) => grammar.nonterminals[id as usize].clone(),
        }
    }

    fn binding_for(
        grammar: &Grammar,
        table: &ParseTable,
        spec: &LanguageSpec,
    ) -> GrammarSchemaBinding {
        let terminal_bindings = grammar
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
                    _ => panic!("unmapped terminal {name}"),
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
                    .map(|&symbol| symbol_name(grammar, symbol))
                    .collect::<Vec<_>>();
                let behavior = match (
                    lhs.as_str(),
                    rhs.iter()
                        .map(String::as_str)
                        .collect::<Vec<_>>()
                        .as_slice(),
                ) {
                    ("program", ["statement"]) => ProductionBehavior::Node {
                        kind: js::PROGRAM,
                        fields: vec![0],
                    },
                    ("statement", ["expression", "SEMI"]) => ProductionBehavior::Node {
                        kind: js::EXPRESSION_STATEMENT,
                        fields: vec![js::FIELD_VALUE, 0],
                    },
                    ("expression", ["expression", "PLUS", "atom"]) => ProductionBehavior::Node {
                        kind: js::BINARY_EXPRESSION,
                        fields: vec![js::FIELD_LEFT, 0, js::FIELD_RIGHT],
                    },
                    ("expression", ["atom"]) => ProductionBehavior::Transparent,
                    ("atom", ["IDENT"]) => ProductionBehavior::Node {
                        kind: js::IDENTIFIER,
                        fields: vec![0],
                    },
                    ("atom", ["NUMBER"]) => ProductionBehavior::Node {
                        kind: js::NUMBER,
                        fields: vec![0],
                    },
                    _ => panic!("unmapped production {lhs} -> {rhs:?}"),
                };
                ProductionBinding { behavior }
            })
            .collect();
        GrammarSchemaBinding::bind(
            grammar,
            table,
            spec,
            terminal_bindings,
            productions,
            RecoveryBinding {
                error_node_kind: js::ERROR,
                error_node_flags: NodeFlags::ERROR,
                error_token_kind: js::TOK_PUNCT,
                error_token_flags: TokenFlags::ERROR,
                missing_token_kind: js::TOK_PUNCT,
                missing_token_flags: TokenFlags::MISSING,
            },
        )
        .expect("real JavaScript schema binding")
    }

    fn map_tokens(source: &str, tokens: &[LosslessToken], grammar: &Grammar) -> Vec<Lexeme> {
        tokens
            .iter()
            .map(|token| {
                if token.flags.contains(TokenFlags::TRIVIA) {
                    return Lexeme {
                        terminal: None,
                        kind: token.kind,
                        flags: token.flags,
                        span: token.span,
                    };
                }
                let text = &source[token.span.start as usize..token.span.end as usize];
                let terminal = match token.kind {
                    js::TOK_IDENT => "IDENT",
                    js::TOK_NUMBER => "NUMBER",
                    js::TOK_PUNCT if text == "+" => "PLUS",
                    js::TOK_PUNCT if text == ";" => "SEMI",
                    _ => panic!("unsupported token {:?} at {:?}", text, token.span),
                };
                Lexeme {
                    terminal: Some(grammar.terminal_id(terminal).expect("terminal")),
                    kind: token.kind,
                    flags: token.flags,
                    span: token.span,
                }
            })
            .collect()
    }

    fn direct_parse(
        table: &ParseTable,
        binding: &GrammarSchemaBinding,
        spec: &LanguageSpec,
        lexemes: &[Lexeme],
        source: &str,
    ) -> Result<DirectResult, String> {
        let mut tokens = Vec::new();
        let mut trivia_by_token = Vec::new();
        let mut pending = Vec::new();
        let mut max_pending_trivia = 0;
        for lexeme in lexemes {
            if let Some(terminal) = lexeme.terminal {
                tokens.push(RuntimeToken {
                    terminal,
                    span: lexeme.span,
                });
                trivia_by_token.push(std::mem::take(&mut pending));
            } else {
                pending.push(GreenChild::Token(GreenToken::new(
                    lexeme.kind,
                    lexeme.span.len(),
                    lexeme.flags,
                )));
                max_pending_trivia = max_pending_trivia.max(pending.len());
            }
        }
        let trailing = pending;
        let mut stack = vec![Frame {
            state: 0,
            value: None,
        }];
        let mut index = 0;
        let mut steps = 0;
        let mut shifts = 0;
        let mut reductions = 0;
        let mut transparent = 0;
        let mut node_child_entries = 0;
        let eof = table.terminal_count - 1;
        loop {
            let terminal = tokens.get(index).map_or(eof, |token| token.terminal);
            let state = stack.last().ok_or("empty stack")?.state;
            let code = table.action_code(state, terminal);
            if code == 0 {
                return Err("syntax error".into());
            }
            if code == CONFLICT_ACTION_CODE {
                return Err("GLR conflict outside this feasibility subset".into());
            }
            steps += 1;
            match Action::decode(code).ok_or("invalid action code")? {
                Action::Shift(target) => {
                    let token = tokens.get(index).ok_or("shift without token")?;
                    let bound = binding
                        .terminal(token.terminal)
                        .ok_or("missing terminal binding")?;
                    stack.push(Frame {
                        state: target,
                        value: Some(Value {
                            child: GreenChild::Token(GreenToken::new(
                                bound.token_kind,
                                token.span.len(),
                                bound.flags,
                            )),
                            leading: trivia_by_token.get(index).cloned().unwrap_or_default(),
                        }),
                    });
                    index += 1;
                    shifts += 1;
                }
                Action::Reduce(production) => {
                    let binding = binding.production(production).ok_or("missing production")?;
                    let rhs_len = table.production_rhs_len[production as usize] as usize;
                    if stack.len() <= rhs_len {
                        return Err("stack underflow".into());
                    }
                    match &binding.behavior {
                        ProductionBehavior::Transparent => {
                            let value = stack
                                .pop()
                                .and_then(|frame| frame.value)
                                .ok_or("missing transparent value")?;
                            transparent += 1;
                            let top = stack.last().ok_or("empty reduction stack")?.state;
                            let lhs = table.production_lhs[production as usize];
                            let target = table.goto(top, lhs).ok_or("missing goto")?;
                            stack.push(Frame {
                                state: target,
                                value: Some(value),
                            });
                        }
                        ProductionBehavior::Node { kind, fields } => {
                            let mut values = Vec::with_capacity(rhs_len);
                            for _ in 0..rhs_len {
                                values.push(
                                    stack
                                        .pop()
                                        .and_then(|frame| frame.value)
                                        .ok_or("missing child value")?,
                                );
                            }
                            values.reverse();
                            let mut children = Vec::with_capacity(rhs_len);
                            let mut leading = Vec::new();
                            let mut has_content = false;
                            for (position, value) in values.into_iter().enumerate() {
                                if !value.leading.is_empty() {
                                    if has_content {
                                        children.extend(value.leading);
                                    } else {
                                        leading.extend(value.leading);
                                    }
                                }
                                let field = fields.get(position).copied().unwrap_or(0);
                                match value.child {
                                    GreenChild::Node { node, .. } => {
                                        children.push(GreenChild::Node { field, node });
                                        has_content = true;
                                    }
                                    GreenChild::Token(token) => {
                                        children.push(GreenChild::Token(token));
                                        has_content = true;
                                    }
                                }
                            }
                            let is_root = *kind == spec.root_kind;
                            if is_root {
                                let mut all = Vec::with_capacity(
                                    children.len() + leading.len() + trailing.len(),
                                );
                                all.extend(std::mem::take(&mut leading));
                                all.extend(children);
                                all.extend(trailing.iter().cloned());
                                children = all;
                            }
                            node_child_entries += children.len() as u64;
                            let width = children.iter().try_fold(0u32, |sum, child| {
                                sum.checked_add(child.width()).ok_or("width overflow")
                            })?;
                            // Production frontend marks each module item TOP_ITEM;
                            // this is scaffold metadata not represented by the binding yet.
                            let flags = if *kind == js::EXPRESSION_STATEMENT {
                                NodeFlags::TOP_ITEM
                            } else {
                                NodeFlags::NONE
                            };
                            let node = Arc::new(GreenNode::new(
                                *kind,
                                width,
                                flags,
                                children.into_boxed_slice(),
                            ));
                            let top = stack.last().ok_or("empty reduction stack")?.state;
                            let lhs = table.production_lhs[production as usize];
                            let target = table.goto(top, lhs).ok_or("missing goto")?;
                            stack.push(Frame {
                                state: target,
                                value: Some(Value {
                                    child: GreenChild::Node { field: 0, node },
                                    leading: if is_root { Vec::new() } else { leading },
                                }),
                            });
                        }
                    }
                    reductions += 1;
                }
                Action::Accept => {
                    let value = stack
                        .last()
                        .and_then(|frame| frame.value.as_ref())
                        .ok_or("missing accept node")?;
                    let root = match &value.child {
                        GreenChild::Node { node, .. } => node.clone(),
                        GreenChild::Token(_) => return Err("root is token".into()),
                    };
                    let tree = CoreTree::new(root);
                    tree.validate_schema(spec)?;
                    tree.validate_lossless(source)?;
                    return Ok(DirectResult {
                        tree,
                        steps,
                        shifts,
                        reductions,
                        transparent_reductions: transparent,
                        node_child_entries,
                        max_pending_trivia,
                    });
                }
            }
        }
    }

    fn signature(tree: &CoreTree) -> String {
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
                } => {
                    out.push_str(&format!(
                        "{}N({kind},{field},{},{},{})",
                        ".".repeat(depth),
                        flags.0,
                        span.start,
                        span.end
                    ));
                }
                WalkItem::Token {
                    depth,
                    field,
                    kind,
                    flags,
                    span,
                    ..
                } => {
                    out.push_str(&format!(
                        "{}T({kind},{field},{},{},{})",
                        ".".repeat(depth),
                        flags.0,
                        span.start,
                        span.end
                    ));
                }
            }
        }
        out
    }

    let grammar = parse_grammar(GRAMMAR_SOURCE).expect("subset grammar");
    let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("subset table");
    assert!(
        table.conflict_cells.is_empty(),
        "this subset is deterministic; no GLR claim"
    );
    let frontend = Engine::new().frontend("javascript").expect("JS frontend");
    let spec = frontend.spec();
    let binding = binding_for(&grammar, &table, spec);
    assert!(binding.compatible_with(&table));

    let js_engine = Engine::new();
    for term_count in [3usize, 8, 32, 128] {
        let source = if term_count == 3 {
            SOURCE.to_owned()
        } else {
            let terms = (0..term_count)
                .map(|index| if index % 2 == 0 { "alpha" } else { "2" })
                .collect::<Vec<_>>()
                .join(" + ");
            format!("{terms};")
        };
        let lexed = frontend.tokenize(&source);
        let lexemes = map_tokens(&source, &lexed.tokens, &grammar);
        let runtime_tokens: Vec<_> = lexemes
            .iter()
            .filter_map(|item| {
                item.terminal.map(|terminal| RuntimeToken {
                    terminal,
                    span: item.span,
                })
            })
            .collect();
        let reference = parse_lr(
            &table,
            &runtime_tokens,
            source.len() as u32,
            LrLimits::default(),
        );
        assert_eq!(reference.status, LrStatus::Complete, "reference LR outcome");
        let direct =
            direct_parse(&table, &binding, spec, &lexemes, &source).expect("direct CoreTree parse");
        let production = js_engine
            .parse(&ParseRequest {
                language_id: "javascript",
                source: &source,
                ..ParseRequest::default()
            })
            .expect("production JS parse");
        assert_eq!(
            production.status,
            code_outline::engine::diagnostics::ParseStatus::Complete
        );
        production
            .tree
            .validate_schema(spec)
            .expect("production schema");
        production
            .tree
            .validate_lossless(&source)
            .expect("production lossless");
        assert_eq!(
            signature(&direct.tree),
            signature(&production.tree),
            "direct CoreTree mismatch for {term_count} terms"
        );
        assert_eq!(direct.tree.width() as usize, source.len());
        let stats = direct.tree.stats();
        assert_eq!(direct.tree.root.token_count as usize, lexed.tokens.len());

        let root_ref_before = Arc::strong_count(&direct.tree.root);
        let shared_root = direct.tree.root.clone();
        assert!(Arc::ptr_eq(&direct.tree.root, &shared_root));
        let root_ref_after_clone = Arc::strong_count(&direct.tree.root);
        drop(shared_root);
        assert_eq!(Arc::strong_count(&direct.tree.root), root_ref_before);

        let alloc_before = alloc::snapshot();
        alloc::reset_peak();
        let start = Instant::now();
        let measured =
            direct_parse(&table, &binding, spec, &lexemes, &source).expect("measured CoreTree");
        let elapsed_ns = start.elapsed().as_nanos();
        let alloc_after = alloc::snapshot();
        assert_eq!(signature(&measured.tree), signature(&direct.tree));
        println!(
            "js_coretree terms={term_count} bytes={} raw_tokens={} parser_tokens={} nodes={} tree_tokens={} retained_bytes={} max_depth={} parse_ns={elapsed_ns} steps={} shifts={} reductions={} transparent_reductions={} reduction_child_entries={} peak_pending_trivia={} alloc_calls={} realloc_calls={} allocated_bytes={} live_delta={} peak_extra={} frees={}",
            source.len(),
            lexed.tokens.len(),
            runtime_tokens.len(),
            stats.nodes,
            stats.tokens,
            stats.retained_bytes,
            stats.max_depth,
            direct.steps,
            direct.shifts,
            direct.reductions,
            direct.transparent_reductions,
            direct.node_child_entries,
            direct.max_pending_trivia,
            alloc_after.alloc_calls - alloc_before.alloc_calls,
            alloc_after.realloc_calls - alloc_before.realloc_calls,
            alloc_after.total_allocated_bytes - alloc_before.total_allocated_bytes,
            alloc_after
                .live_bytes
                .saturating_sub(alloc_before.live_bytes),
            alloc_after
                .peak_bytes
                .saturating_sub(alloc_before.live_bytes),
            alloc_after.free_calls - alloc_before.free_calls,
        );
        println!(
            "parity terms={term_count} reference_lr=complete production_js=complete schema=pass lossless=pass exact_walk=pass arc_root_ptr_shared=true root_refcount={root_ref_before}->{root_ref_after_clone}->{root_ref_before} recovery=not_exercised glr=not_exercised incremental_reuse=not_exercised"
        );
        drop(measured);
    }
    assert_eq!(binding.recovery.error_node_kind, js::ERROR);
    assert!(binding.recovery.error_node_flags.contains(NodeFlags::ERROR));
    assert!(
        binding
            .recovery
            .missing_token_flags
            .contains(TokenFlags::MISSING)
    );
    let malformed = "alpha + ;";
    let malformed_lexed = frontend.tokenize(malformed);
    let malformed_lexemes = map_tokens(malformed, &malformed_lexed.tokens, &grammar);
    let malformed_tokens: Vec<_> = malformed_lexemes
        .iter()
        .filter_map(|item| {
            item.terminal.map(|terminal| RuntimeToken {
                terminal,
                span: item.span,
            })
        })
        .collect();
    let malformed_outcome = parse_lr(
        &table,
        &malformed_tokens,
        malformed.len() as u32,
        LrLimits::default(),
    );
    let malformed_core = js_engine
        .parse(&ParseRequest {
            language_id: "javascript",
            source: malformed,
            ..ParseRequest::default()
        })
        .expect("production recovery parse");
    assert_ne!(malformed_outcome.status, LrStatus::Complete);
    println!(
        "recovery_mapping=valid error_kind={} missing_flags={} generated_subset={:?} production_js={:?}; direct recovery construction is not integrated",
        binding.recovery.error_node_kind,
        binding.recovery.missing_token_flags.0,
        malformed_outcome.status,
        malformed_core.status,
    );
    println!(
        "target_gaps=GLR branch-local pending-value sharing, external reuse descriptor validation, and recovery-to-CoreTree artifact construction remain unmeasured/unimplemented"
    );
    std::process::ExitCode::SUCCESS
}

#[cfg(not(feature = "grammar-dev"))]
fn main() -> std::process::ExitCode {
    eprintln!("e1_coretree_js_feasibility requires --features grammar-dev");
    std::process::ExitCode::FAILURE
}
