//! Direct CoreTree construction feasibility spike (grammar-dev, measurement
//! only). Builds a small production schema, validates a minimal
//! GrammarSchemaBinding, constructs GreenNodes directly from LR reductions
//! (including transparent productions), checks parity against the production
//! EventBuffer path, and measures Arc/Box/walk/reuse-sharing costs.

#[cfg(feature = "grammar-dev")]
#[allow(dead_code)]
#[path = "core_perf_probe/alloc.rs"]
mod alloc;

#[cfg(feature = "grammar-dev")]
#[path = "coretree_support/fixture.rs"]
mod fixture;

#[cfg(feature = "grammar-dev")]
fn main() -> std::process::ExitCode {
    use alloc::snapshot;
    use code_outline::engine::events::{EventBuffer, SyntaxEvent, event_buffer_to_green};
    use code_outline::engine::grammar::lr::{Action, CONFLICT_ACTION_CODE, ParseTable};
    use code_outline::engine::grammar::research::e1_models::model_grammar;
    use code_outline::engine::grammar::research::runtime::{
        LrLimits, LrStatus, RuntimeToken, parse_lr,
    };
    use code_outline::engine::grammar::semantics::coretree_binding::ProductionBehavior;
    use code_outline::engine::grammar::semantics::{SemanticSpec, parse_semantic_profiled};
    use code_outline::engine::schema::{NodeFlags, TokenFlags};
    use code_outline::engine::source::EngineSpan as Span;
    use code_outline::engine::tree::{CoreTree, GreenChild, GreenNode, GreenToken, WalkItem};
    use fixture::{SPEC, count_nodes, count_tokens, tree_signature};
    use std::collections::BTreeSet;
    use std::hint::black_box;
    use std::sync::Arc;
    use std::time::Instant;

    let fixture::Fixture {
        grammar,
        table,
        binding,
    } = fixture::build();
    let source = "1+2";
    let token_names = [
        ("1", "NUMBER", 0u32, 1u32),
        ("+", "PLUS", 1, 2),
        ("2", "NUMBER", 2, 3),
    ];
    let runtime_tokens: Vec<RuntimeToken> = token_names
        .iter()
        .map(|&(_, name, start, end)| RuntimeToken {
            terminal: grammar.terminal_id(name).expect("terminal id"),
            span: Span::new(start, end),
        })
        .collect();

    #[derive(Clone, Copy)]
    struct FixtureLexeme {
        parser_terminal: Option<u16>,
        kind: code_outline::engine::schema::TokenKindId,
        flags: TokenFlags,
        span: Span,
    }
    #[derive(Clone)]
    struct DirectValue {
        item: GreenChild,
        leading: Vec<GreenChild>,
    }
    struct Frame {
        state: u32,
        value: Option<DirectValue>,
    }

    let lexemes_of_tokens = |tokens: &[RuntimeToken]| -> Vec<FixtureLexeme> {
        tokens
            .iter()
            .map(|token| {
                let bound = binding.terminal(token.terminal).expect("terminal binding");
                FixtureLexeme {
                    parser_terminal: Some(token.terminal),
                    kind: bound.token_kind,
                    flags: bound.flags,
                    span: token.span,
                }
            })
            .collect()
    };

    let direct_parse = |lexemes: &[FixtureLexeme],
                        source_text: &str|
     -> Result<(CoreTree, u64, u64, u64, usize), String> {
        let mut tokens = Vec::new();
        let mut leading_by_token: Vec<Vec<GreenChild>> = Vec::new();
        let mut pending: Vec<GreenChild> = Vec::new();
        for lexeme in lexemes {
            if let Some(terminal) = lexeme.parser_terminal {
                tokens.push(RuntimeToken {
                    terminal,
                    span: lexeme.span,
                });
                leading_by_token.push(std::mem::take(&mut pending));
            } else {
                pending.push(GreenChild::Token(GreenToken::new(
                    lexeme.kind,
                    lexeme.span.len(),
                    lexeme.flags,
                )));
            }
        }
        let trailing_trivia = pending;
        let mut stack = vec![Frame {
            state: 0,
            value: None,
        }];
        let mut index = 0usize;
        let mut steps = 0u64;
        let mut shifts = 0u64;
        let mut reductions = 0u64;
        let mut transparent_reductions = 0usize;
        let mut used = BTreeSet::new();
        let eof = table.terminal_count - 1;
        loop {
            let terminal = tokens.get(index).map_or(eof, |token| token.terminal);
            let state = stack.last().ok_or("empty_stack")?.state;
            let code = table.action_code(state, terminal);
            if code == 0 {
                return Err("syntax_error".to_owned());
            }
            if code == CONFLICT_ACTION_CODE {
                return Err("unexpected_conflict_in_fixture".to_owned());
            }
            steps += 1;
            match Action::decode(code).ok_or("decode")? {
                Action::Shift(target) => {
                    let token = *tokens.get(index).ok_or("missing_shift_token")?;
                    let bound = binding.terminal(token.terminal).ok_or("terminal_binding")?;
                    let width = token.span.len();
                    let value = DirectValue {
                        item: GreenChild::Token(GreenToken::new(
                            bound.token_kind,
                            width,
                            bound.flags,
                        )),
                        leading: leading_by_token.get(index).cloned().unwrap_or_default(),
                    };
                    stack.push(Frame {
                        state: target,
                        value: Some(value),
                    });
                    index += 1;
                    shifts += 1;
                }
                Action::Reduce(production) => {
                    let bound = binding.production(production).ok_or("production_binding")?;
                    let rhs_len = table.production_rhs_len[production as usize] as usize;
                    if stack.len() <= rhs_len {
                        return Err("stack_underflow".to_owned());
                    }
                    match &bound.behavior {
                        ProductionBehavior::Transparent => {
                            let frame = stack.pop().ok_or("stack_underflow")?;
                            let value = frame.value.ok_or("missing_transparent_value")?;
                            transparent_reductions += 1;
                            let top_state = stack.last().ok_or("empty_stack")?.state;
                            let lhs = table.production_lhs[production as usize];
                            let next_state = table.goto(top_state, lhs).ok_or("missing_goto")?;
                            stack.push(Frame {
                                state: next_state,
                                value: Some(value),
                            });
                        }
                        ProductionBehavior::Node { kind, fields } => {
                            let mut values = Vec::with_capacity(rhs_len);
                            for _ in 0..rhs_len {
                                let frame = stack.pop().ok_or("stack_underflow")?;
                                let value = frame.value.ok_or("missing_value")?;
                                values.push(value);
                            }
                            values.reverse();
                            let mut children = Vec::with_capacity(rhs_len);
                            let mut pending_leading: Vec<GreenChild> = Vec::new();
                            let mut has_content = false;
                            for (position, value) in values.into_iter().enumerate() {
                                let field = fields.get(position).copied().unwrap_or(0);
                                if value.leading.is_empty() {
                                    // no pending trivia before this child
                                } else if has_content {
                                    children.extend(value.leading);
                                } else {
                                    pending_leading.extend(value.leading);
                                }
                                match value.item {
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
                            let root_node = *kind == SPEC.root_kind;
                            if root_node {
                                let mut final_children = Vec::with_capacity(
                                    children.len() + pending_leading.len() + trailing_trivia.len(),
                                );
                                final_children.extend(std::mem::take(&mut pending_leading));
                                final_children.extend(children);
                                final_children.extend(trailing_trivia.iter().cloned());
                                children = final_children;
                            }
                            let mut width = 0u32;
                            for child in &children {
                                width = width.checked_add(child.width()).ok_or("width_overflow")?;
                            }
                            let node = Arc::new(GreenNode::new(
                                *kind,
                                width,
                                NodeFlags::NONE,
                                children.into_boxed_slice(),
                            ));
                            let top_state = stack.last().ok_or("empty_stack")?.state;
                            let lhs = table.production_lhs[production as usize];
                            let next_state = table.goto(top_state, lhs).ok_or("missing_goto")?;
                            stack.push(Frame {
                                state: next_state,
                                value: Some(DirectValue {
                                    item: GreenChild::Node { field: 0, node },
                                    leading: if root_node {
                                        Vec::new()
                                    } else {
                                        pending_leading
                                    },
                                }),
                            });
                        }
                    }
                    used.insert(production);
                    reductions += 1;
                }
                Action::Accept => {
                    let value = stack
                        .last()
                        .and_then(|frame| frame.value.as_ref())
                        .ok_or("missing_accept_value")?;
                    let root = match &value.item {
                        GreenChild::Node { node, .. } => node.clone(),
                        GreenChild::Token(_) => return Err("accept_value_is_not_node".to_owned()),
                    };
                    let tree = CoreTree::new(root);
                    tree.validate_schema(&SPEC)?;
                    tree.validate_lossless(source_text)?;
                    return Ok((tree, steps, shifts, reductions, transparent_reductions));
                }
            }
        }
    };

    let lexemes_plain = lexemes_of_tokens(&runtime_tokens);
    let reference = parse_lr(
        &table,
        &runtime_tokens,
        source.len() as u32,
        LrLimits::default(),
    );
    assert_eq!(reference.status, LrStatus::Complete);

    // Direct construction timing and allocation/reclaim accounting.
    let mut direct_times = Vec::new();
    let mut direct_tree = None;
    let mut direct_counters = (0u64, 0u64, 0u64, 0usize);
    for _ in 0..1000 {
        let start = Instant::now();
        let (tree, steps, shifts, reductions, transparent) =
            direct_parse(&lexemes_plain, source).expect("direct parse");
        direct_times.push(start.elapsed().as_nanos());
        if direct_tree.is_none() {
            direct_tree = Some(tree);
            direct_counters = (steps, shifts, reductions, transparent);
        }
    }
    direct_times.sort_unstable();
    let direct_tree = direct_tree.expect("tree");
    let (steps, shifts, reductions, transparent_reductions) = direct_counters;
    assert_eq!(steps, reference.steps);
    assert_eq!(shifts, reference.shifts);
    assert_eq!(reductions, reference.reductions);
    assert!(
        transparent_reductions >= 1,
        "fixture must exercise transparent productions"
    );
    let before_direct = snapshot();
    let (fresh_tree, _, _, _, _) = direct_parse(&lexemes_plain, source).expect("direct parse");
    let after_direct = snapshot();
    let direct_nodes = count_nodes(&fresh_tree);
    let direct_tokens = count_tokens(&fresh_tree);
    let direct_retained = fresh_tree.retained_bytes();
    println!(
        "direct_parse: status=complete steps={steps} shifts={shifts} reductions={reductions} transparent_reductions={transparent_reductions} nodes={direct_nodes} tokens={direct_tokens} retained_bytes={direct_retained} alloc_calls={} alloc_reallocs={} alloc_bytes={} retained_live_bytes={} median_parse_ns={}",
        after_direct.alloc_calls - before_direct.alloc_calls,
        after_direct.realloc_calls - before_direct.realloc_calls,
        after_direct.total_allocated_bytes - before_direct.total_allocated_bytes,
        after_direct.live_bytes - before_direct.live_bytes,
        direct_times[direct_times.len() / 2],
    );

    // Production EventBuffer oracle (same explicit production contract).
    let mut oracle_buffer = EventBuffer::new();
    oracle_buffer.start_node(1, 0, NodeFlags::NONE);
    oracle_buffer.start_node(3, 0, NodeFlags::NONE);
    oracle_buffer.start_node(4, 1, NodeFlags::NONE);
    oracle_buffer.token(16, 1, TokenFlags::NONE);
    oracle_buffer.finish_node();
    oracle_buffer.token(17, 1, TokenFlags::NONE);
    oracle_buffer.start_node(4, 2, NodeFlags::NONE);
    oracle_buffer.token(16, 1, TokenFlags::NONE);
    oracle_buffer.finish_node();
    oracle_buffer.finish_node();
    oracle_buffer.finish_node();
    let oracle_tree = CoreTree::new(event_buffer_to_green(&oracle_buffer).expect("oracle tree"));
    oracle_tree.validate_schema(&SPEC).expect("oracle schema");
    oracle_tree
        .validate_lossless(source)
        .expect("oracle lossless");
    let direct_signature = tree_signature(&direct_tree);
    let oracle_signature = tree_signature(&oracle_tree);
    assert_eq!(direct_signature, oracle_signature);
    println!(
        "parity: eventbuffer_signature_equal=true signature={direct_signature} schema_valid=true lossless_valid=true"
    );

    // Walk absolute offsets (width-based representation cost).
    let mut walk_times = Vec::new();
    for _ in 0..1000 {
        let start = Instant::now();
        let mut checksum = 0u32;
        for item in direct_tree.walk() {
            checksum ^= match item {
                WalkItem::Node { span, kind, .. } => span.start ^ span.end ^ u32::from(kind),
                WalkItem::Token { span, token, .. } => {
                    span.start ^ span.end ^ u32::from(token.kind)
                }
            };
        }
        black_box(checksum);
        walk_times.push(start.elapsed().as_nanos());
    }
    walk_times.sort_unstable();

    // Arc sharing vs deep subtree copy.
    let tree = Arc::new(direct_tree.root.clone());
    let binary = match &tree.children[0] {
        GreenChild::Node { node, .. } => node.clone(),
        _ => panic!("expected root binary child"),
    };
    let left = match &binary.children[0] {
        GreenChild::Node { node, .. } => node.clone(),
        _ => panic!("expected left number node"),
    };
    let mut arc_clones = Vec::new();
    let mut node_clones = Vec::new();
    for _ in 0..5000 {
        let start = Instant::now();
        let cloned = left.clone();
        arc_clones.push(start.elapsed().as_nanos());
        black_box(cloned);
        let start = Instant::now();
        let cloned = (*left).clone();
        node_clones.push(start.elapsed().as_nanos());
        black_box(cloned);
    }
    arc_clones.sort_unstable();
    node_clones.sort_unstable();
    let shared_left = Arc::clone(&left);
    let shared_new_root = Arc::new(GreenNode::new(
        3,
        binary.width,
        NodeFlags::NONE,
        vec![
            GreenChild::Node {
                field: 1,
                node: Arc::clone(&left),
            },
            GreenChild::Token(GreenToken::new(17, 1, TokenFlags::NONE)),
            GreenChild::Node {
                field: 2,
                node: Arc::new(GreenNode::new(
                    4,
                    1,
                    NodeFlags::NONE,
                    vec![GreenChild::Token(GreenToken::new(16, 1, TokenFlags::NONE))]
                        .into_boxed_slice(),
                )),
            },
        ]
        .into_boxed_slice(),
    ));
    let shared_root = Arc::new(GreenNode::new(
        SPEC.root_kind,
        binary.width,
        NodeFlags::NONE,
        vec![GreenChild::Node {
            field: 0,
            node: shared_new_root,
        }]
        .into_boxed_slice(),
    ));
    let shared_tree = CoreTree::new(shared_root);
    assert!(Arc::ptr_eq(&left, &shared_left));
    assert_eq!(shared_tree.width(), binary.width);
    println!(
        "coretree_costs: walk_median_ns={} walk_tokens={} walk_nodes={} arc_clone_median_ns={} green_node_copy_median_ns={} shared_left_ptr_equal=true shared_tree_retained_bytes={} full_clone_retained_bytes={} nodes={} tokens={} green_node_bytes={}",
        walk_times[walk_times.len() / 2],
        direct_tokens,
        direct_nodes,
        arc_clones[arc_clones.len() / 2],
        node_clones[node_clones.len() / 2],
        shared_tree.retained_bytes(),
        direct_tree.retained_bytes(),
        direct_nodes,
        direct_tokens,
        std::mem::size_of::<GreenNode>(),
    );

    // Scaling comparison on a tiny model grammar: direct CoreTree binding vs
    // SemanticTree spike (same grammar/table, positional fields for spike).
    let semantic_spec = SemanticSpec::positional(&table);
    for count in [8usize, 64, 256] {
        let mut larger_source = String::new();
        let mut larger_tokens = Vec::new();
        let mut cursor = 0u32;
        for position in 0..count {
            larger_source.push('1');
            larger_tokens.push(RuntimeToken {
                terminal: grammar.terminal_id("NUMBER").expect("NUMBER"),
                span: Span::new(cursor, cursor + 1),
            });
            cursor += 1;
            if position + 1 < count {
                larger_source.push('+');
                larger_tokens.push(RuntimeToken {
                    terminal: grammar.terminal_id("PLUS").expect("PLUS"),
                    span: Span::new(cursor, cursor + 1),
                });
                cursor += 1;
            }
        }
        let larger_lexemes = lexemes_of_tokens(&larger_tokens);
        let start = Instant::now();
        let (tree, _, _, _, _) =
            direct_parse(&larger_lexemes, &larger_source).expect("larger direct");
        let direct_elapsed = start.elapsed().as_nanos();
        let direct_retained = tree.retained_bytes();
        let direct_nodes = count_nodes(&tree);
        let direct_tokens = count_tokens(&tree);
        let start = Instant::now();
        let (semantic_result, profile) = parse_semantic_profiled(
            &table,
            &larger_tokens,
            &semantic_spec,
            &larger_source,
            LrLimits::default(),
        );
        let semantic_elapsed = start.elapsed().as_nanos();
        assert!(matches!(semantic_result.status, LrStatus::Complete));
        let semantic_tree = &semantic_result.trees[0];
        let semantic_retained = semantic_tree.nodes.capacity()
            * std::mem::size_of::<code_outline::engine::grammar::semantics::SemanticNode>()
            + semantic_tree
                .nodes
                .iter()
                .map(|node| {
                    node.children.capacity() * 4
                        + node.fields.capacity() * 12
                        + (node.leading_trivia.capacity() + node.trailing_trivia.capacity()) * 8
                })
                .sum::<usize>();
        println!(
            "scaling_compare terms={count} source_bytes={} direct_nodes={direct_nodes} direct_tokens={direct_tokens} direct_retained_bytes={direct_retained} direct_ns={direct_elapsed} semantic_nodes={} semantic_retained_bytes={semantic_retained} semantic_ns={semantic_elapsed} digest_calls={} digest_bytes={} child_scan_visits={}",
            larger_source.len(),
            semantic_tree.nodes.len(),
            profile.content_digest_calls,
            profile.content_digest_bytes_hashed,
            profile.child_scan_visits,
        );
    }

    // Trivia-hoisting parity with EventBuffer for leading, inter-token and
    // trailing whitespace.
    let trivia_source = "  1 + 2  ";
    let trivia_kind = binding
        .terminal(grammar.terminal_id("WS").expect("WS"))
        .expect("ws binding");
    let number_term = grammar.terminal_id("NUMBER").expect("NUMBER");
    let plus_term = grammar.terminal_id("PLUS").expect("PLUS");
    let trivia_lexemes = vec![
        FixtureLexeme {
            parser_terminal: None,
            kind: trivia_kind.token_kind,
            flags: trivia_kind.flags,
            span: Span::new(0, 2),
        },
        FixtureLexeme {
            parser_terminal: Some(number_term),
            kind: 16,
            flags: TokenFlags::NONE,
            span: Span::new(2, 3),
        },
        FixtureLexeme {
            parser_terminal: None,
            kind: trivia_kind.token_kind,
            flags: trivia_kind.flags,
            span: Span::new(3, 4),
        },
        FixtureLexeme {
            parser_terminal: Some(plus_term),
            kind: 17,
            flags: TokenFlags::NONE,
            span: Span::new(4, 5),
        },
        FixtureLexeme {
            parser_terminal: None,
            kind: trivia_kind.token_kind,
            flags: trivia_kind.flags,
            span: Span::new(5, 6),
        },
        FixtureLexeme {
            parser_terminal: Some(number_term),
            kind: 16,
            flags: TokenFlags::NONE,
            span: Span::new(6, 7),
        },
        FixtureLexeme {
            parser_terminal: None,
            kind: trivia_kind.token_kind,
            flags: trivia_kind.flags,
            span: Span::new(7, 9),
        },
    ];
    let (trivia_tree, _, _, _, _) =
        direct_parse(&trivia_lexemes, trivia_source).expect("trivia direct parse");
    let mut trivia_buffer = EventBuffer::new();
    trivia_buffer.start_node(1, 0, NodeFlags::NONE);
    trivia_buffer.token(20, 2, TokenFlags::TRIVIA);
    trivia_buffer.start_node(3, 0, NodeFlags::NONE);
    trivia_buffer.start_node(4, 1, NodeFlags::NONE);
    trivia_buffer.token(16, 1, TokenFlags::NONE);
    trivia_buffer.finish_node();
    trivia_buffer.token(20, 1, TokenFlags::TRIVIA);
    trivia_buffer.token(17, 1, TokenFlags::NONE);
    trivia_buffer.token(20, 1, TokenFlags::TRIVIA);
    trivia_buffer.start_node(4, 2, NodeFlags::NONE);
    trivia_buffer.token(16, 1, TokenFlags::NONE);
    trivia_buffer.finish_node();
    trivia_buffer.finish_node();
    trivia_buffer.token(20, 2, TokenFlags::TRIVIA);
    trivia_buffer.finish_node();
    let trivia_oracle =
        CoreTree::new(event_buffer_to_green(&trivia_buffer).expect("trivia oracle"));
    trivia_oracle
        .validate_schema(&SPEC)
        .expect("trivia oracle schema");
    trivia_oracle
        .validate_lossless(trivia_source)
        .expect("trivia oracle lossless");
    assert_eq!(tree_signature(&trivia_tree), tree_signature(&trivia_oracle));
    println!(
        "trivia_parity: signature_equal=true tokens={} nodes={} leading_root_trivia={} inter_token_trivia_routed=true trailing_root_trivia={} pending_trivia_queue_entries=3",
        count_tokens(&trivia_tree),
        count_nodes(&trivia_tree),
        matches!(trivia_tree.root.children.first(), Some(GreenChild::Token(t)) if t.is_trivia()),
        matches!(trivia_tree.root.children.last(), Some(GreenChild::Token(t)) if t.is_trivia()),
    );

    // Minimal recovery artifact construction from binding mapping.
    let error_node = Arc::new(GreenNode::new(
        binding.recovery.error_node_kind,
        1,
        binding.recovery.error_node_flags,
        vec![GreenChild::Token(GreenToken::new(
            binding.recovery.error_token_kind,
            1,
            binding.recovery.error_token_flags,
        ))]
        .into_boxed_slice(),
    ));
    let error_tree = CoreTree::new(Arc::new(GreenNode::new(
        SPEC.root_kind,
        1,
        NodeFlags::NONE,
        vec![GreenChild::Node {
            field: 0,
            node: error_node,
        }]
        .into_boxed_slice(),
    )));
    error_tree.validate_schema(&SPEC).expect("error schema");
    error_tree.validate_lossless("@").expect("error lossless");
    println!(
        "recovery_artifact: error_node_kind={} error_token_kind={} error_flags={} schema_valid=true lossless_valid=true missing_token_flags={}",
        binding.recovery.error_node_kind,
        binding.recovery.error_token_kind,
        binding.recovery.error_node_flags.0,
        binding.recovery.missing_token_flags.0,
    );

    // Minimal incremental splice/reuse evidence outside CoreTree: new root
    // reuses the old left Arc and validates leaf evidence separately.
    let reuse_source = "1+3";
    shared_tree.validate_schema(&SPEC).expect("shared schema");
    shared_tree
        .validate_lossless(reuse_source)
        .expect("shared lossless");
    let left_evidence_matches = left.kind == 4
        && left.width == 1
        && left.token_count == 1
        && matches!(left.children.first(), Some(GreenChild::Token(token)) if token.kind == 16 && token.width == 1 && token.flags == TokenFlags::NONE);
    assert!(left_evidence_matches && Arc::ptr_eq(&left, &shared_left));
    println!(
        "incremental_splice: reused_nodes=1 rebuilt_nodes=2 source_edit_width_same=true reused_left_ptr_equal=true external_leaf_evidence_match=true reused_tokens={} rebuilt_tokens={} old_tree_still_valid=true",
        left.token_count,
        shared_tree
            .root
            .token_count
            .saturating_sub(left.token_count),
    );

    // GLR-style branch stack fork cost: cloning Arc values shares completed
    // subtrees; cloning GreenNodes still allocates per node/box slice.
    let branch_entries = 32usize;
    let arcs: Vec<Arc<GreenNode>> = vec![binary.clone(); branch_entries];
    let before_arc_fork = snapshot();
    let arc_fork: Vec<Arc<GreenNode>> = arcs.clone();
    let after_arc_fork = snapshot();
    let before_node_fork = snapshot();
    let node_fork: Vec<GreenNode> = arcs.iter().map(|node| (**node).clone()).collect();
    let after_node_fork = snapshot();
    assert!(Arc::ptr_eq(&arcs[0], &arc_fork[0]));
    black_box(node_fork);
    println!(
        "branch_fork_cost: entries={branch_entries} arc_stack_clone_alloc_calls={} arc_stack_clone_alloc_bytes={} node_deep_clone_alloc_calls={} node_deep_clone_alloc_bytes={} arc_ptr_equal=true pending_children_per_fork=stack_only",
        after_arc_fork.alloc_calls - before_arc_fork.alloc_calls,
        after_arc_fork.total_allocated_bytes - before_arc_fork.total_allocated_bytes,
        after_node_fork.alloc_calls - before_node_fork.alloc_calls,
        after_node_fork.total_allocated_bytes - before_node_fork.total_allocated_bytes,
    );

    // Pending children/trivia cost acknowledgement: direct builder allocates
    // one Vec<GreenChild> pending buffer per node reduction plus Box slice.
    let pending_children_per_node = 1usize;
    let pending_trivia_queue_entries_in_trivia_fixture = 3usize;
    println!(
        "pending_cost: pending_child_vec_per_node={pending_children_per_node} pending_trivia_events_in_fixture={pending_trivia_queue_entries_in_trivia_fixture} trivia_hoisting_parity=direct_fixture_matches_eventbuffer_for_ws_fixture"
    );

    // Keep reference functions linked and silence unused-import style probes.
    let _ = model_grammar(code_outline::engine::grammar::research::e1_models::E1Language::JsSubset);
    let _ = SyntaxEvent::FinishNode;
    let _ = ParseTable::action_code;

    std::process::ExitCode::SUCCESS
}

#[cfg(not(feature = "grammar-dev"))]
fn main() -> std::process::ExitCode {
    eprintln!("e1_coretree_feasibility requires --features grammar-dev");
    std::process::ExitCode::FAILURE
}
