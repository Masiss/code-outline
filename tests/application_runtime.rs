#![cfg(feature = "application")]

use code_outline::application::{
    AppDiagnostic, AppDiagnosticKind, AppParseStatus, ApplicationError, ApplicationRuntime,
    ByteRange, DiagnosticDeltaKind, DocumentRevision, EvidenceLevel, RuntimeLimits, SessionBackend,
    StructuralChangeKind, diagnostic_delta, structural_delta,
};
use code_outline::engine::query::{Pattern, SyntaxQuery};
use code_outline::engine::source::Edit;
use code_outline::{Language, parse_outline};

#[test]
fn revisioned_runtime_opens_core_and_outline_backends_and_rejects_stale_requests() {
    let mut runtime = ApplicationRuntime::with_defaults();
    let first = runtime
        .open(Language::JavaScript, "const item = 1;\n")
        .unwrap();
    assert_eq!(first.revision, DocumentRevision(1));
    assert_eq!(first.backend, SessionBackend::IncrementalCore);
    let stats = runtime.stats();
    assert_eq!(stats.open_documents, 1);
    assert!(stats.estimated_tree_bytes > 0);
    assert!(stats.estimated_lex_bytes > 0);
    assert!(stats.estimated_retained_bytes > stats.live_source_bytes);

    let captures = runtime
        .query(
            first.document_id,
            first.revision,
            &SyntaxQuery::single(Pattern::any_node().with_capture("node")),
        )
        .unwrap();
    assert!(!captures.is_empty());
    assert!(
        captures
            .iter()
            .all(|capture| capture.evidence == EvidenceLevel::ConfirmedSyntax)
    );
    let declarations = runtime
        .declarations(first.document_id, first.revision)
        .unwrap();
    assert!(
        declarations
            .iter()
            .any(|declaration| declaration.name == "item")
    );
    assert!(
        declarations
            .iter()
            .all(|declaration| declaration.evidence == EvidenceLevel::Candidate)
    );

    let edited = runtime
        .apply_edit(first.document_id, first.revision, Edit::new(13, 14, "2"))
        .unwrap();
    assert_eq!(edited.revision, DocumentRevision(2));
    assert_eq!(first.revision, DocumentRevision(1));
    assert!(matches!(
        runtime.snapshot(first.document_id),
        Ok(snapshot) if snapshot.revision == DocumentRevision(2)
    ));
    assert!(matches!(
        runtime.apply_edit(
            first.document_id,
            first.revision,
            Edit::new(0, 0, "// stale\n")
        ),
        Err(ApplicationError::StaleRevision { .. })
    ));
    assert!(matches!(
        runtime.apply_edit(
            first.document_id,
            edited.revision,
            Edit::new(999, 1000, "bad"),
        ),
        Err(ApplicationError::Engine(_))
    ));
    assert_eq!(
        runtime.snapshot(first.document_id).unwrap().revision,
        edited.revision
    );
    assert!(matches!(
        runtime.replace(first.document_id, first.revision, "const stale = 0;"),
        Err(ApplicationError::StaleRevision { .. })
    ));
    let replaced = runtime
        .replace(
            first.document_id,
            edited.revision,
            "const replacement = 3;\n",
        )
        .unwrap();
    assert_eq!(replaced.revision, DocumentRevision(3));
    assert!(matches!(
        runtime.query(
            first.document_id,
            edited.revision,
            &SyntaxQuery::single(Pattern::any_node()),
        ),
        Err(ApplicationError::StaleRevision { .. })
    ));
    assert!(matches!(
        runtime.query(
            first.document_id,
            first.revision,
            &SyntaxQuery::single(Pattern::any_node()),
        ),
        Err(ApplicationError::StaleRevision { .. })
    ));

    let fallback = runtime
        .open(Language::C, "int work(void) { return 0; }\n")
        .unwrap();
    if cfg!(feature = "grammar-dev") {
        assert_eq!(fallback.backend, SessionBackend::IncrementalCore);
    } else {
        assert_eq!(fallback.backend, SessionBackend::LegacyOutline);
        assert_eq!(fallback.status, AppParseStatus::OutlineOnly);
        assert!(matches!(
            runtime.query(
                fallback.document_id,
                fallback.revision,
                &SyntaxQuery::single(Pattern::any_node()),
            ),
            Err(ApplicationError::UnsupportedCapability { .. })
        ));
    }
    assert!(
        runtime
            .declarations(fallback.document_id, fallback.revision)
            .unwrap()
            .iter()
            .any(|declaration| declaration.name == "work")
    );

    assert!(matches!(
        runtime.close(first.document_id, first.revision),
        Err(ApplicationError::StaleRevision { .. })
    ));
    runtime.close(first.document_id, replaced.revision).unwrap();
    runtime
        .close(fallback.document_id, fallback.revision)
        .unwrap();
    assert_eq!(runtime.stats().open_documents, 0);
    assert_eq!(runtime.stats().live_source_bytes, 0);
    assert_eq!(runtime.stats().estimated_tree_bytes, 0);
    assert_eq!(runtime.stats().estimated_lex_bytes, 0);
    assert_eq!(runtime.stats().estimated_retained_bytes, 0);

    let reopened = runtime
        .open(Language::JavaScript, "let again = 0;")
        .unwrap();
    assert_ne!(reopened.document_id, first.document_id);
}

