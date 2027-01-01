use code_outline::engine::budget::ParseLimits;
use code_outline::engine::cancel::CancelToken;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{Frontend, ParsePlan};
use code_outline::engine::frontends::{javascript, python};
use code_outline::engine::query::{Pattern, SyntaxQuery};
use code_outline::engine::session::{DiagnosticSession, IncrementalSession};
use code_outline::engine::source::Edit;

fn js() -> &'static dyn Frontend {
    javascript::frontend()
}

fn py() -> &'static dyn Frontend {
    python::frontend()
}

fn assert_snapshot_matches_fresh(
    session: &DiagnosticSession,
    frontend: &'static dyn Frontend,
    source: &str,
) {
    let snapshot = session.snapshot();
    let fresh = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(snapshot.source.as_ref(), source);
    assert_eq!(
        snapshot.status,
        fresh.status(),
        "status mismatch for {source:?}"
    );
    assert_eq!(
        snapshot.diagnostics,
        fresh.diagnostics(),
        "diagnostics mismatch for {source:?}"
    );
    assert_eq!(snapshot.opaque_regions, fresh.snapshot().opaque_regions);
}

#[test]
fn clean_summary_session_matches_fresh_snapshots_and_query() {
    for (frontend, source) in [
        (
            js(),
            "export function add(a, b) { return a + b; }\nconst total = add(1, 2);\n",
        ),
        (
            py(),
            "def add(a, b):\n    total = a + b\n    return total\nvalue = add(1, 2)\n",
        ),
    ] {
        let session = DiagnosticSession::open(
            frontend,
            ParsePlan::FullSyntax,
            source,
            ParseLimits::default(),
        )
        .unwrap();
        assert!(!session.retains_tree());
        assert_eq!(session.memory_stats().tree_retained_bytes, 0);
        assert_eq!(session.revision(), 1);
        assert_snapshot_matches_fresh(&session, frontend, source);
        let before = session.memory_stats();
        assert!(before.estimated_retained_bytes > source.len());
        let query = SyntaxQuery::single(Pattern::any_node().with_capture("node"));
        let fast = session.query(&query).unwrap();
        let full = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            source,
            ParseLimits::default(),
        )
        .unwrap()
        .query(&query);
        assert_eq!(fast, full);
        assert!(!session.retains_tree());
    }
}

#[test]
fn summary_discarded_function_bodies_preserve_diagnostics_and_declarations() {
    use std::sync::Arc;
    let frontend = js();
    for source in [
        "export function add(a, b) { return a + b; }\nconst total = add(1, 2);\n",
        "export class Box { method(x) { return x * 2; } }\n",
        "export function bad() { return (1 + ; }\n",
        "export function bad() { if ( ) { } }\n",
        "export function bad() { const = ; }\n",
        "export function bad() { let 123 = ; }\n",
        "export function bad() { const g = () => ; }\n",
    ] {
        let session = DiagnosticSession::open_shared_collecting_declarations(
            frontend,
            ParsePlan::FullSyntax,
            Arc::from(source),
            ParseLimits::default(),
        )
        .unwrap();
        assert_snapshot_matches_fresh(&session, frontend, source);
    }
    let clean = "export function add(a, b) { return a + b; }\nconst total = add(1, 2);\nexport class Box { method(x) { return x * 2; } }\n";
    let mut session = DiagnosticSession::open_shared_collecting_declarations(
        frontend,
        ParsePlan::FullSyntax,
        Arc::from(clean),
        ParseLimits::default(),
    )
    .unwrap();
    assert!(!session.retains_tree());
    let facts = session.take_declaration_facts().unwrap();
    let names: Vec<_> = facts
        .iter()
        .map(|fact| &clean[fact.name.start as usize..fact.name.end as usize])
        .collect();
    for expected in ["add", "total", "Box", "method"] {
        assert!(names.contains(&expected), "missing {expected}: {names:?}");
    }
}

