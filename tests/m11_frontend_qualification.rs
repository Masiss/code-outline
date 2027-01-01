#![cfg(feature = "grammar-dev")]

//! M11 mixed-language qualification for Vue and Svelte document frontends:
//! document structure, embedded JS/TS routing, source mapping, projection,
//! recovery isolation, incremental parity and frozen real-world corpora.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::frontends::component::{
    COMPONENT_SCRIPT_ELEMENT, COMPONENT_STYLE_ELEMENT, COMPONENT_TEMPLATE_ELEMENT,
};
use code_outline::engine::frontends::javascript::{FUNCTION_DECLARATION, INTERFACE_DECLARATION};
use code_outline::engine::mixed::{
    EmbeddedRegionKind, MixedDocument, map_selected_span, parse_mixed,
};
use code_outline::engine::query::{Pattern, SyntaxQuery, query};
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::engine::tree::lossless_yield;

fn frontend(id: &str) -> &'static dyn Frontend {
    if id == "css" {
        return code_outline::engine::frontends::component::style::frontend();
    }
    find(id).unwrap_or_else(|| panic!("missing frontend {id}"))
}

fn mixed(id: &str, source: &str, plan: ParsePlan) -> MixedDocument {
    parse_mixed(frontend(id), source, plan, ParseLimits::default()).unwrap()
}

fn assert_valid_document(
    id: &str,
    source: &str,
    result: &code_outline::engine::frontend::CoreParseResult,
) {
    result.tree.validate_lossless(source).unwrap();
    result.tree.validate_schema(frontend(id).spec()).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
}

fn assert_embedded_valid(embedded: &MixedDocument, source: &str) {
    for region in &embedded.regions {
        let Some(result) = &region.result else {
            continue;
        };
        let content = &source
            [region.region.content_span.start as usize..region.region.content_span.end as usize];
        result.tree.validate_lossless(content).unwrap();
        let lang = region.region.language_id.expect("embedded language");
        result.tree.validate_schema(frontend(lang).spec()).unwrap();
        assert_eq!(
            lossless_yield(&result.tree, content).as_deref(),
            Some(content)
        );
        for diagnostic in &result.diagnostics {
            assert!(diagnostic.span.start <= diagnostic.span.end);
            assert!(content.is_char_boundary(diagnostic.span.start as usize));
            assert!(content.is_char_boundary(diagnostic.span.end as usize));
        }
        let original = map_selected_span(&result.source_map, result.source_map[0].document_span);
        assert_eq!(Some(region.region.content_span), original);
    }
}