#[test]
fn recovered_or_resource_limited_queries_are_never_confirmed_syntax() {
    let mut recovered_runtime = ApplicationRuntime::with_defaults();
    let recovered = recovered_runtime
        .open(Language::JavaScript, "const broken = ;\n")
        .unwrap();
    let recovered_captures = recovered_runtime
        .query(
            recovered.document_id,
            recovered.revision,
            &SyntaxQuery::single(Pattern::any_node().with_capture("node")),
        )
        .unwrap();
    assert!(matches!(
        recovered.status,
        AppParseStatus::Recovered | AppParseStatus::Partial(_)
    ));
    assert!(
        recovered_captures
            .iter()
            .all(|capture| capture.evidence == EvidenceLevel::Candidate)
    );

    let mut limits = RuntimeLimits::default();
    limits.parse_limits.max_tokens = 1;
    let mut limited_runtime = ApplicationRuntime::new(limits);
    let limited = limited_runtime
        .open(Language::JavaScript, "const value = 1;\n")
        .unwrap();
    assert!(
        matches!(limited.status, AppParseStatus::ResourceExceeded(_)),
        "unexpected status: {:?}",
        limited.status
    );
    let captures = limited_runtime
        .query(
            limited.document_id,
            limited.revision,
            &SyntaxQuery::single(Pattern::any_node().with_capture("node")),
        )
        .unwrap();
    assert!(
        captures
            .iter()
            .all(|capture| capture.evidence == EvidenceLevel::Candidate)
    );
}

#[test]
fn runtime_enforces_per_document_total_and_document_count_limits_atomically() {
    let limits = RuntimeLimits {
        max_open_documents: 1,
        max_total_source_bytes: 20,
        max_source_bytes: 16,
        ..RuntimeLimits::default()
    };
    let mut runtime = ApplicationRuntime::new(limits);
    let open = runtime.open(Language::Python, "x = 1\n").unwrap();
    let before = runtime.stats();
    assert!(matches!(
        runtime.open(Language::Rust, "fn y() {}"),
        Err(ApplicationError::DocumentLimit)
    ));
    assert!(matches!(
        runtime.replace(open.document_id, open.revision, "x".repeat(17)),
        Err(ApplicationError::SourceByteLimit { .. })
    ));
    assert_eq!(runtime.stats(), before);
    assert_eq!(
        runtime.snapshot(open.document_id).unwrap().revision,
        open.revision
    );

    assert!(matches!(
        runtime.apply_edit(
            open.document_id,
            open.revision,
            Edit::new(0, 0, "z".repeat(15)),
        ),
        Err(ApplicationError::SourceByteLimit { .. })
    ));
    assert_eq!(
        runtime.snapshot(open.document_id).unwrap().revision,
        open.revision
    );
}

