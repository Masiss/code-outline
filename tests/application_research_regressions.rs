#![cfg(feature = "application")]

use code_outline::application::{
    AppParseStatus, ApplicationRuntime, CheckLimits, IndexLimits, RelationshipChangeKind,
    RelationshipIndex, RelationshipLimits, RelationshipUpdateContext, RelationshipWorkspace,
    RuntimeLimits, SymbolVisibility, TypeKind, WorkspaceIndex, WorkspaceRoot,
    incremental_outline_parse, relationship_snapshot,
};
use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::ParsePlan;
use code_outline::engine::frontends::javascript;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::parse_outline;
use code_outline::{Declaration, Language, ScopeId};

fn scope_owner_name(
    declarations: &[Declaration],
    source: &str,
    scope: Option<ScopeId>,
) -> Option<String> {
    scope
        .and_then(|scope| declarations.get(scope.index() as usize))
        .and_then(|owner| owner.name.text(source))
        .map(str::to_owned)
}

#[test]
fn identifier_keyword_edit_does_not_reuse_stale_outline() {
    let before_source = "union X { x: u32 }\n";
    let after_source = "uniox X { x: u32 }\n";
    let before = parse_outline(before_source, Language::Rust).expect("before outline");
    assert_eq!(
        before.declarations.len(),
        1,
        "fixture must exercise union keyword"
    );
    let fresh = parse_outline(after_source, Language::Rust).expect("fresh outline");
    assert_eq!(fresh.declarations.len(), 0);
    let edit = Edit::new(0, 5, "uniox");
    let incremental =
        incremental_outline_parse(Language::Rust, before_source, &before, &edit, after_source);
    assert!(
        incremental.is_none(),
        "application must not certify identifier/keyword reuse without frontend certificate"
    );
    if let Some(result) = incremental {
        assert_eq!(result, fresh, "reused outline must equal fresh parse");
    }
}

#[test]
fn resource_exhausted_session_edit_preserves_committed_state() {
    let source = "let a=1;\n";
    let limits = ParseLimits {
        max_tokens: 32,
        ..ParseLimits::default()
    };
    let mut session = IncrementalSession::open(
        javascript::frontend(),
        ParsePlan::FullSyntax,
        source,
        limits,
    )
    .expect("open");
    assert_eq!(session.status(), ParseStatus::Complete);
    let original_revision = session.revision();
    let mut replacement = String::new();
    for _ in 0..60 {
        replacement.push_str("let b=2;\n");
    }
    let edit = Edit::new(source.len() as u32, source.len() as u32, replacement);
    let result = session.apply_edit(edit).expect("apply");
    assert!(
        matches!(result.status, ParseStatus::ResourceExceeded(_)),
        "expected resource exhaustion, got {:?}",
        result.status
    );
    assert_eq!(session.revision(), original_revision);
    assert_eq!(session.source().as_ref(), source);
    assert_eq!(session.status(), ParseStatus::Complete);
    assert_eq!(result.tree.width(), source.len() as u32);
}

#[test]
fn resource_exhausted_application_edit_preserves_revision_and_source() {
    let source = "let a=1;\n";
    let mut runtime = ApplicationRuntime::new(RuntimeLimits {
        parse_limits: ParseLimits {
            max_tokens: 32,
            ..ParseLimits::default()
        },
        ..RuntimeLimits::default()
    });
    let snapshot = runtime.open(Language::JavaScript, source).expect("open");
    assert_eq!(snapshot.status, AppParseStatus::Complete);
    assert_eq!(snapshot.revision.0, 1);
    let mut replacement = String::new();
    for _ in 0..60 {
        replacement.push_str("let b=2;\n");
    }
    let replacement_len = replacement.len();
    let after = runtime
        .apply_edit(
            snapshot.document_id,
            snapshot.revision,
            Edit::new(source.len() as u32, source.len() as u32, replacement),
        )
        .expect("apply");
    assert!(
        matches!(after.status, AppParseStatus::ResourceExceeded(_)),
        "expected resource exhaustion, got {:?}",
        after.status
    );
    assert_eq!(after.revision, snapshot.revision);
    assert_eq!(after.source_bytes as usize, source.len());
    assert_eq!(after.observed_revision.0, 2);
    assert!(!after.observed_is_current);
    assert_eq!(
        after.observed_source_bytes as usize,
        source.len() + replacement_len
    );
    let current = runtime.snapshot(snapshot.document_id).expect("snapshot");
    assert_eq!(current.revision, snapshot.revision);
    assert_eq!(current.source_bytes as usize, source.len());
    assert_eq!(current.observed_revision, after.observed_revision);
    assert!(!current.observed_is_current);
    assert_eq!(current.status, AppParseStatus::Complete);
    let committed = runtime
        .replace(snapshot.document_id, snapshot.revision, "let ok=1;\n")
        .expect("replace");
    assert_eq!(committed.revision.0, 2);
    assert_eq!(committed.observed_revision.0, 3);
    assert!(committed.observed_is_current);
    assert_eq!(committed.observed_source_bytes, committed.source_bytes);
}

#[test]
fn workspace_lookup_constrains_path_before_limit_and_counts_rejections() {
    let mut index = WorkspaceIndex::new(
        WorkspaceRoot::new("path-filter-order").unwrap(),
        IndexLimits {
            max_results: 2,
            ..IndexLimits::default()
        },
    );
    for path in ["src/f0.js", "src/f1.js", "src/f32.js"] {
        index
            .upsert(path, Language::JavaScript, "function foo() {}\n")
            .unwrap();
    }
    let global = index.lookup_query("foo");
    assert!(global.truncated);
    assert_eq!(global.candidates.len(), 2);
    assert!(
        global
            .candidates
            .iter()
            .all(|entry| entry.candidate.path.as_str() != "src/f32.js")
    );

    let filtered = index.lookup_query_in_path("foo", Some("src/f32.js"));
    assert!(!filtered.truncated);
    assert_eq!(filtered.candidates.len(), 1);
    assert_eq!(filtered.candidates[0].candidate.path.as_str(), "src/f32.js");

    let long_name = format!("const {} = 1;\n", "a".repeat(513));
    let rejected = index
        .upsert("src/f32.js", Language::JavaScript, &long_name)
        .unwrap();
    assert!(matches!(
        rejected,
        code_outline::application::IndexOutcome::Rejected { .. }
    ));
    assert_eq!(index.stats().rejected_files, 1);
    assert!(!index.lookup("foo").coverage.complete_for_registered_inputs);
    index
        .upsert("src/f32.js", Language::JavaScript, "function foo() {}\n")
        .unwrap();
    assert_eq!(index.stats().rejected_files, 0);
    assert!(index.lookup("foo").coverage.complete_for_registered_inputs);
}