#[test]
fn m11_conformance_components_have_structure_complete_embedded_scripts_and_routing() {
    for (id, path) in [
        (
            "vue",
            "tests/fixtures/m11/conformance/vue/Representative.vue",
        ),
        (
            "svelte",
            "tests/fixtures/m11/conformance/svelte/Representative.svelte",
        ),
    ] {
        let source = std::fs::read_to_string(path).unwrap();
        for plan in [
            ParsePlan::FullSyntax,
            ParsePlan::Surface,
            ParsePlan::Outline,
        ] {
            let embedded = mixed(id, &source, plan);
            assert_eq!(
                embedded.document.status,
                ParseStatus::Complete,
                "{id} {plan:?}: {:?}",
                embedded.document.diagnostics
            );
            assert!(embedded.document.diagnostics.is_empty());
            assert_valid_document(id, &source, &embedded.document);
            assert_embedded_valid(&embedded, &source);
            assert_eq!(embedded.regions.len(), 3, "{id} {plan:?}");
            let kinds: Vec<_> = embedded.regions.iter().map(|r| r.region.kind).collect();
            assert!(kinds.contains(&EmbeddedRegionKind::Template));
            assert!(kinds.contains(&EmbeddedRegionKind::Script));
            assert!(kinds.contains(&EmbeddedRegionKind::Style));
            if plan == ParsePlan::FullSyntax {
                assert!(
                    embedded.document.opaque_regions.is_empty(),
                    "{id}: template markup and embedded bodies are parsed at FullSyntax"
                );
            } else {
                assert!(
                    !embedded.document.opaque_regions.is_empty(),
                    "{id} {plan:?}: embedded bodies remain explicit opaque projection regions"
                );
            }
            let script = embedded
                .regions
                .iter()
                .find(|r| r.region.kind == EmbeddedRegionKind::Script)
                .unwrap();
            assert_eq!(script.region.language_id, Some("typescript"));
            let parsed = script.result.as_ref().expect("script parsed");
            assert_eq!(
                parsed.status,
                ParseStatus::Complete,
                "{id} {plan:?}: {:?}",
                parsed.diagnostics
            );
            assert!(parsed.diagnostics.is_empty());
            for region in &embedded.regions {
                if region.region.kind == EmbeddedRegionKind::Style {
                    assert_eq!(region.region.language_id, Some("css"));
                    assert!(region.unsupported.is_none());
                    let parsed = region.result.as_ref().expect("style parsed");
                    assert_eq!(parsed.status, ParseStatus::Complete);
                    assert!(parsed.diagnostics.is_empty());
                }
                if region.region.kind == EmbeddedRegionKind::Template {
                    assert!(region.result.is_none());
                    assert!(region.unsupported.is_none());
                }
            }
            // Document-level structure nodes are queryable and exact.
            for (kind, expected) in [
                (COMPONENT_TEMPLATE_ELEMENT, "<"),
                (COMPONENT_SCRIPT_ELEMENT, "<script"),
                (COMPONENT_STYLE_ELEMENT, "<style"),
            ] {
                let captures = embedded.query_document(&SyntaxQuery::single(
                    Pattern::node(kind).with_capture("item"),
                ));
                assert!(!captures.is_empty(), "{id} {plan:?} kind {kind}");
                for capture in captures {
                    let text = &source[capture.span.start as usize..capture.span.end as usize];
                    let trimmed = text.trim_start();
                    let block = kind == COMPONENT_TEMPLATE_ELEMENT
                        && id == "svelte"
                        && trimmed.starts_with('{');
                    assert!(
                        trimmed.starts_with(expected) || block,
                        "{id} {plan:?} kind {kind}: {text:?}"
                    );
                }
            }
            // Query routing into the embedded TypeScript parse maps captures to
            // original source coordinates.
            let interface_query =
                SyntaxQuery::single(Pattern::node(INTERFACE_DECLARATION).with_capture("item"));
            let routed = embedded.query_embedded(&interface_query, "typescript");
            assert!(!routed.is_empty(), "{id} {plan:?}");
            for capture in routed {
                let original = capture.original_span.expect("mapped capture");
                assert!(
                    source[original.start as usize..original.end as usize].contains("interface")
                );
                let content = &source[embedded.regions[capture.region_index]
                    .region
                    .content_span
                    .start as usize
                    ..embedded.regions[capture.region_index]
                        .region
                        .content_span
                        .end as usize];
                assert_eq!(
                    content[capture.span.start as usize..capture.span.end as usize],
                    source[original.start as usize..original.end as usize]
                );
            }
        }
    }
}

#[test]
fn m11_frozen_corpora_satisfy_document_and_embedded_invariants() {
    for (id, dir) in [
        ("vue", "tests/fixtures/m11/corpus/vue"),
        ("svelte", "tests/fixtures/m11/corpus/svelte"),
    ] {
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.is_file())
            .collect();
        paths.sort();
        assert_eq!(paths.len(), 12, "{id} frozen corpus size");
        let mut doc_complete = 0usize;
        for path in paths {
            let source = std::fs::read_to_string(&path).unwrap();
            for plan in [
                ParsePlan::FullSyntax,
                ParsePlan::Surface,
                ParsePlan::Outline,
            ] {
                let embedded = mixed(id, &source, plan);
                assert_valid_document(id, &source, &embedded.document);
                assert_embedded_valid(&embedded, &source);
                if plan == ParsePlan::FullSyntax {
                    if embedded.document.status == ParseStatus::Complete {
                        doc_complete += 1;
                        assert!(embedded.document.diagnostics.is_empty());
                    } else {
                        assert!(
                            !embedded.document.diagnostics.is_empty(),
                            "{id} {}: incomplete document lacks explicit diagnostics",
                            path.display()
                        );
                    }
                    for region in &embedded.regions {
                        if let Some(result) = &region.result
                            && result.status != ParseStatus::Complete
                        {
                            assert!(
                                !result.diagnostics.is_empty(),
                                "{id} {}: incomplete embedded parse lacks diagnostics",
                                path.display()
                            );
                        }
                    }
                }
            }
        }
        assert!(
            doc_complete >= 11,
            "{id}: document FullSyntax Complete {doc_complete}/12 below 11/12 gate"
        );
    }
}

