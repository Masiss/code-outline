#![cfg(feature = "application")]

use code_outline::Language;
use code_outline::application::{
    CheckLimits, CheckTarget, RelationshipIndex, RelationshipLimits, RelationshipUpdateContext,
    RelationshipWorkspace, check_file, import_resolves_to,
};
use code_outline::parse_outline;

#[test]
fn compact_path_index_matches_full_workspace_scan_for_all_resolution_rules() {
    let limits = RelationshipLimits {
        max_workspace_files: 256,
        max_retained_bytes: 16 * 1024 * 1024,
        ..RelationshipLimits::default()
    };
    let files: &[(Language, &str)] = &[
        (Language::JavaScript, "src/app/main.js"),
        (Language::JavaScript, "src/app/util.js"),
        (Language::JavaScript, "src/app/dir/index.js"),
        (Language::TypeScript, "src/shared/helper.ts"),
        (Language::JavaScript, "src/app/util.test.js"),
        (Language::Python, "src/py/pkg/__init__.py"),
        (Language::Python, "src/py/pkg/mod.py"),
        (Language::Python, "src/py/pkg/sub/helper.py"),
        (Language::Python, "src/py/pkg/sub/app.py"),
        (Language::Rust, "src/rs/src/lib.rs"),
        (Language::Rust, "src/rs/src/util.rs"),
        (Language::Rust, "src/rs/src/foo/mod.rs"),
        (Language::Go, "src/go/pkg/a.go"),
        (Language::Go, "src/go/pkg/util.go"),
        (Language::Java, "src/java/com/example/Foo.java"),
        (Language::Java, "src/java/com/example/Bar.java"),
        (Language::CSharp, "src/cs/App/Foo.cs"),
        (Language::C, "include/foo.h"),
        (Language::C, "src/local.h"),
        (Language::C, "src/app.c"),
        (Language::Cpp, "include/bar.hpp"),
        (Language::Cpp, "src/cpp/app.cpp"),
    ];
    let mut index = RelationshipIndex::new(limits);
    for (language, path) in files {
        index
            .index_snapshot(path, *language, 1, "// fixture\n")
            .unwrap();
    }
    let contracts: &[(Language, &str, &[&str])] = &[
        (
            Language::JavaScript,
            "src/app/main.js",
            &[
                "./util.js",
                "./util",
                "./dir",
                "./dir/index",
                "../shared/helper",
                "shared/helper",
                "/src/app/util",
                "./util.test.js",
            ],
        ),
        (
            Language::Python,
            "src/py/pkg/sub/app.py",
            &[".", ".mod", ".mod.foo", "pkg", "pkg.mod", "pkg.sub.helper"],
        ),
        (
            Language::Rust,
            "src/rs/src/consumer.rs",
            &[
                "crate::util",
                "crate::foo",
                "crate",
                "util::Thing",
                "foo::bar",
            ],
        ),
        (
            Language::Go,
            "src/go/cmd/main.go",
            &["example.com/x/pkg", "pkg"],
        ),
        (
            Language::Java,
            "src/java/com/example/Use.java",
            &["com.example.Foo", "example.Bar", "Foo"],
        ),
        (Language::CSharp, "src/cs/App/Use.cs", &["App.Foo", "Foo"]),
        (
            Language::C,
            "src/app.c",
            &["foo.h", "local.h", "sys/foo.h", "../include/foo.h"],
        ),
        (
            Language::Cpp,
            "src/cpp/app.cpp",
            &["bar.hpp", "include/bar.hpp"],
        ),
    ];
    for (_, consumer, specifiers) in contracts {
        for specifier in *specifiers {
            let consumer_language = consumer_language(files, consumer);
            let mut expected: Vec<(String, Language)> = index
                .paths()
                .filter(|(path, candidate_language)| {
                    *path != *consumer
                        && compatible(consumer_language, *candidate_language)
                        && import_resolves_to(consumer, specifier, consumer_language, path)
                })
                .map(|(path, language)| (path.to_owned(), language))
                .collect();
            expected.sort_by(|left, right| left.0.cmp(&right.0));
            let actual = index.resolve_import_targets(consumer, consumer_language, specifier);
            assert_eq!(
                actual, expected,
                "consumer={consumer} language={consumer_language:?} specifier={specifier:?}"
            );
        }
    }
}

fn consumer_language(files: &[(Language, &str)], path: &str) -> Language {
    files
        .iter()
        .find(|(_, candidate)| *candidate == path)
        .map(|(language, _)| *language)
        .unwrap_or(Language::JavaScript)
}

fn compatible(left: Language, right: Language) -> bool {
    let js = |language: Language| {
        matches!(
            language,
            Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
        )
    };
    left == right
        || (js(left) && js(right))
        || matches!(
            (left, right),
            (Language::C, Language::Cpp) | (Language::Cpp, Language::C)
        )
}

