#![cfg(feature = "application")]

use code_outline::application::{
    CheckEvidence, CheckKind, CheckLimits, RelationshipError, RelationshipLimits,
    RelationshipWorkspace, relationship_snapshot,
};
use code_outline::{Language, parse_outline};

struct Case {
    name: &'static str,
    language: Language,
    exporter_path: &'static str,
    exporter: &'static str,
    consumer: &'static str,
    symbol: &'static str,
    typo: &'static str,
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            name: "javascript",
            language: Language::JavaScript,
            exporter_path: "src/a.js",
            exporter: "export function helper(x) { return x; }\n",
            consumer: "import { helper } from './a.js';\nexport function run() { return helper(1); }\n",
            symbol: "helper",
            typo: "helpr",
        },
        Case {
            name: "typescript",
            language: Language::TypeScript,
            exporter_path: "src/a.ts",
            exporter: "export function helper(x: number): number { return x; }\n",
            consumer: "import { helper } from './a';\nexport function run(): number { return helper(1); }\n",
            symbol: "helper",
            typo: "helpr",
        },
        Case {
            name: "python",
            language: Language::Python,
            exporter_path: "src/a.py",
            exporter: "def helper(x):\n    return x\n",
            consumer: "from .a import helper\ndef run():\n    return helper(1)\n",
            symbol: "helper",
            typo: "helpr",
        },
        Case {
            name: "rust",
            language: Language::Rust,
            exporter_path: "src/a.rs",
            exporter: "pub fn helper(x: i32) -> i32 { x }\n",
            consumer: "use crate::a::helper;\npub fn run() -> i32 { helper(1) }\n",
            symbol: "helper",
            typo: "helpr",
        },
        Case {
            name: "go",
            language: Language::Go,
            exporter_path: "src/p/a.go",
            exporter: "package p\nfunc Helper(x int) int { return x }\n",
            consumer: "package q\nimport \"example/p\"\nfunc Run() int { return p.Helper(1) }\n",
            symbol: "Helper",
            typo: "Helpr",
        },
        Case {
            name: "java",
            language: Language::Java,
            exporter_path: "src/p/A.java",
            exporter: "package p;\npublic class A { public static int helper(int x) { return x; } }\n",
            consumer: "import p.A;\nclass B { int run() { return A.helper(1); } }\n",
            symbol: "helper",
            typo: "helpr",
        },
        Case {
            name: "csharp",
            language: Language::CSharp,
            exporter_path: "src/P.cs",
            exporter: "namespace P { public class A { public static int Helper(int x) => x; } }\n",
            consumer: "using P;\nclass B { int Run() { return A.Helper(1); } }\n",
            symbol: "Helper",
            typo: "Helpr",
        },
        Case {
            name: "c",
            language: Language::C,
            exporter_path: "src/a.h",
            exporter: "int helper(int x);\n",
            consumer: "#include \"a.h\"\nint run(void) { return helper(1); }\n",
            symbol: "helper",
            typo: "helpr",
        },
        Case {
            name: "cpp",
            language: Language::Cpp,
            exporter_path: "src/a.hpp",
            exporter: "int helper(int x);\n",
            consumer: "#include \"a.hpp\"\nint run() { return helper(1); }\n",
            symbol: "helper",
            typo: "helpr",
        },
        Case {
            name: "vue",
            language: Language::Vue,
            exporter_path: "src/a.vue",
            exporter: "<script>export function helper(x) { return x; }</script>\n",
            consumer: "<script>import { helper } from './a.vue'; export function run() { return helper(1); }</script>\n",
            symbol: "helper",
            typo: "helpr",
        },
        Case {
            name: "svelte",
            language: Language::Svelte,
            exporter_path: "src/a.svelte",
            exporter: "<script>export function helper(x) { return x; }</script>\n",
            consumer: "<script>import { helper } from './a.svelte'; export function run() { return helper(1); }</script>\n",
            symbol: "helper",
            typo: "helpr",
        },
    ]
}

fn workspace(case: &Case, exporter: &str, consumer: &str) -> RelationshipWorkspace {
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    workspace
        .upsert(case.exporter_path, case.language, 1, exporter)
        .unwrap();
    workspace
        .upsert("src/b", case.language, 1, consumer)
        .unwrap();
    workspace
}

fn replace_last(source: &str, needle: &str, replacement: &str) -> String {
    let Some(index) = source.rfind(needle) else {
        return source.to_owned();
    };
    format!(
        "{}{}{}",
        &source[..index],
        replacement,
        &source[index + needle.len()..]
    )
}