#[test]
fn all_eleven_language_modes_keep_expected_backends_and_candidate_ranges() {
    let samples = [
        (
            Language::C,
            "add",
            "int add(int left, int right) { return left + right; }",
        ),
        (
            Language::Cpp,
            "add",
            "int add(int left, int right) { return left + right; }",
        ),
        (Language::CSharp, "Box", "class Box { int value; }"),
        (
            Language::Go,
            "Add",
            "package p\nfunc Add(value int) int { return value }\n",
        ),
        (Language::Java, "Box", "class Box { int value; }"),
        (Language::JavaScript, "value", "const value = 1;\n"),
        (Language::Python, "value", "def value():\n    return 1\n"),
        (Language::Rust, "value", "fn value() -> i32 { 1 }\n"),
        (Language::TypeScript, "value", "const value: number = 1;\n"),
        (Language::Vue, "value", "<script>const value = 1;</script>"),
        (
            Language::Svelte,
            "value",
            "<script>const value = 1;</script>",
        ),
    ];
    let mut runtime = ApplicationRuntime::with_defaults();
    for (language, expected_name, source) in samples {
        let opened = runtime.open(language, source).unwrap();
        let declaration = runtime
            .declarations(opened.document_id, opened.revision)
            .unwrap();
        assert!(!declaration.is_empty(), "{language:?}");
        assert!(
            declaration
                .iter()
                .all(|item| item.evidence == EvidenceLevel::Candidate)
        );
        assert!(
            declaration.iter().any(|item| item.name == expected_name),
            "{language:?} did not return hand-labeled {expected_name}"
        );
        let uses_core = matches!(
            language,
            Language::JavaScript | Language::TypeScript | Language::Python
        ) || cfg!(feature = "grammar-dev");
        if uses_core {
            assert_eq!(opened.backend, SessionBackend::IncrementalCore);
        } else {
            assert_eq!(opened.backend, SessionBackend::LegacyOutline);
            assert_eq!(opened.status, AppParseStatus::OutlineOnly);
        }
        runtime.close(opened.document_id, opened.revision).unwrap();
    }
}

#[test]
fn diagnostic_delta_maps_shifted_ranges_and_keeps_edit_intersections_uncertain() {
    let old = AppDiagnostic {
        kind: AppDiagnosticKind::UnexpectedToken,
        range: ByteRange { start: 10, end: 11 },
    };
    let shifted = AppDiagnostic {
        range: ByteRange { start: 12, end: 13 },
        ..old
    };
    let delta = diagnostic_delta(
        &[old],
        &[shifted],
        &Edit::new(0, 0, "xx"),
        AppParseStatus::Complete,
        AppParseStatus::Complete,
    );
    assert_eq!(delta.items.len(), 1);
    assert_eq!(delta.items[0].kind, DiagnosticDeltaKind::Shifted);
    assert!(!delta.items[0].uncertain);

    let boundary = AppDiagnostic {
        kind: AppDiagnosticKind::UnexpectedToken,
        range: ByteRange { start: 0, end: 2 },
    };
    let boundary_delta = diagnostic_delta(
        &[boundary],
        &[boundary],
        &Edit::new(2, 2, "x"),
        AppParseStatus::Complete,
        AppParseStatus::Complete,
    );
    assert_eq!(boundary_delta.items[0].kind, DiagnosticDeltaKind::Existing);

    let fixed = diagnostic_delta(
        &[old],
        &[],
        &Edit::new(0, 0, "xx"),
        AppParseStatus::Complete,
        AppParseStatus::Complete,
    );
    assert_eq!(fixed.items[0].kind, DiagnosticDeltaKind::Resolved);

    let intersected = diagnostic_delta(
        &[old],
        &[],
        &Edit::new(10, 11, ""),
        AppParseStatus::Complete,
        AppParseStatus::Complete,
    );
    assert_eq!(intersected.items[0].kind, DiagnosticDeltaKind::Uncertain);
    assert!(intersected.items[0].uncertain);

    let zero_width = AppDiagnostic {
        kind: AppDiagnosticKind::MissingToken,
        range: ByteRange { start: 10, end: 10 },
    };
    let moved_zero_width = AppDiagnostic {
        range: ByteRange { start: 11, end: 11 },
        ..zero_width
    };
    let zero_width_delta = diagnostic_delta(
        &[zero_width],
        &[moved_zero_width],
        &Edit::new(10, 10, "x"),
        AppParseStatus::Recovered,
        AppParseStatus::Recovered,
    );
    assert_eq!(zero_width_delta.items.len(), 1);
    assert_eq!(
        zero_width_delta.items[0].kind,
        DiagnosticDeltaKind::Uncertain
    );
    assert!(zero_width_delta.items[0].uncertain);

    let introduced = AppDiagnostic {
        kind: AppDiagnosticKind::MissingToken,
        range: ByteRange { start: 4, end: 4 },
    };
    let recovered = diagnostic_delta(
        &[],
        &[introduced],
        &Edit::new(0, 0, " "),
        AppParseStatus::Complete,
        AppParseStatus::Recovered,
    );
    assert_eq!(recovered.items[0].kind, DiagnosticDeltaKind::Introduced);
    assert!(recovered.items[0].uncertain);
}

