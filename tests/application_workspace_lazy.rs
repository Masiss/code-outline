#![cfg(feature = "application")]

use code_outline::application::{
    FileRevision, IndexLimits, IndexOutcome, SourceBackedWorkspaceIndex, SourceBoundOutline,
    VerifiedSource, WorkspaceError, WorkspaceIndex, WorkspaceRoot,
};
use code_outline::{Language, parse_outline};
use std::path::Path;

fn fixtures(root: &Path) {
    let _ = std::fs::remove_dir_all(root);
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(
        root.join("src/Box.java"),
        "public class Box {\n  public int shared() { return 1; }\n  public int uniqueA() { return 2; }\n}\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src/Other.java"),
        "public class Other {\n  public int shared() { return 3; }\n}\n",
    )
    .unwrap();
    std::fs::write(
        root.join("src/app.js"),
        "export function shared(x) { return x; }\nexport class Widget { run() { return shared(1); } }\n",
    )
    .unwrap();
    std::fs::write(root.join("src/lib.rs"), "pub fn shared() -> i32 { 1 }\n").unwrap();
}

#[test]
fn source_backed_index_matches_workspace_index_and_rejects_stale_sources() {
    let root_path = std::env::temp_dir().join(format!(
        "code-outline-workspace-lazy-{}",
        std::process::id()
    ));
    fixtures(&root_path);
    let root_text = root_path.to_str().unwrap().to_owned();
    let root = WorkspaceRoot::new(root_text).unwrap();
    let limits = IndexLimits {
        max_files: 64,
        max_source_bytes_per_file: 1024 * 1024,
        max_declarations: 10_000,
        max_retained_logical_bytes: 16 * 1024 * 1024,
        ..IndexLimits::default()
    };
    let mut eager = WorkspaceIndex::new(root.clone(), limits);
    let mut lazy = SourceBackedWorkspaceIndex::new_filesystem(&root, limits, 1024 * 1024);
    let entries = [
        ("src/Box.java", Language::Java),
        ("src/Other.java", Language::Java),
        ("src/app.js", Language::JavaScript),
        ("src/lib.rs", Language::Rust),
    ];
    for (path, language) in entries {
        let source = std::fs::read_to_string(root_path.join(path)).unwrap();
        let parsed = parse_outline(&source, language).unwrap();
        eager
            .upsert_parsed(path, language, &source, &parsed)
            .unwrap();
        lazy.upsert_parsed(path, language, &source, &parsed)
            .unwrap();
    }
    lazy.finalize();

    for query in [
        "shared",
        "Box.shared",
        "Other.shared",
        "Missing.shared",
        "Widget.run",
        "Box.uniqueA",
    ] {
        let expected = eager.lookup_query_in_path(query, None);
        let actual = lazy.lookup_query_in_path(query, None).unwrap();
        assert_eq!(actual.candidates, expected.candidates, "query {query}");
        assert_eq!(actual.truncated, expected.truncated, "query {query}");
        assert_eq!(actual.qualified, expected.qualified, "query {query}");
        assert_eq!(actual.syntax_issue, expected.syntax_issue, "query {query}");
    }
    let expected = eager.lookup_query_in_path("shared", Some("src/Box.java"));
    let actual = lazy
        .lookup_query_in_path("shared", Some("src/Box.java"))
        .unwrap();
    assert_eq!(actual.candidates, expected.candidates);
    for (query, path) in [
        ("shared", "src/Box.java"),
        ("Widget.run", "src/app.js"),
        ("shared", "src/lib.rs"),
    ] {
        let source = std::fs::read_to_string(root_path.join(path)).unwrap();
        let lazy_candidate = lazy
            .lookup_query_in_path(query, None)
            .unwrap()
            .candidates
            .into_iter()
            .find(|entry| entry.candidate.path.as_str() == path)
            .unwrap()
            .candidate;
        let eager_candidate = eager
            .lookup_query_in_path(query, None)
            .candidates
            .into_iter()
            .find(|entry| entry.candidate.path.as_str() == path)
            .unwrap()
            .candidate;
        assert_eq!(
            lazy.context(&lazy_candidate, &source).unwrap(),
            eager.context(&eager_candidate, &source).unwrap(),
            "context {query} {path}"
        );
    }

    // A verified cached parse can be reused without another outline parse.
    let box_source = std::fs::read_to_string(root_path.join("src/Box.java")).unwrap();
    assert!(
        lazy.cached_parsed_verified("src/Box.java", VerifiedSource::new(&box_source))
            .is_some()
    );
    assert!(
        lazy.cached_parsed_verified("src/Box.java", VerifiedSource::new("different"))
            .is_none()
    );

    // Mutating disk content invalidates the source-backed candidate read.
    std::fs::write(
        root_path.join("src/lib.rs"),
        "pub fn changed() -> i32 { 2 }\n",
    )
    .unwrap();
    assert_eq!(
        lazy.lookup_query_in_path("shared", None),
        Err(WorkspaceError::SourceMismatch)
    );

    // Updating through the lazy index restores parity with an eager update.
    let changed = std::fs::read_to_string(root_path.join("src/lib.rs")).unwrap();
    let parsed = parse_outline(&changed, Language::Rust).unwrap();
    lazy.upsert_parsed("src/lib.rs", Language::Rust, &changed, &parsed)
        .unwrap();
    let mut eager_updated = WorkspaceIndex::new(root, limits);
    for (path, language) in entries {
        let source = std::fs::read_to_string(root_path.join(path)).unwrap();
        let parsed = parse_outline(&source, language).unwrap();
        eager_updated
            .upsert_parsed(path, language, &source, &parsed)
            .unwrap();
    }
    let expected = eager_updated.lookup_query_in_path("shared", None);
    let actual = lazy.lookup_query_in_path("shared", None).unwrap();
    assert_eq!(actual.candidates, expected.candidates);
    assert!(lazy.remove("src/lib.rs"));
    assert_eq!(lazy.file_count(), 3);
    let _ = std::fs::remove_dir_all(root_path);
}