#[test]
fn summary_edits_match_fresh_and_fall_back_when_recovery_is_needed() {
    let frontend = js();
    let source = "export function fn_0(x) { return x + 1; }\nconst value = fn_0(1);\n";
    let mut session = DiagnosticSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(!session.retains_tree());
    let mut current = source.to_owned();
    let edits = [
        Edit::new(
            current.find("fn_0").unwrap() as u32,
            current.find("fn_0").unwrap() as u32 + 4,
            "gn_0",
        ),
        Edit::new(
            current.find("1").unwrap() as u32,
            current.find("1").unwrap() as u32 + 1,
            "2",
        ),
        Edit::new(
            current.len() as u32,
            current.len() as u32,
            "\nexport function extra() { return 3; }\n",
        ),
    ];
    for edit in edits {
        current = edit.apply(&current).unwrap();
        session.apply_edit(edit).unwrap();
        assert!(!session.retains_tree());
        assert_eq!(session.revision(), session.revision().max(1));
        assert_snapshot_matches_fresh(&session, frontend, &current);
    }
    // Introduce a syntax error: fallback to full materialization and stay valid.
    let error_edit = Edit::new(0, 0, "function broken( {\n");
    current = error_edit.apply(&current).unwrap();
    let snapshot = session.apply_edit(error_edit).unwrap();
    assert!(session.retains_tree());
    assert_eq!(snapshot.source.as_ref(), current);
    assert_snapshot_matches_fresh(&session, frontend, &current);
    assert!(snapshot.status != ParseStatus::Complete || !snapshot.diagnostics.is_empty());

    // Repairs while in full mode must remain fresh-equivalent.
    let repair = Edit::new(0, "function broken( {\n".len() as u32, "");
    current = repair.apply(&current).unwrap();
    let snapshot = session.apply_edit(repair).unwrap();
    assert_eq!(snapshot.source.as_ref(), current);
    assert_snapshot_matches_fresh(&session, frontend, &current);
}

#[test]
fn malformed_and_opaque_sources_use_full_fallback() {
    let malformed = "function broken( {\n";
    let session = DiagnosticSession::open(
        js(),
        ParsePlan::FullSyntax,
        malformed,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(session.retains_tree());
    assert_snapshot_matches_fresh(&session, js(), malformed);

    // Surface/outline plans are not summary-eligible.
    let surface = DiagnosticSession::open(
        js(),
        ParsePlan::Surface,
        "function f() { return 1; }\n",
        ParseLimits::default(),
    )
    .unwrap();
    assert!(surface.retains_tree());
}

#[test]
fn summary_edit_cancellation_and_budget_failure_preserve_committed_state() {
    let frontend = js();
    let source = "function a() { return 1; }\n";
    let mut session = DiagnosticSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(!session.retains_tree());
    let cancel = CancelToken::new();
    cancel.cancel();
    let snapshot = session
        .apply_edit_cancellable(Edit::new(0, 0, "// cancelled\n"), &cancel)
        .unwrap();
    assert_eq!(snapshot.status, ParseStatus::Cancelled);
    assert_eq!(snapshot.source.as_ref(), source);
    assert_eq!(session.revision(), 1);
    assert_snapshot_matches_fresh(&session, frontend, source);
    assert!(!session.retains_tree());

    let tight_limits = ParseLimits {
        max_tokens: 24,
        ..ParseLimits::default()
    };
    let mut tight = DiagnosticSession::open(
        frontend,
        ParsePlan::FullSyntax,
        "function a() { return 1; }\n",
        tight_limits,
    )
    .unwrap();
    let committed_source = tight.source();
    let committed_revision = tight.revision();
    let huge = "function b() { return 1; }\n".repeat(40);
    let snapshot = tight.apply_edit(Edit::new(0, 0, huge)).unwrap();
    assert!(matches!(snapshot.status, ParseStatus::ResourceExceeded(_)));
    // Transactional failure preserves the previous committed source/revision.
    assert_eq!(snapshot.source, committed_source);
    assert_eq!(tight.revision(), committed_revision);
    assert!(!tight.retains_tree());
}

#[test]
fn summary_edit_handles_boundary_edits_without_stale_items() {
    let frontend = py();
    let source = "def a():\n    return 1\n\ndef b():\n    return 2\n";
    let mut session = DiagnosticSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(!session.retains_tree());
    let edits = [
        Edit::new(0, 0, "# header\n"),
        Edit::new(13, 20, ""),
        Edit::new(
            source.len() as u32,
            source.len() as u32,
            "\ndef c():\n    return 3\n",
        ),
    ];
    let mut current = source.to_owned();
    for edit in edits {
        if edit.validate(&current).is_err() {
            continue;
        }
        current = edit.apply(&current).unwrap();
        session.apply_edit(edit).unwrap();
        assert_snapshot_matches_fresh(&session, frontend, &current);
    }
}

#[test]
fn randomized_edits_on_clean_and_recovered_sources_match_fresh() {
    let frontend = js();
    let base = "export function alpha(a, b) {\n  const sum = a + b;\n  return sum;\n}\nexport const value = alpha(1, 2);\n";
    let mut state: u64 = 0x1234_5678_9abc_def0;
    let mut next = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        state
    };
    let mut session = DiagnosticSession::open(
        frontend,
        ParsePlan::FullSyntax,
        base,
        ParseLimits::default(),
    )
    .unwrap();
    let mut source = base.to_owned();
    let snippets = [
        "// note\n",
        " ",
        "\n",
        "let extra = 1;\n",
        "/* c */",
        "bn",
        "(",
        ")",
        "x",
    ];
    for step in 0..160 {
        let len = source.len();
        if len == 0 {
            break;
        }
        let choice = next() as usize;
        let start = if choice.is_multiple_of(5) {
            len
        } else {
            (next() as usize) % (len + 1)
        };
        let mut start = start.min(len);
        while !source.is_char_boundary(start) {
            start -= 1;
        }
        let action = (choice / 7) % 3;
        let edit = if action == 0 {
            let snippet = snippets[(next() as usize) % snippets.len()];
            Edit::new(start as u32, start as u32, snippet)
        } else if action == 1 {
            let end = (start + ((next() as usize) % 5) + 1).min(len);
            let mut end = end;
            while !source.is_char_boundary(end) {
                end -= 1;
            }
            Edit::new(start as u32, end as u32, "")
        } else {
            let end = (start + 1).min(len);
            let mut end = end;
            while !source.is_char_boundary(end) {
                end -= 1;
            }
            if end <= start {
                continue;
            }
            Edit::new(
                start as u32,
                end as u32,
                snippets[(next() as usize) % snippets.len()],
            )
        };
        if edit.validate(&source).is_err() {
            continue;
        }
        let edit_debug = format!("{edit:?}");
        source = edit.apply(&source).unwrap();
        session.apply_edit(edit).unwrap();
        let snapshot = session.snapshot();
        let fresh = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            source.as_str(),
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(snapshot.source.as_ref(), source);
        assert_eq!(
            snapshot.status,
            fresh.status(),
            "status mismatch at step {step} source={source:?}"
        );
        assert_eq!(
            session.lexed_tokens(),
            fresh.lexed_tokens(),
            "tokens mismatch at step {step} edit={edit_debug} source={source:?}"
        );
        assert_eq!(
            snapshot.diagnostics,
            fresh.diagnostics(),
            "diagnostics mismatch at step {step} edit={edit_debug} source={source:?}"
        );
        assert_eq!(
            snapshot.opaque_regions,
            fresh.snapshot().opaque_regions,
            "opaque mismatch at step {step}"
        );
    }
}