fn check_key(report: &code_outline::application::CheckReport) -> Vec<(String, String)> {
    let mut findings: Vec<(String, String)> = report
        .findings
        .iter()
        .map(|finding| (format!("{:?}", finding.kind), finding.name.clone()))
        .collect();
    findings.sort();
    findings
}

#[test]
fn bounded_workspace_scoped_checks_match_full_target_baseline() {
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits {
        max_workspace_files: 64,
        ..RelationshipLimits::default()
    });
    let files: &[(Language, &str, &str)] = &[
        (
            Language::TypeScript,
            "src/js/lib.ts",
            "export function helper(x: number): number { return x; }\nexport class Base { run(x: number): number { return x; } }\n",
        ),
        (
            Language::TypeScript,
            "src/js/mid.ts",
            "export { helper } from './lib';\n",
        ),
        (
            Language::TypeScript,
            "src/js/near.ts",
            "export function nearby(x: number): number { return x; }\n",
        ),
        (
            Language::TypeScript,
            "src/js/consumer.ts",
            "import { helper as h } from './mid';\nimport { Base } from './lib';\nexport function run(base: Base): number { return h(\"s\") + nearby(1) + base.run(1); }\n",
        ),
        (
            Language::Python,
            "src/py/pkg/__init__.py",
            "from .mod import helper\n",
        ),
        (
            Language::Python,
            "src/py/pkg/mod.py",
            "def helper(x: int) -> int:\n    return x\n",
        ),
        (
            Language::Python,
            "src/py/app.py",
            "from pkg.mod import helper\nfrom pkg import helper as h2\ndef run():\n    return helper(\"s\") + h2(1)\n",
        ),
        (
            Language::Rust,
            "src/rs/src/lib.rs",
            "pub mod util;\npub fn helper(x: i32) -> i32 { x }\n",
        ),
        (
            Language::Rust,
            "src/rs/src/util.rs",
            "pub fn tool(x: i32) -> i32 { x }\n",
        ),
        (
            Language::Rust,
            "src/rs/src/app.rs",
            "use crate::util::tool;\nfn run() { tool(1); }\n",
        ),
        (
            Language::Java,
            "src/java/com/example/Foo.java",
            "package com.example; public class Foo { public int m(int x) { return x; } }\n",
        ),
        (
            Language::Java,
            "src/java/com/example/Use.java",
            "package com.example; import com.example.Foo; public class Use { int run() { Foo f = new Foo(); return f.m(); } }\n",
        ),
        (Language::C, "include/foo.h", "int helper(int x);\n"),
        (
            Language::C,
            "src/app.c",
            "#include \"foo.h\"\nint run(void) { return helper(\"s\"); }\n",
        ),
        (
            Language::Go,
            "src/go/pkg/a.go",
            "package pkg\nfunc Helper(x int) int { return x }\n",
        ),
        (
            Language::Go,
            "src/go/cmd/main.go",
            "package main\nimport \"example.com/x/pkg\"\nfunc run() { pkg.Helper(\"s\") }\n",
        ),
    ];
    for (language, path, source) in files {
        workspace.upsert(path, *language, 1, source).unwrap();
    }
    let paths: Vec<&str> = files.iter().map(|(_, path, _)| *path).collect();
    for (_, path, _) in files {
        let snapshot = workspace.snapshot(path).unwrap();
        let some_targets: Vec<CheckTarget<'_>> = files
            .iter()
            .filter(|(_, other, _)| other != path)
            .map(|(language, other, _)| CheckTarget {
                path: other,
                language: *language,
                snapshot: workspace.snapshot(other).unwrap(),
            })
            .collect();
        let baseline = check_file(
            path,
            consumer_language(
                files
                    .iter()
                    .map(|(l, p, _)| (*l, *p))
                    .collect::<Vec<_>>()
                    .as_slice(),
                path,
            ),
            snapshot,
            &some_targets,
            CheckLimits::default(),
        );
        let scoped = workspace.checks(path, CheckLimits::default()).unwrap();
        assert_eq!(
            check_key(&baseline),
            check_key(&scoped),
            "path={path}; baseline={:?}; scoped={:?}",
            baseline.findings,
            scoped.findings
        );
        assert_eq!(baseline.coverage_uncertain, scoped.coverage_uncertain);
        let _ = paths;
    }
}

