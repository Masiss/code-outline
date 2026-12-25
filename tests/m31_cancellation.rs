#![cfg(feature = "application")]

use code_outline::Language;
use code_outline::application::{
    AppParseStatus, ApplicationRuntime, CheckLimits, CheckReport, CheckTarget, RelationshipError,
    RelationshipLimits, RelationshipWorkspace, RuntimeLimits, check_file_cancellable,
    relationship_snapshot, relationship_snapshot_cancellable,
};
use code_outline::engine::budget::ParseLimits;
use code_outline::engine::cancel::CancelToken;
use code_outline::engine::frontend::{ParsePlan, parse_cancellable};
use code_outline::engine::frontends::javascript;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::parse_outline;

fn large_js(count: usize) -> String {
    let mut source = String::with_capacity(count * 48);
    for index in 0..count {
        source.push_str(&format!(
            "export function helper_{index}(x) {{ return x + {index}; }}\nconst value_{index} = helper_{index}(1);\n"
        ));
    }
    source
}

#[test]
fn cancelled_parse_reports_explicit_cancelled_status() {
    let source = large_js(30_000);
    let cancel = CancelToken::new_after_polls(2);
    let result = parse_cancellable(
        javascript::frontend(),
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
        &cancel,
    )
    .expect("parse call");
    assert_eq!(
        result.status,
        code_outline::engine::diagnostics::ParseStatus::Cancelled
    );
    assert!(cancel.is_cancelled());
}

#[test]
fn cancelled_session_edit_preserves_committed_state_and_retry_recovers() {
    let source = large_js(30_000);
    let mut session = IncrementalSession::open(
        javascript::frontend(),
        ParsePlan::FullSyntax,
        source.clone(),
        ParseLimits::default(),
    )
    .expect("open");
    let original_revision = session.revision();
    let pos = source.find("helper_15000").expect("anchor") as u32;
    let edit = Edit::new(pos, pos + 1, "H");
    let cancel = CancelToken::new_after_polls(4);
    let cancelled = session
        .apply_edit_cancellable(edit.clone(), &cancel)
        .expect("cancellable apply");
    assert_eq!(
        cancelled.status,
        code_outline::engine::diagnostics::ParseStatus::Cancelled
    );
    assert_eq!(session.revision(), original_revision);
    assert_eq!(session.source().as_ref(), source.as_str());
    let retried = session.apply_edit(edit).expect("retry");
    assert_ne!(
        retried.status,
        code_outline::engine::diagnostics::ParseStatus::Cancelled
    );
    assert_eq!(session.revision(), original_revision + 1);
    assert!(session.source().contains("Helper_15000"));
}

#[test]
fn cancelled_application_edit_preserves_revision_and_source() {
    let source = large_js(20_000);
    let mut runtime = ApplicationRuntime::new(RuntimeLimits {
        max_source_bytes: 4 * 1024 * 1024,
        max_total_source_bytes: 8 * 1024 * 1024,
        parse_limits: ParseLimits {
            max_source_bytes: 4 * 1024 * 1024,
            ..ParseLimits::default()
        },
        ..RuntimeLimits::default()
    });
    let snapshot = runtime
        .open(Language::JavaScript, source.clone())
        .expect("open");
    let pos = source.find("helper_9000").expect("anchor") as u32;
    let edit = Edit::new(pos, pos + 1, "H");
    let cancel = CancelToken::new_after_polls(4);
    let cancelled = runtime
        .apply_edit_cancellable(
            snapshot.document_id,
            snapshot.revision,
            edit.clone(),
            &cancel,
        )
        .expect("cancellable edit");
    assert_eq!(cancelled.status, AppParseStatus::Cancelled);
    let unchanged = runtime.snapshot(snapshot.document_id).expect("snapshot");
    assert_eq!(unchanged.revision, snapshot.revision);
    assert_eq!(unchanged.status, AppParseStatus::Complete);
    let retried = runtime
        .apply_edit(snapshot.document_id, snapshot.revision, edit)
        .expect("retry");
    assert_eq!(retried.status, AppParseStatus::Complete);
    assert_eq!(retried.revision.0, snapshot.revision.0 + 1);
}

