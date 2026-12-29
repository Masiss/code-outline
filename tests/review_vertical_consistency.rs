#![cfg(feature = "application")]

use std::sync::Arc;

use code_outline::Language;
use code_outline::application::{
    ApplicationRuntime, IndexLimits, RelationshipEvidence, RelationshipIndex, RelationshipLimits,
    RelationshipUpdateContext, RelationshipWorkspace, RuntimeLimits, SourceBackedWorkspaceIndex,
    SourceBoundOutline, UsageForm, VerifiedSource, relationship_delta, relationship_snapshot,
    structural_delta,
};
use code_outline::parse_outline;

fn find_usage<'a>(
    snapshot: &'a code_outline::application::RelationshipSnapshot,
    name: &str,
    form: UsageForm,
) -> &'a code_outline::application::RelationshipUsage {
    snapshot
        .usages
        .iter()
        .find(|usage| usage.name == name && usage.form == form)
        .unwrap_or_else(|| panic!("missing usage {name} {form:?}"))
}

#[test]
fn vue_and_svelte_unicode_and_unsupported_scripts_do_not_panic_or_invent_usages() {
    for (language, source) in [
        (
            Language::Vue,
            "<template><div>xé</div></template>\n<script>const x = 1;</script>\n",
        ),
        (
            Language::Svelte,
            "<div>xé</div>\n<script>const x = 1;</script>\n",
        ),
    ] {
        let parsed = parse_outline(source, language).expect("legacy outline");
        let snapshot =
            relationship_snapshot(source, language, &parsed, RelationshipLimits::default());
        assert_eq!(snapshot.source_bytes as usize, source.len());
        assert!(
            snapshot
                .declarations
                .iter()
                .any(|declaration| declaration.name == "x")
        );
    }

    for (language, source) in [
        (Language::Vue, "<script lang=\"coffee\">foo()</script>\n"),
        (
            Language::Svelte,
            "<script lang=\"coffee\">export const x = 1;</script>\n",
        ),
    ] {
        let parsed = parse_outline(source, language).expect("legacy outline");
        let snapshot =
            relationship_snapshot(source, language, &parsed, RelationshipLimits::default());
        assert!(snapshot.coverage.parse_uncertain, "{language:?}");
        assert!(
            snapshot.usages.iter().all(|usage| usage.name != "foo"),
            "{language:?} tokenized an unsupported script dialect"
        );
    }
}

#[cfg(feature = "grammar-dev")]
#[test]
fn runtime_mixed_artifact_marks_unsupported_embedded_script_uncertain() {
    for (language, source) in [
        (Language::Vue, "<script lang=\"coffee\">foo()</script>\n"),
        (
            Language::Svelte,
            "<script lang=\"coffee\">export const x = 1;</script>\n",
        ),
    ] {
        let mut runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
        let opened = runtime
            .open_shared_with_declaration_lowering(language, Arc::from(source))
            .unwrap();
        let artifact = runtime
            .lower_outline_artifact(opened.document_id, opened.revision)
            .unwrap()
            .expect("mixed artifact");
        assert!(artifact.coverage_uncertain, "{language:?}");
        assert!(artifact.declarations.is_empty(), "{language:?}");
    }
}

#[test]
fn runtime_artifact_is_independent_of_first_access_api_order() {
    let source = "x = 1\n";
    let mut lower_first = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = lower_first
        .open_shared_with_declaration_lowering(Language::Python, Arc::from(source))
        .unwrap();
    let lowered = lower_first
        .lower_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("lowered artifact");
    let declarations_after_lower = lower_first
        .declarations(opened.document_id, opened.revision)
        .unwrap();
    assert_eq!(lowered.declarations.len(), 1);
    assert!(!lowered.coverage_uncertain);
    assert_eq!(declarations_after_lower.len(), 1);

    let mut declarations_first = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = declarations_first
        .open_shared_with_declaration_lowering(Language::Python, Arc::from(source))
        .unwrap();
    let declarations = declarations_first
        .declarations(opened.document_id, opened.revision)
        .unwrap();
    let lowered_after = declarations_first
        .lower_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("lowered artifact");
    assert_eq!(declarations.len(), 1);
    assert_eq!(
        declarations_first
            .declarations(opened.document_id, opened.revision)
            .unwrap(),
        declarations
    );
    assert_eq!(lowered_after.declarations.len(), 1);
    assert!(!lowered_after.coverage_uncertain);

    let mut core_full = ApplicationRuntime::with_defaults();
    let opened = core_full.open(Language::Python, source).unwrap();
    let direct = core_full
        .declarations(opened.document_id, opened.revision)
        .unwrap();
    let lowered = core_full
        .lower_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("full tree artifact");
    assert_eq!(direct.len(), 1);
    assert_eq!(lowered.declarations.len(), 1);
}

