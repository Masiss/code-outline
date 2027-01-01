#![cfg(feature = "grammar-dev")]

#[allow(dead_code)]
#[path = "support/coretree_stress_frontend.rs"]
mod stress_frontend;

use code_outline::engine::api::{Engine, ParseRequest};
use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::{DiagnosticKind, ParseStatus};
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::frontends::javascript::{self as js, generated};
use code_outline::engine::grammar::generated_tables;
use code_outline::engine::registry::{FrontendRegistry, find, validate_registry};
use code_outline::engine::schema::{NodeFlags, ProjectionCutKind, TOKEN_ERROR, TokenFlags};
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::{IncludedRange, YieldContract};
use code_outline::engine::tree::WalkItem;
use std::sync::Arc;

fn generated_frontend() -> &'static dyn Frontend {
    generated::frontend()
}

fn assert_contract(frontend: &dyn Frontend, source: &str, plan: ParsePlan) {
    let first = parse(frontend, source, plan, ParseLimits::default()).expect("first parse");
    let second = parse(frontend, source, plan, ParseLimits::default()).expect("second parse");
    assert_eq!(
        first.tree.structural_dump(),
        second.tree.structural_dump(),
        "deterministic tree"
    );
    assert_eq!(first.status, second.status);
    assert_eq!(first.diagnostics, second.diagnostics);
    first.tree.validate_lossless(source).expect("lossless");
    first
        .tree
        .validate_schema(frontend.spec())
        .expect("schema valid");
}

