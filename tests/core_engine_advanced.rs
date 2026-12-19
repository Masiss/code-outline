use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::query::{Pattern, SyntaxQuery, query};
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::engine::tree::lossless_yield;

fn js() -> &'static dyn Frontend {
    find("javascript").expect("javascript frontend")
}

fn py() -> &'static dyn Frontend {
    find("python").expect("python frontend")
}

#[test]
fn frontend_restartable_lexer_checkpoints_restore_identical_tail() {
    use code_outline::engine::lex::{LosslessLexer, validate_lossless_tokens};

    for (frontend, source) in [
        (
            js(),
            "export const greeting = `hello ${name}`;\nfunction f(x) { return /a+/g.test(x); }\n",
        ),
        (
            py(),
            "def f(x):\n    # comment\n    return f\"value {x}\" + '世界'\n\nclass C:\n    pass\n",
        ),
    ] {
        let mut lexer = frontend.restartable_lexer(source);
        let first = lexer.next_token().expect("first token");
        assert!(first.span.start == 0);
        let checkpoint = lexer.checkpoint();
        assert!(checkpoint.offset >= first.span.end);
        let tail_one: Vec<_> = std::iter::from_fn(|| lexer.next_token()).collect();
        assert!(!tail_one.is_empty());
        assert_eq!(lexer.next_token(), None);
        lexer.restore(checkpoint.state);
        let tail_two: Vec<_> = std::iter::from_fn(|| lexer.next_token()).collect();
        assert_eq!(tail_one, tail_two);
        assert!(lexer.examined() >= u64::from(source.len() as u32));
        let all: Vec<_> = [first].into_iter().chain(tail_one).collect();
        if let Err(error) = validate_lossless_tokens(source, &all) {
            panic!("{error}\nall={all:?}");
        }
        // Mid-stream checkpoint too.
        let mut mid = frontend.restartable_lexer(source);
        let skip = 3.min(source.len());
        for _ in 0..skip {
            let _ = mid.next_token();
        }
        let cp = mid.checkpoint();
        let a: Vec<_> = std::iter::from_fn(|| mid.next_token()).collect();
        mid.restore(cp.state);
        let b: Vec<_> = std::iter::from_fn(|| mid.next_token()).collect();
        assert_eq!(a, b);
    }
}