#[test]
fn workspace_incremental_keyword_edit_matches_fresh_parse() {
    let before_source = "class Foo {}\n";
    let after_source = "clazz Foo {}\n";
    let before_parsed = parse_outline(before_source, Language::JavaScript).unwrap();
    let after_parsed = parse_outline(after_source, Language::JavaScript).unwrap();
    assert_eq!(before_parsed.declarations.len(), 1);
    assert_eq!(after_parsed.declarations.len(), 0);

    let mut index = WorkspaceIndex::with_defaults(WorkspaceRoot::new("keyword-reuse").unwrap());
    index
        .upsert_parsed(
            "src/a.js",
            Language::JavaScript,
            before_source,
            &before_parsed,
        )
        .unwrap();
    let incremental = index
        .upsert_parsed_incremental(
            "src/a.js",
            Language::JavaScript,
            after_source,
            &after_parsed,
            before_source,
            &before_parsed,
        )
        .unwrap();
    if incremental.is_none() {
        index
            .upsert_parsed(
                "src/a.js",
                Language::JavaScript,
                after_source,
                &after_parsed,
            )
            .unwrap();
    }
    assert!(
        index.lookup("Foo").candidates.is_empty(),
        "incremental index update must not keep a declaration fresh parse removed"
    );
    assert_eq!(index.stats().declarations, 0);
}

#[test]
fn relationship_incremental_rename_updates_name_dependent_visibility() {
    let before_source = "def foo():\n    pass\n";
    let after_source = "def _oo():\n    pass\n";
    let before_parsed = parse_outline(before_source, Language::Python).unwrap();
    let after_parsed = parse_outline(after_source, Language::Python).unwrap();
    let limits = RelationshipLimits::default();
    let mut workspace = RelationshipWorkspace::new(limits);
    workspace
        .upsert_parsed(
            "src/a.py",
            Language::Python,
            1,
            before_source,
            &before_parsed,
        )
        .unwrap();
    let update = workspace
        .upsert_active_parsed(
            "src/a.py",
            Language::Python,
            2,
            after_source,
            &after_parsed,
            RelationshipUpdateContext {
                before: Some((before_source, &before_parsed)),
                source_provider: &|_| None,
            },
        )
        .unwrap();
    assert!(update.changed);
    let snapshot = workspace.snapshot("src/a.py").unwrap();
    let declaration = &snapshot.declarations[0];
    assert_eq!(declaration.name, "_oo");
    assert_eq!(
        declaration.visibility,
        SymbolVisibility::Protected,
        "same-length declaration rename must refresh name-dependent visibility"
    );
    let mut fresh = RelationshipWorkspace::new(limits);
    fresh
        .upsert_parsed("src/a.py", Language::Python, 1, after_source, &after_parsed)
        .unwrap();
    assert_eq!(snapshot, fresh.snapshot("src/a.py").unwrap());
}

#[test]
fn dependent_check_reuses_report_for_interface_preserving_dependency_edit() {
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    workspace
        .upsert(
            "src/lib.ts",
            Language::TypeScript,
            1,
            "export function helper(x: number): number { return x + 1; }\n",
        )
        .unwrap();
    workspace
        .upsert(
            "src/consumer.ts",
            Language::TypeScript,
            1,
            "import { helper } from './lib';\nexport function run(): number { return helper(1); }\n",
        )
        .unwrap();
    let first = workspace
        .checks_cached("src/consumer.ts", CheckLimits::default())
        .unwrap();
    assert!(first.findings.is_empty(), "{first:?}");
    assert_eq!(workspace.check_cache_misses(), 1);

    // A body-only literal edit leaves the observable dependency interface
    // unchanged; dependent checks must reuse the cached report.
    workspace
        .upsert(
            "src/lib.ts",
            Language::TypeScript,
            2,
            "export function helper(x: number): number { return x + 2; }\n",
        )
        .unwrap();
    let reused = workspace
        .checks_cached("src/consumer.ts", CheckLimits::default())
        .unwrap();
    assert_eq!(first, reused);
    assert_eq!(workspace.check_cache_hits(), 1);
    assert_eq!(workspace.check_cache_misses(), 1);

    // A signature change alters the observable interface and invalidates.
    workspace
        .upsert(
            "src/lib.ts",
            Language::TypeScript,
            3,
            "export function helper(x: number, y: number): number { return x + y; }\n",
        )
        .unwrap();
    let broken = workspace
        .checks_cached("src/consumer.ts", CheckLimits::default())
        .unwrap();
    assert!(
        broken
            .findings
            .iter()
            .any(|finding| finding.name == "helper"),
        "{broken:?}"
    );
    assert_eq!(workspace.check_cache_misses(), 2);

    // Shifting a dependency declaration range changes reported target
    // locations and must also invalidate.
    workspace
        .upsert(
            "src/lib.ts",
            Language::TypeScript,
            4,
            "\nexport function helper(x: number, y: number): number { return x + y; }\n",
        )
        .unwrap();
    let shifted = workspace
        .checks_cached("src/consumer.ts", CheckLimits::default())
        .unwrap();
    assert_ne!(broken, shifted);
    assert_eq!(workspace.check_cache_misses(), 3);
}

