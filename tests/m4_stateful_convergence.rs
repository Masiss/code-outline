#![cfg(feature = "grammar-dev")]

//! Three-language stateful convergence tests for sequential edits in one
//! large top-level item: resumed parses must extend checkpoints, match fresh
//! parsing structurally, and fall back safely when recovery is needed.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;

fn js_source() -> String {
    let mut s = String::from("function big(x) {\n    let total = x;\n");
    for i in 0..80 {
        s.push_str(&format!("    total = total + {i};\n"));
    }
    s.push_str("    return total;\n}\n");
    s
}

fn py_source() -> String {
    let mut s = String::from("def big(x):\n    total = x\n");
    for i in 0..80 {
        s.push_str(&format!("    total = total + {i}\n"));
    }
    s.push_str("    return total\n");
    s
}

fn go_source() -> String {
    let mut s = String::from("package demo\n\nfunc big(x int) int {\n\ttotal := x\n");
    for i in 0..80 {
        s.push_str(&format!("\ttotal = total + {i}\n"));
    }
    s.push_str("\treturn total\n}\n");
    s
}

fn assert_matches_fresh(
    frontend: &'static dyn Frontend,
    session: &IncrementalSession,
    plan: ParsePlan,
) {
    let source = session.source();
    let fresh = parse(frontend, source.as_ref(), plan, ParseLimits::default()).unwrap();
    assert_eq!(session.status(), fresh.status);
    assert_eq!(session.diagnostics(), fresh.diagnostics.as_slice());
    assert_eq!(
        session.tree().structural_dump(),
        fresh.tree.structural_dump(),
        "session tree diverged from fresh parse"
    );
    fresh.tree.validate_lossless(source.as_ref()).unwrap();
    fresh.tree.validate_schema(frontend.spec()).unwrap();
}

#[test]
fn generated_sessions_extend_checkpoints_across_sequential_item_edits() {
    for (id, source, suffix) in [
        ("javascript-generated", js_source(), ";"),
        ("python-generated", py_source(), ""),
    ] {
        let frontend = find(id).unwrap();
        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            source,
            ParseLimits::default(),
        )
        .unwrap();
        let initial_steps = session.work().steps;
        assert!(initial_steps > 0);
        let initial_stats = session.incremental_state_stats();
        assert!(
            initial_stats.retained_bytes <= 128 * 1024,
            "{id}: checkpoint retained bytes must count shared tree nodes once: {initial_stats:?}"
        );
        let mut last_resumed_actions = initial_stats.resumed_actions;
        let mut resumed_edits = 0usize;
        for target in [20usize, 35, 50, 65] {
            let current = session.source();
            let anchor = format!("total = total + {target}{suffix}");
            let start = current.find(&anchor).unwrap();
            let replacement = format!("total = total + {}{suffix}", target + 200);
            let updated = session
                .apply_edit(Edit::new(
                    start as u32,
                    (start + anchor.len()) as u32,
                    replacement,
                ))
                .unwrap();
            assert!(updated.status.is_success(), "{id}: {:?}", updated.status);
            assert_matches_fresh(frontend, &session, ParsePlan::FullSyntax);
            let stats = session.incremental_state_stats();
            assert!(
                stats.checkpoint_count >= 2,
                "{id}: resumed parse should retain/extend multiple checkpoints: {stats:?}"
            );
            if stats.checkpoint_resumes > resumed_edits as u64 {
                resumed_edits += 1;
                let delta = stats.resumed_actions.saturating_sub(last_resumed_actions);
                assert!(
                    delta < initial_steps,
                    "{id}: resumed suffix work {delta} should be below a fresh item parse {initial_steps}"
                );
                last_resumed_actions = stats.resumed_actions;
            }
        }
        assert!(resumed_edits >= 2, "{id}: expected resumed edits");
    }
}

#[test]
fn generated_go_session_extends_checkpoints_and_recovers_after_resume() {
    let frontend = find("go-generated").unwrap();
    let source = go_source();
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let initial_steps = session.work().steps;
    let initial_stats = session.incremental_state_stats();
    assert!(
        initial_stats.retained_bytes <= 128 * 1024,
        "Go checkpoint retained bytes must count shared tree nodes once: {initial_stats:?}"
    );
    let mut resumed_edits = 0usize;
    let mut last_resumed_actions = 0u64;
    for target in [20usize, 35, 50, 65] {
        let current = session.source();
        let anchor = format!("total = total + {target}");
        let start = current.find(&anchor).unwrap();
        let replacement = format!("total = total + {}", target + 200);
        let updated = session
            .apply_edit(Edit::new(
                start as u32,
                (start + anchor.len()) as u32,
                replacement,
            ))
            .unwrap();
        assert!(updated.status.is_success(), "{:?}", updated.status);
        assert_matches_fresh(frontend, &session, ParsePlan::FullSyntax);
        let stats = session.incremental_state_stats();
        assert!(
            stats.checkpoint_count >= 2,
            "Go resumed parse should retain/extend multiple checkpoints: {stats:?}"
        );
        if stats.checkpoint_resumes > resumed_edits as u64 {
            resumed_edits += 1;
            let delta = stats.resumed_actions.saturating_sub(last_resumed_actions);
            assert!(delta < initial_steps);
            last_resumed_actions = stats.resumed_actions;
        }
    }
    assert!(resumed_edits >= 2);

    // A syntax-breaking edit after safe resumes must fall back losslessly and
    // match a fresh parse.
    let current = session.source();
    let anchor = "total = total + 265";
    let start = current.find(anchor).unwrap();
    let updated = session
        .apply_edit(Edit::new(
            start as u32,
            (start + anchor.len()) as u32,
            "total = total +",
        ))
        .unwrap();
    assert!(
        updated.status != code_outline::engine::diagnostics::ParseStatus::Complete
            || !updated.diagnostics.is_empty()
    );
    assert_matches_fresh(frontend, &session, ParsePlan::FullSyntax);
    assert_eq!(session.last_fallback_reason(), None);
}