#[test]
fn python_indented_comment_and_blank_lines_are_lossless_and_reusable() {
    let source = "def f(x):\n    # indented comment\n\n    return x + 1\n\nclass C:\n    # class comment\n    def m(self):\n        return 2\n";
    let result = parse(py(), source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    assert!(
        result.status.is_success(),
        "{:?} {:?}",
        result.status,
        result.diagnostics
    );
    result.tree.validate_lossless(source).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
    let mut session =
        IncrementalSession::open(py(), ParsePlan::FullSyntax, source, ParseLimits::default())
            .unwrap();
    let at = source.find("x + 1").unwrap() as u32;
    let edited = session.apply_edit(Edit::new(at, at + 5, "x + 10")).unwrap();
    let new_source = session.source().as_ref().to_string();
    edited.tree.validate_lossless(&new_source).unwrap();
    let fresh = parse(
        py(),
        &new_source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(edited.tree.structural_dump(), fresh.tree.structural_dump());
}

#[test]
fn long_history_snapshots_remain_isolated_and_reclaimable() {
    let mut source = String::from("function base(a) { return a + 1; }\n");
    for index in 0..30 {
        source.push_str(&format!("const value{index} = {index};\n"));
    }
    let mut session = IncrementalSession::open(
        js(),
        ParsePlan::FullSyntax,
        source.clone(),
        ParseLimits::default(),
    )
    .unwrap();
    let at = source.find("a + 1").unwrap() as u32;
    let mut retained = Vec::new();
    for step in 0..400u32 {
        let replacement = if step % 2 == 0 { "b" } else { "a" };
        let _ = session
            .apply_edit(Edit::new(at, at + 1, replacement))
            .unwrap();
        if step % 80 == 0 {
            retained.push(session.snapshot());
        }
    }
    for (index, snapshot) in retained.iter().enumerate() {
        snapshot.tree.validate_lossless(snapshot.source()).unwrap();
        assert_eq!(
            snapshot.tree.width() as usize,
            snapshot.source().len(),
            "snapshot {index}"
        );
        let fresh = parse(
            js(),
            snapshot.source(),
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(
            snapshot.tree.structural_dump(),
            fresh.tree.structural_dump()
        );
    }
    let latest = session.tree_stats();
    assert!(latest.retained_bytes > 0);
    drop(retained);
    assert_eq!(session.tree_stats().retained_bytes, latest.retained_bytes);
}

#[test]
fn engine_rejects_unordered_and_overlapping_included_ranges() {
    use code_outline::engine::api::{Engine, ParseRequest};
    use code_outline::engine::source::IncludedRange;
    let source = "const a = 1; const b = 2;";
    let engine = Engine::new();
    let unordered = [
        IncludedRange::from_usize(source, 13, source.len()).unwrap(),
        IncludedRange::from_usize(source, 0, 12).unwrap(),
    ];
    let request = ParseRequest {
        language_id: "javascript",
        source,
        included_ranges: &unordered,
        ..ParseRequest::default()
    };
    assert!(matches!(
        engine.parse(&request).unwrap_err(),
        code_outline::engine::frontend::EngineError::InvalidSource(
            code_outline::engine::source::SourceError::InvalidRangeOrder
        )
    ));
    let overlap = [
        IncludedRange::from_usize(source, 0, 15).unwrap(),
        IncludedRange::from_usize(source, 10, source.len()).unwrap(),
    ];
    let request = ParseRequest {
        language_id: "javascript",
        source,
        included_ranges: &overlap,
        ..ParseRequest::default()
    };
    assert!(matches!(
        engine.parse(&request).unwrap_err(),
        code_outline::engine::frontend::EngineError::InvalidSource(
            code_outline::engine::source::SourceError::OverlappingRanges
        )
    ));
}

#[test]
fn selective_recognition_does_not_scale_with_skipped_body_statements() {
    let small_body = "  const x = 1;\n";
    let large_body = (0..400)
        .map(|i| format!("  const x{i} = {i} + 1;\n"))
        .collect::<String>();
    let make_source =
        |body: &str| format!("function target(a) {{\n{body}  return a;\n}}\nconst tail = 1;\n");
    let surface_small = parse(
        js(),
        &make_source(small_body),
        ParsePlan::Surface,
        ParseLimits::default(),
    )
    .unwrap();
    let surface_large = parse(
        js(),
        &make_source(&large_body),
        ParsePlan::Surface,
        ParseLimits::default(),
    )
    .unwrap();
    let full_large = parse(
        js(),
        &make_source(&large_body),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    let target_full: Vec<_> = query(
        &full_large.tree,
        &SyntaxQuery::single(
            Pattern::node(code_outline::engine::frontends::javascript::FUNCTION_DECLARATION)
                .with_capture("fn"),
        ),
    );
    assert_eq!(target_full.len(), 1);
    // Selective parse still lexes linearly, but does not recognize the 400
    // body statements: its node count stays constant while full syntax grows.
    assert!(surface_large.work.nodes < full_large.work.nodes / 2);
    assert!(
        surface_large.work.nodes <= surface_small.work.nodes + 1,
        "surface small={:?} large={:?}",
        surface_small.work,
        surface_large.work
    );
    assert!(surface_large.work.max_depth <= surface_small.work.max_depth);
    let opaque = query(
        &surface_large.tree,
        &SyntaxQuery::single(
            Pattern::node(code_outline::engine::frontends::javascript::OPAQUE_REGION)
                .with_capture("opaque"),
        ),
    );
    assert_eq!(opaque.len(), 1);
    let body =
        &make_source(&large_body)[opaque[0].span.start as usize..opaque[0].span.end as usize];
    assert!(body.starts_with('{') && body.ends_with('}'));
    assert!(body.len() > large_body.len());
}

#[test]
fn included_ranges_preserve_gaps_and_selected_coordinates_explicitly() {
    use code_outline::engine::api::{Engine, ParseRequest};
    use code_outline::engine::source::{IncludedRange, YieldContract};
    let source = "const keep1 = 1;\nconst dropMe = 2;\nconst keep2 = 3;\n";
    let first_end = "const keep1 = 1;\n".len();
    let second_start = source.find("const keep2").unwrap();
    let ranges = [
        IncludedRange::from_usize(source, 0, first_end).unwrap(),
        IncludedRange::from_usize(source, second_start, source.len()).unwrap(),
    ];
    let engine = Engine::new();

    let physical = engine
        .parse(&ParseRequest {
            language_id: "javascript",
            source,
            plan: ParsePlan::FullSyntax,
            included_ranges: &ranges,
            yield_contract: YieldContract::PhysicalSource,
            ..ParseRequest::default()
        })
        .unwrap();
    assert!(physical.status.is_success(), "{:?}", physical.status);
    physical.tree.validate_lossless(source).unwrap();
    assert_eq!(
        lossless_yield(&physical.tree, source).as_deref(),
        Some(source)
    );
    let ids = query(
        &physical.tree,
        &SyntaxQuery::single(
            Pattern::node(code_outline::engine::frontends::javascript::IDENTIFIER)
                .with_capture("id"),
        ),
    );
    let texts: Vec<_> = ids
        .iter()
        .map(|capture| &source[capture.span.start as usize..capture.span.end as usize])
        .collect();
    assert!(texts.contains(&"keep1"));
    assert!(texts.contains(&"keep2"));
    assert!(!texts.contains(&"dropMe"));
    let keep2_capture = ids
        .iter()
        .find(|capture| &source[capture.span.start as usize..capture.span.end as usize] == "keep2")
        .unwrap();
    assert_eq!(
        keep2_capture.span.start as usize,
        source.find("keep2").unwrap()
    );
    // Selected slices are recognized independently; gap bytes are opaque and
    // were never parsed as JavaScript declarations.
    let full = parse(js(), source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    assert!(physical.work.nodes < full.work.nodes);
    assert!(physical.work.tokens < full.work.tokens);

    let selected = engine
        .parse(&ParseRequest {
            language_id: "javascript",
            source,
            plan: ParsePlan::FullSyntax,
            included_ranges: &ranges,
            yield_contract: YieldContract::SelectedRanges,
            ..ParseRequest::default()
        })
        .unwrap();
    let expected = "const keep1 = 1;\nconst keep2 = 3;\n";
    assert!(selected.status.is_success(), "{:?}", selected.status);
    selected.tree.validate_lossless(expected).unwrap();
    assert_eq!(
        lossless_yield(&selected.tree, expected).as_deref(),
        Some(expected)
    );
    assert_eq!(selected.tree.width() as usize, expected.len());
    assert_eq!(selected.source_map.len(), 2);
    assert_eq!(selected.source_map[0].document_span.start, 0);
    assert_eq!(selected.source_map[0].document_span.end as usize, first_end);
    assert_eq!(selected.source_map[0].original_span.start, 0);
    assert_eq!(selected.source_map[0].original_span.end as usize, first_end);
    assert_eq!(
        selected.source_map[1].document_span.start as usize,
        first_end
    );
    assert_eq!(
        selected.source_map[1].original_span.start as usize,
        second_start
    );
    assert_eq!(
        selected.source_map[1].original_span.end as usize,
        source.len()
    );
    let virtual_document = engine
        .parse(&ParseRequest {
            language_id: "javascript",
            source,
            plan: ParsePlan::FullSyntax,
            included_ranges: &ranges,
            yield_contract: YieldContract::VirtualDocument,
            ..ParseRequest::default()
        })
        .unwrap();
    virtual_document.tree.validate_lossless(source).unwrap();
    assert_eq!(
        lossless_yield(&virtual_document.tree, source).as_deref(),
        Some(source)
    );
    assert!(virtual_document.status.is_success());
}

#[test]
fn included_range_cutting_inside_construct_reports_recovery_losslessly() {
    use code_outline::engine::api::{Engine, ParseRequest};
    use code_outline::engine::source::{IncludedRange, YieldContract};
    let source = "function complete() { return 1; }\nfunction cut(a) { return a; }\n";
    let start = source.find("function cut").unwrap();
    let end = source.find("return a").unwrap() + "return a".len();
    let ranges = [IncludedRange::from_usize(source, start, end).unwrap()];
    let result = Engine::new()
        .parse(&ParseRequest {
            language_id: "javascript",
            source,
            plan: ParsePlan::FullSyntax,
            included_ranges: &ranges,
            yield_contract: YieldContract::PhysicalSource,
            ..ParseRequest::default()
        })
        .unwrap();
    assert!(
        matches!(
            result.status,
            ParseStatus::Recovered | ParseStatus::Partial(_)
        ),
        "{:?}",
        result.status
    );
    result.tree.validate_lossless(source).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
    let complete = query(
        &result.tree,
        &SyntaxQuery::single(
            Pattern::node(code_outline::engine::frontends::javascript::FUNCTION_DECLARATION)
                .with_capture("fn"),
        ),
    );
    assert!(!complete.is_empty());
}

#[test]
fn long_history_ten_thousand_edits_reclaims_retained_snapshots() {
    let source = "function f(a) { return a; }\n";
    let mut session =
        IncrementalSession::open(js(), ParsePlan::FullSyntax, source, ParseLimits::default())
            .unwrap();
    let at = source.find("return a").unwrap() as u32 + "return ".len() as u32;
    let mut retained = Vec::new();
    for step in 0..10_000u32 {
        let replacement = if step % 2 == 0 { "b" } else { "a" };
        let _ = session
            .apply_edit(Edit::new(at, at + 1, replacement))
            .unwrap();
        if step % 2_000 == 0 {
            retained.push(session.snapshot());
        }
    }
    let current_bytes = session.tree_stats().retained_bytes;
    assert!(current_bytes > 0);
    for snapshot in &retained {
        snapshot.tree.validate_lossless(snapshot.source()).unwrap();
        assert!(snapshot.tree.retained_bytes() > 0);
    }
    assert!(!retained.is_empty());
    drop(retained);
    assert_eq!(session.tree_stats().retained_bytes, current_bytes);
}

#[test]
fn event_buffer_rollback_restores_exact_transaction_state() {
    use code_outline::engine::diagnostics::DiagnosticKind;
    use code_outline::engine::events::{EventBuffer, event_buffer_to_green};
    use code_outline::engine::schema::{NodeFlags, TOKEN_ERROR, TokenFlags};
    use code_outline::engine::source::EngineSpan as Span;

    let mut buffer = EventBuffer::new();
    let fresh = buffer.checkpoint();
    assert_eq!(buffer.status(), None);
    buffer.start_node(1, 0, NodeFlags::NONE);
    buffer.token(TOKEN_ERROR, 1, TokenFlags::ERROR);
    buffer.diagnostic(DiagnosticKind::Recovery, Span::new(0, 1));
    buffer.mark_status(ParseStatus::Partial("speculative"));
    buffer.rollback(fresh);
    assert!(buffer.events().is_empty());
    assert!(buffer.diagnostics().is_empty());
    assert_eq!(buffer.status(), None, "fresh checkpoint restores None");

    // Roll back a speculative nested child while keeping the open parent.
    buffer.start_node(1, 0, NodeFlags::NONE);
    buffer.token(TOKEN_ERROR, 1, TokenFlags::NONE);
    let mid = buffer.checkpoint();
    buffer.start_node(2, 1, NodeFlags::NONE);
    buffer.token(TOKEN_ERROR, 2, TokenFlags::ERROR);
    buffer.diagnostic(DiagnosticKind::Recovery, Span::new(1, 3));
    buffer.mark_status(ParseStatus::Recovered);
    buffer.rollback(mid);
    assert_eq!(buffer.events().len(), 2);
    assert_eq!(buffer.diagnostics().len(), 0);
    assert_eq!(buffer.status(), None);
    buffer.finish_node();
    let root = event_buffer_to_green(&buffer).unwrap();
    assert_eq!(root.width, 1);
    assert_eq!(root.children.len(), 1);

    // Same transaction state must be guaranteed after a full rollback to a
    // non-empty checkpoint, including the original status/diagnostic list.
    let mut second = EventBuffer::new();
    second.start_node(3, 0, NodeFlags::NONE);
    second.token(TOKEN_ERROR, 2, TokenFlags::NONE);
    second.mark_status(ParseStatus::Recovered);
    second.diagnostic(DiagnosticKind::UnexpectedToken, Span::new(1, 2));
    let cp = second.checkpoint();
    second.token(TOKEN_ERROR, 4, TokenFlags::ERROR);
    second.mark_status(ParseStatus::ResourceExceeded("temporary"));
    second.rollback(cp);
    assert_eq!(second.events().len(), 2);
    assert_eq!(second.diagnostics().len(), 1);
    assert_eq!(second.status(), Some(ParseStatus::Recovered));
    assert_eq!(second.diagnostics()[0].span, Span::new(1, 2));
}

#[test]
fn opaque_descriptors_expose_projection_tokens_and_range_gaps() {
    use code_outline::engine::api::{Engine, ParseRequest};
    use code_outline::engine::frontend::OpaqueRegionKind;
    use code_outline::engine::source::{IncludedRange, YieldContract};

    let js_source =
        "function draw(x) {\n  const t = `value ${x}`;\n  return t;\n}\nconst tail = 1;\n";
    let selective = parse(js(), js_source, ParsePlan::Surface, ParseLimits::default()).unwrap();
    assert_eq!(selective.opaque_regions.len(), 1);
    let region = selective.opaque_regions[0];
    assert_eq!(region.kind, OpaqueRegionKind::ProjectionCut);
    assert_eq!(
        &js_source[region.span.start as usize..region.span.end as usize],
        "{\n  const t = `value ${x}`;\n  return t;\n}"
    );

    let template_source = "const t = `hello ${name}`;\n";
    let full = parse(
        js(),
        template_source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(full.opaque_regions.len(), 1);
    let descriptor = full.opaque_regions[0];
    assert_eq!(descriptor.kind, OpaqueRegionKind::OpaqueToken);
    assert_eq!(descriptor.reason, "opaque_token");
    assert_eq!(
        &template_source[descriptor.span.start as usize..descriptor.span.end as usize],
        "`hello ${name}`"
    );

    let source = "const keep1 = 1;\nconst drop = 2;\nconst keep2 = 3;\n";
    let second_start = source.find("const keep2").unwrap();
    let ranges = [
        IncludedRange::from_usize(source, 0, "const keep1 = 1;\n".len()).unwrap(),
        IncludedRange::from_usize(source, second_start, source.len()).unwrap(),
    ];
    let engine = Engine::new();
    let physical = engine
        .parse(&ParseRequest {
            language_id: "javascript",
            source,
            plan: ParsePlan::FullSyntax,
            included_ranges: &ranges,
            yield_contract: YieldContract::PhysicalSource,
            ..ParseRequest::default()
        })
        .unwrap();
    let gap = physical
        .opaque_regions
        .iter()
        .filter(|region| region.kind == OpaqueRegionKind::ExcludedGap)
        .collect::<Vec<_>>();
    assert_eq!(gap.len(), 1);
    assert_eq!(gap[0].span.start as usize, "const keep1 = 1;\n".len());
    assert_eq!(gap[0].span.end as usize, second_start);
    assert_eq!(
        &source[gap[0].span.start as usize..gap[0].span.end as usize],
        "const drop = 2;\n"
    );
    assert_eq!(physical.work.input_bytes, source.len() as u64);
    assert!(physical.work.inspected_bytes <= source.len() as u64);
    let gap_len = (gap[0].span.end - gap[0].span.start) as usize;
    assert_eq!(
        physical.work.inspected_bytes,
        (source.len() - gap_len) as u64,
        "physical range parse inspects only selected bytes"
    );
}

#[test]
fn inspected_byte_budget_is_not_fabricated_by_token_count() {
    let source = "  const a = 1;\n";
    let exact_limits = ParseLimits {
        max_inspected_bytes: source.len() as u64,
        ..ParseLimits::default()
    };
    let ok = parse(js(), source, ParsePlan::FullSyntax, exact_limits).unwrap();
    assert!(ok.status.is_success(), "{:?}", ok.status);
    assert_eq!(ok.work.inspected_bytes, source.len() as u64);
    let too_small = ParseLimits {
        max_inspected_bytes: source.len() as u64 - 1,
        ..ParseLimits::default()
    };
    let limited = parse(js(), source, ParsePlan::FullSyntax, too_small).unwrap();
    assert!(
        matches!(
            limited.status,
            ParseStatus::ResourceExceeded("max_inspected_bytes")
        ),
        "{:?}",
        limited.status
    );
    limited.tree.validate_lossless(source).unwrap();
    assert_eq!(
        lossless_yield(&limited.tree, source).as_deref(),
        Some(source)
    );
}

#[test]
fn tree_walk_is_lazy_and_sharing_retains_unique_bytes() {
    use code_outline::engine::schema::{NodeFlags, TOKEN_ERROR, TokenFlags};
    use code_outline::engine::tree::{CoreTree, GreenChild, GreenNode, GreenToken, WalkItem};
    use std::sync::Arc;

    let flat_children: Vec<_> = (0..20_000)
        .map(|_| GreenChild::Token(GreenToken::new(TOKEN_ERROR, 0, TokenFlags::SYNTHETIC)))
        .collect();
    let flat = CoreTree::new(Arc::new(GreenNode::new(
        1,
        0,
        NodeFlags::NONE,
        flat_children.into_boxed_slice(),
    )));
    let visited = flat.walk().count();
    assert_eq!(visited, 20_001);
    assert_eq!(flat.stats().nodes, 1);
    assert_eq!(flat.stats().tokens, 20_000);

    let shared = Arc::new(GreenNode::new(
        7,
        100,
        NodeFlags::NONE,
        (0..100)
            .map(|_| GreenChild::Token(GreenToken::new(TOKEN_ERROR, 1, TokenFlags::NONE)))
            .collect::<Vec<_>>(),
    ));
    let shared_bytes = shared.retained_bytes();
    let shared_tree = CoreTree::new(Arc::new(GreenNode::new(
        1,
        200,
        NodeFlags::NONE,
        vec![
            GreenChild::Node {
                field: 0,
                node: Arc::clone(&shared),
            },
            GreenChild::Node {
                field: 1,
                node: shared,
            },
        ]
        .into_boxed_slice(),
    )));
    let expected =
        std::mem::size_of::<GreenNode>() + 2 * std::mem::size_of::<GreenChild>() + shared_bytes;
    assert_eq!(shared_tree.retained_bytes(), expected);
    let mut walked_nodes = 0;
    for item in shared_tree.walk() {
        if let WalkItem::Node { .. } = item {
            walked_nodes += 1;
        }
    }
    assert_eq!(walked_nodes, 3);
}

#[test]
fn deep_tree_destruction_does_not_overflow_a_small_stack() {
    use code_outline::engine::schema::NodeFlags;
    use code_outline::engine::tree::{CoreTree, GreenChild, GreenNode};
    use std::sync::Arc;

    let mut node = Arc::new(GreenNode::new(2, 0, NodeFlags::NONE, Vec::new()));
    for _ in 0..20_000 {
        node = Arc::new(GreenNode::new(
            1,
            0,
            NodeFlags::NONE,
            vec![GreenChild::Node { field: 0, node }].into_boxed_slice(),
        ));
    }
    let tree = CoreTree::new(node);
    let handle = std::thread::Builder::new()
        .stack_size(64 * 1024)
        .spawn(move || {
            let _ = tree.stats().nodes;
            drop(tree);
        })
        .unwrap();
    handle.join().unwrap();
}

#[test]
fn selective_projection_cuts_only_skip_declared_function_bodies() {
    use code_outline::engine::frontend::OpaqueRegionKind;
    use code_outline::engine::query::{Pattern, SyntaxQuery, query};

    let js_source = "if (flag) { const insideIf = 1; }\ntry { work(); } catch (e) { recover(e); }\nfunction target(a) { const hidden = a; return hidden; }\n";
    let js = parse(js(), js_source, ParsePlan::Surface, ParseLimits::default()).unwrap();
    js.tree.validate_lossless(js_source).unwrap();
    assert_eq!(js.opaque_regions.len(), 1);
    assert_eq!(js.opaque_regions[0].kind, OpaqueRegionKind::ProjectionCut);
    assert_eq!(
        &js_source
            [js.opaque_regions[0].span.start as usize..js.opaque_regions[0].span.end as usize],
        "{ const hidden = a; return hidden; }"
    );
    let identifiers = query(
        &js.tree,
        &SyntaxQuery::single(
            Pattern::node(code_outline::engine::frontends::javascript::IDENTIFIER)
                .with_capture("id"),
        ),
    );
    let names: Vec<_> = identifiers
        .iter()
        .map(|capture| &js_source[capture.span.start as usize..capture.span.end as usize])
        .collect();
    assert!(names.contains(&"insideIf"), "names={names:?}");
    assert!(names.contains(&"recover"), "names={names:?}");
    assert!(!names.contains(&"hidden"), "function body must stay opaque");

    let py_source = "if flag:\n    inside_if = 1\n\ndef target(a):\n    hidden = a\n    return hidden\n\nclass SameLine: value = 1\n";
    let py = parse(py(), py_source, ParsePlan::Outline, ParseLimits::default()).unwrap();
    py.tree.validate_lossless(py_source).unwrap();
    let py_identifiers = query(
        &py.tree,
        &SyntaxQuery::single(
            Pattern::node(code_outline::engine::frontends::python::IDENTIFIER).with_capture("id"),
        ),
    );
    let py_names: Vec<_> = py_identifiers
        .iter()
        .map(|capture| &py_source[capture.span.start as usize..capture.span.end as usize])
        .collect();
    assert!(py_names.contains(&"inside_if"), "names={py_names:?}");
    assert!(!py_names.contains(&"hidden"));
    assert!(
        py.opaque_regions
            .iter()
            .any(|region| region.kind == OpaqueRegionKind::ProjectionCut
                && &py_source[region.span.start as usize..region.span.end as usize] == "value = 1"),
        "same-line class fallback must have an opaque descriptor: {:?}",
        py.opaque_regions
    );
}