#[test]
fn multi_file_active_relationship_patch_matches_fresh_workspace() {
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    let before = "function helper() { return 1; }\n";
    let after = "const added = 1;\nfunction helper() { return 1; }\n";
    let consumer = "function run() { return added(); }\n";
    workspace
        .upsert("src/lib.js", Language::JavaScript, 1, before)
        .unwrap();
    workspace
        .upsert("src/consumer.js", Language::JavaScript, 1, consumer)
        .unwrap();
    let before_parsed = parse_outline(before, Language::JavaScript).unwrap();
    let after_parsed = parse_outline(after, Language::JavaScript).unwrap();
    let update = workspace
        .upsert_active_parsed(
            "src/lib.js",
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
    assert!(update.changed);
    assert_eq!(update.cached_other_files, 1);
    assert!(update.cross_file_affected.iter().any(|usage| {
        usage.path == "src/consumer.js"
            && usage.name == "added"
            && usage.change_kind == RelationshipChangeKind::Added
    }));
    let mut fresh = RelationshipWorkspace::new(RelationshipLimits::default());
    fresh
        .upsert("src/lib.js", Language::JavaScript, 2, after)
        .unwrap();
    fresh
        .upsert("src/consumer.js", Language::JavaScript, 1, consumer)
        .unwrap();
    assert_eq!(
        workspace.snapshot("src/lib.js"),
        fresh.snapshot("src/lib.js")
    );
    assert_eq!(
        workspace.snapshot("src/consumer.js"),
        fresh.snapshot("src/consumer.js")
    );
}

#[test]
fn relationship_argument_types_preserve_shadowing_and_flow_sensitivity() {
    let source = r#"
let outer = 1;
function first(x) { call(x); }
function second(x) { call(x); }
function shadow(outer) { call(outer); }
function assigned(x) { x = "s"; call(x); }
"#;
    let parsed = parse_outline(source, Language::JavaScript).unwrap();
    let snapshot = relationship_snapshot(
        source,
        Language::JavaScript,
        &parsed,
        RelationshipLimits::default(),
    );
    let call_kinds: Vec<_> = snapshot
        .usages
        .iter()
        .filter(|usage| usage.name == "call")
        .map(|usage| usage.argument_literals.get(0))
        .collect();
    assert_eq!(
        call_kinds,
        vec![
            TypeKind::Unknown,
            TypeKind::Unknown,
            TypeKind::Unknown,
            TypeKind::String,
        ]
    );
}

#[test]
fn outline_line_insertion_inside_block_comment_falls_back() {
    let before_text = "/* comment\n*/\nfunction real() { return 1; }\n";
    let insert_at = before_text.find('\n').unwrap() as u32 + 1;
    let edit = Edit::new(insert_at, insert_at, "const fake = 1;\n");
    let after_text = edit.apply(before_text).unwrap();
    let before = parse_outline(before_text, Language::JavaScript).unwrap();
    let fresh = parse_outline(&after_text, Language::JavaScript).unwrap();
    assert_eq!(fresh.declarations.len(), 1);
    let reused = incremental_outline_parse(
        Language::JavaScript,
        before_text,
        &before,
        &edit,
        &after_text,
    );
    assert!(
        reused.is_none(),
        "line insertion inside a comment must not publish a declaration absent from fresh parse"
    );
}

#[test]
fn qualified_lookup_keeps_bounded_path_sorted_exact_and_fallback_results() {
    let mut index = WorkspaceIndex::new(
        WorkspaceRoot::new("qualified-bounded").unwrap(),
        IndexLimits {
            max_files: 64,
            max_declarations: 1024,
            max_retained_logical_bytes: 8 * 1024 * 1024,
            max_results: 4,
            ..IndexLimits::default()
        },
    );
    for i in 0..24 {
        index
            .upsert(
                &format!("src/f{i:02}.js"),
                Language::JavaScript,
                "function shared() {}\n",
            )
            .unwrap();
    }
    index
        .upsert(
            "src/z.js",
            Language::JavaScript,
            "class Box {\n  shared() {}\n}\n",
        )
        .unwrap();

    let exact = index.lookup_query("Box.shared");
    assert_eq!(exact.candidates.len(), 1, "{exact:?}");
    assert_eq!(exact.candidates[0].candidate.path.as_str(), "src/z.js");
    assert_eq!(
        exact.candidates[0].match_kind,
        Some(code_outline::application::QualifiedMatchKind::Exact)
    );
    assert!(!exact.truncated);

    let fallback = index.lookup_query("Other.shared");
    assert_eq!(fallback.candidates.len(), 4);
    assert!(fallback.truncated);
    assert_eq!(fallback.candidates[0].candidate.path.as_str(), "src/f00.js");
    assert!(fallback.candidates.iter().all(|candidate| {
        candidate.match_kind == Some(code_outline::application::QualifiedMatchKind::BareFallback)
    }));

    let filtered = index.lookup_query_in_path("Other.shared", Some("src/f23.js"));
    assert_eq!(filtered.candidates.len(), 1);
    assert_eq!(filtered.candidates[0].candidate.path.as_str(), "src/f23.js");
    assert!(!filtered.truncated);
}

#[test]
fn python_line_continuation_trivia_like_change_never_reuses_stale_relationship_facts() {
    let old = "x = 1 \\\n//old_name\n";
    let new = "x = 1 \\\n//new_name\n";
    let old_parsed = parse_outline(old, Language::Python).unwrap();
    let new_parsed = parse_outline(new, Language::Python).unwrap();
    let fresh = relationship_snapshot(
        new,
        Language::Python,
        &new_parsed,
        RelationshipLimits::default(),
    );
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    workspace
        .upsert_parsed("src/a.py", Language::Python, 1, old, &old_parsed)
        .unwrap();
    let update = workspace
        .upsert_active_parsed(
            "src/a.py",
            Language::Python,
            2,
            new,
            &new_parsed,
            RelationshipUpdateContext {
                before: Some((old, &old_parsed)),
                source_provider: &|_| None,
            },
        )
        .unwrap();
    assert!(update.changed);
    assert!(update.recomputed);
    assert_eq!(workspace.snapshot("src/a.py"), Some(&fresh));
    assert!(fresh.usages.iter().any(|usage| usage.name == "new_name"
        && usage.evidence != code_outline::application::RelationshipEvidence::LocalBinding));
    assert!(!fresh.usages.iter().any(|usage| usage.name == "old_name"));

    let mut compact = RelationshipIndex::new(RelationshipLimits::default());
    compact
        .index_snapshot_parsed("src/a.py", Language::Python, 1, old, &old_parsed)
        .unwrap();
    compact
        .upsert_active_parsed(
            "src/a.py",
            Language::Python,
            2,
            new,
            &new_parsed,
            RelationshipUpdateContext {
                before: Some((old, &old_parsed)),
                source_provider: &|_| None,
            },
        )
        .unwrap();
    assert!(compact.files_using_name("old_name", 8).is_empty());
    assert_eq!(
        compact.files_using_name("new_name", 8),
        vec!["src/a.py".to_owned()]
    );
}

#[test]
fn source_bound_outline_rejects_stale_supplied_artifacts() {
    use code_outline::application::SourceBoundOutline;
    let stale_source = "fn stale_name() {}\n";
    let stale_parsed = parse_outline(stale_source, Language::Rust).unwrap();
    let bound = SourceBoundOutline::new(Language::Rust, stale_source, &stale_parsed);
    let fresh_source = "fn fresh_name() {}\n";
    assert!(!bound.matches(Language::Rust, fresh_source));
    assert!(!bound.matches(Language::JavaScript, stale_source));

    let mut runtime = ApplicationRuntime::with_defaults();
    assert!(matches!(
        runtime.open_with_bound_outline(Language::Rust, fresh_source, bound),
        Err(code_outline::application::ApplicationError::SourceBindingMismatch)
    ));
    assert_eq!(runtime.stats().open_documents, 0);

    let fresh_parsed = parse_outline(fresh_source, Language::Rust).unwrap();
    let fresh_bound = SourceBoundOutline::new(Language::Rust, fresh_source, &fresh_parsed);
    let opened = runtime
        .open_with_bound_outline(Language::Rust, fresh_source, fresh_bound)
        .unwrap();
    let declarations = runtime
        .declarations(opened.document_id, opened.revision)
        .unwrap();
    assert!(
        declarations
            .iter()
            .any(|declaration| declaration.name == "fresh_name")
    );

    let mut workspace = WorkspaceIndex::with_defaults(WorkspaceRoot::new("bound").unwrap());
    assert!(matches!(
        workspace.upsert_bound_parsed("src/a.rs", Language::Rust, fresh_source, bound),
        Err(code_outline::application::WorkspaceError::SourceMismatch)
    ));
    assert_eq!(workspace.stats().registered_files, 0);
    workspace
        .upsert_bound_parsed("src/a.rs", Language::Rust, fresh_source, fresh_bound)
        .unwrap();
    assert_eq!(workspace.lookup("fresh_name").candidates.len(), 1);
    assert!(workspace.lookup("stale_name").candidates.is_empty());

    let mut relationships = RelationshipWorkspace::new(RelationshipLimits::default());
    assert!(matches!(
        relationships.upsert_bound_parsed("src/a.rs", Language::Rust, 1, fresh_source, bound),
        Err(code_outline::application::RelationshipError::ParseFailure)
    ));
    assert_eq!(relationships.file_count(), 0);
    relationships
        .upsert_bound_parsed("src/a.rs", Language::Rust, 1, fresh_source, fresh_bound)
        .unwrap();
    assert!(relationships.matches_source("src/a.rs", fresh_source));
}

#[test]
fn diagnostics_only_runtime_preserves_declarations_diagnostics_and_queries() {
    use code_outline::application::ApplicationRuntime;
    use code_outline::engine::query::{Pattern, SyntaxQuery};
    let mut runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let source = "export function add(a, b) { return a + b; }\n";
    let snapshot = runtime.open(Language::JavaScript, source).unwrap();
    assert_eq!(snapshot.status, AppParseStatus::Complete);
    assert_eq!(runtime.stats().estimated_tree_bytes, 0);
    assert!(runtime.stats().estimated_lex_bytes > 0);
    let declarations = runtime
        .declarations(snapshot.document_id, snapshot.revision)
        .unwrap();
    assert!(
        declarations
            .iter()
            .any(|declaration| declaration.name == "add")
    );
    let query = SyntaxQuery::single(
        Pattern::node(javascript::FUNCTION_DECLARATION).with_capture("function"),
    );
    let captures = runtime
        .query(snapshot.document_id, snapshot.revision, &query)
        .unwrap();
    assert!(captures.iter().any(|capture| capture.name == "function"));
    let edit = Edit::new(
        source.find("add").unwrap() as u32,
        source.find("add").unwrap() as u32 + 3,
        "sum",
    );
    let updated = runtime
        .apply_edit(snapshot.document_id, snapshot.revision, edit)
        .unwrap();
    assert_eq!(updated.revision.0, 2);
    assert_eq!(updated.status, AppParseStatus::Complete);
    let declarations = runtime
        .declarations(updated.document_id, updated.revision)
        .unwrap();
    assert!(
        declarations
            .iter()
            .any(|declaration| declaration.name == "sum")
    );
    let broken = runtime
        .apply_edit(
            updated.document_id,
            updated.revision,
            Edit::new(0, 0, "function broken( {\n"),
        )
        .unwrap();
    assert_ne!(broken.status, AppParseStatus::Complete);
    assert!(!broken.diagnostics.is_empty());
}

#[test]
fn scale_relationship_index_declaration_rename_reuses_active_snapshot() {
    let before = "export function old_name(a) { return a + 1; }\nconst value = old_name(1);\n";
    let after = "export function new_name(a) { return a + 1; }\nconst value = old_name(1);\n";
    let third = "export function newer_me(a) { return a + 1; }\nconst value = old_name(1);\n";
    let before_parsed = parse_outline(before, Language::JavaScript).unwrap();
    let after_parsed = parse_outline(after, Language::JavaScript).unwrap();
    let third_parsed = parse_outline(third, Language::JavaScript).unwrap();
    let limits = RelationshipLimits::default();
    let mut index = RelationshipIndex::new(limits);
    index
        .index_snapshot_parsed("src/a.js", Language::JavaScript, 1, before, &before_parsed)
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
    assert_eq!(update.revision, 2);
    assert!(update.delta.changes.iter().any(|change| {
        change.kind == RelationshipChangeKind::Renamed
            && change.name == "old_name"
            && change.new_name.as_deref() == Some("new_name")
    }));
    let mut fresh = RelationshipIndex::new(limits);
    fresh
        .index_snapshot_parsed("src/a.js", Language::JavaScript, 2, after, &after_parsed)
        .unwrap();
    for name in ["old_name", "new_name", "value"] {
        assert_eq!(
            index.files_using_name(name, 8),
            fresh.files_using_name(name, 8),
            "{name} membership mismatch after first rename"
        );
    }
    let update = index
        .upsert_active_parsed(
            "src/a.js",
            Language::JavaScript,
            3,
            third,
            &third_parsed,
            RelationshipUpdateContext {
                before: Some((after, &after_parsed)),
                source_provider: &|_| None,
            },
        )
        .unwrap();
    assert_eq!(update.revision, 3);
    assert!(update.delta.changes.iter().any(|change| {
        change.kind == RelationshipChangeKind::Renamed
            && change.name == "new_name"
            && change.new_name.as_deref() == Some("newer_me")
    }));
    let mut fresh_third = RelationshipIndex::new(limits);
    fresh_third
        .index_snapshot_parsed("src/a.js", Language::JavaScript, 3, third, &third_parsed)
        .unwrap();
    for name in ["old_name", "new_name", "newer_me", "value"] {
        assert_eq!(
            index.files_using_name(name, 8),
            fresh_third.files_using_name(name, 8),
            "{name} membership mismatch after second rename"
        );
    }
}

#[test]
fn local_declaration_slice_reuse_matches_fresh_outline() {
    let cases = [
        (
            Language::JavaScript,
            "export function alpha(a) { return a + 1; }\nconst beta = alpha(1);\n",
            "alpha",
            "gamma",
        ),
        (
            Language::Python,
            "def alpha(a):\n    return a + 1\n\nbeta = alpha(1)\n",
            "alpha",
            "gamma",
        ),
        (
            Language::Rust,
            "pub fn alpha(a: i32) -> i32 { a + 1 }\nfn beta() { let x = 1; }\n",
            "alpha",
            "gamma",
        ),
        (
            Language::C,
            "int alpha(int a) { return a + 1; }\nint beta(void) { return 2; }\n",
            "alpha",
            "gamma",
        ),
    ];
    for (language, source, old_name, new_name) in cases {
        assert_eq!(old_name.len(), new_name.len());
        let before = parse_outline(source, language).unwrap();
        let start = source.find(old_name).unwrap() as u32;
        let edit = Edit::new(start, start + old_name.len() as u32, new_name);
        let after = edit.apply(source).unwrap();
        let fresh = parse_outline(&after, language).unwrap();
        let reused = incremental_outline_parse(language, source, &before, &edit, &after)
            .expect("local declaration slice should be certified");
        assert_eq!(reused, fresh, "slice reuse mismatch for {language:?}");
    }
}

#[test]
fn local_declaration_slice_never_publishes_stale_keyword_changes() {
    let cases = [
        (
            Language::JavaScript,
            "function foo() { return 1; }\nconst value = foo();\n",
            "foo",
            "for",
        ),
        (Language::Rust, "union X { x: u32 }\n", "union", "uniox"),
        (
            Language::Python,
            "def foo():\n    return 1\n\nvalue = foo()\n",
            "foo",
            "for",
        ),
    ];
    for (language, source, old_name, new_name) in cases {
        let before = parse_outline(source, language).unwrap();
        let start = source.find(old_name).unwrap() as u32;
        let edit = Edit::new(start, start + old_name.len() as u32, new_name);
        let after = edit.apply(source).unwrap();
        let fresh = parse_outline(&after, language).unwrap();
        if let Some(reused) = incremental_outline_parse(language, source, &before, &edit, &after) {
            assert_eq!(
                reused, fresh,
                "stale reuse for {language:?} {old_name}->{new_name}"
            );
        }
    }
}

#[test]
fn runtime_shared_source_open_reuses_allocation_and_tracks_revision() {
    use std::sync::Arc;
    for mut runtime in [
        ApplicationRuntime::with_defaults(),
        ApplicationRuntime::diagnostics_only(RuntimeLimits::default()),
    ] {
        let source: Arc<str> = Arc::from("function shared() { return 1; }\n");
        let opened = runtime
            .open_shared(Language::JavaScript, Arc::clone(&source))
            .unwrap();
        let borrowed = runtime.source(opened.document_id, opened.revision).unwrap();
        assert!(Arc::ptr_eq(&source, &borrowed));
        let edit = Edit::new(
            source.find("shared").unwrap() as u32,
            source.find("shared").unwrap() as u32 + 6,
            "renamed",
        );
        let updated = runtime
            .apply_edit(opened.document_id, opened.revision, edit)
            .unwrap();
        assert_eq!(updated.revision.0, 2);
        let new_source = runtime
            .source(updated.document_id, updated.revision)
            .unwrap();
        assert_eq!(new_source.as_ref(), "function renamed() { return 1; }\n");
        assert!(matches!(
            runtime.source(updated.document_id, opened.revision),
            Err(code_outline::application::ApplicationError::StaleRevision { .. })
        ));
    }
}

#[cfg(not(feature = "grammar-dev"))]
#[test]
fn outline_runtime_shares_parsed_artifacts_without_deep_clone() {
    use std::sync::Arc;
    let source = "fn shared_name(x: u32) -> u32 { x + 1 }\n";
    let parsed = Arc::new(parse_outline(source, Language::Rust).unwrap());
    let mut runtime = ApplicationRuntime::with_defaults();
    let opened = runtime
        .open_with_bound_parsed_shared(Language::Rust, Arc::from(source), Arc::clone(&parsed))
        .unwrap();
    let artifact = runtime
        .outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("outline backend artifact");
    assert!(Arc::ptr_eq(&parsed, &artifact));
    let edited = "fn changed_name(x: u32) -> u32 { x + 1 }\n";
    let start = source.find("shared_name").unwrap() as u32;
    let edit = Edit::new(start, start + "shared_name".len() as u32, "changed_name");
    let next_parsed = Arc::new(parse_outline(edited, Language::Rust).unwrap());
    let updated = runtime
        .apply_edit_with_parsed_shared(
            opened.document_id,
            opened.revision,
            edit,
            Arc::clone(&next_parsed),
        )
        .unwrap();
    let artifact = runtime
        .outline_artifact(updated.document_id, updated.revision)
        .unwrap()
        .expect("outline backend artifact after edit");
    assert!(Arc::ptr_eq(&next_parsed, &artifact));
}

#[test]
fn runtime_edit_adopts_shared_replacement_source_for_core_and_outline() {
    use std::sync::Arc;
    let mut runtime = ApplicationRuntime::with_defaults();

    let outline_source: Arc<str> = Arc::from("fn alpha() -> u32 { 1 }\n");
    let outline_opened = runtime
        .open_shared(Language::Rust, Arc::clone(&outline_source))
        .unwrap();
    let outline_next: Arc<str> = Arc::from("fn omega() -> u32 { 1 }\n");
    let start = outline_source.find("alpha").unwrap() as u32;
    let outline_edit = Edit::new(start, start + 5, "omega");
    let outline_updated = runtime
        .apply_edit_with_source_shared(
            outline_opened.document_id,
            outline_opened.revision,
            outline_edit.clone(),
            Arc::clone(&outline_next),
            None,
        )
        .unwrap();
    let outline_kept = runtime
        .source(outline_updated.document_id, outline_updated.revision)
        .unwrap();
    assert!(Arc::ptr_eq(&outline_kept, &outline_next));
    let outline_bad: Arc<str> = Arc::from("fn other() -> u32 { 1 }\n");
    assert!(
        runtime
            .apply_edit_with_source_shared(
                outline_updated.document_id,
                outline_updated.revision,
                outline_edit,
                outline_bad,
                None,
            )
            .is_err()
    );
    assert_eq!(
        runtime
            .source(outline_updated.document_id, outline_updated.revision)
            .unwrap()
            .as_ref(),
        outline_next.as_ref()
    );

    let core_source: Arc<str> = Arc::from("export function alpha(x) { return x + 1; }\n");
    let core_opened = runtime
        .open_shared(Language::JavaScript, Arc::clone(&core_source))
        .unwrap();
    let core_next: Arc<str> = Arc::from("export function omega(x) { return x + 1; }\n");
    let core_start = core_source.find("alpha").unwrap() as u32;
    let core_edit = Edit::new(core_start, core_start + 5, "omega");
    let core_updated = runtime
        .apply_edit_with_source_shared(
            core_opened.document_id,
            core_opened.revision,
            core_edit,
            Arc::clone(&core_next),
            None,
        )
        .unwrap();
    let core_kept = runtime
        .source(core_updated.document_id, core_updated.revision)
        .unwrap();
    assert!(Arc::ptr_eq(&core_kept, &core_next));
    assert_eq!(core_updated.revision.0, core_opened.revision.0 + 1);
}

#[test]
fn core_runtime_reuses_bound_outline_artifact_for_declarations_and_edits() {
    use std::sync::Arc;
    let source = "export function alpha(x) { return x + 1; }\n";
    let parsed = Arc::new(parse_outline(source, Language::JavaScript).unwrap());
    let mut runtime = ApplicationRuntime::with_defaults();
    let opened = runtime
        .open_with_bound_parsed_shared(Language::JavaScript, Arc::from(source), Arc::clone(&parsed))
        .unwrap();
    let artifact = runtime
        .cached_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("core bound artifact");
    assert!(Arc::ptr_eq(&parsed, &artifact));
    let declarations = runtime
        .declarations(opened.document_id, opened.revision)
        .unwrap();
    assert_eq!(declarations.len(), 1);
    assert_eq!(declarations[0].name, "alpha");

    let edited = "export function omega(x) { return x + 1; }\n";
    let next_parsed = Arc::new(parse_outline(edited, Language::JavaScript).unwrap());
    let start = source.find("alpha").unwrap() as u32;
    let updated = runtime
        .apply_edit_with_source_shared(
            opened.document_id,
            opened.revision,
            Edit::new(start, start + 5, "omega"),
            Arc::from(edited),
            Some(Arc::clone(&next_parsed)),
        )
        .unwrap();
    let artifact = runtime
        .cached_outline_artifact(updated.document_id, updated.revision)
        .unwrap()
        .expect("core edited artifact");
    assert!(Arc::ptr_eq(&next_parsed, &artifact));
    let declarations = runtime
        .declarations(updated.document_id, updated.revision)
        .unwrap();
    assert_eq!(declarations.len(), 1);
    assert_eq!(declarations[0].name, "omega");
}

#[test]
fn diagnostic_summary_retains_declaration_facts_across_incremental_edits() {
    use std::sync::Arc;
    let cases = [
        (
            Language::JavaScript,
            "export function alpha(x) { return x + 1; }\nconst value = 2;\n/** doc */\nexport class Box {\n  run(y) { return y; }\n}\n",
            vec![
                ("x + 1", "z + 1"),
                ("const value", "const extra = 3;\nconst value"),
                ("return y", "return y + 1"),
            ],
        ),
        (
            Language::TypeScript,
            "export interface Box { value: string; }\nexport type R<T> = { ok: T };\nexport function f(x: number): number { return x; }\n",
            vec![
                ("value: string", "value: number"),
                ("ok: T", "ok: T | null"),
                ("number): number", "string): string"),
            ],
        ),
        (
            Language::Python,
            "import os\n# docs\nclass Box:\n    \"\"\"doc\"\"\"\n    def run(self, x):\n        return x\nvalue = 1\n",
            vec![
                ("def run(self, x):", "def run(self, y):"),
                ("return x", "return y + 1"),
                ("value = 1", "value = 2"),
            ],
        ),
    ];
    for (language, source, substitutions) in cases {
        let mut runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
        let opened = runtime
            .open_shared_with_declaration_lowering(language, Arc::from(source))
            .unwrap();
        let (mut id, mut revision) = (opened.document_id, opened.revision);
        let mut current = source.to_owned();
        for (old, new) in substitutions {
            let start = current.find(old).unwrap();
            let start_u32 = u32::try_from(start).unwrap();
            let end_u32 = start_u32 + u32::try_from(old.len()).unwrap();
            let updated = runtime
                .apply_edit(id, revision, Edit::new(start_u32, end_u32, new))
                .unwrap();
            current.replace_range(start..start + old.len(), new);
            id = updated.document_id;
            revision = updated.revision;
        }
        let artifact = runtime
            .lower_outline_artifact(id, revision)
            .unwrap()
            .expect("retained edit facts");
        let legacy = parse_outline(&current, language).unwrap();
        let extra_variables = usize::from(language == Language::Python);
        let actual_names: Vec<_> = artifact
            .declarations
            .iter()
            .filter_map(|declaration| declaration.name.text(&current))
            .collect();
        let legacy_names: Vec<_> = legacy
            .declarations
            .iter()
            .filter_map(|declaration| {
                current.get(declaration.name.start() as usize..declaration.name.end() as usize)
            })
            .collect();
        let expected_structural_members = usize::from(language == Language::TypeScript);
        assert_eq!(
            artifact.declarations.len(),
            legacy.declarations.len() + extra_variables + expected_structural_members,
            "language {language:?}; lowered: {actual_names:?}; legacy: {legacy_names:?}"
        );
        assert_eq!(artifact.diagnostics, legacy.diagnostics);
        assert_eq!(
            artifact.documentation_fragments,
            legacy.documentation_fragments
        );
        let mut unmatched: Vec<_> = artifact.declarations.iter().collect();
        for expected in &legacy.declarations {
            let index = unmatched
                .iter()
                .position(|lowered| {
                    lowered.kind == expected.kind
                        && lowered.name == expected.name
                        && lowered.range == expected.range
                })
                .expect("every legacy declaration remains in Core facts");
            let lowered = unmatched.remove(index);
            assert_eq!(lowered.kind, expected.kind);
            assert_eq!(lowered.name, expected.name);
            assert_eq!(lowered.range, expected.range);
            assert_eq!(lowered.signature, expected.signature);
            assert_eq!(
                scope_owner_name(&artifact.declarations, &current, lowered.parent_scope),
                scope_owner_name(&legacy.declarations, &current, expected.parent_scope)
            );
            assert_eq!(
                scope_owner_name(&artifact.declarations, &current, lowered.own_scope),
                scope_owner_name(&legacy.declarations, &current, expected.own_scope)
            );
            assert_eq!(lowered.documentation, expected.documentation);
        }
        if extra_variables == 1 {
            let variable = unmatched.pop().unwrap();
            assert_eq!(variable.range.text(&current), Some("value = 2"));
            assert_eq!(variable.parent_scope, None);
        }
        if expected_structural_members == 1 {
            let member = unmatched.pop().unwrap();
            assert_eq!(member.name.text(&current), Some("ok"));
            assert!(
                member
                    .range
                    .text(&current)
                    .unwrap()
                    .contains("ok: T | null")
            );
        }
        assert!(unmatched.is_empty());
    }
}

#[test]
fn core_runtime_lowers_declarations_from_retained_tree_and_falls_back_when_needed() {
    let cases = [
        (
            Language::JavaScript,
            "/** box docs */\nexport class Box {\n  /** run docs */\n  run(x) { return x; }\n}\nconst value = 1;\n",
        ),
        (
            Language::TypeScript,
            "/** interface docs */\nexport interface Box {\n  value: string;\n}\nexport enum State { Idle, Ready = 2 }\nexport const value: number = 1;\n",
        ),
        (
            Language::Python,
            "import os\n# docs\nclass Box:\n    \"\"\"doc\"\"\"\n    def run(self, x):\n        return x\nvalue = 1\n",
        ),
    ];
    for (language, source) in cases {
        let legacy = parse_outline(source, language).unwrap();
        let extra_variables = usize::from(language == Language::Python);
        let mut runtime = ApplicationRuntime::with_defaults();
        let opened = runtime.open(language, source).unwrap();
        let declarations = runtime
            .declarations(opened.document_id, opened.revision)
            .unwrap();
        assert_eq!(
            declarations.len(),
            legacy.declarations.len() + extra_variables
        );
        let artifact = runtime
            .cached_outline_artifact(opened.document_id, opened.revision)
            .unwrap()
            .expect("tree-lowered outline artifact");
        assert_eq!(
            artifact.declarations.len(),
            legacy.declarations.len() + extra_variables
        );
        for (lowered, expected) in artifact
            .declarations
            .iter()
            .take(legacy.declarations.len())
            .zip(&legacy.declarations)
        {
            assert_eq!(lowered.kind, expected.kind);
            assert_eq!(lowered.name, expected.name);
            assert_eq!(lowered.range, expected.range);
            assert_eq!(lowered.signature, expected.signature);
            assert_eq!(lowered.parent_scope, expected.parent_scope);
            assert_eq!(lowered.own_scope, expected.own_scope);
            assert_eq!(lowered.documentation, expected.documentation);
        }
        if extra_variables == 1 {
            let variable = artifact.declarations.last().unwrap();
            assert_eq!(variable.range.text(source), Some("value = 1"));
            assert_eq!(variable.parent_scope, None);
        }
    }

    let source = "export class Box {\n  run(x) { return x; }\n}\n";
    let mut runtime = ApplicationRuntime::with_defaults();
    let opened = runtime.open(Language::JavaScript, source).unwrap();
    let start = source.find("Box").unwrap() as u32;
    let updated = runtime
        .apply_edit(
            opened.document_id,
            opened.revision,
            Edit::new(start, start + 3, "Crate"),
        )
        .unwrap();
    let declarations = runtime
        .declarations(updated.document_id, updated.revision)
        .unwrap();
    assert_eq!(declarations.len(), 2);
    assert_eq!(declarations[0].name, "Crate");
    let edited = source.replace("Box", "Crate");
    let legacy = parse_outline(&edited, Language::JavaScript).unwrap();
    let artifact = runtime
        .cached_outline_artifact(updated.document_id, updated.revision)
        .unwrap()
        .expect("edited tree-lowered artifact");
    assert_eq!(artifact.declarations.len(), legacy.declarations.len());
    for (lowered, expected) in artifact.declarations.iter().zip(&legacy.declarations) {
        assert_eq!(lowered.kind, expected.kind);
        assert_eq!(lowered.name, expected.name);
        assert_eq!(lowered.range, expected.range);
        assert_eq!(lowered.signature, expected.signature);
        assert_eq!(lowered.parent_scope, expected.parent_scope);
        assert_eq!(lowered.own_scope, expected.own_scope);
    }

    let fallback = "module.exports = async () => { const x = 1; return x; };\n";
    let legacy = parse_outline(fallback, Language::JavaScript).unwrap();
    let mut runtime = ApplicationRuntime::with_defaults();
    let opened = runtime.open(Language::JavaScript, fallback).unwrap();
    let declarations = runtime
        .declarations(opened.document_id, opened.revision)
        .unwrap();
    assert_eq!(declarations.len(), legacy.declarations.len());
    assert_eq!(declarations[0].name, "exports = async");
    let artifact = runtime
        .cached_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("fallback legacy artifact");
    assert_eq!(artifact.declarations.len(), legacy.declarations.len());
    for (lowered, expected) in artifact.declarations.iter().zip(&legacy.declarations) {
        assert_eq!(lowered.kind, expected.kind);
        assert_eq!(lowered.name, expected.name);
        assert_eq!(lowered.range, expected.range);
        assert_eq!(lowered.signature, expected.signature);
        assert_eq!(lowered.parent_scope, expected.parent_scope);
        assert_eq!(lowered.own_scope, expected.own_scope);
    }
}

#[test]
fn python_core_declaration_lowering_matches_legacy_and_rejects_header_comment_quirk() {
    use std::sync::Arc;
    let source = "import os\n@dec\nasync def foo(a: int, b=1) -> str:\n    \"\"\"doc\"\"\"\n    x = 1\n    return str(a+b)\n\n# Bar docs\n# second line\nclass Bar(Base):\n    def m(self):\n        pass\n\nif x:\n    def nested():\n        pass\n";
    let legacy = parse_outline(source, Language::Python).unwrap();
    let mut runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = runtime
        .open_shared_with_declaration_lowering(Language::Python, Arc::from(source))
        .unwrap();
    let lowered = runtime
        .lower_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("python lowering facts");
    assert_eq!(lowered.declarations.len(), legacy.declarations.len());
    for (lowered_decl, legacy_decl) in lowered.declarations.iter().zip(&legacy.declarations) {
        assert_eq!(lowered_decl.kind, legacy_decl.kind);
        assert_eq!(lowered_decl.name, legacy_decl.name);
        assert_eq!(lowered_decl.range, legacy_decl.range);
        assert_eq!(lowered_decl.signature, legacy_decl.signature);
        assert_eq!(
            lowered_decl.parent_scope.map(|scope| scope.index()),
            legacy_decl.parent_scope.map(|scope| scope.index())
        );
        assert_eq!(
            lowered_decl.own_scope.map(|scope| scope.index()),
            legacy_decl.own_scope.map(|scope| scope.index())
        );
        assert_eq!(lowered_decl.documentation, legacy_decl.documentation);
    }

    let quirky =
        "class Task(Base):  # trailing header comment\n    def run(self):\n        return 1\n";
    let mut runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = runtime
        .open_shared_with_declaration_lowering(Language::Python, Arc::from(quirky))
        .unwrap();
    assert!(
        runtime
            .lower_outline_artifact(opened.document_id, opened.revision)
            .unwrap()
            .is_none()
    );
}

#[test]
fn javascript_core_declaration_lowering_matches_legacy_and_falls_back_for_unsupported() {
    use std::sync::Arc;
    let source = "export function alpha(x) { return x + 1; }\nconst value = alpha(1);\nconst { a, b: c, nested: { d } } = obj;\nlet p = 1, q = 2;\nexport const load = async (path) => path;\nconst [x, y] = arr;\nconst factory = function (seed) { return seed + 1; };\n/** box docs */\nclass Box {\n  /** ctor docs */\n  constructor(x) { this.x = x; }\n  static usage = [\n    'a',\n    'b',\n  ]\n  #count = 0 // inline docs\n  run(y) { return y; }\n}\nmodule.exports = Box;\n";
    let legacy = parse_outline(source, Language::JavaScript).unwrap();
    let mut runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = runtime
        .open_shared_with_declaration_lowering(Language::JavaScript, Arc::from(source))
        .unwrap();
    let lowered = runtime
        .lower_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("javascript lowering facts");
    let lowered_names: Vec<_> = lowered
        .declarations
        .iter()
        .filter_map(|declaration| declaration.name.text(source))
        .collect();
    let legacy_names: Vec<_> = legacy
        .declarations
        .iter()
        .filter_map(|declaration| {
            source.get(declaration.name.start() as usize..declaration.name.end() as usize)
        })
        .collect();
    assert_eq!(
        lowered.declarations.len(),
        legacy.declarations.len(),
        "lowered: {lowered_names:?}; legacy: {legacy_names:?}"
    );
    for (lowered_decl, legacy_decl) in lowered.declarations.iter().zip(&legacy.declarations) {
        assert_eq!(lowered_decl.kind, legacy_decl.kind);
        assert_eq!(lowered_decl.name, legacy_decl.name);
        assert_eq!(lowered_decl.range, legacy_decl.range);
        assert_eq!(lowered_decl.signature, legacy_decl.signature);
        assert_eq!(
            scope_owner_name(&lowered.declarations, source, lowered_decl.parent_scope),
            scope_owner_name(&legacy.declarations, source, legacy_decl.parent_scope)
        );
        assert_eq!(
            scope_owner_name(&lowered.declarations, source, lowered_decl.own_scope),
            scope_owner_name(&legacy.declarations, source, legacy_decl.own_scope)
        );
        assert_eq!(lowered_decl.documentation, legacy_decl.documentation);
    }

    let typescript = "/** box docs */\nexport interface Box<T> extends Base {\n  /** value docs */\n  readonly value: T;\n  method(x: T): void;\n  [key: string]: unknown;\n}\nexport type Result<T> = { ok: true; value: T };\nexport enum State { Idle, Loading = 2 }\nexport class Repo {\n  /** ctor docs */\n  constructor(name) { this.name = name; }\n  run(x) { return x; }\n}\n/** ambient docs */\nexport declare class Ambient {\n  type: string;\n}\n";
    let legacy = parse_outline(typescript, Language::TypeScript).unwrap();
    let mut runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = runtime
        .open_shared_with_declaration_lowering(Language::TypeScript, Arc::from(typescript))
        .unwrap();
    let lowered = runtime
        .lower_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("typescript lowering facts");
    let lowered_names: Vec<_> = lowered
        .declarations
        .iter()
        .filter_map(|declaration| declaration.name.text(typescript))
        .collect();
    let legacy_names: Vec<_> = legacy
        .declarations
        .iter()
        .filter_map(|declaration| {
            typescript.get(declaration.name.start() as usize..declaration.name.end() as usize)
        })
        .collect();
    let mut unmatched: Vec<_> = lowered.declarations.iter().collect();
    for legacy_decl in &legacy.declarations {
        let index = unmatched
            .iter()
            .position(|lowered_decl| {
                lowered_decl.kind == legacy_decl.kind
                    && lowered_decl.name == legacy_decl.name
                    && lowered_decl.range == legacy_decl.range
            })
            .expect("every legacy declaration remains in Core facts");
        let lowered_decl = unmatched.remove(index);
        assert_eq!(lowered_decl.kind, legacy_decl.kind);
        assert_eq!(lowered_decl.name, legacy_decl.name);
        assert_eq!(lowered_decl.range, legacy_decl.range);
        assert_eq!(lowered_decl.signature, legacy_decl.signature);
        assert_eq!(
            scope_owner_name(&lowered.declarations, typescript, lowered_decl.parent_scope),
            scope_owner_name(&legacy.declarations, typescript, legacy_decl.parent_scope)
        );
        assert_eq!(
            scope_owner_name(&lowered.declarations, typescript, lowered_decl.own_scope),
            scope_owner_name(&legacy.declarations, typescript, legacy_decl.own_scope)
        );
        assert_eq!(lowered_decl.documentation, legacy_decl.documentation);
    }
    let mut additional_member_names: Vec<_> = unmatched
        .iter()
        .filter_map(|declaration| declaration.name.text(typescript))
        .collect();
    additional_member_names.sort_unstable();
    assert_eq!(
        additional_member_names,
        ["ok", "value"],
        "lowered: {lowered_names:?}; legacy: {legacy_names:?}"
    );
    assert!(unmatched.iter().any(|declaration| {
        declaration.name.text(typescript) == Some("ok")
            && declaration
                .range
                .text(typescript)
                .unwrap()
                .contains("ok: true")
    }));
    assert!(unmatched.iter().any(|declaration| {
        declaration.name.text(typescript) == Some("value")
            && declaration
                .range
                .text(typescript)
                .unwrap()
                .contains("value: T")
    }));

    let unsupported = "module.exports = async () => { const x = 1; return x; };\n";
    let mut runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = runtime
        .open_shared_with_declaration_lowering(Language::JavaScript, Arc::from(unsupported))
        .unwrap();
    assert!(
        runtime
            .lower_outline_artifact(opened.document_id, opened.revision)
            .unwrap()
            .is_none()
    );
    let module_chain = "module.exports = first\nmodule.exports.second = second\n";
    let mut runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = runtime
        .open_shared_with_declaration_lowering(Language::JavaScript, Arc::from(module_chain))
        .unwrap();
    assert!(
        runtime
            .lower_outline_artifact(opened.document_id, opened.revision)
            .unwrap()
            .is_none()
    );
}

#[test]
fn summary_lowering_preserves_declaration_facts_across_lower_and_edit() {
    use std::sync::Arc;
    let source = "export function alpha(x) { return x + 1; }\nconst value = 2;\n";
    let mut runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = runtime
        .open_shared_with_declaration_lowering(Language::JavaScript, Arc::from(source))
        .unwrap();
    let first = runtime
        .lower_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("initial lowered artifact");
    assert!(
        first
            .declarations
            .iter()
            .filter_map(|declaration| declaration.name.text(source))
            .any(|name| name == "alpha")
    );
    let start = source.find("alpha").unwrap() as u32;
    let updated = runtime
        .apply_edit(
            opened.document_id,
            opened.revision,
            Edit::new(start, start + 5, "omega"),
        )
        .unwrap();
    let second = runtime
        .lower_outline_artifact(updated.document_id, updated.revision)
        .unwrap()
        .expect("facts survive first lowering across edit");
    let current = source.replace("alpha", "omega");
    let mut second_names: Vec<String> = second
        .declarations
        .iter()
        .filter_map(|declaration| declaration.name.text(&current).map(str::to_owned))
        .collect();
    second_names.sort();
    assert_eq!(second_names, vec!["omega".to_owned(), "value".to_owned()]);
}

#[test]
fn relationship_coverage_preserves_explicit_artifact_uncertainty() {
    let source = "export function alpha() { return 1; }\n";
    let mut parsed = parse_outline(source, Language::JavaScript).unwrap();
    parsed.coverage_uncertain = true;
    let snapshot = relationship_snapshot(
        source,
        Language::JavaScript,
        &parsed,
        RelationshipLimits::default(),
    );
    assert!(snapshot.coverage.parse_uncertain);
    assert!(snapshot.coverage.truncated());
}

#[cfg(feature = "grammar-dev")]
#[test]
fn runtime_lowers_generated_and_mixed_artifacts_across_edits() {
    use std::sync::Arc;
    let cases = [
        (
            Language::CSharp,
            "class A { int F() { return 1; } }\n",
            "F",
            "G",
        ),
        (
            Language::Vue,
            "<template><div /></template>\n<script>\nexport function alpha(x) { return x; }\n</script>\n",
            "alpha",
            "omega",
        ),
    ];
    for (language, source, anchor, replacement) in cases {
        let mut runtime = ApplicationRuntime::with_defaults();
        let opened = runtime
            .open_shared(language, Arc::from(source))
            .expect("open generated/mixed");
        let first = runtime
            .lower_outline_artifact(opened.document_id, opened.revision)
            .expect("lower call")
            .expect("initial generated/mixed artifact");
        assert!(
            first
                .declarations
                .iter()
                .filter_map(|declaration| declaration.name.text(source))
                .any(|name| name == anchor),
            "{language:?}: missing {anchor}"
        );
        let start = source.find(anchor).unwrap() as u32;
        let updated = runtime
            .apply_edit(
                opened.document_id,
                opened.revision,
                Edit::new(start, start + anchor.len() as u32, replacement),
            )
            .unwrap();
        let edited = source.replace(anchor, replacement);
        let second = runtime
            .lower_outline_artifact(updated.document_id, updated.revision)
            .expect("lower after edit")
            .expect("edited generated/mixed artifact");
        assert!(
            second
                .declarations
                .iter()
                .filter_map(|declaration| declaration.name.text(&edited))
                .any(|name| name == replacement),
            "{language:?}: missing {replacement}"
        );
    }
}

#[test]
fn recovered_core_document_does_not_publish_cached_lowered_artifact() {
    use std::sync::Arc;
    let source = "export function alpha() { return 1; }\n@@@\n";
    let mut runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = runtime
        .open_shared_with_declaration_lowering(Language::JavaScript, Arc::from(source))
        .unwrap();
    assert_ne!(opened.status, AppParseStatus::Complete);
    assert!(
        runtime
            .lower_outline_artifact(opened.document_id, opened.revision)
            .unwrap()
            .is_none()
    );
    let start = source.find("@@@").unwrap() as u32;
    let updated = runtime
        .apply_edit(
            opened.document_id,
            opened.revision,
            Edit::new(start, start + 3, ""),
        )
        .unwrap();
    assert_eq!(updated.status, AppParseStatus::Complete);
    assert!(
        runtime
            .lower_outline_artifact(updated.document_id, updated.revision)
            .unwrap()
            .is_some()
    );
}
