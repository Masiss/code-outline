#![cfg(feature = "grammar-dev")]

//! Owner-approved bounded Gate F package loader tests: versioned data package,
//! explicit root discovery, validation/fault isolation, parse/recover/edit/query/
//! facts, runtime routing, budget errors and updated package data in-process.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::facts::declaration_facts_from_tree;
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::grammar::research::e1_models::{
    JS_GRAMMAR_SOURCE, JS_PACKAGE_SOURCE, RUST_GRAMMAR_SOURCE, RUST_PACKAGE_SOURCE,
};
use code_outline::engine::package_loader::{
    PACKAGE_FORMAT_VERSION, PackageLoadLimits, PackageRegistry,
};
use code_outline::engine::query_text::QueryLimits;
use code_outline::engine::session::{DiagnosticSession, IncrementalSession};
use code_outline::engine::source::Edit;

static NEXT_DIR: AtomicU64 = AtomicU64::new(1);

fn temp_root(label: &str) -> PathBuf {
    let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let root = std::env::temp_dir().join(format!(
        "code-outline-package-loader-{label}-{}-{id}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

#[allow(clippy::too_many_arguments)]
fn write_package(
    root: &Path,
    directory: &str,
    id: &str,
    name: &str,
    base: &str,
    grammar: &str,
    package: &str,
    queries: Option<&str>,
) {
    let dir = root.join(directory);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("package.meta"),
        format!(
            "format = {PACKAGE_FORMAT_VERSION}\ndata-version = 1\nid = {id}\nname = {name}\nbase = {base}\n"
        ),
    )
    .unwrap();
    std::fs::write(dir.join("grammar.gr"), grammar).unwrap();
    std::fs::write(dir.join("package.pkg"), package).unwrap();
    if let Some(queries) = queries {
        std::fs::write(dir.join("queries.txt"), queries).unwrap();
    }
}

fn rust_package_source(id: &str, name: &str) -> String {
    RUST_PACKAGE_SOURCE
        .replace("package-id rust-generated", &format!("package-id {id}"))
        .replace(
            "package-name Rust subset (generated)",
            &format!("package-name {name}"),
        )
}

#[test]
fn bounded_package_loader_parses_recovers_edits_queries_and_facts() {
    let root = temp_root("rust");
    write_package(
        &root,
        "rust-policy",
        "out-of-tree-rust",
        "Out-of-tree Rust package",
        "rust-generated",
        RUST_GRAMMAR_SOURCE,
        &rust_package_source("out-of-tree-rust", "Out-of-tree Rust package"),
        Some("functions\t(function_item) @fn\n"),
    );
    let packages = PackageRegistry::discover(&root);
    assert!(packages.errors().is_empty(), "{:?}", packages.errors());
    assert_eq!(packages.packages().len(), 1);
    let entry = packages
        .find("out-of-tree-rust")
        .expect("discovered package");
    assert_eq!(entry.format_version(), PACKAGE_FORMAT_VERSION);
    assert_eq!(entry.data_version(), 1);
    assert_eq!(entry.base_id(), "rust-generated");
    assert_eq!(entry.queries().len(), 1);
    assert_eq!(entry.queries()[0].name(), "functions");
    assert!(!entry.is_compiled(), "unused package must not build tables");
    let frontend_addresses = std::thread::scope(|scope| {
        let handles = (0..8)
            .map(|_| {
                scope.spawn(|| {
                    let frontend = entry.frontend().expect("compile package frontend");
                    std::ptr::from_ref(frontend) as *const () as usize
                })
            })
            .collect::<Vec<_>>();
        handles
            .into_iter()
            .map(|handle| handle.join().expect("frontend compilation thread"))
            .collect::<Vec<_>>()
    });
    assert!(
        frontend_addresses
            .iter()
            .all(|address| *address == frontend_addresses[0]),
        "concurrent frontend requests must share one compiled package"
    );
    let frontend = entry.frontend().expect("compile package frontend");
    assert!(entry.is_compiled());
    assert_eq!(frontend.spec().id, "out-of-tree-rust");

    let source = "pub fn helper(x: i32) -> i32 { x + 1 }\n";
    let parsed = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("package parse");
    assert_eq!(parsed.status, ParseStatus::Complete);
    parsed.tree.validate_lossless(source).unwrap();
    parsed.tree.validate_schema(frontend.spec()).unwrap();
    let facts = declaration_facts_from_tree(frontend, source, &parsed.tree)
        .expect("package declaration facts");
    assert!(
        facts.iter().any(|fact| {
            source.get(fact.name.start as usize..fact.name.end as usize) == Some("helper")
        }),
        "{facts:?}"
    );
    let captures = entry.queries()[0]
        .compiled()
        .execute(&parsed.tree, source, None, QueryLimits::default())
        .expect("package query");
    assert!(captures.iter().any(|capture| capture.name == "fn"));

    let diagnostic = DiagnosticSession::open_shared_collecting_declarations(
        frontend,
        ParsePlan::FullSyntax,
        std::sync::Arc::from(source),
        ParseLimits::default(),
    )
    .expect("package diagnostic runtime open");
    assert_eq!(diagnostic.status(), ParseStatus::Complete);
    assert!(
        diagnostic
            .declaration_facts()
            .expect("package runtime facts")
            .iter()
            .any(|fact| {
                source.get(fact.name.start as usize..fact.name.end as usize) == Some("helper")
            })
    );

    let before = source.to_owned();
    let after = source.replace("helper", "assist");
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        before.clone(),
        ParseLimits::default(),
    )
    .expect("open package session");
    let start = before.find("helper").unwrap() as u32;
    let updated = session
        .apply_edit(Edit::new(start, start + 6, "assist"))
        .expect("package edit");
    let fresh = parse(
        frontend,
        &after,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh package parse");
    assert_eq!(updated.tree.structural_dump(), fresh.tree.structural_dump());
    assert_eq!(updated.status, ParseStatus::Complete);
    let captures = entry.queries()[0]
        .compiled()
        .execute(&updated.tree, &after, None, QueryLimits::default())
        .expect("edited query");
    assert!(captures.iter().any(|capture| capture.name == "fn"));
    let facts =
        declaration_facts_from_tree(frontend, &after, &updated.tree).expect("edited package facts");
    assert!(facts.iter().any(|fact| {
        after.get(fact.name.start as usize..fact.name.end as usize) == Some("assist")
    }));

    let malformed = "pub fn broken( {\n";
    let recovered = parse(
        frontend,
        malformed,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("recovered package parse");
    assert_ne!(recovered.status, ParseStatus::Complete);
    assert!(!recovered.diagnostics.is_empty());
    recovered.tree.validate_lossless(malformed).unwrap();
    recovered.tree.validate_schema(frontend.spec()).unwrap();
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn package_loader_fault_isolation_budgets_reload_and_policy_packages() {
    let root = temp_root("isolation");
    write_package(
        &root,
        "valid-rust",
        "out-of-tree-rust",
        "Out-of-tree Rust package",
        "rust-generated",
        RUST_GRAMMAR_SOURCE,
        &rust_package_source("out-of-tree-rust", "Out-of-tree Rust package"),
        Some("functions\t(function_item) @fn\n"),
    );
    let mut policy = rust_package_source("out-of-tree-rust-policy", "Rust strict recovery policy");
    policy = policy.replace("recovery general-insertion true\n", "");
    write_package(
        &root,
        "policy-rust",
        "out-of-tree-rust-policy",
        "Rust strict recovery policy",
        "rust-generated",
        RUST_GRAMMAR_SOURCE,
        &policy,
        None,
    );
    write_package(
        &root,
        "query-rust",
        "out-of-tree-query",
        "Out-of-tree query package",
        "rust-generated",
        RUST_GRAMMAR_SOURCE,
        &rust_package_source("out-of-tree-query", "Out-of-tree query package"),
        Some("modules\t(mod_item) @module\n"),
    );
    let unused_root = root.join("unused");
    std::fs::create_dir_all(&unused_root).unwrap();
    write_package(
        &root,
        "unused",
        "out-of-tree-unused",
        "Unused package",
        "rust-generated",
        RUST_GRAMMAR_SOURCE,
        &rust_package_source("out-of-tree-unused", "Unused package"),
        None,
    );
    let bad_format = root.join("bad-format");
    std::fs::create_dir_all(&bad_format).unwrap();
    std::fs::write(
        bad_format.join("package.meta"),
        "format = 999\nid = bad\nname = Bad\nbase = rust-generated\ndata-version = 1\n",
    )
    .unwrap();
    let bad_grammar = root.join("bad-grammar");
    std::fs::create_dir_all(&bad_grammar).unwrap();
    std::fs::write(
        bad_grammar.join("package.meta"),
        "format = 1\ndata-version = 1\nid = bad-grammar\nname = Bad grammar\nbase = rust-generated\n",
    )
    .unwrap();
    std::fs::write(bad_grammar.join("grammar.gr"), "grammar broken version 1\n").unwrap();
    std::fs::write(bad_grammar.join("package.pkg"), "package-id bad-grammar\n").unwrap();
    let bad_manifest = root.join("bad-manifest");
    std::fs::create_dir_all(&bad_manifest).unwrap();
    std::fs::write(
        bad_manifest.join("package.meta"),
        "format = 1\ndata-version = 1\nid = bad-manifest\nname = Bad manifest\nbase = rust-generated\n",
    )
    .unwrap();
    std::fs::write(bad_manifest.join("grammar.gr"), RUST_GRAMMAR_SOURCE).unwrap();
    std::fs::write(
        bad_manifest.join("package.pkg"),
        rust_package_source("bad-manifest", "Bad manifest")
            .replace("entry program", "entry missing_entry"),
    )
    .unwrap();

    let packages = PackageRegistry::discover(&root);
    let ids: Vec<&str> = packages.packages().iter().map(|entry| entry.id()).collect();
    assert_eq!(
        ids,
        vec![
            "out-of-tree-query",
            "out-of-tree-rust",
            "out-of-tree-rust-policy",
            "out-of-tree-unused"
        ],
        "{:?}",
        packages.errors()
    );
    assert_eq!(packages.errors().len(), 3, "{:?}", packages.errors());
    assert!(packages.errors().iter().any(|error| {
        error
            .message
            .contains("unsupported package format version 999")
    }));
    assert!(
        packages
            .errors()
            .iter()
            .any(|error| error.message.contains("grammar"))
    );

    let rust_entry = packages.find("out-of-tree-rust").unwrap();
    let rust_frontend = rust_entry.frontend().unwrap();
    let source = "pub fn run(a: i32) -> i32 { a + 1 }\n";
    let rust_parsed = parse(
        rust_frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("rust package parse");
    assert_eq!(rust_parsed.status, ParseStatus::Complete);
    rust_parsed.tree.validate_lossless(source).unwrap();
    rust_parsed
        .tree
        .validate_schema(rust_frontend.spec())
        .unwrap();
    let captures = rust_entry.queries()[0]
        .compiled()
        .execute(&rust_parsed.tree, source, None, QueryLimits::default())
        .expect("rust package query");
    assert!(captures.iter().any(|capture| capture.name == "fn"));
    let query_entry = packages.find("out-of-tree-query").unwrap();
    let query_source = "pub mod nested {}\n";
    let query_parsed = parse(
        query_entry.frontend().unwrap(),
        query_source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("query package parse");
    assert!(
        query_entry.queries()[0]
            .compiled()
            .execute(
                &query_parsed.tree,
                query_source,
                None,
                QueryLimits::default()
            )
            .expect("query package query")
            .iter()
            .any(|capture| capture.name == "module")
    );
    assert!(!query_entry.is_compiled() || query_entry.frontend().is_ok());

    let policy_entry = packages.find("out-of-tree-rust-policy").unwrap();
    assert_ne!(policy_entry.spec().id, rust_entry.spec().id);
    let malformed = "pub fn broken( {\n";
    let recovered = parse(
        policy_entry.frontend().unwrap(),
        malformed,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("policy package recovery parse");
    assert_ne!(recovered.status, ParseStatus::Complete);
    assert!(!recovered.diagnostics.is_empty());
    recovered.tree.validate_lossless(malformed).unwrap();

    let unused = packages.find("out-of-tree-unused").unwrap();
    assert!(!unused.is_compiled(), "unused package must stay uncompiled");

    // Explicit budget rejection and deterministic package metadata validation.
    let limited = PackageRegistry::discover_with_limits(
        &root,
        PackageLoadLimits {
            max_grammar_bytes: 32,
            ..PackageLoadLimits::default()
        },
    );
    assert!(
        limited
            .errors()
            .iter()
            .any(|error| error.message.contains("exceeds limit 32"))
    );
    let package_limited = PackageRegistry::discover_with_limits(
        &root,
        PackageLoadLimits {
            max_packages: 1,
            ..PackageLoadLimits::default()
        },
    );
    assert!(
        package_limited
            .errors()
            .iter()
            .any(|error| error.message == "package limit 1 exceeded"),
        "overflow must be reported after a bounded number of packages"
    );
    assert!(
        package_limited.errors().len() <= 2,
        "package validation errors and overflow must stay bounded"
    );

    // Accept updated package data in the same engine binary (new discovery).
    std::fs::write(
        root.join("valid-rust/package.meta"),
        "format = 1\ndata-version = 2\nid = out-of-tree-rust\nname = Updated Rust package\nbase = rust-generated\n",
    )
    .unwrap();
    std::fs::write(
        root.join("valid-rust/package.pkg"),
        rust_package_source("out-of-tree-rust", "Updated Rust package"),
    )
    .unwrap();
    let reloaded = PackageRegistry::discover(&root);
    let updated = reloaded.find("out-of-tree-rust").unwrap();
    assert_eq!(updated.data_version(), 2);
    assert_eq!(updated.name(), "Updated Rust package");
    assert_eq!(updated.spec().name, "Updated Rust package");
    let reparsed = parse(
        updated.frontend().unwrap(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("updated package parse");
    assert_eq!(reparsed.status, ParseStatus::Complete);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn package_loader_owns_discovered_schema_and_policy_metadata() {
    let root = temp_root("javascript-meta");
    let package = JS_PACKAGE_SOURCE
        .replace(
            "package-id javascript-generated",
            "package-id out-of-tree-js",
        )
        .replace(
            "package-name JavaScript generated subset",
            "package-name Out-of-tree JavaScript package",
        );
    write_package(
        &root,
        "js-policy",
        "out-of-tree-js",
        "Out-of-tree JavaScript package",
        "javascript",
        JS_GRAMMAR_SOURCE,
        &package,
        None,
    );
    let packages = PackageRegistry::discover(&root);
    assert!(packages.errors().is_empty(), "{:?}", packages.errors());
    let entry = packages.find("out-of-tree-js").expect("package entry");
    assert!(matches!(entry.spec().id, std::borrow::Cow::Owned(_)));
    assert_eq!(entry.spec().id, "out-of-tree-js");
    assert_eq!(entry.spec().name, "Out-of-tree JavaScript package");
    assert!(matches!(
        entry.spec().node_kinds,
        std::borrow::Cow::Owned(_)
    ));
    let generated = entry
        .spec()
        .node_kinds
        .iter()
        .find(|kind| kind.name == "generated_statements")
        .expect("package-declared extra node kind");
    assert!(matches!(generated.name, std::borrow::Cow::Owned(_)));
    assert!(
        entry
            .spec()
            .unsupported
            .iter()
            .any(|item| item == "generated_subset_grammar_only")
    );
    assert!(!entry.is_compiled(), "metadata discovery stays lazy");
    let _ = std::fs::remove_dir_all(root);
}