#[test]
fn m11_recovery_isolates_independent_regions_and_reports_unclosed_regions() {
    let source = "<template><div/></template>\n<script>function broken( { return 1; }</script>\n<script>export function ok() { return 2; }</script>\n<style>.x{}</style>\n";
    let embedded = mixed("vue", source, ParsePlan::FullSyntax);
    assert_eq!(embedded.document.status, ParseStatus::Complete);
    assert_valid_document("vue", source, &embedded.document);
    let scripts: Vec<_> = embedded
        .regions
        .iter()
        .filter(|r| r.region.kind == EmbeddedRegionKind::Script)
        .collect();
    assert_eq!(scripts.len(), 2);
    let broken = scripts[0].result.as_ref().unwrap();
    assert_ne!(broken.status, ParseStatus::Complete);
    assert!(!broken.diagnostics.is_empty());
    let ok = scripts[1].result.as_ref().unwrap();
    assert_eq!(ok.status, ParseStatus::Complete);
    assert!(ok.diagnostics.is_empty());
    let functions = query(
        &ok.tree,
        &SyntaxQuery::single(Pattern::node(FUNCTION_DECLARATION).with_capture("fn")),
    );
    assert!(functions.iter().any(|capture| {
        let content = &source[scripts[1].region.content_span.start as usize
            ..scripts[1].region.content_span.end as usize];
        content[capture.span.start as usize..capture.span.end as usize].contains("ok")
    }));

    let unclosed = "<template><div/></template>\n<script>export function earlier() { return 1; }</script>\n<style>.x { color: red; }\n";
    let result = parse(
        frontend("vue"),
        unclosed,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, ParseStatus::Recovered);
    assert!(!result.diagnostics.is_empty());
    assert_valid_document("vue", unclosed, &result);
    let template_nodes = query(
        &result.tree,
        &SyntaxQuery::single(Pattern::node(COMPONENT_TEMPLATE_ELEMENT).with_capture("t")),
    );
    assert!(!template_nodes.is_empty());
    let script_nodes = query(
        &result.tree,
        &SyntaxQuery::single(Pattern::node(COMPONENT_SCRIPT_ELEMENT).with_capture("s")),
    );
    assert!(!script_nodes.is_empty());
}