#[test]
fn structural_delta_reports_declaration_facts_and_duplicate_ambiguity() {
    let before_source = "class OldName { nested() {} }\n";
    let after_source = "class NewName { nested() {} }\n";
    let before = parse_outline(before_source, Language::JavaScript).unwrap();
    let after = parse_outline(after_source, Language::JavaScript).unwrap();
    let delta = structural_delta(before_source, &before, after_source, &after);
    assert!(delta.changes.iter().any(|change| {
        change.kind == StructuralChangeKind::Removed && change.name == "OldName"
    }));
    assert!(
        delta.changes.iter().any(|change| {
            change.kind == StructuralChangeKind::Added && change.name == "NewName"
        })
    );
    assert!(delta.changes.iter().any(|change| {
        change.kind == StructuralChangeKind::ContainerChanged && change.name == "nested"
    }));
    assert!(
        delta
            .changes
            .iter()
            .all(|change| change.evidence == EvidenceLevel::Candidate)
    );

    let old_signature = parse_outline("function f(value) {}\n", Language::JavaScript).unwrap();
    let new_signature =
        parse_outline("function f(value, extra) {}\n", Language::JavaScript).unwrap();
    let signature_delta = structural_delta(
        "function f(value) {}\n",
        &old_signature,
        "function f(value, extra) {}\n",
        &new_signature,
    );
    assert!(
        signature_delta
            .changes
            .iter()
            .any(|change| change.kind == StructuralChangeKind::SignatureChanged)
    );

    let duplicates =
        parse_outline("const same = 1; const same = 2;\n", Language::JavaScript).unwrap();
    let ambiguous = structural_delta(
        "const same = 1; const same = 2;\n",
        &duplicates,
        "const same = 3; const same = 4;\n",
        &parse_outline("const same = 3; const same = 4;\n", Language::JavaScript).unwrap(),
    );
    assert!(
        ambiguous
            .changes
            .iter()
            .any(|change| change.kind == StructuralChangeKind::Ambiguous)
    );
}

#[cfg(feature = "analysis")]
#[test]
fn revisioned_semantic_adapter_matches_existing_js_ts_analysis_exactly() {
    use code_outline::analysis::{AnalysisOptions, analyze};
    use code_outline::application::ApplicationError;

    let sources = [
        (
            Language::TypeScript,
            include_str!("fixtures/scopes_references.ts"),
        ),
        (
            Language::TypeScript,
            include_str!("fixtures/imports_exports.ts"),
        ),
        (
            Language::TypeScript,
            include_str!("fixtures/calls_members.ts"),
        ),
    ];
    let mut runtime = ApplicationRuntime::with_defaults();
    for (language, source) in sources {
        let snapshot = runtime.open(language, source).unwrap();
        let actual = runtime
            .analyze(
                snapshot.document_id,
                snapshot.revision,
                AnalysisOptions::default(),
            )
            .unwrap();
        let expected = analyze(source, AnalysisOptions::default());
        assert_eq!(actual.result, expected);
        assert_eq!(actual.revision, snapshot.revision);
        assert_eq!(
            actual.parse_status,
            runtime.snapshot(snapshot.document_id).unwrap().status
        );
        if source.contains("missingGlobal") {
            let unresolved = actual
                .result
                .facts
                .references
                .iter()
                .find(|reference| {
                    source.get(reference.name.start as usize..reference.name.end as usize)
                        == Some("missingGlobal")
                })
                .expect("frozen unresolved reference remains visible");
            assert_eq!(
                unresolved.resolution,
                code_outline::analysis::Resolution::Unresolved
            );
            assert_eq!(unresolved.binding_id, None);
        }
    }
    let python = runtime
        .open(Language::Python, "def f():\n    return 1\n")
        .unwrap();
    assert!(matches!(
        runtime.analyze(
            python.document_id,
            python.revision,
            AnalysisOptions::default()
        ),
        Err(ApplicationError::UnsupportedCapability { .. })
    ));
}