#[test]
fn production_generated_frontend_registers_production_schema_and_generated_table() {
    let generated = find("javascript-generated").expect("registered generated frontend");
    assert!(
        find("javascript").is_some(),
        "default JS remains registered"
    );
    let registry = FrontendRegistry::builtins();
    let ids = registry.ids();
    assert!(ids.contains(&"javascript-generated"));
    assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(validate_registry().iter().all(|(_, v)| v.is_ok()));

    let production = js::frontend().spec();
    let spec = generated.spec();
    assert_eq!(spec.id, "javascript-generated");
    assert_eq!(spec.root_kind, production.root_kind);
    assert_eq!(spec.error_kind, production.error_kind);
    assert_eq!(spec.fields, production.fields);
    assert_eq!(spec.token_kinds, production.token_kinds);
    assert_eq!(spec.projection_cuts, production.projection_cuts);
    assert_eq!(spec.node_schema_version, production.node_schema_version);
    assert_eq!(
        spec.grammar_schema_version,
        production.grammar_schema_version
    );
    assert!(spec.capabilities.full_syntax);
    assert!(spec.capabilities.surface_syntax);
    assert!(spec.capabilities.outline_projection);
    assert!(spec.capabilities.incremental);
    for kind in production.node_kinds.iter() {
        assert_eq!(spec.node_name(kind.id), Some(kind.name.as_ref()));
    }
    assert_eq!(
        generated.tokenize("let a = 1;").tokens,
        js::frontend().tokenize("let a = 1;").tokens
    );

    let generated_frontend = generated::frontend().spec().id.clone();
    assert_eq!(generated_frontend, "javascript-generated");
    let generated_impl = generated::GeneratedJsFrontend::new();
    assert_eq!(
        generated_impl.table().table_digest,
        generated_tables::js_subset_lalr::TABLE_DIGEST
    );
    assert_eq!(
        generated_impl.table().grammar_digest,
        generated_tables::js_subset_lalr::GRAMMAR_DIGEST
    );
    assert_eq!(generated_impl.binding().entry_kind, js::PROGRAM);

    let source = "let total = 1 + 2 * 3;\nfunction add(a, b) { return a + b; }\nclass C extends B { m(x) { return x; } field; }\nif (total) { total = total + 1; } else { total = 0; }\nwhile (total) { total = total - 1; }\nadd(1, total);\n";
    assert_contract(generated, source, ParsePlan::FullSyntax);
    let proc = parse(
        js::frontend(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    let gen_result = parse(
        generated,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(gen_result.status, ParseStatus::Complete);
    assert_eq!(gen_result.diagnostics, proc.diagnostics);
    let item_spans = |result: &code_outline::engine::frontend::CoreParseResult| {
        result
            .tree
            .root
            .children
            .iter()
            .filter_map(|child| match child {
                code_outline::engine::tree::GreenChild::Node { node, .. } if node.is_top_item() => {
                    Some((
                        node.kind,
                        node.width,
                        if node.flags.contains(NodeFlags::TOP_ITEM) {
                            NodeFlags::TOP_ITEM
                        } else {
                            NodeFlags::NONE
                        },
                    ))
                }
                code_outline::engine::tree::GreenChild::Node { .. } => None,
                code_outline::engine::tree::GreenChild::Token(_) => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(item_spans(&gen_result), item_spans(&proc));
}

#[test]
fn recovery_parity_ranges_insertion_error_token_deletion_and_restart() {
    let exact_parity = [
        (
            "let x = ;\nlet y = 2;\n",
            DiagnosticKind::UnexpectedToken,
            8u32,
            9u32,
        ),
        (
            "let x = 1 + ;\nlet y = 2;\n",
            DiagnosticKind::UnexpectedToken,
            12,
            13,
        ),
        ("let = 2;\nlet y = 3;\n", DiagnosticKind::MissingToken, 4, 5),
        (
            "let x, = 1;\nlet y = 2;\n",
            DiagnosticKind::MissingToken,
            7,
            8,
        ),
        (
            "let x = @;\nlet y = 2;\n",
            DiagnosticKind::UnexpectedToken,
            8,
            9,
        ),
        (
            "let x = 1 + @;\nlet y = 2;\n",
            DiagnosticKind::UnexpectedToken,
            12,
            13,
        ),
        (
            "function f() { let x = ; return x; }\nlet y = 2;\n",
            DiagnosticKind::UnexpectedToken,
            23,
            24,
        ),
    ];
    for (source, kind, start, end) in exact_parity {
        assert_contract(js::frontend(), source, ParsePlan::FullSyntax);
        assert_contract(generated_frontend(), source, ParsePlan::FullSyntax);
        let proc = parse(
            js::frontend(),
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        let gen_result = parse(
            generated_frontend(),
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(gen_result.status, ParseStatus::Recovered, "{source:?}");
        assert_eq!(proc.status, ParseStatus::Recovered, "{source:?}");
        assert_eq!(
            gen_result.diagnostics.len(),
            1,
            "{source:?}: {:?}",
            gen_result.diagnostics
        );
        assert_eq!(
            (
                proc.diagnostics[0].kind,
                proc.diagnostics[0].span.start,
                proc.diagnostics[0].span.end
            ),
            (kind, start, end),
            "{source:?}"
        );
        assert_eq!(gen_result.diagnostics, proc.diagnostics, "{source:?}");
        assert!(gen_result.tree.structural_dump().contains("flags="));
        // Restart: the following valid declaration is present as a top item.
        assert!(
            gen_result
                .tree
                .root
                .children
                .iter()
                .any(|child| match child {
                    code_outline::engine::tree::GreenChild::Node { node, .. } => {
                        node.is_top_item() && node.kind == js::VARIABLE_DECLARATION
                    }
                    _ => false,
                })
        );
    }

    // Broad malformed corpus: explicit recovery/lossless/determinism and no
    // panic, resource overrun, or silent full claim.
    let malformed = [
        "function f(a { return a; }\nlet y = 2;\n",
        "if (x { x = 1; }\nlet y = 2;\n",
        "while (x { x = 1; }\nlet y = 2;\n",
        "class C { m( { return 1; } }\nlet y = 2;\n",
        "function f() { let x = 1;\nlet y = 2;\n",
        "let x = 1; }\nlet y = 2;\n",
        "let x = \"unterminated;\nlet y = 2;\n",
        "let x = @ 2;\nlet y = 2;\n",
    ];
    for source in malformed {
        let gen_result = parse(
            generated_frontend(),
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap_or_else(|error| panic!("{source:?}: {error}"));
        let second = parse(
            generated_frontend(),
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(
            gen_result.tree.structural_dump(),
            second.tree.structural_dump()
        );
        assert_eq!(gen_result.diagnostics, second.diagnostics);
        assert_eq!(gen_result.status, second.status);
        assert_eq!(gen_result.tree.validate_lossless(source), Ok(()));
        assert_eq!(
            gen_result.tree.validate_schema(generated_frontend().spec()),
            Ok(())
        );
        assert_ne!(gen_result.status, ParseStatus::Complete, "{source:?}");
        assert!(!gen_result.diagnostics.is_empty(), "{source:?}");
    }

    // Error/deletion token carries ERROR flag, remains lossless, and recovery
    // restarts on the next declaration.
    let source = "let x = @;\nlet y = 2;\n";
    let gen_result = parse(
        generated_frontend(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(gen_result.tree.walk().any(|item| matches!(
        item,
        WalkItem::Token { flags, .. } if flags.contains(TokenFlags::ERROR)
    )));
    let second_start = source.find("let y").unwrap() as u32;
    assert!(gen_result.tree.walk().any(|item| matches!(
        item,
        WalkItem::Node { kind, flags, span, .. }
            if kind == js::VARIABLE_DECLARATION
                && flags.contains(NodeFlags::TOP_ITEM)
                && span.start == second_start
                && span.end == second_start + "let y = 2;".len() as u32
    )));
}

#[test]
fn projection_contracts_are_selective_explicit_opaque_and_lossless() {
    let small = "function f(a) { return a; }\nclass C { m(x) { return x; } field; }\nlet z = 2;\n";
    let mut big = String::from("function f(a) {");
    for index in 0..80 {
        big.push_str(&format!(" let x{index} = a + {index};"));
    }
    big.push_str(" return a; }\nlet z = 2;\n");
    for plan in [ParsePlan::Surface, ParsePlan::Outline] {
        assert_contract(generated_frontend(), small, plan);
        let parsed = parse(generated_frontend(), small, plan, ParseLimits::default()).unwrap();
        assert_eq!(parsed.status, ParseStatus::Complete);
        assert_eq!(parsed.opaque_regions.len(), 2);
        for region in &parsed.opaque_regions {
            assert_eq!(
                region.kind,
                code_outline::engine::frontend::OpaqueRegionKind::ProjectionCut
            );
            assert_eq!(region.reason, "opaque_projection_region");
            let text = &small[region.span.start as usize..region.span.end as usize];
            assert!(text.starts_with('{') && text.ends_with('}'), "{text:?}");
        }
        let mut opaque_nodes = 0;
        for item in parsed.tree.walk() {
            if let WalkItem::Node { kind, flags, .. } = item
                && kind == js::OPAQUE_REGION
            {
                assert!(flags.contains(NodeFlags::OPAQUE));
                opaque_nodes += 1;
            }
        }
        assert_eq!(opaque_nodes, 2);
        assert!(!parsed.tree.walk().any(|item| matches!(
            item,
            WalkItem::Node { kind, .. } if kind == js::IDENTIFIER
                && parsed.opaque_regions.iter().any(|r| {
                    let span = item.span();
                    span.start >= r.span.start && span.end <= r.span.end
                })
        )));
        let tiny = "function f(a) { return a; }\nlet z = 2;\n";
        let tiny_outline = parse(generated_frontend(), tiny, plan, ParseLimits::default()).unwrap();
        let big_outline = parse(generated_frontend(), &big, plan, ParseLimits::default()).unwrap();
        let tiny_full = parse(
            generated_frontend(),
            tiny,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        let big_full = parse(
            generated_frontend(),
            &big,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(tiny_outline.work.steps, big_outline.work.steps);
        assert_eq!(tiny_outline.work.nodes, big_outline.work.nodes);
        assert!(big_full.work.steps > tiny_full.work.steps.saturating_mul(10));
    }
    let cut_spec = generated_frontend()
        .spec()
        .projection_cuts
        .iter()
        .find(|cut| cut.id == "js.function_body")
        .expect("declared projection cut");
    assert_eq!(cut_spec.kind, ProjectionCutKind::Defer);

    // Session path with a projection plan matches fresh projected parse.
    let mut session = IncrementalSession::open(
        generated_frontend(),
        ParsePlan::Outline,
        small,
        ParseLimits::default(),
    )
    .expect("projection session");
    let at = session.source().as_ref().find("return x").unwrap() as u32;
    let result = session
        .apply_edit(code_outline::engine::source::Edit::new(
            at,
            at,
            "/* kept */ ",
        ))
        .expect("projection edit");
    let fresh = parse(
        generated_frontend(),
        session.source().as_ref(),
        ParsePlan::Outline,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
    assert_eq!(result.opaque_regions, fresh.opaque_regions);
    result
        .tree
        .validate_lossless(session.source().as_ref())
        .unwrap();
}

#[test]
fn included_ranges_contracts_for_generated_frontend() {
    let source = "let a = 1;GAP let b = 2;";
    let first_end = source.find("GAP").unwrap() as u32;
    let second_start = source.find("let b").unwrap() as u32;
    let second_end = source.len() as u32;
    let ranges = [
        IncludedRange::from_usize(source, 0, first_end as usize).unwrap(),
        IncludedRange::from_usize(source, second_start as usize, second_end as usize).unwrap(),
    ];
    let engine = Engine::new();
    let physical = engine
        .parse(&ParseRequest {
            language_id: "javascript-generated",
            source,
            plan: ParsePlan::FullSyntax,
            limits: ParseLimits::default(),
            included_ranges: &ranges,
            yield_contract: YieldContract::PhysicalSource,
        })
        .expect("physical included parse");
    assert_eq!(physical.status, ParseStatus::Complete);
    physical.tree.validate_lossless(source).unwrap();
    physical
        .tree
        .validate_schema(generated_frontend().spec())
        .unwrap();
    assert_eq!(physical.opaque_regions.len(), 1);
    assert_eq!(
        physical.opaque_regions[0].kind,
        code_outline::engine::frontend::OpaqueRegionKind::ExcludedGap
    );
    assert!(physical.tree.walk().any(|item| matches!(
        item,
        WalkItem::Token { kind, flags, span, .. }
            if kind == TOKEN_ERROR && flags.contains(TokenFlags::OPAQUE)
                && span.start == first_end && span.end == second_start
    )));

    let selected = engine
        .parse(&ParseRequest {
            language_id: "javascript-generated",
            source,
            plan: ParsePlan::FullSyntax,
            limits: ParseLimits::default(),
            included_ranges: &ranges,
            yield_contract: YieldContract::SelectedRanges,
        })
        .expect("selected included parse");
    assert_eq!(selected.status, ParseStatus::Complete);
    let selected_source = "let a = 1;let b = 2;";
    selected.tree.validate_lossless(selected_source).unwrap();
    selected
        .tree
        .validate_schema(generated_frontend().spec())
        .unwrap();
    assert_eq!(selected.source_map.len(), 2);
    assert_eq!(selected.source_map[0].document_span.start, 0);
    assert_eq!(selected.source_map[0].document_span.end, first_end);
    assert_eq!(selected.source_map[0].original_span.start, 0);
    assert_eq!(selected.source_map[1].document_span.start, first_end);
    assert_eq!(
        selected.source_map[1].document_span.end,
        selected_source.len() as u32
    );
    assert_eq!(selected.source_map[1].original_span.start, second_start);
    assert_eq!(selected.source_map[1].original_span.end, second_end);
    assert_eq!(selected.opaque_regions.len(), 0);
}

#[test]
fn incremental_changed_item_checkpoints_history_and_reclamation() {
    let frontend = generated_frontend();
    let mut source = String::from("function big() {\n");
    for index in 0..40 {
        source.push_str(&format!("  let v{index} = {index} + 1;\n"));
    }
    source.push_str("}\nlet tail = 1;\n");
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .expect("open session");

    // Edit near the end of the single changed item: session-native prefix
    // checkpoints must resume inside the item and match a fresh parse.
    let target = "let v37 = 37 + 1;";
    let at = session.source().as_ref().find(target).unwrap() as u32;
    let edit = code_outline::engine::source::Edit::new(at + 4, at + 4 + 3, "v37x");
    let result = session.apply_edit(edit).expect("late item edit");
    let fresh = parse(
        frontend,
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
    assert_eq!(result.diagnostics, fresh.diagnostics);
    assert_eq!(result.status, fresh.status);
    result
        .tree
        .validate_lossless(session.source().as_ref())
        .unwrap();
    let stats = session.incremental_state_stats();
    assert!(stats.checkpoint_resumes >= 1, "{stats:?}");
    assert!(stats.resumed_actions > 0, "{stats:?}");
    assert!(stats.fresh_actions > 0, "{stats:?}");
    assert!(stats.retained_bytes > 0 && stats.retained_bytes <= stats.peak_retained_bytes);
    assert!(stats.checkpoint_count >= 1);

    // Append, insertion, and deletion all converge to fresh equality while
    // top-level item/snapshot sharing remains valid.
    let snapshot = session.snapshot();
    let old_root = Arc::clone(&snapshot.tree().root);
    let old_source = Arc::clone(&session.source());
    let end = session.source().as_ref().len() as u32;
    let appended = session
        .apply_edit(code_outline::engine::source::Edit::new(
            end,
            end,
            "let extra = 9;\n",
        ))
        .expect("append");
    let fresh = parse(
        frontend,
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(
        appended.tree.structural_dump(),
        fresh.tree.structural_dump()
    );
    appended
        .tree
        .validate_lossless(session.source().as_ref())
        .unwrap();
    snapshot
        .tree()
        .validate_lossless(snapshot.source())
        .unwrap();
    assert_eq!(snapshot.source(), old_source.as_ref());
    drop(snapshot);
    assert!(Arc::strong_count(&old_root) >= 1);

    let source_now = session.source();
    let tail_at = source_now.find("let tail").unwrap() as u32;
    let deleted = session
        .apply_edit(code_outline::engine::source::Edit::new(
            tail_at,
            tail_at + "let tail".len() as u32,
            "",
        ))
        .expect("delete declaration");
    let fresh = parse(
        frontend,
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(deleted.tree.structural_dump(), fresh.tree.structural_dump());

    let peak = session.incremental_state_stats().peak_retained_bytes;
    assert!(peak <= 2 * 1024 * 1024, "retention bounded: {peak}");
    session.reset_incremental_state();
    let stats = session.incremental_state_stats();
    assert_eq!(stats.checkpoint_count, 0);
    assert_eq!(stats.retained_bytes, 0);
}

#[test]
fn ambiguity_forest_branch_growth_resolver_and_cap_are_deterministic() {
    let grammar = "grammar ambig_stage6 version 1 start statement\n\
token A\n\
token PLUS\n\
token END\n\
rule statement : expr END ;\n\
rule expr glr : expr PLUS expr | A ;\n";
    let frontend = Box::leak(Box::new(stress_frontend::StressFrontend::build(grammar)));
    let mut alternatives = Vec::new();
    let mut steps = Vec::new();
    for operators in [2usize, 3, 4] {
        let mut source = String::new();
        for index in 0..=operators {
            if index > 0 {
                source.push_str(" PLUS ");
            }
            source.push('A');
        }
        source.push_str(" END\n");
        let parsed = parse(
            frontend,
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("ambiguous parse");
        assert_eq!(
            parsed.status,
            ParseStatus::Partial("ambiguous_generated_parse")
        );
        assert_eq!(parsed.ambiguity_forests.len(), 1);
        let forest = &parsed.ambiguity_forests[0];
        assert!(forest.alternatives.len() >= 2);
        assert_eq!(forest.selected, None);
        let item_width = source.trim_end_matches('\n').len() as u32;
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
        parsed.tree.validate_lossless(&source).unwrap();
        parsed.tree.validate_schema(frontend.spec()).unwrap();
        alternatives.push(forest.alternatives.len());
        steps.push(parsed.work.steps);
    }
    assert!(
        alternatives[0] < alternatives[1] && alternatives[1] < alternatives[2],
        "{alternatives:?}"
    );
    assert!(steps[0] < steps[1] && steps[1] < steps[2], "{steps:?}");

    let limited = ParseLimits {
        max_glr_branches: 1,
        ..ParseLimits::default()
    };
    let capped_source = "A PLUS A PLUS A END\n";
    let capped = parse(frontend, capped_source, ParsePlan::FullSyntax, limited).unwrap();
    assert_eq!(
        capped.status,
        ParseStatus::ResourceExceeded("max_glr_branches")
    );
    capped.tree.validate_lossless(capped_source).unwrap();
    capped.tree.validate_schema(frontend.spec()).unwrap();
}

#[test]
fn deterministic_count_scaling_for_forest_recovery_coretree_and_history() {
    // CoreTree construction scales with source size while projection cuts keep
    // recognition work constant with respect to cut bodies.
    let mut nodes = Vec::new();
    let mut retained = Vec::new();
    for count in [8usize, 32, 128] {
        let mut source = String::new();
        for index in 0..count {
            source.push_str(&format!("let x{index} = {index} + 1;\n"));
        }
        let parsed = parse(
            generated_frontend(),
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(parsed.status, ParseStatus::Complete);
        assert_eq!(parsed.tree.validate_lossless(&source), Ok(()));
        assert_eq!(
            parsed.tree.validate_schema(generated_frontend().spec()),
            Ok(())
        );
        nodes.push(parsed.work.nodes);
        retained.push(parsed.tree.stats().retained_bytes);
        assert!(parsed.tree.stats().nodes >= count);
        assert!(parsed.work.reparsed_tokens >= count as u64);
    }
    assert!(nodes[0] < nodes[1] && nodes[1] < nodes[2], "{nodes:?}");
    assert!(
        retained[0] < retained[1] && retained[1] < retained[2],
        "{retained:?}"
    );

    // Recovery work/diagnostics scale with malformed item count, and explicit
    // limits bound diagnostic storage without violating losslessness.
    for count in [4usize, 16] {
        let mut source = String::new();
        for _ in 0..count {
            source.push_str("let x = ;\nlet ok = 1;\n");
        }
        let parsed = parse(
            generated_frontend(),
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(parsed.status, ParseStatus::Recovered);
        assert_eq!(parsed.tree.validate_lossless(&source), Ok(()));
        assert_eq!(
            parsed.tree.validate_schema(generated_frontend().spec()),
            Ok(())
        );
        assert!(parsed.diagnostics.len() >= count);
        assert!(parsed.work.recovery_attempts > 0);
    }
    let mut limited_source = String::new();
    for _ in 0..16 {
        limited_source.push_str("let x = ;\n");
    }
    let limits = ParseLimits {
        max_diagnostics: 3,
        ..ParseLimits::default()
    };
    let limited = parse(
        generated_frontend(),
        &limited_source,
        ParsePlan::FullSyntax,
        limits,
    )
    .unwrap();
    assert!(limited.diagnostics.len() <= 3);
    assert_eq!(limited.tree.validate_lossless(&limited_source), Ok(()));

    // Ambiguous forest branch cap remains explicit and deterministic.
    let ambiguity = parse(
        generated_frontend(),
        "let a = 1;\n",
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(ambiguity.ambiguity_forests.len(), 0);

    // Repeated top-level history retains bounded checkpoint state and resets
    // cleanly.
    let mut source = String::new();
    for index in 0..24 {
        source.push_str(&format!("let h{index} = {index};\n"));
    }
    let mut session = IncrementalSession::open(
        generated_frontend(),
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let mut reused_top_items = 0u64;
    for index in 0..24 {
        let old = format!(" = {index};");
        let new = format!(" = {};", index + 50);
        let current = session.source();
        let Some(at) = current.find(&old) else {
            panic!("fixture declaration {index} missing");
        };
        let edit = code_outline::engine::source::Edit::new(at as u32, (at + old.len()) as u32, new);
        let parsed = session.apply_edit(edit).unwrap();
        let fresh = parse(
            generated_frontend(),
            session.source().as_ref(),
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(parsed.tree.structural_dump(), fresh.tree.structural_dump());
        assert_eq!(parsed.diagnostics, fresh.diagnostics);
        assert_eq!(
            parsed.tree.validate_lossless(session.source().as_ref()),
            Ok(())
        );
        reused_top_items = reused_top_items.saturating_add(parsed.work.reused_nodes);
    }
    assert!(reused_top_items > 0, "top-level history should reuse nodes");
    let stats = session.incremental_state_stats();
    assert!(stats.retained_bytes <= stats.peak_retained_bytes);
    assert!(stats.peak_retained_bytes <= 2 * 1024 * 1024);
}
