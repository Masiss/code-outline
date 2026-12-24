#![cfg(feature = "application")]

use code_outline::Language;
use code_outline::application::{
    CheckKind, CheckLimits, RelationshipLimits, RelationshipWorkspace,
};

fn findings(language: Language, path: &str, source: &str) -> Vec<(CheckKind, String)> {
    let mut ws = RelationshipWorkspace::new(RelationshipLimits::default());
    ws.upsert(path, language, 1, source).unwrap();
    ws.checks(path, CheckLimits::default())
        .unwrap()
        .findings
        .into_iter()
        .map(|finding| (finding.kind, finding.name))
        .collect()
}

#[test]
fn initializer_and_assignment_call_types_propagate_across_languages() {
    let bad_cases: &[(Language, &str, &str, CheckKind, &str)] = &[
        (
            Language::TypeScript,
            "src/a.ts",
            "export function value(): string { return \"ok\"; }\nexport function run() {\n  const x: number = value();\n  return x;\n}\n",
            CheckKind::WrongInitializerType,
            "x",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "export function value(): string { return \"ok\"; }\nexport function run(): number {\n  let x: number = 1;\n  x = value();\n  return x;\n}\n",
            CheckKind::WrongAssignmentType,
            "x",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "export function value(): string { return \"ok\"; }\nexport function run(): number {\n  const y = value();\n  return y;\n}\n",
            CheckKind::WrongReturnType,
            "run",
        ),
        (
            Language::Python,
            "src/a.py",
            "def value() -> str:\n    return \"ok\"\n\ndef run() -> int:\n    y = value()\n    return y\n",
            CheckKind::WrongReturnType,
            "run",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\nfunc value() string { return \"ok\" }\nfunc run() int { y := value(); return y }\n",
            CheckKind::WrongReturnType,
            "run",
        ),
    ];
    for (language, path, source, kind, name) in bad_cases {
        let found = findings(*language, path, source);
        assert!(
            found
                .iter()
                .any(|(found_kind, found_name)| found_kind == kind && found_name == name),
            "{language:?} {source:?} -> {found:?}"
        );
    }
    let clean_cases: &[(Language, &str, &str)] = &[
        (
            Language::TypeScript,
            "src/a.ts",
            "export function value(): number { return 1; }\nexport function run(): number {\n  const y = value();\n  return y;\n}\n",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "export function value(): string { return \"ok\"; }\nexport function run() {\n  const x: string = value();\n  let y: string = \"a\";\n  y = value();\n  return x.length + y.length;\n}\n",
        ),
        (
            Language::Python,
            "src/a.py",
            "def value() -> str:\n    return \"ok\"\n\ndef run() -> str:\n    y = value()\n    return y\n",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\nfunc value() string { return \"ok\" }\nfunc run() string { y := value(); return y }\n",
        ),
    ];
    for (language, path, source) in clean_cases {
        let found = findings(*language, path, source);
        assert!(
            found.is_empty(),
            "{language:?} clean {source:?} -> {found:?}"
        );
    }
}

#[test]
fn cross_file_initializer_types_and_cache_follow_exporter_changes() {
    let mut ws = RelationshipWorkspace::new(RelationshipLimits::default());
    ws.upsert(
        "src/lib.ts",
        Language::TypeScript,
        1,
        "export function value(): string { return \"ok\"; }\n",
    )
    .unwrap();
    ws.upsert(
        "src/a.ts",
        Language::TypeScript,
        1,
        "import { value } from \"./lib\";\nexport function run(): number {\n  const y = value();\n  return y;\n}\n",
    )
    .unwrap();
    let first = ws
        .checks_cached("src/a.ts", CheckLimits::default())
        .unwrap();
    assert!(
        first
            .findings
            .iter()
            .any(|finding| finding.kind == CheckKind::WrongReturnType && finding.name == "run"),
        "{first:?}"
    );
    let cached = ws
        .checks_cached("src/a.ts", CheckLimits::default())
        .unwrap();
    assert_eq!(first, cached);
    assert_eq!(ws.check_cache_hits(), 1);
    ws.upsert(
        "src/lib.ts",
        Language::TypeScript,
        2,
        "export function value(): number { return 1; }\n",
    )
    .unwrap();
    let repaired = ws
        .checks_cached("src/a.ts", CheckLimits::default())
        .unwrap();
    assert!(repaired.findings.is_empty(), "{repaired:?}");
    assert_eq!(ws.check_cache_misses(), 2);

    let mut py = RelationshipWorkspace::new(RelationshipLimits::default());
    py.upsert(
        "src/lib.py",
        Language::Python,
        1,
        "def value() -> str:\n    return \"ok\"\n",
    )
    .unwrap();
    py.upsert(
        "src/a.py",
        Language::Python,
        1,
        "from .lib import value\ndef run() -> int:\n    y = value()\n    return y\n",
    )
    .unwrap();
    let findings = py
        .checks("src/a.py", CheckLimits::default())
        .unwrap()
        .findings;
    assert!(
        findings
            .iter()
            .any(|finding| finding.kind == CheckKind::WrongReturnType && finding.name == "run"),
        "{findings:?}"
    );
}