#[test]
fn m11_incremental_edits_at_region_boundaries_match_fresh_parse_and_reroute() {
    let source = "<template><div/></template>\n<script lang=\"ts\">export interface Item { id: number }\n</script>\n<style>.x{}</style>\n";
    let fe = frontend("vue");
    let insert_at = source.find("<script").unwrap() as u32;
    let inserted = "<script>export function added() { return 1; }</script>\n";
    let lang_at = source.find("lang=\"ts\"").unwrap() as u32;
    let content_at = source.find("id: number").unwrap() as u32;
    for plan in [
        ParsePlan::FullSyntax,
        ParsePlan::Surface,
        ParsePlan::Outline,
    ] {
        // Region boundary insertion.
        let mut session =
            IncrementalSession::open(fe, plan, source, ParseLimits::default()).unwrap();
        let updated = session
            .apply_edit(Edit::new(insert_at, insert_at, inserted))
            .unwrap();
        assert!(
            session.last_lex_converged(),
            "region-boundary edit must converge incrementally"
        );
        let new_source = session.source().to_string();
        let fresh = parse(fe, &new_source, plan, ParseLimits::default()).unwrap();
        assert_eq!(updated.tree.structural_dump(), fresh.tree.structural_dump());
        assert_valid_document("vue", &new_source, &updated);
        let embedded = mixed("vue", &new_source, plan);
        assert_eq!(embedded.regions.len(), 4);
        assert_valid_document("vue", &new_source, &embedded.document);
        assert_embedded_valid(&embedded, &new_source);
        let added = embedded
            .regions
            .iter()
            .filter(|r| r.region.kind == EmbeddedRegionKind::Script)
            .find(|r| {
                new_source[r.region.content_span.start as usize..r.region.content_span.end as usize]
                    .contains("added")
            })
            .expect("inserted script region");
        assert_eq!(added.region.language_id, Some("javascript"));
        assert_eq!(added.result.as_ref().unwrap().status, ParseStatus::Complete);

        // Attribute edit changes embedded frontend routing.
        let mut session =
            IncrementalSession::open(fe, plan, source, ParseLimits::default()).unwrap();
        let updated = session
            .apply_edit(Edit::new(lang_at, lang_at + 9, "lang=\"js\""))
            .unwrap();
        assert!(
            session.last_lex_converged(),
            "attribute edit must converge incrementally"
        );
        let new_source = session.source().to_string();
        let fresh = parse(fe, &new_source, plan, ParseLimits::default()).unwrap();
        assert_eq!(updated.tree.structural_dump(), fresh.tree.structural_dump());
        let embedded = mixed("vue", &new_source, plan);
        let script = embedded
            .regions
            .iter()
            .find(|r| r.region.kind == EmbeddedRegionKind::Script)
            .unwrap();
        assert_eq!(script.region.language_id, Some("javascript"));
        assert_eq!(
            script.result.as_ref().unwrap().status,
            ParseStatus::Complete
        );

        // Content edit inside a region.
        let mut session =
            IncrementalSession::open(fe, plan, source, ParseLimits::default()).unwrap();
        let updated = session
            .apply_edit(Edit::new(content_at, content_at + 10, "id: string"))
            .unwrap();
        let new_source = session.source().to_string();
        let fresh = parse(fe, &new_source, plan, ParseLimits::default()).unwrap();
        assert_eq!(updated.tree.structural_dump(), fresh.tree.structural_dump());
        assert_valid_document("vue", &new_source, &updated);
        let embedded = mixed("vue", &new_source, plan);
        assert_embedded_valid(&embedded, &new_source);
    }
}

#[test]
fn m11_resource_limits_and_unknown_embedded_language_are_explicit() {
    let source = "<script lang=\"coffee\">square = (x) -> x * x</script>\n";
    let embedded = mixed("svelte", source, ParsePlan::FullSyntax);
    assert_eq!(embedded.regions.len(), 1);
    assert_eq!(embedded.regions[0].region.kind, EmbeddedRegionKind::Script);
    assert!(embedded.regions[0].result.is_none());
    assert_eq!(
        embedded.regions[0].unsupported,
        Some("unsupported_script_language")
    );

    let limits = ParseLimits {
        max_source_bytes: 4,
        ..ParseLimits::default()
    };
    let error = parse_mixed(frontend("svelte"), source, ParsePlan::FullSyntax, limits)
        .expect_err("source limit must be enforced");
    assert!(error.to_string().contains("exceeds"), "{error}");
}