fn replace_first(source: &str, needle: &str, replacement: &str) -> String {
    let Some(index) = source.find(needle) else {
        return source.to_owned();
    };
    format!(
        "{}{}{}",
        &source[..index],
        replacement,
        &source[index + needle.len()..]
    )
}

#[test]
fn live_checks_detect_usage_typos_and_missing_imports_across_eleven_languages() {
    for case in cases() {
        let mut workspace = workspace(&case, case.exporter, case.consumer);
        let clean = workspace.checks("src/b", CheckLimits::default()).unwrap();
        assert!(
            clean.findings.is_empty(),
            "{}: clean scenario produced {:?}",
            case.name,
            clean.findings
        );
        let typo_source = replace_last(case.consumer, case.symbol, case.typo);
        workspace
            .upsert("src/b", case.language, 2, &typo_source)
            .unwrap();
        let report = workspace.checks("src/b", CheckLimits::default()).unwrap();
        assert!(
            report.findings.iter().any(|finding| {
                finding.name == case.typo
                    && finding
                        .suggestion
                        .as_deref()
                        .is_some_and(|suggestion| suggestion == case.symbol)
            }),
            "{}: typo not detected in {:?}",
            case.name,
            report.findings
        );
        assert!(
            report
                .findings
                .iter()
                .all(|finding| finding.evidence != CheckEvidence::DeclarationFact
                    || finding.kind == CheckKind::DuplicateDeclaration)
        );
    }
}

#[test]
fn live_checks_detect_missing_exports_and_relative_modules() {
    for case in cases() {
        if matches!(
            case.language,
            Language::JavaScript
                | Language::TypeScript
                | Language::Python
                | Language::Rust
                | Language::Vue
                | Language::Svelte
        ) {
            let broken = replace_first(case.consumer, case.symbol, "missing_symbol");
            let workspace = workspace(&case, case.exporter, &broken);
            let report = workspace.checks("src/b", CheckLimits::default()).unwrap();
            assert!(
                report.findings.iter().any(|finding| {
                    finding.kind == CheckKind::MissingExport
                        && finding.name == "missing_symbol"
                        && finding.related_path.as_deref() == Some(case.exporter_path)
                }),
                "{}: missing export not detected in {:?}",
                case.name,
                report.findings
            );
        } else if matches!(
            case.language,
            Language::Go | Language::Java | Language::CSharp
        ) {
            let renamed = match case.language {
                Language::Java => replace_first(case.exporter, "class A", "class B"),
                Language::CSharp => replace_first(case.exporter, "namespace P", "namespace Q"),
                _ => replace_first(case.exporter, case.symbol, "assist"),
            };
            let workspace = workspace(&case, &renamed, case.consumer);
            let report = workspace.checks("src/b", CheckLimits::default()).unwrap();
            assert!(
                !report.findings.is_empty(),
                "{}: renamed export not detected",
                case.name
            );
        } else {
            let renamed = replace_first(case.exporter, case.symbol, "assist");
            let workspace = workspace(&case, &renamed, case.consumer);
            let report = workspace.checks("src/b", CheckLimits::default()).unwrap();
            assert!(
                report.findings.iter().any(|finding| {
                    finding.kind == CheckKind::MissingExport
                        && finding.name == case.symbol
                        && finding.related_path.as_deref() == Some(case.exporter_path)
                }),
                "{}: missing header symbol not detected in {:?}",
                case.name,
                report.findings
            );
        }
    }

    let module_cases = [
        (
            Language::JavaScript,
            "src/a.js",
            "import { helper } from './missing.js';\nexport function run() { return helper(1); }\n",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "import { helper } from './missing';\nexport function run() { return helper(1); }\n",
        ),
        (
            Language::Python,
            "src/a.py",
            "from .missing import helper\ndef run():\n    return helper(1)\n",
        ),
        (
            Language::Vue,
            "src/a.vue",
            "<script>import { helper } from './missing.vue'; export function run() { return helper(1); }</script>\n",
        ),
        (
            Language::Svelte,
            "src/a.svelte",
            "<script>import { helper } from './missing.svelte'; export function run() { return helper(1); }</script>\n",
        ),
        (
            Language::C,
            "src/a.c",
            "#include \"./missing.h\"\nint run(void) { return 1; }\n",
        ),
        (
            Language::Cpp,
            "src/a.cpp",
            "#include \"./missing.hpp\"\nint run() { return 1; }\n",
        ),
    ];
    for (language, path, source) in module_cases {
        let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
        workspace.upsert(path, language, 1, source).unwrap();
        let report = workspace.checks(path, CheckLimits::default()).unwrap();
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.kind == CheckKind::MissingModule && finding.uncertain),
            "{language:?}: missing module not detected in {:?}",
            report.findings
        );
    }
}

