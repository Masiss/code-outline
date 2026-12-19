//! Semantic construction scalability and information-redundancy probe
//! (grammar-dev, measurement only). Detects superlinear/quadratic work across
//! source size, tree depth, children per node, production length, long lists
//! and trivia density; inventories SemanticNode representation redundancy.

#[cfg(feature = "grammar-dev")]
fn main() -> std::process::ExitCode {
    use code_outline::engine::e1_tooling::map_tokens;
    use code_outline::engine::grammar::lr::{ParseTable, TableAlgorithm, build_table};
    use code_outline::engine::grammar::research::e1_models::{
        E1Language, model_grammar, valid_corpus,
    };
    use code_outline::engine::grammar::research::runtime::{
        LrLimits, LrStatus, RuntimeToken, parse_lr,
    };
    use code_outline::engine::grammar::semantics::{
        SemanticNode, SemanticNodeKind, SemanticParseResult, SemanticSpec, parse_semantic,
        parse_semantic_profiled,
    };
    use code_outline::engine::grammar::{Grammar, parse_grammar};
    use code_outline::engine::source::EngineSpan as Span;
    use std::time::Instant;

    struct Row {
        param: f64,
        source_bytes: usize,
        parse_ns: u128,
        digest_bytes: u64,
        retained_node_bytes: usize,
        retained_heap_bytes: usize,
    }
    let limits = LrLimits::default();
    let node_size = std::mem::size_of::<SemanticNode>();
    let field_size = std::mem::size_of::<code_outline::engine::grammar::semantics::SemanticField>();

    let evaluate = |family: &str,
                    param_label: &str,
                    param: usize,
                    _grammar: &Grammar,
                    table: &ParseTable,
                    source: &str,
                    tokens: &[RuntimeToken]|
     -> Row {
        let reference = parse_lr(table, tokens, source.len() as u32, limits);
        assert_eq!(
            reference.status,
            LrStatus::Complete,
            "{family} param={param} recognition status={:?} diagnostics={:?}",
            reference.status,
            reference.diagnostics
        );
        let spec = SemanticSpec::positional(table);
        let mut times = Vec::new();
        let mut result: Option<SemanticParseResult> = None;
        for _ in 0..3 {
            let start = Instant::now();
            let sem = parse_semantic(table, tokens, &spec, source, limits);
            times.push(start.elapsed().as_nanos());
            assert_eq!(sem.status, LrStatus::Complete, "{family} param={param}");
            if result.is_none() {
                result = Some(sem);
            }
        }
        times.sort_unstable();
        let result = result.expect("semantic result");
        let (profiled_result, profile) =
            parse_semantic_profiled(table, tokens, &spec, source, limits);
        assert_eq!(
            profiled_result, result,
            "profiled and unprofiled semantic parses must agree ({family} param={param})"
        );
        drop(profiled_result);
        let tree = &result.trees[0];
        let (ownership, ownership_profile) = tree.validate_ownership_profiled();
        assert!(ownership.is_ok(), "{family} param={param}: {ownership:?}");
        let mut depth = vec![0usize; tree.nodes.len()];
        let mut max_depth = 0usize;
        let mut max_children = 0usize;
        // Nodes are appended bottom-up, so iterating ascending ids visits
        // children before their parents.
        for node in &tree.nodes {
            max_children = max_children.max(node.children.len());
            let child_max = node
                .children
                .iter()
                .map(|&child| depth[child as usize])
                .max()
                .unwrap_or(0);
            depth[node.id as usize] = child_max + 1;
            max_depth = max_depth.max(depth[node.id as usize]);
        }
        let mut children_cap = 0usize;
        let mut fields_cap = 0usize;
        let mut trivia_cap = 0usize;
        for node in &tree.nodes {
            children_cap += node.children.capacity();
            fields_cap += node.fields.capacity();
            trivia_cap += node.leading_trivia.capacity() + node.trailing_trivia.capacity();
        }
        let retained_node_bytes = tree.nodes.capacity() * node_size;
        let retained_heap_bytes = children_cap * std::mem::size_of::<u32>()
            + fields_cap * field_size
            + trivia_cap * std::mem::size_of::<Span>();
        let digest_bytes = profile.content_digest_bytes_hashed;
        println!(
            "scaling family={family} {param_label}={param} source_bytes={} tokens={} nodes={} depth={max_depth} max_children={max_children} parse_ns={} digest_bytes={} digest_over_source={:.1} retained_node_bytes={retained_node_bytes} retained_heap_bytes={retained_heap_bytes}",
            source.len(),
            tokens.len(),
            tree.nodes.len(),
            times[times.len() / 2],
            digest_bytes,
            digest_bytes as f64 / source.len().max(1) as f64
        );
        println!(
            "semantic_profile family={family} {param_label}={param} digest_calls={} child_scan_visits={} field_lookup_calls={} node_index_accesses={} used_production_inserts={} error_nodes={} branch_clones={} branch_clone_nodes={} branch_clone_child_entries={} branch_clone_field_entries={} branch_clone_trivia_entries={} branch_clone_used_productions={} branch_id_rewrite_nodes={}",
            profile.content_digest_calls,
            profile.child_scan_visits,
            profile.field_lookup_calls,
            profile.node_index_accesses,
            profile.used_production_inserts,
            profile.error_nodes_created,
            profile.branch_clone_count,
            profile.branch_clone_nodes,
            profile.branch_clone_child_entries,
            profile.branch_clone_field_entries,
            profile.branch_clone_trivia_entries,
            profile.branch_clone_used_productions,
            profile.branch_id_rewrite_nodes,
        );
        println!(
            "ownership_profile family={family} {param_label}={param} owner_entries={} child_visits={} field_checks={} trivia_clones={} leaf_fold_entries={}",
            ownership_profile.ownership_validation_owner_entries,
            ownership_profile.ownership_validation_child_visits,
            ownership_profile.ownership_validation_field_checks,
            ownership_profile.ownership_validation_trivia_clones,
            ownership_profile.ownership_validation_leaf_fold_entries,
        );
        Row {
            param: param as f64,
            source_bytes: source.len(),
            parse_ns: times[times.len() / 2],
            digest_bytes,
            retained_node_bytes,
            retained_heap_bytes,
        }
    };
    let slope = |rows: &[Row], x: fn(&Row) -> f64, y: fn(&Row) -> f64| -> f64 {
        if rows.len() < 2 {
            return f64::NAN;
        }
        let (mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0);
        let n = rows.len() as f64;
        for row in rows {
            let lx = x(row).max(1.0).ln();
            let ly = y(row).max(1.0).ln();
            sx += lx;
            sy += ly;
            sxx += lx * lx;
            sxy += lx * ly;
        }
        let denom = n * sxx - sx * sx;
        if denom.abs() < 1e-12 {
            f64::NAN
        } else {
            (n * sxy - sx * sy) / denom
        }
    };
    let report_slopes = |family: &str, rows: &[Row]| {
        println!(
            "slopes family={family} time_vs_param={:.2} digest_bytes_vs_param={:.2} time_vs_source={:.2} digest_bytes_vs_source={:.2} retained_nodes_vs_param={:.2}",
            slope(rows, |r| r.param, |r| r.parse_ns as f64),
            slope(rows, |r| r.param, |r| r.digest_bytes as f64),
            slope(rows, |r| r.source_bytes as f64, |r| r.parse_ns as f64),
            slope(rows, |r| r.source_bytes as f64, |r| r.digest_bytes as f64),
            slope(
                rows,
                |r| r.param,
                |r| (r.retained_node_bytes + r.retained_heap_bytes) as f64
            ),
        );
    };

    // 1. Source size scaling on model corpus (sequential statements).
    for (language, points) in [
        (E1Language::JsSubset, vec![1usize, 2, 4, 8, 16, 32, 64]),
        (E1Language::PythonSubset, vec![1usize, 2, 4, 8, 16, 32]),
    ] {
        let grammar = model_grammar(language);
        let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
        let mut rows = Vec::new();
        for units in points {
            let source = valid_corpus(language, units);
            let tokens = map_tokens(language, &grammar, &source);
            rows.push(evaluate(
                &format!("{}_units", language.name()),
                "units",
                units,
                &grammar,
                &table,
                &source,
                &tokens,
            ));
        }
        report_slopes(&format!("{}_units", language.name()), &rows);
    }

    // 2. Nested expression depth and nested block depth (JS model).
    {
        let grammar = model_grammar(E1Language::JsSubset);
        let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
        let mut rows = Vec::new();
        for depth in [2usize, 4, 8, 16, 32, 64, 128, 256] {
            let source = format!("let x = {}1{};\n", "(".repeat(depth), ")".repeat(depth));
            let tokens = map_tokens(E1Language::JsSubset, &grammar, &source);
            rows.push(evaluate(
                "js_nested_expr",
                "depth",
                depth,
                &grammar,
                &table,
                &source,
                &tokens,
            ));
        }
        report_slopes("js_nested_expr", &rows);

        let mut rows = Vec::new();
        for depth in [1usize, 2, 4, 8, 16, 32, 64, 128] {
            let source = format!("{}x = 1;{}", "if (x) {".repeat(depth), "}".repeat(depth));
            let tokens = map_tokens(E1Language::JsSubset, &grammar, &source);
            rows.push(evaluate(
                "js_nested_blocks",
                "depth",
                depth,
                &grammar,
                &table,
                &source,
                &tokens,
            ));
        }
        report_slopes("js_nested_blocks", &rows);

        // Long parameter list (left-recursive model list rule).
        let mut rows = Vec::new();
        for count in [4usize, 8, 16, 32, 64, 128, 256] {
            let params = (0..count)
                .map(|index| format!("p{index}"))
                .collect::<Vec<_>>()
                .join(", ");
            let source = format!("function f({params}) {{ return 1; }}\n");
            let tokens = map_tokens(E1Language::JsSubset, &grammar, &source);
            rows.push(evaluate(
                "js_param_list",
                "params",
                count,
                &grammar,
                &table,
                &source,
                &tokens,
            ));
        }
        report_slopes("js_param_list", &rows);

        // Trivia density: whitespace between tokens of one statement.
        let mut rows = Vec::new();
        for spaces in [0usize, 1, 4, 16, 64, 256] {
            let gap = " ".repeat(spaces);
            let tokens_text = ["let", "x", "=", "1", ";"];
            let source = tokens_text.join(&gap);
            let tokens = map_tokens(E1Language::JsSubset, &grammar, &source);
            rows.push(evaluate(
                "js_trivia_spaces",
                "spaces",
                spaces,
                &grammar,
                &table,
                &source,
                &tokens,
            ));
        }
        report_slopes("js_trivia_spaces", &rows);
    }

    // 3. Synthetic flat arity (one production with N children) and long list chain.
    for (family, flat) in [
        ("synthetic_flat_arity", true),
        ("synthetic_list_chain", false),
    ] {
        let mut rows = Vec::new();
        for count in [8usize, 16, 32, 64, 128, 256, 512] {
            let mut grammar_source = String::from("grammar scaling_arity version 1 start root\n");
            grammar_source.push_str("token T\n");
            grammar_source.push_str("rule root : list ;\n");
            if flat {
                grammar_source.push_str("rule list :");
                for _ in 0..count {
                    grammar_source.push_str(" T");
                }
                grammar_source.push_str(" ;\n");
            } else {
                grammar_source.push_str("rule list : list T | T ;\n");
            }
            let grammar = parse_grammar(&grammar_source).expect("scaling grammar");
            let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("scaling table");
            let token_id = grammar.terminal_id("T").expect("T");
            let source = (0..count).map(|_| "T").collect::<Vec<_>>().join(" ");
            let tokens: Vec<RuntimeToken> = (0..count)
                .map(|index| RuntimeToken {
                    terminal: token_id,
                    span: Span::new(index as u32 * 2, index as u32 * 2 + 1),
                })
                .collect();
            rows.push(evaluate(
                family,
                "children_or_items",
                count,
                &grammar,
                &table,
                &source,
                &tokens,
            ));
        }
        report_slopes(family, &rows);
    }

    // 4. Information redundancy / node payload inventory on model JS units=8.
    {
        let grammar = model_grammar(E1Language::JsSubset);
        let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("table");
        let source = valid_corpus(E1Language::JsSubset, 8);
        let tokens = map_tokens(E1Language::JsSubset, &grammar, &source);
        let spec = SemanticSpec::positional(&table);
        let result = parse_semantic(&table, &tokens, &spec, &source, limits);
        let tree = &result.trees[0];
        let nodes = &tree.nodes;
        let node_size = std::mem::size_of::<SemanticNode>();
        let field_size =
            std::mem::size_of::<code_outline::engine::grammar::semantics::SemanticField>();
        let vec_header_size = std::mem::size_of::<Vec<u32>>();
        let node_header_bytes = 4 * vec_header_size;
        let mut children_cap = 0usize;
        let mut children_len = 0usize;
        let mut fields_cap = 0usize;
        let mut fields_len = 0usize;
        let mut trivia_cap = 0usize;
        let mut trivia_len = 0usize;
        let mut production_nodes = 0usize;
        let mut terminal_nodes = 0usize;
        for node in nodes {
            children_cap += node.children.capacity();
            children_len += node.children.len();
            fields_cap += node.fields.capacity();
            fields_len += node.fields.len();
            trivia_cap += node.leading_trivia.capacity() + node.trailing_trivia.capacity();
            trivia_len += node.leading_trivia.len() + node.trailing_trivia.len();
            if matches!(node.kind, SemanticNodeKind::Production(_)) {
                production_nodes += 1;
            } else if matches!(node.kind, SemanticNodeKind::Terminal(_)) {
                terminal_nodes += 1;
            }
        }
        let children_heap = children_cap * std::mem::size_of::<u32>();
        let fields_heap = fields_cap * field_size;
        let trivia_heap = trivia_cap * std::mem::size_of::<Span>();
        let child_slack = (children_cap - children_len) * std::mem::size_of::<u32>();
        let field_slack = (fields_cap - fields_len) * field_size;
        let trivia_slack = (trivia_cap - trivia_len) * std::mem::size_of::<Span>();
        let node_headers = nodes.len() * node_header_bytes;
        let node_structs = nodes.capacity() * node_size;
        let node_vec_slack = (nodes.capacity() - nodes.len()) * node_size;
        let field_entries = fields_len;
        let duplicate_id_bytes = nodes.len() * std::mem::size_of::<u32>();
        let duplicate_branch_bytes = nodes.len() * std::mem::size_of::<u32>();
        let duplicate_child_in_fields = field_entries * std::mem::size_of::<u32>();
        let child_index_bytes = field_entries * std::mem::size_of::<u32>();
        let field_id_bytes = field_entries * std::mem::size_of::<u32>();
        println!(
            "redundancy_layout: SemanticNode_bytes={node_size} vec_headers_bytes={node_header_bytes} nonvec_payload_bytes={} offset_id={} offset_kind={} offset_span={} offset_content_span={} offset_digest={} offset_leading={} offset_trailing={} offset_children={} offset_fields={} offset_token_range={} offset_entry_state={} offset_exit_state={} offset_branch_id={} SemanticField_bytes={field_size} OptionSpan_bytes={} OptionState_bytes={}",
            node_size - node_header_bytes,
            std::mem::offset_of!(SemanticNode, id),
            std::mem::offset_of!(SemanticNode, kind),
            std::mem::offset_of!(SemanticNode, span),
            std::mem::offset_of!(SemanticNode, content_span),
            std::mem::offset_of!(SemanticNode, content_digest),
            std::mem::offset_of!(SemanticNode, leading_trivia),
            std::mem::offset_of!(SemanticNode, trailing_trivia),
            std::mem::offset_of!(SemanticNode, children),
            std::mem::offset_of!(SemanticNode, fields),
            std::mem::offset_of!(SemanticNode, token_range),
            std::mem::offset_of!(SemanticNode, entry_state),
            std::mem::offset_of!(SemanticNode, exit_state),
            std::mem::offset_of!(SemanticNode, branch_id),
            std::mem::size_of::<Option<Span>>(),
            std::mem::size_of::<Option<u32>>(),
        );
        println!(
            "redundancy_counts: nodes={} production_nodes={production_nodes} terminal_nodes={terminal_nodes} children_len={children_len} children_cap={children_cap} fields_len={fields_len} fields_cap={fields_cap} trivia_len={trivia_len} trivia_cap={trivia_cap} nodes_vec_capacity={}",
            nodes.len(),
            nodes.capacity(),
        );
        println!(
            "redundancy_bytes: node_vec_allocated={node_structs} node_vec_slack={node_vec_slack} node_headers={node_headers} children_heap={children_heap} fields_heap={fields_heap} trivia_heap={trivia_heap} child_slack={child_slack} field_slack={field_slack} trivia_slack={trivia_slack} total_tree_retained_est={} id_index_duplicate={duplicate_id_bytes} branch_id_repeated={duplicate_branch_bytes} fields_child_id_duplicate={duplicate_child_in_fields} fields_child_index={child_index_bytes} fields_field_id={field_id_bytes} token_text_copies=0",
            node_structs + children_heap + fields_heap + trivia_heap
        );
        println!(
            "construction_only: frames_peak={} semantic_stack_bytes_peak={} nodes_created_total={} used_productions_BTreeSet_nodes={} diagnostics_not_retained_in_tree={} branch_nodes_vec_cloned_at_finalize=true temp_children_vec_per_production=true temp_fields_vec_no_reserve=true",
            result.work.semantic_frames_peak,
            result.work.semantic_stack_bytes_peak,
            result.work.nodes_created,
            result.work.used_productions.len(),
            result.diagnostics.len()
        );
        println!(
            "representation_gap: production_lossless_tree_not_integrated_so_semantic_tree_and_CoreTree_duplicate_not_yet_measured; current SemanticTree must be bridged without retaining two full copies of the same structure"
        );
        // Time destruction of semantic tree.
        let mut drop_times = Vec::new();
        for _ in 0..5 {
            let sem = parse_semantic(&table, &tokens, &spec, &source, limits);
            let start = Instant::now();
            drop(sem);
            drop_times.push(start.elapsed().as_nanos());
        }
        drop_times.sort_unstable();
        println!("drop_tree_median_ns={}", drop_times[drop_times.len() / 2]);
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(not(feature = "grammar-dev"))]
fn main() -> std::process::ExitCode {
    eprintln!("e1_semantic_scaling requires --features grammar-dev");
    std::process::ExitCode::FAILURE
}