#[test]
fn m11_mixed_regions_share_the_document_work_budget() {
    let source = concat!(
        "<script>const first = 1;</script>\n",
        "<script>const second = 2;</script>\n",
        "<script>const third = 3;</script>\n",
    );
    let frontend = frontend("vue");
    let complete = parse_mixed(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(complete.regions.len(), 3);
    let first = complete.regions[0]
        .result
        .as_ref()
        .expect("first embedded script parse");
    let max_steps = complete.document.work.steps + first.work.steps;
    assert!(max_steps > 0);

    let limited = parse_mixed(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits {
            max_steps,
            ..ParseLimits::default()
        },
    )
    .unwrap();
    assert_eq!(
        limited.regions[0].result.as_ref().unwrap().status,
        ParseStatus::Complete
    );
    assert!(matches!(
        limited.regions[1].result.as_ref().unwrap().status,
        ParseStatus::ResourceExceeded("max_steps")
    ));
    assert!(limited.regions[2].result.is_none());
    assert_eq!(
        limited.regions[2].unsupported,
        Some("parse_resource_limit_exceeded")
    );
    let total_steps = limited.document.work.steps
        + limited
            .regions
            .iter()
            .filter_map(|region| region.result.as_ref())
            .map(|result| result.work.steps)
            .sum::<u64>();
    assert_eq!(total_steps, max_steps + 1);
}

#[test]
fn m11_component_script_facts_use_remaining_session_budget() {
    let source = concat!(
        "<script>const first = 1;</script>\n",
        "<script>const second = 2;</script>\n",
    );
    let vue_frontend = frontend("vue");
    let complete = IncrementalSession::open(
        vue_frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(complete.declaration_facts().is_some());

    let script = parse(
        frontend("javascript"),
        "const first = 1;",
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    let max_steps = complete.work().steps + script.work.steps;
    let limited = IncrementalSession::open(
        vue_frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits {
            max_steps,
            ..ParseLimits::default()
        },
    )
    .unwrap();
    assert_eq!(limited.status(), ParseStatus::Complete);
    assert!(limited.declaration_facts().is_none());
}

#[test]
fn m11_mixed_declaration_facts_reuse_owned_regions_and_reject_stale_source() {
    use code_outline::engine::facts::declaration_facts_from_tree_with_work;

    let source = concat!(
        "<script>const first = 1;</script>\n",
        "<script>const second = 2;</script>\n",
    );
    let vue = frontend("vue");
    let mixed = parse_mixed(vue, source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    let prior_steps = mixed.document.work.steps
        + mixed
            .regions
            .iter()
            .filter_map(|region| region.result.as_ref())
            .map(|result| result.work.steps)
            .sum::<u64>();
    assert!(prior_steps > 0);
    let result = mixed
        .declaration_facts(
            vue,
            source,
            ParseLimits {
                max_steps: prior_steps,
                ..ParseLimits::default()
            },
        )
        .expect("owned region parses should satisfy the shared work budget");
    let names: Vec<_> = result
        .facts
        .iter()
        .map(|fact| &source[fact.name.start as usize..fact.name.end as usize])
        .collect();
    assert_eq!(names, ["first", "second"]);
    assert_eq!(result.work.steps, prior_steps);

    let session =
        IncrementalSession::open(vue, ParsePlan::FullSyntax, source, ParseLimits::default())
            .unwrap();
    let stage = session
        .declaration_facts_with_work()
        .expect("component session facts");
    assert_eq!(stage.facts, result.facts);
    assert!(stage.work.steps > session.work().steps);
    let parsed = parse(vue, source, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    let direct = declaration_facts_from_tree_with_work(vue, source, &parsed.tree)
        .expect("document tree facts");
    assert_eq!(direct.facts, stage.facts);
    assert!(direct.work.steps > 0);

    let changed = source.replacen("first", "other", 1);
    assert_eq!(changed.len(), source.len());
    assert!(
        mixed
            .declaration_facts(vue, &changed, ParseLimits::default())
            .is_none(),
        "a same-length source change must invalidate owned region reuse"
    );
    assert!(
        mixed
            .declaration_facts(frontend("svelte"), source, ParseLimits::default())
            .is_none(),
        "a different frontend/language must not reuse component regions"
    );
}

#[test]
fn m11_recovered_component_edits_localize_other_items_and_match_fresh() {
    for id in ["vue", "svelte"] {
        let frontend = frontend(id);
        let source = "<template><div></template>\n<script>\nconst value = 1;\n</script>\n<style>.a{}</style>\n";
        let before = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(before.status, ParseStatus::Recovered, "{id}");
        assert!(!before.diagnostics.is_empty(), "{id}");
        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            source,
            ParseLimits::default(),
        )
        .unwrap();
        let at = source.find("1").unwrap() as u32;
        let edit = Edit::new(at, at + 1, "2");
        let after = edit.apply(source).unwrap();
        let result = session.apply_edit(edit).unwrap();
        let fresh = parse(
            frontend,
            &after,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(result.status, fresh.status, "{id}");
        assert_eq!(result.diagnostics, fresh.diagnostics, "{id}");
        assert_eq!(
            result.tree.structural_dump(),
            fresh.tree.structural_dump(),
            "{id}"
        );
        assert_eq!(session.last_fallback_reason(), None, "{id}");
        assert_eq!(result.work.incremental_fallbacks, 0, "{id}");
        assert!(result.work.reused_bytes > 0, "{id}: {:?}", result.work);
        assert!(
            result.work.bytes_reparsed < after.len() as u64,
            "{id}: {:?} len={}",
            result.work,
            after.len()
        );
    }
}

#[test]
fn m11_component_recovered_localization_maps_raw_token_boundaries_with_split_template_tokens() {
    for id in ["vue", "svelte"] {
        let frontend = frontend(id);
        let source = "<template><div><span>one</span></template>\n<script>\nconst value = 1;\n</script>\n<style>.a{}</style>\n";
        let before = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(before.status, ParseStatus::Recovered, "{id}");
        let raw_tokens = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            source,
            ParseLimits::default(),
        )
        .unwrap()
        .lexed_tokens()
        .len();
        assert!(
            before.tree.root.token_count as usize > raw_tokens,
            "{id}: template syntax must split raw tokens into more tree leaves"
        );
        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            source,
            ParseLimits::default(),
        )
        .unwrap();
        let at = source.find("1").unwrap() as u32;
        let edit = Edit::new(at, at + 1, "2");
        let after = edit.apply(source).unwrap();
        let result = session.apply_edit(edit).unwrap();
        let fresh = parse(
            frontend,
            &after,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(result.status, fresh.status, "{id}");
        assert_eq!(result.diagnostics, fresh.diagnostics, "{id}");
        assert_eq!(
            result.tree.structural_dump(),
            fresh.tree.structural_dump(),
            "{id}"
        );
        assert_eq!(session.last_fallback_reason(), None, "{id}");
        assert_eq!(result.work.incremental_fallbacks, 0, "{id}");
        assert!(result.work.reused_bytes > 0, "{id}: {:?}", result.work);
        assert!(
            result.work.bytes_reparsed < after.len() as u64,
            "{id}: {:?} len={}",
            result.work,
            after.len()
        );
    }
}

#[test]
fn component_reuse_boundary_allows_clean_items_and_rejects_dirty() {
    for id in ["vue", "svelte"] {
        let frontend = frontend(id);
        let clean = "<template><div>ok</div></template><script>const value = 1;</script>";
        let parsed = parse(
            frontend,
            clean,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        let tokens = frontend.tokenize(clean).tokens;
        let clean_node = parsed
            .tree
            .root
            .children
            .iter()
            .find_map(|child| match child {
                code_outline::engine::tree::GreenChild::Node { node, .. } => Some(node),
                code_outline::engine::tree::GreenChild::Token(_) => None,
            })
            .expect("component item node");
        assert!(
            frontend.reuse_boundary_safe(clean, &tokens, 0, clean_node),
            "{id}"
        );

        let dirty =
            "<template><div>ok</div></template><script>const value = 1;</script><style>.a{}";
        let recovered = parse(
            frontend,
            dirty,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        let dirty_tokens = frontend.tokenize(dirty).tokens;
        let dirty_node = recovered
            .tree
            .root
            .children
            .iter()
            .rev()
            .find_map(|child| match child {
                code_outline::engine::tree::GreenChild::Node { node, .. } => Some(node),
                code_outline::engine::tree::GreenChild::Token(_) => None,
            })
            .expect("recovered component item node");
        assert!(
            !frontend.reuse_boundary_safe(dirty, &dirty_tokens, 0, dirty_node),
            "{id}"
        );
    }
}
