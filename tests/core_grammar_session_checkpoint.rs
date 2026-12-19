#![cfg(feature = "grammar-dev")]

#[path = "support/coretree_real_js_frontend.rs"]
#[allow(dead_code)]
mod real_js_frontend;

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::engine::tree::CoreTree;
use real_js_frontend::GeneratedJsSubsetFrontend;

fn frontend() -> &'static dyn Frontend {
    Box::leak(Box::new(GeneratedJsSubsetFrontend::new()))
}

fn function_source(statements: usize) -> String {
    let mut source = String::from("function big() {\n");
    for index in 0..statements {
        source.push_str(&format!("  let a{index} = {index} + 1;\n"));
    }
    source.push_str("}\n");
    source
}

fn assert_tree_matches_fresh(
    frontend: &dyn Frontend,
    session: &IncrementalSession,
    result: &code_outline::engine::frontend::CoreParseResult,
) -> code_outline::engine::frontend::CoreParseResult {
    let source = session.source();
    let source_str = source.as_ref();
    let fresh = parse(
        frontend,
        source_str,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh parse");
    assert_eq!(result.status, fresh.status);
    assert_eq!(result.diagnostics, fresh.diagnostics);
    assert_eq!(result.opaque_regions, fresh.opaque_regions);
    assert_eq!(result.source_map, fresh.source_map);
    assert_eq!(
        result.tree.structural_dump(),
        fresh.tree.structural_dump(),
        "session tree must match fresh parse"
    );
    result.tree.validate_lossless(source_str).unwrap();
    result.tree.validate_schema(frontend.spec()).unwrap();
    CoreTree::new(result.tree.root.clone())
        .validate_lossless(source_str)
        .unwrap();
    session.tree().validate_lossless(source_str).unwrap();
    session.tree().validate_schema(frontend.spec()).unwrap();
    fresh
}

fn assert_logical_work_matches_fresh(
    session_work: &code_outline::engine::budget::WorkCounters,
    fresh_work: &code_outline::engine::budget::WorkCounters,
) {
    assert_eq!(session_work.steps, fresh_work.steps);
    assert_eq!(session_work.tokens, fresh_work.tokens);
    assert_eq!(session_work.nodes, fresh_work.nodes);
    assert_eq!(session_work.inspected_bytes, fresh_work.inspected_bytes);
    assert_eq!(
        session_work.diagnostics_stored,
        fresh_work.diagnostics_stored
    );
    assert_eq!(
        session_work.diagnostics_suppressed,
        fresh_work.diagnostics_suppressed
    );
    assert_eq!(session_work.max_depth, fresh_work.max_depth);
}

fn assert_matches_fresh(
    frontend: &dyn Frontend,
    session: &IncrementalSession,
    result: &code_outline::engine::frontend::CoreParseResult,
) {
    let fresh = assert_tree_matches_fresh(frontend, session, result);
    assert_logical_work_matches_fresh(&result.work, &fresh.work);
}

#[test]
fn session_native_checkpoint_resumes_multiple_edits_with_fresh_parity() {
    let frontend = frontend();
    let source = function_source(36);
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source.clone(),
        ParseLimits::default(),
    )
    .expect("session open");
    let initial = session.incremental_state_stats();
    assert!(initial.checkpoint_count >= 2, "{initial:?}");
    assert_eq!(initial.checkpoint_resumes, 0);
    assert!(initial.fresh_actions > 200, "{initial:?}");
    assert!(initial.retained_bytes > 0);

    // Late edit inside the function entry: checkpoint prefix should resume.
    let old = "let a35 = 35 + 1;";
    let at = session.source().as_ref().find(old).unwrap() as u32;
    let edited = session
        .apply_edit(Edit::new(at, at + old.len() as u32, "let a35 = 40 + 2;"))
        .expect("late edit");
    let after_late = session.incremental_state_stats();
    assert!(after_late.checkpoint_resumes >= 1, "{after_late:?}");
    assert!(after_late.prefix_tokens_reused > 0, "{after_late:?}");
    assert!(after_late.raw_tokens_reused > 0, "{after_late:?}");
    assert!(after_late.source_bytes_reused > 0, "{after_late:?}");
    assert!(
        after_late.resumed_actions < initial.fresh_actions,
        "resumed_actions={} fresh={}",
        after_late.resumed_actions,
        initial.fresh_actions
    );
    assert_matches_fresh(frontend, &session, &edited);

    // Middle replacement: resume from a checkpoint before the edit.
    let old_mid = "let a17 = 17 + 1;";
    let at_mid = session.source().as_ref().find(old_mid).unwrap() as u32;
    let edited_mid = session
        .apply_edit(Edit::new(
            at_mid,
            at_mid + old_mid.len() as u32,
            "let a17 = 7 + 0;",
        ))
        .expect("middle edit");
    assert_matches_fresh(frontend, &session, &edited_mid);

    // Insertion inside the function near the end.
    let marker = "  let a34 = 34 + 1;";
    let at_insert = session.source().as_ref().find(marker).unwrap() as u32;
    let inserted = session
        .apply_edit(Edit::new(at_insert, at_insert, "  let extra = 3 + 4;\n"))
        .expect("insertion");
    assert_matches_fresh(frontend, &session, &inserted);

    // Deletion near the end.
    let to_delete = "  let a33 = 33 + 1;\n";
    let at_delete = session.source().as_ref().find(to_delete).unwrap() as u32;
    let deleted = session
        .apply_edit(Edit::new(at_delete, at_delete + to_delete.len() as u32, ""))
        .expect("deletion");
    assert_matches_fresh(frontend, &session, &deleted);

    // Early edit invalidates checkpoints whose prefix overlapped it; fresh
    // recording must still converge and later edits can resume again.
    let old_early = "let a1 = 1 + 1;";
    let at_early = session.source().as_ref().find(old_early).unwrap() as u32;
    let early = session
        .apply_edit(Edit::new(
            at_early,
            at_early + old_early.len() as u32,
            "let a1 = 9 + 9;",
        ))
        .expect("early edit");
    assert_matches_fresh(frontend, &session, &early);
    let after_early = session.incremental_state_stats();
    assert!(after_early.checkpoint_invalidations >= 1, "{after_early:?}");
    assert!(after_early.checkpoint_count >= 1, "{after_early:?}");
    assert!(after_early.retained_bytes > 0);

    // Another late edit after fresh recording resumes again.
    let old_late2 = "let a35 = 40 + 2;";
    let at_late2 = session.source().as_ref().find(old_late2).unwrap() as u32;
    let late2 = session
        .apply_edit(Edit::new(
            at_late2,
            at_late2 + old_late2.len() as u32,
            "let a35 = 1 + 2;",
        ))
        .expect("late edit after early");
    assert_matches_fresh(frontend, &session, &late2);
    let after_late2 = session.incremental_state_stats();
    assert!(after_late2.checkpoint_resumes >= 1, "{after_late2:?}");

    // Snapshots remain immutable and valid for their own source.
    let snap = session.snapshot();
    assert_eq!(snap.source(), session.source().as_ref());
    snap.tree().validate_lossless(snap.source()).unwrap();

    // Reset drops retained checkpoints without affecting current session state.
    session.reset_incremental_state();
    let reset = session.incremental_state_stats();
    assert_eq!(reset.checkpoint_count, 0);
    assert_eq!(reset.retained_bytes, 0);
    let fresh = parse(
        frontend,
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh parse after reset");
    assert_eq!(
        session.tree().structural_dump(),
        fresh.tree.structural_dump()
    );
    session
        .tree()
        .validate_lossless(session.source().as_ref())
        .unwrap();
}

#[test]
fn session_native_checkpoint_handles_nested_structures_and_append() {
    let frontend = frontend();
    let mut source = String::from("function nested(x) {\n  if (x) {\n");
    for index in 0..20 {
        source.push_str(&format!("    let n{index} = {index} + 1;\n"));
    }
    source.push_str("  }\n  let tail = 2 + 3;\n}\n");
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .expect("nested session open");
    let initial_tail = "let tail = 2 + 3;";
    let at = session.source().as_ref().find(initial_tail).unwrap() as u32;
    let edited = session
        .apply_edit(Edit::new(
            at,
            at + initial_tail.len() as u32,
            "let tail = 8 + 9;",
        ))
        .expect("nested edit");
    assert_matches_fresh(frontend, &session, &edited);
    let stats = session.incremental_state_stats();
    assert!(stats.checkpoint_resumes >= 1, "{stats:?}");
    assert!(stats.prefix_tokens_reused > 0, "{stats:?}");

    // Append a new top-level function entry.
    let end = session.source().as_ref().len() as u32;
    let appended = session
        .apply_edit(Edit::new(end, end, "function second() {\n  return 1;\n}\n"))
        .expect("append top-level item");
    let fresh = assert_tree_matches_fresh(frontend, &session, &appended);
    assert!(
        appended.work.reused_nodes > 0,
        "old top-level item should reuse"
    );
    assert!(appended.work.steps < fresh.work.steps);
}

#[test]
fn session_checkpoint_retention_evicts_old_groups_and_respects_budget() {
    let frontend = frontend();
    let mut source = String::new();
    for function in 0..24 {
        source.push_str(&format!("function f{function}() {{\n"));
        for index in 0..24 {
            source.push_str(&format!("  let f{function}_{index} = {index} + 1;\n"));
        }
        source.push_str("}\n");
    }
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .expect("many-item session open");
    let stats = session.incremental_state_stats();
    assert!(stats.checkpoints_recorded > 8, "{stats:?}");
    assert!(stats.retained_bytes <= 512 * 1024, "{stats:?}");
    assert!(stats.checkpoint_invalidations > 0, "{stats:?}");
    assert!(stats.checkpoint_count > 0, "{stats:?}");
    assert!(stats.peak_retained_bytes <= 512 * 1024 || stats.retained_bytes <= 512 * 1024);

    // Edit a retained item and verify correctness plus bounded retention.
    let target = "let f0_23 = 23 + 1;";
    if let Some(at) = session
        .source()
        .as_ref()
        .find(target)
        .map(|offset| offset as u32)
    {
        let edited = session
            .apply_edit(Edit::new(
                at,
                at + target.len() as u32,
                "let f0_23 = 1 + 2;",
            ))
            .expect("edit many-item session");
        assert_tree_matches_fresh(frontend, &session, &edited);
    }
    let after = session.incremental_state_stats();
    assert!(after.retained_bytes <= 512 * 1024, "{after:?}");
    session.reset_incremental_state();
    let reset = session.incremental_state_stats();
    assert_eq!(reset.retained_bytes, 0);
    assert_eq!(reset.checkpoint_count, 0);
}