#[test]
fn live_checks_ignore_comments_dunders_builtins_and_external_imports() {
    let sources = [
        (
            Language::Rust,
            "// helper is only in a comment\npub fn run() -> i32 { 1 }\n",
        ),
        (
            Language::Go,
            "package p\n// helper is only in a comment\nfunc Run() int { return 1 }\n",
        ),
        (
            Language::Java,
            "class A {\n  // helper is only in a comment\n  int run() { return 1; }\n}\n",
        ),
        (
            Language::CSharp,
            "class A {\n  // helper is only in a comment\n  int Run() { return 1; }\n}\n",
        ),
        (
            Language::C,
            "// helper is only in a comment\nint run(void) { return 1; }\n",
        ),
        (
            Language::Cpp,
            "// helper is only in a comment\nint run() { return 1; }\n",
        ),
        (
            Language::JavaScript,
            "// helper is only in a comment\nexport function run() { return 1; }\n",
        ),
        (
            Language::TypeScript,
            "// helper is only in a comment\nexport function run(): number { return 1; }\n",
        ),
        (
            Language::Python,
            "# helper is only in a comment\ndef run():\n    return 1\n",
        ),
        (
            Language::Vue,
            "<script>// helper is only in a comment\nexport function run() { return 1; }</script>\n",
        ),
        (
            Language::Svelte,
            "<script>// helper is only in a comment\nexport function run() { return 1; }</script>\n",
        ),
    ];
    for (language, source) in sources {
        let parsed = parse_outline(source, language).unwrap();
        let snapshot =
            relationship_snapshot(source, language, &parsed, RelationshipLimits::default());
        assert!(
            !snapshot.usages.iter().any(|usage| usage.name == "helper"),
            "{language:?}: comment word became usage"
        );
        let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
        workspace
            .upsert("src/comment", language, 1, source)
            .unwrap();
        let report = workspace
            .checks("src/comment", CheckLimits::default())
            .unwrap();
        assert!(
            report.findings.is_empty(),
            "{language:?}: {:?}",
            report.findings
        );
    }

    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    workspace
        .upsert(
            "src/a.py",
            Language::Python,
            1,
            "from external_package import helper\nfrom . import submodule\ndef run():\n    return helper(1)\n",
        )
        .unwrap();
    workspace
        .upsert("src/__init__.py", Language::Python, 1, "value = 1\n")
        .unwrap();
    let report = workspace
        .checks("src/a.py", CheckLimits::default())
        .unwrap();
    assert!(report.findings.is_empty(), "{:?}", report.findings);

    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    workspace
        .upsert(
            "src/a.rs",
            Language::Rust,
            1,
            "#[cfg(all(unix))]\npub fn run() -> i32 { 1 }\n",
        )
        .unwrap();
    let report = workspace
        .checks("src/a.rs", CheckLimits::default())
        .unwrap();
    assert!(report.findings.is_empty(), "{:?}", report.findings);

    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    workspace
        .upsert(
            "src/a.py",
            Language::Python,
            1,
            "def run(obj):\n    obj.rstrip()\n    return 1\n",
        )
        .unwrap();
    let report = workspace
        .checks("src/a.py", CheckLimits::default())
        .unwrap();
    assert!(report.findings.is_empty(), "{:?}", report.findings);
}

#[test]
fn live_checks_bound_findings_and_handle_updates_and_unknown_paths() {
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    workspace
        .upsert(
            "src/a.rs",
            Language::Rust,
            1,
            "pub fn helper() {}\npub fn run() { helper(); }\n",
        )
        .unwrap();
    workspace
        .upsert(
            "src/b.rs",
            Language::Rust,
            1,
            "use crate::a::helper;\npub fn go() { helper(); }\n",
        )
        .unwrap();
    workspace
        .upsert(
            "src/c.rs",
            Language::Rust,
            1,
            "use crate::a::helper;\npub fn go2() { helper(); }\n",
        )
        .unwrap();
    workspace
        .upsert(
            "src/a.rs",
            Language::Rust,
            2,
            "pub fn assist() {}\npub fn run() { assist(); }\n",
        )
        .unwrap();
    let limited = workspace
        .checks("src/b.rs", CheckLimits { max_findings: 1 })
        .unwrap();
    assert!(limited.findings.len() <= 1);
    assert_eq!(
        workspace.checks("missing.rs", CheckLimits::default()),
        Err(RelationshipError::InvalidPath)
    );
    let report = workspace
        .checks("src/b.rs", CheckLimits::default())
        .unwrap();
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.kind == CheckKind::MissingExport)
    );
    assert!(!report.findings.is_empty());
    let clean = workspace
        .checks("src/a.rs", CheckLimits::default())
        .unwrap();
    assert!(clean.findings.is_empty(), "{:?}", clean.findings);
}