#[test]
fn incremental_check_cache_tracks_dependency_and_directory_changes() {
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    workspace
        .upsert(
            "src/lib.ts",
            Language::TypeScript,
            1,
            "export function helper(x: number): number { return x; }\n",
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
    workspace
        .upsert(
            "src/near.ts",
            Language::TypeScript,
            1,
            "export function nearby(): number { return 1; }\n",
        )
        .unwrap();
    let first = workspace
        .checks_cached("src/consumer.ts", CheckLimits::default())
        .unwrap();
    assert!(first.findings.is_empty());
    assert_eq!(workspace.check_cache_misses(), 1);
    let second = workspace
        .checks_cached("src/consumer.ts", CheckLimits::default())
        .unwrap();
    assert_eq!(first, second);
    assert_eq!(workspace.check_cache_hits(), 1);
    // Unrelated directory/file changes do not change the consumer's scope key.
    workspace
        .upsert(
            "other/unrelated.ts",
            Language::TypeScript,
            1,
            "export function elsewhere(): number { return 1; }\n",
        )
        .unwrap();
    let third = workspace
        .checks_cached("src/consumer.ts", CheckLimits::default())
        .unwrap();
    assert_eq!(first, third);
    assert_eq!(workspace.check_cache_hits(), 2);
    // A same-directory export changes the directory fingerprint (MissingImport
    // discovery), invalidating the cached report even with unchanged deps.
    workspace
        .upsert(
            "src/near.ts",
            Language::TypeScript,
            1,
            "export function nearby_renamed(): number { return 2; }\n",
        )
        .unwrap();
    let _ = workspace
        .checks_cached("src/consumer.ts", CheckLimits::default())
        .unwrap();
    assert_eq!(workspace.check_cache_misses(), 2);
    // Editing the dependency invalidates and updates the report.
    workspace
        .upsert(
            "src/lib.ts",
            Language::TypeScript,
            2,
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
    assert_eq!(workspace.check_cache_misses(), 3);
    // Report limits are part of the cache signature.
    let limited = workspace
        .checks_cached("src/consumer.ts", CheckLimits { max_findings: 1 })
        .unwrap();
    assert!(limited.findings.len() <= 1);
    assert_eq!(workspace.check_cache_misses(), 4);
}

#[test]
fn incremental_index_finds_new_cross_file_alias_candidates_without_full_scan() {
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    workspace
        .upsert(
            "src/use.js",
            Language::JavaScript,
            1,
            "import { helper as h } from './a.js';\nexport function run() { return h(1); }\n",
        )
        .unwrap();
    let added = workspace
        .upsert(
            "src/a.js",
            Language::JavaScript,
            1,
            "export function helper(x) { return x; }\n",
        )
        .unwrap();
    assert!(
        added
            .cross_file_affected
            .iter()
            .any(|usage| usage.path == "src/use.js" && usage.name == "h"),
        "{:?}",
        added.cross_file_affected
    );
    let scope = workspace.resolution_scope("src/use.js").unwrap();
    assert!(scope.contains(&"src/a.js".to_owned()), "{scope:?}");
}

#[test]
fn active_workspace_recomputes_tail_trivia_and_code_edits_to_match_fresh() {
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    workspace
        .upsert(
            "src/a.ts",
            Language::TypeScript,
            1,
            "export function helper(x: number): number { return x; }\n",
        )
        .unwrap();
    let old = "export function helper(x: number): number { return x; }\n";
    let new = "export function helper(x: number): number { return x; }\n// reviewed\n";
    let old_parsed = parse_outline(old, Language::TypeScript).unwrap();
    let new_parsed = parse_outline(new, Language::TypeScript).unwrap();
    let update = workspace
        .upsert_active_parsed(
            "src/a.ts",
            Language::TypeScript,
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
    assert!(workspace.matches_source("src/a.ts", new));
    let mut fresh = RelationshipWorkspace::new(RelationshipLimits::default());
    fresh
        .upsert_parsed("src/a.ts", Language::TypeScript, 2, new, &new_parsed)
        .unwrap();
    assert_eq!(
        workspace.snapshot("src/a.ts"),
        fresh.snapshot("src/a.ts"),
        "trivia tail refresh must equal fresh extraction"
    );
    assert!(
        workspace
            .checks("src/a.ts", CheckLimits::default())
            .unwrap()
            .findings
            .is_empty()
    );
    let code_changed = "export function helper(x: number): number { return x + 1; }\n";
    let changed_parsed = parse_outline(code_changed, Language::TypeScript).unwrap();
    let update = workspace
        .upsert_active_parsed(
            "src/a.ts",
            Language::TypeScript,
            3,
            code_changed,
            &changed_parsed,
            RelationshipUpdateContext {
                before: Some((new, &new_parsed)),
                source_provider: &|_| None,
            },
        )
        .unwrap();
    assert!(update.changed && update.recomputed);
    assert!(workspace.matches_source("src/a.ts", code_changed));
}
