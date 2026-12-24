#![cfg(feature = "application")]

use std::fs;
use std::path::{Path, PathBuf};

use code_outline::Language;
use code_outline::application::{
    CheckFinding, CheckKind, CheckLimits, RelationshipLimits, RelationshipWorkspace,
};

fn check(language: Language, path: &str, source: &str) -> Vec<CheckFinding> {
    let mut ws = RelationshipWorkspace::new(RelationshipLimits::default());
    ws.upsert(path, language, 1, source).unwrap();
    ws.checks(path, CheckLimits::default()).unwrap().findings
}

fn collect_files(root: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(root)
        .unwrap()
        .filter_map(|entry| entry.ok())
        .collect();
    entries.sort_by_key(|entry| entry.path());
    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            collect_files(&path, out);
        } else if path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                matches!(
                    ext,
                    "c" | "cc"
                        | "cpp"
                        | "cs"
                        | "go"
                        | "java"
                        | "js"
                        | "py"
                        | "rs"
                        | "ts"
                        | "vue"
                        | "svelte"
                )
            })
        {
            out.push(path);
        }
    }
}

fn language_for(path: &Path) -> Language {
    match path.extension().and_then(|ext| ext.to_str()).unwrap_or("") {
        "c" => Language::C,
        "cc" | "cpp" => Language::Cpp,
        "cs" => Language::CSharp,
        "go" => Language::Go,
        "java" => Language::Java,
        "js" => Language::JavaScript,
        "py" => Language::Python,
        "rs" => Language::Rust,
        "ts" => Language::TypeScript,
        "vue" => Language::Vue,
        "svelte" => Language::Svelte,
        _ => Language::Rust,
    }
}