#[test]
fn compact_relationship_index_reports_import_changes() {
    let before = "import { f } from './a';\nf();\n";
    let after = "import { f } from './b';\nf();\n";
    let before_parsed = parse_outline(before, Language::JavaScript).unwrap();
    let after_parsed = parse_outline(after, Language::JavaScript).unwrap();
    let limits = RelationshipLimits::default();
    let fresh = relationship_delta(
        before,
        &before_parsed,
        after,
        &after_parsed,
        Language::JavaScript,
        limits,
    );
    let fresh_import_changes = fresh
        .changes
        .iter()
        .filter(|change| {
            change.kind == code_outline::application::RelationshipChangeKind::ImportChanged
        })
        .count();
    assert_eq!(fresh_import_changes, 2);

    let mut index = RelationshipIndex::new(limits);
    index
        .upsert_active_parsed(
            "src/a.js",
            Language::JavaScript,
            1,
            before,
            &before_parsed,
            RelationshipUpdateContext {
                before: None,
                source_provider: &|_| None,
            },
        )
        .unwrap();
    let update = index
        .upsert_active_parsed(
            "src/a.js",
            Language::JavaScript,
            2,
            after,
            &after_parsed,
            RelationshipUpdateContext {
                before: Some((before, &before_parsed)),
                source_provider: &|_| None,
            },
        )
        .unwrap();
    assert_eq!(update.delta, fresh);
    assert_eq!(
        update
            .delta
            .changes
            .iter()
            .filter(|change| {
                change.kind == code_outline::application::RelationshipChangeKind::ImportChanged
            })
            .count(),
        2
    );
}

#[test]
fn coverage_uncertainty_propagates_through_structural_and_relationship_consumers() {
    let source = "export function alpha() { return 1; }\n";
    let clean = parse_outline(source, Language::JavaScript).unwrap();
    let mut uncertain = clean.clone();
    uncertain.coverage_uncertain = true;

    let delta = structural_delta(source, &clean, source, &uncertain);
    assert!(delta.coverage_uncertain);

    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    workspace
        .upsert_parsed("src/a.js", Language::JavaScript, 1, source, &clean)
        .unwrap();
    let update = workspace
        .upsert_parsed("src/a.js", Language::JavaScript, 2, source, &uncertain)
        .unwrap();
    assert!(update.changed && update.recomputed);
    assert!(update.delta.coverage_uncertain);
    assert!(
        workspace
            .snapshot("src/a.js")
            .unwrap()
            .coverage
            .parse_uncertain
    );
    workspace
        .upsert_parsed("src/a.js", Language::JavaScript, 3, source, &clean)
        .unwrap();
    assert!(
        !workspace
            .snapshot("src/a.js")
            .unwrap()
            .coverage
            .parse_uncertain
    );
}