#[test]
fn lazy_index_seeded_parsed_is_reused_by_identity_and_cache_is_bounded() {
    use std::sync::Arc;
    let root_path = std::env::temp_dir().join(format!(
        "code-outline-workspace-lazy-seed-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root_path);
    std::fs::create_dir_all(root_path.join("src")).unwrap();
    let source_text = "export function seeded(x) { return x; }\n";
    std::fs::write(root_path.join("src/seed.js"), source_text).unwrap();
    let root_text = root_path.to_str().unwrap().to_owned();
    let root = WorkspaceRoot::new(root_text).unwrap();
    let limits = IndexLimits {
        max_files: 16,
        max_source_bytes_per_file: 1024 * 1024,
        max_declarations: 10_000,
        max_retained_logical_bytes: 16 * 1024 * 1024,
        ..IndexLimits::default()
    };
    let source: Arc<str> = Arc::from(source_text);
    let parsed = Arc::new(parse_outline(&source, Language::JavaScript).unwrap());
    let cache_limit = 2048;
    let mut lazy = SourceBackedWorkspaceIndex::new_filesystem(&root, limits, cache_limit);
    lazy.upsert_parsed_verified(
        "src/seed.js",
        Language::JavaScript,
        VerifiedSource::new(&source),
        &parsed,
    )
    .unwrap();
    lazy.seed_parsed_verified(
        "src/seed.js",
        Language::JavaScript,
        VerifiedSource::new(&source),
        Arc::clone(&source),
        Arc::clone(&parsed),
    )
    .unwrap();
    let cached = lazy
        .cached_parsed_verified("src/seed.js", VerifiedSource::new(&source))
        .expect("seeded parse");
    assert!(Arc::ptr_eq(&cached, &parsed));
    assert!(lazy.cache_bytes() <= cache_limit);
    assert!(
        lazy.seed_parsed_verified(
            "src/seed.js",
            Language::JavaScript,
            VerifiedSource::new("different"),
            Arc::clone(&source),
            Arc::clone(&parsed),
        )
        .is_err()
    );
    assert!(
        lazy.seed_parsed_verified(
            "src/missing.js",
            Language::JavaScript,
            VerifiedSource::new(&source),
            Arc::clone(&source),
            Arc::clone(&parsed),
        )
        .is_err()
    );

    // Replacing an existing cache entry must not leak its byte accounting.
    let changed = "export function changed(x) { return x + 1; }\n";
    let changed_arc: Arc<str> = Arc::from(changed);
    let changed_parsed = Arc::new(parse_outline(changed, Language::JavaScript).unwrap());
    lazy.upsert_parsed_verified(
        "src/seed.js",
        Language::JavaScript,
        VerifiedSource::new(&changed_arc),
        &changed_parsed,
    )
    .unwrap();
    lazy.seed_parsed_verified(
        "src/seed.js",
        Language::JavaScript,
        VerifiedSource::new(&changed_arc),
        Arc::clone(&changed_arc),
        Arc::clone(&changed_parsed),
    )
    .unwrap();
    let cached = lazy
        .cached_parsed_verified("src/seed.js", VerifiedSource::new(&changed_arc))
        .expect("replaced parse");
    assert!(Arc::ptr_eq(&cached, &changed_parsed));
    for iteration in 0..20 {
        let source =
            format!("export function changed_{iteration}(x) {{ return x + {iteration}; }}\n");
        let source_arc: Arc<str> = Arc::from(source.into_boxed_str());
        let parsed = Arc::new(parse_outline(&source_arc, Language::JavaScript).unwrap());
        lazy.upsert_parsed_verified(
            "src/seed.js",
            Language::JavaScript,
            VerifiedSource::new(&source_arc),
            &parsed,
        )
        .unwrap();
        lazy.seed_parsed_verified(
            "src/seed.js",
            Language::JavaScript,
            VerifiedSource::new(&source_arc),
            Arc::clone(&source_arc),
            parsed,
        )
        .unwrap();
        assert!(lazy.cache_bytes() <= cache_limit);
    }
    assert!(lazy.cache_bytes() <= 1024);
    let _ = std::fs::remove_dir_all(root_path);
}

#[test]
fn lazy_index_incrementally_updates_unchanged_name_sets_and_falls_back_on_renames() {
    let root_path = std::env::temp_dir().join(format!(
        "code-outline-workspace-lazy-incremental-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root_path);
    std::fs::create_dir_all(root_path.join("src")).unwrap();
    let before = "export function f(x) { return x + 1; }\n";
    std::fs::write(root_path.join("src/app.js"), before).unwrap();
    let root = WorkspaceRoot::new(root_path.to_str().unwrap().to_owned()).unwrap();
    let limits = IndexLimits {
        max_files: 16,
        max_source_bytes_per_file: 1024 * 1024,
        max_declarations: 10_000,
        max_retained_logical_bytes: 16 * 1024 * 1024,
        ..IndexLimits::default()
    };
    let mut lazy = SourceBackedWorkspaceIndex::new_filesystem(&root, limits, 1024 * 1024);
    let before_parsed = parse_outline(before, Language::JavaScript).unwrap();
    lazy.upsert_parsed("src/app.js", Language::JavaScript, before, &before_parsed)
        .unwrap();
    lazy.finalize();

    let after = "export function f(x) { return x + 2; }\n";
    std::fs::write(root_path.join("src/app.js"), after).unwrap();
    let after_parsed = parse_outline(after, Language::JavaScript).unwrap();
    let outcome = lazy
        .upsert_bound_parsed_incremental_verified(
            "src/app.js",
            Language::JavaScript,
            VerifiedSource::new(after),
            SourceBoundOutline::from_verified(
                Language::JavaScript,
                VerifiedSource::new(after),
                &after_parsed,
            ),
            before,
            &before_parsed,
        )
        .unwrap()
        .expect("same-name body edit should update incrementally");
    assert_eq!(
        outcome,
        IndexOutcome::Indexed {
            revision: FileRevision(2),
            declarations: 1,
        }
    );
    let lookup = lazy.lookup_query_in_path("f", None).unwrap();
    assert_eq!(lookup.candidates.len(), 1);
    assert_eq!(
        lookup.candidates[0].candidate.file_revision,
        FileRevision(2)
    );
    let candidate = lookup.candidates[0].candidate.clone();
    assert_eq!(
        lazy.context(&candidate, after).unwrap().signature_excerpt,
        "export function f(x)"
    );
    assert_eq!(
        lazy.context(&candidate, before),
        Err(WorkspaceError::SourceMismatch)
    );
    let renamed = "export function g(x) { return x + 2; }\n";
    std::fs::write(root_path.join("src/app.js"), renamed).unwrap();
    let renamed_parsed = parse_outline(renamed, Language::JavaScript).unwrap();
    assert_eq!(
        lazy.upsert_bound_parsed_incremental_verified(
            "src/app.js",
            Language::JavaScript,
            VerifiedSource::new(renamed),
            SourceBoundOutline::from_verified(
                Language::JavaScript,
                VerifiedSource::new(renamed),
                &renamed_parsed
            ),
            after,
            &after_parsed,
        )
        .unwrap(),
        None
    );
    let outcome = lazy
        .upsert_bound_parsed_verified(
            "src/app.js",
            Language::JavaScript,
            VerifiedSource::new(renamed),
            SourceBoundOutline::from_verified(
                Language::JavaScript,
                VerifiedSource::new(renamed),
                &renamed_parsed,
            ),
        )
        .unwrap();
    assert_eq!(
        outcome,
        IndexOutcome::Indexed {
            revision: FileRevision(3),
            declarations: 1,
        }
    );
    assert!(
        lazy.lookup_query_in_path("f", None)
            .unwrap()
            .candidates
            .is_empty()
    );
    assert_eq!(
        lazy.lookup_query_in_path("g", None)
            .unwrap()
            .candidates
            .len(),
        1
    );
    let _ = std::fs::remove_dir_all(root_path);
}