#[test]
fn randomized_python_edits_match_fresh() {
    let frontend = py();
    let base = "def alpha(a, b):\n    total = a + b\n    return total\n\nvalue = alpha(1, 2)\n";
    let mut session = DiagnosticSession::open(
        frontend,
        ParsePlan::FullSyntax,
        base,
        ParseLimits::default(),
    )
    .unwrap();
    let mut source = base.to_owned();
    let snippets = [
        "# note\n",
        "\n",
        " ",
        "    ",
        "x = 1\n",
        "if x:\n    x = 2\n",
        "\t",
    ];
    let mut seed: u64 = 0x0ddc_0ffe_e123_4567;
    let mut next = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        seed
    };
    for step in 0..120 {
        let len = source.len();
        if len == 0 {
            break;
        }
        let choice = next() as usize;
        let start = (next() as usize) % (len + 1);
        let mut start = start.min(len);
        while !source.is_char_boundary(start) {
            start -= 1;
        }
        let action = (choice / 5) % 3;
        let edit = if action == 0 {
            Edit::new(
                start as u32,
                start as u32,
                snippets[(next() as usize) % snippets.len()],
            )
        } else if action == 1 {
            let mut end = (start + ((next() as usize) % 4) + 1).min(len);
            while !source.is_char_boundary(end) {
                end -= 1;
            }
            Edit::new(start as u32, end as u32, "")
        } else {
            let mut end = (start + 1).min(len);
            while !source.is_char_boundary(end) {
                end -= 1;
            }
            if end <= start {
                continue;
            }
            Edit::new(
                start as u32,
                end as u32,
                snippets[(next() as usize) % snippets.len()],
            )
        };
        if edit.validate(&source).is_err() {
            continue;
        }
        source = edit.apply(&source).unwrap();
        session.apply_edit(edit).unwrap();
        let snapshot = session.snapshot();
        let fresh = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            source.as_str(),
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(
            snapshot.status,
            fresh.status(),
            "status mismatch step {step} source={source:?}"
        );
        assert_eq!(
            snapshot.diagnostics,
            fresh.diagnostics(),
            "diagnostics mismatch step {step} source={source:?}"
        );
        assert_eq!(snapshot.opaque_regions, fresh.snapshot().opaque_regions);
    }
}