#[test]
fn lazy_workspace_metadata_preserves_correctness_without_cache_residency() {
    let root_path = std::env::temp_dir().join(format!(
        "code-outline-review-lazy-core-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root_path);
    std::fs::create_dir_all(root_path.join("src")).unwrap();
    let source = "x = 1\n";
    std::fs::write(root_path.join("src/x.py"), source).unwrap();
    let root = code_outline::application::WorkspaceRoot::new(root_path.to_str().unwrap()).unwrap();

    let mut runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = runtime
        .open_shared_with_declaration_lowering(Language::Python, Arc::from(source))
        .unwrap();
    let artifact = runtime
        .lower_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("core python artifact");

    let mut lazy = SourceBackedWorkspaceIndex::new_filesystem(&root, IndexLimits::default(), 0);
    lazy.upsert_parsed("src/x.py", Language::Python, source, &artifact)
        .unwrap();
    lazy.finalize();
    let cold = lazy.lookup_query_in_path("x", None).unwrap();
    assert_eq!(cold.candidates.len(), 1);
    assert_eq!(cold.candidates[0].candidate.name, "x");
    assert_eq!(
        lazy.context_verified(&cold.candidates[0].candidate, VerifiedSource::new(source))
            .unwrap()
            .candidate
            .name,
        "x"
    );

    let mut seeded =
        SourceBackedWorkspaceIndex::new_filesystem(&root, IndexLimits::default(), 1024 * 1024);
    let source_arc: Arc<str> = Arc::from(source);
    seeded
        .upsert_parsed_verified(
            "src/x.py",
            Language::Python,
            VerifiedSource::new(source),
            &artifact,
        )
        .unwrap();
    seeded.finalize();
    seeded
        .seed_parsed_verified(
            "src/x.py",
            Language::Python,
            VerifiedSource::new(source),
            Arc::clone(&source_arc),
            Arc::clone(&artifact),
        )
        .unwrap();
    let warm = seeded.lookup_query_in_path("x", None).unwrap();
    assert_eq!(cold.candidates, warm.candidates);
    let _ = std::fs::remove_dir_all(root_path);
}

#[test]
fn lazy_workspace_incremental_and_rename_updates_preserve_coverage_metadata() {
    let root_path = std::env::temp_dir().join(format!(
        "code-outline-review-lazy-coverage-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root_path);
    std::fs::create_dir_all(root_path.join("src")).unwrap();
    let before = "fn alpha() {}\n";
    let after_body = "fn alpha() { let changed = 1; }\n";
    let after_rename = "fn gamma() { let changed = 1; }\n";
    std::fs::write(root_path.join("src/a.rs"), before).unwrap();
    let root = code_outline::application::WorkspaceRoot::new(root_path.to_str().unwrap()).unwrap();
    let mut lazy =
        SourceBackedWorkspaceIndex::new_filesystem(&root, IndexLimits::default(), 1024 * 1024);
    let before_parsed = parse_outline(before, Language::Rust).unwrap();
    lazy.upsert_parsed("src/a.rs", Language::Rust, before, &before_parsed)
        .unwrap();
    lazy.finalize();

    std::fs::write(root_path.join("src/a.rs"), after_body).unwrap();
    let after_parsed = parse_outline(after_body, Language::Rust).unwrap();
    let mut uncertain_after = after_parsed.clone();
    uncertain_after.coverage_uncertain = true;
    let outcome = lazy
        .upsert_bound_parsed_incremental_verified(
            "src/a.rs",
            Language::Rust,
            VerifiedSource::new(after_body),
            SourceBoundOutline::from_verified(
                Language::Rust,
                VerifiedSource::new(after_body),
                &uncertain_after,
            ),
            before,
            &before_parsed,
        )
        .unwrap();
    assert!(outcome.is_some(), "body edit should stay incremental");
    let lookup = lazy.lookup_query_in_path("alpha", None).unwrap();
    assert_eq!(lookup.coverage.uncertain_files, 1);
    assert!(lookup.candidates[0].candidate.coverage_uncertain);

    std::fs::write(root_path.join("src/a.rs"), after_rename).unwrap();
    let renamed_parsed = parse_outline(after_rename, Language::Rust).unwrap();
    let outcome = lazy
        .upsert_bound_parsed_incremental_verified(
            "src/a.rs",
            Language::Rust,
            VerifiedSource::new(after_rename),
            SourceBoundOutline::from_verified(
                Language::Rust,
                VerifiedSource::new(after_rename),
                &renamed_parsed,
            ),
            after_body,
            &uncertain_after,
        )
        .unwrap();
    assert!(outcome.is_some(), "rename should stay incremental");
    let lookup = lazy.lookup_query_in_path("gamma", None).unwrap();
    assert_eq!(lookup.coverage.uncertain_files, 0);
    assert!(!lookup.candidates[0].candidate.coverage_uncertain);
    let _ = std::fs::remove_dir_all(root_path);
}

#[test]
fn javascript_var_is_function_scoped_while_let_and_const_remain_block_scoped() {
    let var_source = "function f() {\n    { var x = foo; }\n    return x();\n}\n";
    let var_parsed = parse_outline(var_source, Language::JavaScript).unwrap();
    let var_snapshot = relationship_snapshot(
        var_source,
        Language::JavaScript,
        &var_parsed,
        RelationshipLimits::default(),
    );
    assert_eq!(
        find_usage(&var_snapshot, "x", UsageForm::Call).evidence,
        RelationshipEvidence::LocalBinding
    );

    let let_source = "function f() {\n    { let x = foo; }\n    return x();\n}\n";
    let let_parsed = parse_outline(let_source, Language::JavaScript).unwrap();
    let let_snapshot = relationship_snapshot(
        let_source,
        Language::JavaScript,
        &let_parsed,
        RelationshipLimits::default(),
    );
    assert_ne!(
        find_usage(&let_snapshot, "x", UsageForm::Call).evidence,
        RelationshipEvidence::LocalBinding
    );
}

#[cfg(feature = "grammar-dev")]
#[test]
fn diagnostics_plain_runtime_matches_full_core_producer_and_api_order_across_frontends() {
    let cases = [
        (
            Language::JavaScript,
            "tests/fixtures/real_world/javascript_supported.js",
        ),
        (
            Language::TypeScript,
            "tests/fixtures/m7/conformance/typescript/representative.ts",
        ),
        (
            Language::Python,
            "tests/fixtures/real_world/python_supported.py",
        ),
        (
            Language::C,
            "tests/fixtures/m9/conformance/c/representative.c",
        ),
        (
            Language::Cpp,
            "tests/fixtures/m9/conformance/cpp/representative.cpp",
        ),
        (
            Language::Java,
            "tests/fixtures/m9/conformance/java/Representative.java",
        ),
        (
            Language::CSharp,
            "tests/fixtures/m7/conformance/csharp/representative.cs",
        ),
        (Language::Go, "tests/fixtures/real_world/go_supported.go"),
        (
            Language::Rust,
            "tests/fixtures/m7/conformance/rust/representative.rs",
        ),
        (
            Language::Vue,
            "tests/fixtures/m11/conformance/vue/Representative.vue",
        ),
        (
            Language::Svelte,
            "tests/fixtures/m11/conformance/svelte/Representative.svelte",
        ),
    ];
    fn signature(parsed: &code_outline::ParseResult, source: &str) -> Vec<String> {
        parsed
            .declarations
            .iter()
            .map(|declaration| {
                format!(
                    "{:?}|{}|{}-{}|{}-{}|{:?}|{:?}|{}-{}|{}",
                    declaration.kind,
                    declaration.name.text(source).unwrap_or(""),
                    declaration.range.start(),
                    declaration.range.end(),
                    declaration.name.start(),
                    declaration.name.end(),
                    declaration.parent_scope.map(|scope| scope.index()),
                    declaration.own_scope.map(|scope| scope.index()),
                    declaration.signature.start(),
                    declaration.signature.end(),
                    declaration.signature.text(source).unwrap_or(""),
                )
            })
            .collect()
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    for (language, fixture) in cases {
        let source = std::fs::read_to_string(root.join(fixture)).unwrap();
        let source = Arc::<str>::from(source);
        let mut full = ApplicationRuntime::with_defaults();
        let full_open = full.open_shared(language, Arc::clone(&source)).unwrap();
        let full_artifact = full
            .lower_outline_artifact(full_open.document_id, full_open.revision)
            .unwrap()
            .unwrap_or_else(|| panic!("{language:?}: full runtime artifact missing"));
        let expected = signature(full_artifact.as_ref(), &source);

        let mut declarations_first = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
        let opened = declarations_first
            .open_shared(language, Arc::clone(&source))
            .unwrap();
        let declarations = declarations_first
            .declarations(opened.document_id, opened.revision)
            .unwrap();
        let artifact = declarations_first
            .lower_outline_artifact(opened.document_id, opened.revision)
            .unwrap()
            .unwrap_or_else(|| panic!("{language:?}: diagnostics artifact missing"));
        assert_eq!(declarations.len(), expected.len(), "{language:?}");
        assert_eq!(
            signature(artifact.as_ref(), &source),
            expected,
            "{language:?}"
        );
        assert_eq!(
            artifact.coverage_uncertain, full_artifact.coverage_uncertain,
            "{language:?}"
        );

        let mut lower_first = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
        let opened = lower_first
            .open_shared(language, Arc::clone(&source))
            .unwrap();
        let artifact = lower_first
            .lower_outline_artifact(opened.document_id, opened.revision)
            .unwrap()
            .unwrap_or_else(|| panic!("{language:?}: lower-first artifact missing"));
        assert_eq!(
            signature(artifact.as_ref(), &source),
            expected,
            "{language:?}"
        );
        let declarations_after = lower_first
            .declarations(opened.document_id, opened.revision)
            .unwrap();
        assert_eq!(declarations_after.len(), expected.len(), "{language:?}");
    }
}

#[test]
fn recovered_declarations_fallback_never_publishes_lowered_artifact_by_order() {
    let source = "export function broken( {\n  return 1;\n";
    let mut runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = runtime
        .open_shared(Language::JavaScript, Arc::from(source))
        .unwrap();
    assert_ne!(
        opened.status,
        code_outline::application::AppParseStatus::Complete
    );
    let declarations = runtime
        .declarations(opened.document_id, opened.revision)
        .unwrap();
    assert!(!declarations.is_empty());
    assert!(
        runtime
            .lower_outline_artifact(opened.document_id, opened.revision)
            .unwrap()
            .is_none(),
        "uncertain fallback cache must not be exposed as a lowered artifact"
    );
    let cached = runtime
        .cached_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("declarations fallback artifact is still cached");
    assert!(cached.is_coverage_uncertain());
}