#[test]
fn rust_uses_generated_core_only_when_grammar_dev_is_enabled() {
    let mut runtime = ApplicationRuntime::with_defaults();
    let snapshot = runtime
        .open(
            Language::Rust,
            "fn add(left: i32, right: i32) -> i32 { left + right }\n",
        )
        .expect("bounded Rust source opens");

    #[cfg(feature = "grammar-dev")]
    assert_eq!(snapshot.backend, SessionBackend::IncrementalCore);
    #[cfg(not(feature = "grammar-dev"))]
    assert_eq!(snapshot.backend, SessionBackend::LegacyOutline);
}

#[test]
fn go_uses_generated_core_and_lowers_declarations_only_with_grammar_dev() {
    let mut runtime = ApplicationRuntime::with_defaults();
    let source =
        "package demo\ntype Server struct { Addr string }\nfunc Run(s *Server) int { return 1 }\n";
    let snapshot = runtime.open(Language::Go, source).unwrap();
    #[cfg(feature = "grammar-dev")]
    {
        assert_eq!(snapshot.backend, SessionBackend::IncrementalCore);
        let declarations = runtime
            .declarations(snapshot.document_id, snapshot.revision)
            .unwrap();
        let names: Vec<&str> = declarations.iter().map(|d| d.name.as_str()).collect();
        assert!(names.contains(&"Server"), "{names:?}");
        assert!(names.contains(&"Run"), "{names:?}");
        let edited = runtime
            .apply_edit(
                snapshot.document_id,
                snapshot.revision,
                Edit::new(
                    source.find("Run").unwrap() as u32,
                    source.find("Run").unwrap() as u32 + 3,
                    "Start",
                ),
            )
            .unwrap();
        let declarations = runtime
            .declarations(edited.document_id, edited.revision)
            .unwrap();
        assert!(declarations.iter().any(|d| d.name == "Start"));
        assert!(!declarations.iter().any(|d| d.name == "Run"));
    }
    #[cfg(not(feature = "grammar-dev"))]
    {
        assert_eq!(snapshot.backend, SessionBackend::LegacyOutline);
        assert_eq!(snapshot.status, AppParseStatus::OutlineOnly);
    }
}

#[test]
fn core_declaration_cache_reuses_parse_and_invalidates_on_edit() {
    let mut runtime = ApplicationRuntime::with_defaults();
    let opened = runtime
        .open(Language::JavaScript, "export function alpha() {}\n")
        .unwrap();
    let first = runtime
        .declarations(opened.document_id, opened.revision)
        .unwrap();
    assert!(first.iter().any(|declaration| declaration.name == "alpha"));
    let second = runtime
        .declarations(opened.document_id, opened.revision)
        .unwrap();
    assert_eq!(first, second);

    let renamed = runtime
        .apply_edit(
            opened.document_id,
            opened.revision,
            Edit::new(16, 21, "beta"),
        )
        .unwrap();
    let after = runtime
        .declarations(opened.document_id, renamed.revision)
        .unwrap();
    assert!(after.iter().any(|declaration| declaration.name == "beta"));
    assert!(!after.iter().any(|declaration| declaration.name == "alpha"));
    assert!(matches!(
        runtime.declarations(opened.document_id, opened.revision),
        Err(ApplicationError::StaleRevision { .. })
    ));
}

#[test]
fn diagnostics_runtime_stats_account_for_fact_bytes_and_close_clears_them() {
    use std::sync::Arc;
    let source = "export function alpha(x) { return x + 1; }\nconst value = 2;\n";
    let mut runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = runtime
        .open_shared_with_declaration_lowering(Language::JavaScript, Arc::from(source))
        .unwrap();
    let before = runtime.stats();
    assert!(before.estimated_facts_bytes > 0);
    assert!(
        before.estimated_retained_bytes >= before.live_source_bytes + before.estimated_facts_bytes
    );
    let start = source.find("alpha").unwrap() as u32;
    let updated = runtime
        .apply_edit(
            opened.document_id,
            opened.revision,
            Edit::new(start, start + 5, "omega"),
        )
        .unwrap();
    let after_edit = runtime.stats();
    assert!(after_edit.estimated_facts_bytes > 0);
    runtime
        .close(updated.document_id, updated.revision)
        .unwrap();
    let closed = runtime.stats();
    assert_eq!(closed.estimated_facts_bytes, 0);
    assert_eq!(closed.estimated_retained_bytes, 0);
}
