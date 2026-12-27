#![cfg(feature = "application")]

use code_outline::application::{
    IndexLimits, SourceBackedWorkspaceIndex, VerifiedSource, WorkspaceError, WorkspaceIndex,
    WorkspaceRoot,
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