#[test]
fn live_checks_skip_missing_export_when_target_coverage_is_uncertain() {
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    workspace
        .upsert(
            "src/a.js",
            Language::JavaScript,
            1,
            "export function helper() { return ;;;\n",
        )
        .unwrap();
    workspace
        .upsert(
            "src/b.js",
            Language::JavaScript,
            1,
            "import { helper } from './a.js';\nexport function run() { return helper(); }\n",
        )
        .unwrap();
    let report = workspace
        .checks("src/b.js", CheckLimits::default())
        .unwrap();
    assert!(report.coverage_uncertain);
    assert!(
        !report
            .findings
            .iter()
            .any(|finding| finding.kind == CheckKind::MissingExport)
    );
}

#[test]
fn live_checks_detect_rust_and_javascript_duplicate_declarations() {
    let mut rust = RelationshipWorkspace::new(RelationshipLimits::default());
    rust.upsert(
        "src/a.rs",
        Language::Rust,
        1,
        "pub fn helper() {}\npub fn helper() {}\n",
    )
    .unwrap();
    let report = rust.checks("src/a.rs", CheckLimits::default()).unwrap();
    assert!(report.findings.iter().any(|finding| {
        finding.kind == CheckKind::DuplicateDeclaration
            && finding.name == "helper"
            && finding.evidence == CheckEvidence::DeclarationFact
    }));

    let mut js = RelationshipWorkspace::new(RelationshipLimits::default());
    js.upsert(
        "src/a.js",
        Language::JavaScript,
        1,
        "const value = 1;\nconst value = 2;\n",
    )
    .unwrap();
    let report = js.checks("src/a.js", CheckLimits::default()).unwrap();
    assert!(report.findings.iter().any(|finding| {
        finding.kind == CheckKind::DuplicateDeclaration && finding.name == "value"
    }));
}

#[test]
fn live_checks_validate_reexport_sources() {
    let mut js = RelationshipWorkspace::new(RelationshipLimits::default());
    js.upsert(
        "src/a.js",
        Language::JavaScript,
        1,
        "export function helper(x) { return x; }\n",
    )
    .unwrap();
    js.upsert(
        "src/b.js",
        Language::JavaScript,
        1,
        "export { helper as h } from './a.js';\n",
    )
    .unwrap();
    let clean = js.checks("src/b.js", CheckLimits::default()).unwrap();
    assert!(clean.findings.is_empty(), "{:?}", clean.findings);
    js.upsert(
        "src/a.js",
        Language::JavaScript,
        2,
        "export function assist(x) { return x; }\n",
    )
    .unwrap();
    let broken = js.checks("src/b.js", CheckLimits::default()).unwrap();
    assert!(
        broken.findings.iter().any(|finding| {
            finding.kind == CheckKind::MissingExport
                && finding.name == "helper"
                && finding.related_path.as_deref() == Some("src/a.js")
        }),
        "{:?}",
        broken.findings
    );

    let mut missing = RelationshipWorkspace::new(RelationshipLimits::default());
    missing
        .upsert(
            "src/c.js",
            Language::JavaScript,
            1,
            "export * from './missing.js';\n",
        )
        .unwrap();
    let report = missing.checks("src/c.js", CheckLimits::default()).unwrap();
    assert!(
        report
            .findings
            .iter()
            .any(|finding| { finding.kind == CheckKind::MissingModule && finding.uncertain }),
        "{:?}",
        report.findings
    );

    let mut rust = RelationshipWorkspace::new(RelationshipLimits::default());
    rust.upsert(
        "src/a.rs",
        Language::Rust,
        1,
        "pub fn helper() -> i32 { 1 }\n",
    )
    .unwrap();
    rust.upsert("src/b.rs", Language::Rust, 1, "pub use crate::a::helper;\n")
        .unwrap();
    let clean = rust.checks("src/b.rs", CheckLimits::default()).unwrap();
    assert!(clean.findings.is_empty(), "{:?}", clean.findings);
    rust.upsert(
        "src/a.rs",
        Language::Rust,
        2,
        "pub fn assist() -> i32 { 1 }\n",
    )
    .unwrap();
    let broken = rust.checks("src/b.rs", CheckLimits::default()).unwrap();
    assert!(
        broken.findings.iter().any(|finding| {
            finding.kind == CheckKind::MissingExport
                && finding.name == "helper"
                && finding.related_path.as_deref() == Some("src/a.rs")
        }),
        "{:?}",
        broken.findings
    );
}