#[test]
fn cancelled_relationship_and_checks_report_cancelled_without_partial_results() {
    let source = large_js(4_000);
    let parsed = parse_outline(&source, Language::JavaScript).expect("outline");
    let limits = RelationshipLimits {
        max_declarations_per_file: 20_000,
        max_usages_per_file: 20_000,
        ..RelationshipLimits::default()
    };
    let cancel = CancelToken::new_after_polls(2);
    let result =
        relationship_snapshot_cancellable(&source, Language::JavaScript, &parsed, limits, &cancel);
    assert!(matches!(result, Err(RelationshipError::Cancelled)));

    let snapshot = relationship_snapshot(
        &source,
        Language::JavaScript,
        &parsed,
        RelationshipLimits {
            max_declarations_per_file: 20_000,
            max_usages_per_file: 20_000,
            ..RelationshipLimits::default()
        },
    );
    let cancel = CancelToken::new_after_polls(2);
    let report: CheckReport = check_file_cancellable(
        "src/a.js",
        Language::JavaScript,
        &snapshot,
        &[] as &[CheckTarget<'_>],
        CheckLimits::default(),
        &cancel,
    );
    assert!(report.cancelled);
    assert!(report.coverage_uncertain);
    assert!(report.findings.is_empty());
}

#[test]
fn budget_failure_preserves_previous_state_and_larger_budget_recovers() {
    // Core: under-budget open reports ResourceExceeded while preserving source;
    // a new session with sufficient budget parses the same source completely.
    let source = large_js(600);
    let tight = ParseLimits {
        max_tokens: 32,
        ..ParseLimits::default()
    };
    let session = IncrementalSession::open(
        javascript::frontend(),
        ParsePlan::FullSyntax,
        source.clone(),
        tight,
    )
    .expect("tight session");
    assert!(matches!(
        session.status(),
        code_outline::engine::diagnostics::ParseStatus::ResourceExceeded(_)
    ));
    assert_eq!(session.source().as_ref(), source.as_str());
    assert_eq!(session.revision(), 1);
    let recovered = IncrementalSession::open(
        javascript::frontend(),
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .expect("recovered session");
    assert_eq!(
        recovered.status(),
        code_outline::engine::diagnostics::ParseStatus::Complete
    );

    // Application: rejected over-limit edit does not advance source/revision;
    // a larger runtime accepts the same edited source.
    let small = "export function a() { return 1; }\n";
    let mut runtime = ApplicationRuntime::new(RuntimeLimits {
        max_source_bytes: small.len() + 4,
        max_total_source_bytes: 1024 * 1024,
        ..RuntimeLimits::default()
    });
    let snapshot = runtime.open(Language::JavaScript, small).expect("open");
    let edit = Edit::new(0, 0, "//".to_owned() + &"x".repeat(64));
    assert!(
        runtime
            .apply_edit(snapshot.document_id, snapshot.revision, edit.clone())
            .is_err()
    );
    let unchanged = runtime.snapshot(snapshot.document_id).expect("snapshot");
    assert_eq!(unchanged.revision, snapshot.revision);
    assert_eq!(unchanged.source_bytes as usize, small.len());
    let edited = edit.apply(small).expect("edit");
    let mut larger = ApplicationRuntime::new(RuntimeLimits {
        max_source_bytes: edited.len() + 16,
        max_total_source_bytes: 1024 * 1024,
        ..RuntimeLimits::default()
    });
    let recovered = larger
        .open(Language::JavaScript, edited)
        .expect("open edited");
    assert!(matches!(
        recovered.status,
        AppParseStatus::Complete | AppParseStatus::Recovered
    ));

    // Relationship/checks budget failure preserves prior committed state and
    // a larger budget on a new workspace/retry succeeds.
    let first = "export function shared() { return 1; }\n";
    let mut second = String::new();
    for index in 0..200 {
        second.push_str(&format!(
            "export function shared_{index}() {{ return {index}; }}\n"
        ));
    }
    let mut tight_ws = RelationshipWorkspace::new(RelationshipLimits {
        max_retained_bytes: 1024,
        max_workspace_files: 4,
        max_declarations_per_file: 4096,
        ..RelationshipLimits::default()
    });
    tight_ws
        .upsert("src/a.js", Language::JavaScript, 1, first)
        .expect("first upsert");
    assert!(matches!(
        tight_ws.upsert("src/a.js", Language::JavaScript, 2, &second),
        Err(RelationshipError::RetainedBytesLimit)
    ));
    assert!(
        tight_ws
            .snapshot("src/a.js")
            .is_some_and(|snapshot| snapshot.matches_source(first))
    );
    let mut recovered_ws = RelationshipWorkspace::new(RelationshipLimits {
        max_retained_bytes: 1024 * 1024,
        max_workspace_files: 4,
        ..RelationshipLimits::default()
    });
    recovered_ws
        .upsert("src/a.js", Language::JavaScript, 2, &second)
        .expect("recovered upsert");
    assert!(
        recovered_ws
            .snapshot("src/a.js")
            .is_some_and(|snapshot| snapshot.matches_source(&second))
    );

    // Check findings budget: bounded truncation on one call can be recovered
    // with a larger budget without mutating the workspace.
    let dup = "const dup_a = 1;\nconst dup_a = 2;\nconst dup_b = 3;\nconst dup_b = 4;\n";
    let mut ws = RelationshipWorkspace::new(RelationshipLimits {
        max_workspace_files: 4,
        ..RelationshipLimits::default()
    });
    ws.upsert("src/dup.js", Language::JavaScript, 1, dup)
        .expect("upsert dups");
    let tight_report = ws
        .checks("src/dup.js", CheckLimits { max_findings: 1 })
        .expect("tight checks");
    assert!(tight_report.truncated);
    let full_report = ws
        .checks("src/dup.js", CheckLimits::default())
        .expect("full checks");
    assert!(!full_report.truncated);
    assert!(full_report.findings.len() > tight_report.findings.len());
}