#[test]
fn shared_source_open_preserves_caller_allocation() {
    use std::sync::Arc;
    let source: Arc<str> = Arc::from("function shared() { return 1; }\n");
    let diagnostic = DiagnosticSession::open_shared(
        js(),
        ParsePlan::FullSyntax,
        Arc::clone(&source),
        ParseLimits::default(),
    )
    .unwrap();
    assert!(Arc::ptr_eq(&source, &diagnostic.source()));
    let incremental = IncrementalSession::open_shared(
        js(),
        ParsePlan::FullSyntax,
        Arc::clone(&source),
        ParseLimits::default(),
    )
    .unwrap();
    assert!(Arc::ptr_eq(&source, &incremental.source()));
}

#[test]
fn edit_with_source_adopts_caller_arc_and_rejects_mismatched_source() {
    use std::sync::Arc;

    let source = "export function alpha(x) { return x + 1; }\n";
    let after: Arc<str> = Arc::from("export function omega(x) { return x + 1; }\n");
    let start = source.find("alpha").unwrap() as u32;
    let edit = Edit::new(start, start + 5, "omega");

    let mut summary = DiagnosticSession::open_shared(
        js(),
        ParsePlan::FullSyntax,
        Arc::from(source),
        ParseLimits::default(),
    )
    .unwrap();
    let snapshot = summary
        .apply_edit_with_source(edit.clone(), Arc::clone(&after))
        .unwrap();
    assert_eq!(snapshot.revision, 2);
    assert!(Arc::ptr_eq(&snapshot.source, &after));
    assert_eq!(snapshot.source.as_ref(), after.as_ref());

    let bad: Arc<str> = Arc::from("export function omega(x) { return x + 2; }\n");
    assert!(summary.apply_edit_with_source(edit.clone(), bad).is_err());
    let committed = summary.snapshot();
    assert_eq!(committed.revision, 2);
    assert!(Arc::ptr_eq(&committed.source, &after));

    let mut full = IncrementalSession::open_shared(
        js(),
        ParsePlan::FullSyntax,
        Arc::from(source),
        ParseLimits::default(),
    )
    .unwrap();
    full.apply_edit_with_source(edit.clone(), Arc::clone(&after))
        .unwrap();
    assert!(Arc::ptr_eq(&full.source(), &after));
    let bad_full: Arc<str> = Arc::from("export function omega(x) { return x + 2; }\n");
    assert!(full.apply_edit_with_source(edit, bad_full).is_err());
    assert!(Arc::ptr_eq(&full.source(), &after));
    assert_eq!(full.revision(), 2);
}

#[test]
fn summary_memory_stats_account_for_declaration_facts_across_edits() {
    use std::sync::Arc;
    let frontend = js();
    let source = "export function alpha(x) { return x + 1; }\nconst value = 2;\n";
    let mut session = DiagnosticSession::open_shared_collecting_declarations(
        frontend,
        ParsePlan::FullSyntax,
        Arc::from(source),
        ParseLimits::default(),
    )
    .unwrap();
    let before = session.memory_stats();
    assert!(before.declaration_facts >= 2);
    assert!(before.declaration_fact_bytes > 0);
    assert!(before.estimated_retained_bytes >= before.declaration_fact_bytes);
    let start = source.find("alpha").unwrap() as u32;
    let edit = Edit::new(start, start + 5, "omega");
    session.apply_edit(edit).unwrap();
    let after = session.memory_stats();
    assert!(after.declaration_facts >= 2);
    assert!(after.declaration_fact_bytes > 0);
    assert!(after.estimated_retained_bytes >= after.declaration_fact_bytes);
}

#[test]
fn declaration_fact_apis_report_fact_stage_work_without_consuming_summary() {
    let frontend = js();
    let source = "export function add(a, b) { return a + b; }\nconst total = add(1, 2);\n";
    let mut session = DiagnosticSession::open_shared_collecting_declarations(
        frontend,
        ParsePlan::FullSyntax,
        std::sync::Arc::from(source),
        ParseLimits::default(),
    )
    .unwrap();
    assert!(!session.retains_tree());
    let first = session
        .declaration_facts_with_work()
        .expect("summary facts with work");
    let repeated = session
        .declaration_facts_with_work()
        .expect("facts API is non-destructive");
    assert_eq!(first, repeated);
    assert_eq!(first.facts, session.declaration_facts().unwrap());
    assert_eq!(first.work, session.work());
    assert!(first.work.steps > 0 && first.work.nodes > 0);
    let taken = session
        .take_declaration_facts_with_work()
        .expect("take facts with work");
    assert_eq!(taken, first);
    assert!(session.declaration_facts_with_work().is_none());
}