#[test]
fn eleven_language_workflow_detects_repairs_and_rechecks_repeatedly() {
    let cases: &[(Language, &str, &str, &str, CheckKind, &str)] = &[
        (
            Language::JavaScript,
            "src/a.js",
            "export function f() { return 1; const x = 2; }\n",
            "export function f() { const x = 2; return x; }\n",
            CheckKind::UnreachableCode,
            "const",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(c: boolean): number { if (c) { return 1; } }\n",
            "export function f(c: boolean): number { if (c) { return 1; } return 2; }\n",
            CheckKind::MissingReturn,
            "f",
        ),
        (
            Language::Python,
            "src/a.py",
            "def f(x: int) -> int:\n    x = \"s\"\n    return 1\n",
            "def f(x: int) -> int:\n    x = 1\n    return 1\n",
            CheckKind::WrongAssignmentType,
            "x",
        ),
        (
            Language::Rust,
            "src/a.rs",
            "pub fn f(x: i32) {}\npub fn run() { let v = \"s\"; f(v); }\n",
            "pub fn f(x: i32) {}\npub fn run() { let v = 1; f(v); }\n",
            CheckKind::WrongArgumentType,
            "f",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\nfunc f() int { return 1; x := 2; _ = x }\n",
            "package p\nfunc f() int { x := 2; _ = x; return 1 }\n",
            CheckKind::UnreachableCode,
            "x",
        ),
        (
            Language::Java,
            "src/A.java",
            "class A { int f(boolean c) { if (c) { return 1; } } }\n",
            "class A { int f(boolean c) { if (c) { return 1; } else { return 2; } } }\n",
            CheckKind::MissingReturn,
            "f",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { int F(int x) { return x; } void Run() { F(\"s\"); } }\n",
            "class A { int F(int x) { return x; } void Run() { F(1); } }\n",
            CheckKind::WrongArgumentType,
            "F",
        ),
        (
            Language::C,
            "src/a.c",
            "int f(void) { return 1; int x = 2; }\n",
            "int f(void) { int x = 2; return x; }\n",
            CheckKind::UnreachableCode,
            "int",
        ),
        (
            Language::Cpp,
            "src/a.cpp",
            "int f(int x) { return x; }\nint f(int x, int y) { return x + y; }\nint run() { return f(1, 2, 3); }\n",
            "int f(int x) { return x; }\nint f(int x, int y) { return x + y; }\nint run() { return f(1) + f(1, 2); }\n",
            CheckKind::WrongArity,
            "f",
        ),
        (
            Language::Vue,
            "src/a.vue",
            "<script lang=\"ts\">export function f(x: number): number { return x; } f(\"s\");</script>\n",
            "<script lang=\"ts\">export function f(x: number): number { return x; } f(1);</script>\n",
            CheckKind::WrongArgumentType,
            "f",
        ),
        (
            Language::Svelte,
            "src/a.svelte",
            "<script lang=\"ts\">export function f(): number { if (true) { return 1; } }</script>\n",
            "<script lang=\"ts\">export function f(): number { if (true) { return 1; } return 2; }</script>\n",
            CheckKind::MissingReturn,
            "f",
        ),
    ];
    for (language, path, bad, clean, expected_kind, expected_name) in cases {
        let mut ws = RelationshipWorkspace::new(RelationshipLimits::default());
        let mut revision = 0u64;
        for cycle in 0..3 {
            revision += 1;
            ws.upsert(path, *language, revision, bad).unwrap();
            let report = ws.checks(path, CheckLimits::default()).unwrap();
            assert!(
                report.findings.iter().any(|finding| {
                    finding.kind == *expected_kind && finding.name == *expected_name
                }),
                "{language:?} cycle {cycle} bad findings: {:?}",
                report.findings
            );
            revision += 1;
            ws.upsert(path, *language, revision, clean).unwrap();
            let repaired = ws.checks(path, CheckLimits::default()).unwrap();
            assert!(
                repaired.findings.is_empty(),
                "{language:?} cycle {cycle} repaired findings: {:?}",
                repaired.findings
            );
        }
    }
}

#[test]
fn independent_semantic_task_suite_qualification() {
    let mut passed = 0usize;
    let mut total = 0usize;
    let single_file_tasks: &[(Language, &str, &str, &str, CheckKind, &str)] = &[
        (
            Language::Java,
            "src/A.java",
            "class A { int f(boolean c) { if (c) return 1; } }\n",
            "class A { int f(boolean c) { if (c) return 1; return 2; } }\n",
            CheckKind::MissingReturn,
            "f",
        ),
        (
            Language::Python,
            "src/a.py",
            "def f():\n    return 1\n    x = 2\n",
            "def f():\n    x = 2\n    return x\n",
            CheckKind::UnreachableCode,
            "x",
        ),
        (
            Language::C,
            "src/a.c",
            "int f(void) { int x = 1; x = \"s\"; return x; }\n",
            "int f(void) { int x = 1; x = 2; return x; }\n",
            CheckKind::WrongAssignmentType,
            "x",
        ),
        (
            Language::Rust,
            "src/a.rs",
            "pub fn f(x: i32) {}\npub fn run() { let v = \"s\"; f(v); }\n",
            "pub fn f(x: i32) {}\npub fn run() { let v = 1; f(v); }\n",
            CheckKind::WrongArgumentType,
            "f",
        ),
        (
            Language::Python,
            "src/a.py",
            "def f(x: list[int]) -> int:\n    return len(x)\nf([\"s\"])\n",
            "def f(x: list[int]) -> int:\n    return len(x)\nf([1])\n",
            CheckKind::WrongArgumentType,
            "f",
        ),
        (
            Language::Java,
            "src/A.java",
            "interface I { int m(int x); }\nclass A implements I { }\n",
            "interface I { int m(int x); }\nclass A implements I { public int m(int x) { return x; } }\n",
            CheckKind::MissingInterfaceMember,
            "m",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { int M(int x) { return x; } }\nclass B : A { int M() { return 1; } }\n",
            "class A { int M(int x) { return x; } }\nclass B : A { int M(int x) { return x; } }\n",
            CheckKind::IncompatibleOverride,
            "M",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "class A { m() {} n() { this.missing(); } }\n",
            "class A { m() {} n() { this.m(); } }\n",
            CheckKind::MissingMember,
            "missing",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(x: string | null): number { return x.length; }\n",
            "export function f(x: string | null): number { if (x == null) return 0; return x.length; }\n",
            CheckKind::PossibleNullAccess,
            "x",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "export function get(): number { return 1; }\nexport function use(): string { return get(); }\n",
            "export function get(): number { return 1; }\nexport function use(): number { return get(); }\n",
            CheckKind::WrongReturnType,
            "use",
        ),
        (
            Language::Cpp,
            "src/a.cpp",
            "int f(int x) { return x; }\nint f(int x, int y) { return x + y; }\nint run() { return f(1, 2, 3); }\n",
            "int f(int x) { return x; }\nint f(int x, int y) { return x + y; }\nint run() { return f(1) + f(1, 2); }\n",
            CheckKind::WrongArity,
            "f",
        ),
        (
            Language::Java,
            "src/A.java",
            "class A { int m(int x) { return x; } }\nclass B extends A { int run() { B b = new B(); return b.m(); } }\n",
            "class A { int m(int x) { return x; } }\nclass B extends A { int run() { B b = new B(); return b.m(1); } }\n",
            CheckKind::WrongArity,
            "m",
        ),
    ];
    for (language, path, bad, clean, kind, name) in single_file_tasks {
        total += 1;
        let findings = check(*language, path, bad);
        assert!(
            findings
                .iter()
                .any(|finding| finding.kind == *kind && finding.name == *name),
            "task {total} bad findings: {findings:?}"
        );
        assert!(
            check(*language, path, clean).is_empty(),
            "task {total} clean findings: {:?}",
            check(*language, path, clean)
        );
        passed += 1;
    }
    // Cross-file task with both update orders (repair hidden caller first vs
    // exporter first) exercises incremental invalidation and rechecking.
    for order in 0..2 {
        total += 1;
        let mut ws = RelationshipWorkspace::new(RelationshipLimits::default());
        ws.upsert(
            "src/a.ts",
            Language::TypeScript,
            1,
            "export function helper(x: number): number { return x; }\n",
        )
        .unwrap();
        ws.upsert(
            "src/b.ts",
            Language::TypeScript,
            1,
            "import { helper } from \"./a\";\nexport function run(): number { return helper(1); }\n",
        )
        .unwrap();
        let clean = ws.checks("src/b.ts", CheckLimits::default()).unwrap();
        assert!(
            clean
                .findings
                .iter()
                .all(|f| f.kind == CheckKind::MissingModule),
            "{clean:?}"
        );
        // Signature change makes the existing caller invalid.
        ws.upsert(
            "src/a.ts",
            Language::TypeScript,
            2,
            "export function helper(x: number, y: number): number { return x + y; }\n",
        )
        .unwrap();
        let broken = ws.checks("src/b.ts", CheckLimits::default()).unwrap();
        assert!(
            broken
                .findings
                .iter()
                .any(|finding| finding.kind == CheckKind::WrongArity),
            "{broken:?}"
        );
        if order == 0 {
            ws.upsert(
                "src/b.ts",
                Language::TypeScript,
                2,
                "import { helper } from \"./a\";\nexport function run(): number { return helper(1, 2); }\n",
            )
            .unwrap();
            ws.upsert(
                "src/a.ts",
                Language::TypeScript,
                3,
                "export function helper(x: number, y: number): number { return x + y; }\n",
            )
            .unwrap();
        } else {
            ws.upsert(
                "src/a.ts",
                Language::TypeScript,
                3,
                "export function helper(x: number, y: number): number { return x + y; }\n",
            )
            .unwrap();
            ws.upsert(
                "src/b.ts",
                Language::TypeScript,
                2,
                "import { helper } from \"./a\";\nexport function run(): number { return helper(1, 2); }\n",
            )
            .unwrap();
        }
        let repaired = ws.checks("src/b.ts", CheckLimits::default()).unwrap();
        assert!(
            repaired
                .findings
                .iter()
                .all(|finding| finding.kind == CheckKind::MissingModule),
            "{repaired:?}"
        );
        passed += 1;
    }
    assert_eq!(passed, total);
    assert!(total >= 14);
}

#[test]
fn real_world_corpus_has_zero_certain_false_positives() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let folders = [
        "tests/fixtures/m6/corpus",
        "tests/fixtures/m7/corpus",
        "tests/fixtures/m9/corpus",
        "tests/fixtures/m11/corpus",
    ];
    let mut paths = Vec::new();
    for folder in folders {
        collect_files(&root.join(folder), &mut paths);
    }
    assert!(
        paths.len() >= 148,
        "corpus shrank unexpectedly: {}",
        paths.len()
    );
    let mut ws = RelationshipWorkspace::new(RelationshipLimits {
        max_workspace_files: 512,
        max_retained_bytes: 128 * 1024 * 1024,
        ..RelationshipLimits::default()
    });
    for path in &paths {
        let relative = path
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .to_string();
        let source = fs::read_to_string(path).unwrap();
        ws.upsert(&relative, language_for(path), 1, &source)
            .unwrap();
    }
    let mut certain = Vec::new();
    let mut uncertain_missing_module = 0usize;
    for path in &paths {
        let relative = path
            .strip_prefix(root)
            .unwrap()
            .to_string_lossy()
            .to_string();
        let report = ws.checks(&relative, CheckLimits::default()).unwrap();
        for finding in report.findings {
            if !finding.uncertain {
                certain.push(format!("{relative}:{:?}:{}", finding.kind, finding.name));
            } else if finding.kind == CheckKind::MissingModule {
                uncertain_missing_module += 1;
            }
        }
    }
    assert!(certain.is_empty(), "certain corpus findings: {certain:?}");
    assert!(
        uncertain_missing_module <= 76,
        "uncertain MissingModule grew: {uncertain_missing_module}"
    );
}
