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

fn has(language: Language, path: &str, source: &str, kind: CheckKind, name: &str) -> bool {
    findings(language, path, source)
        .iter()
        .any(|(found, found_name)| *found == kind && found_name == name)
}

#[test]
fn partial_return_paths_detected_across_typed_languages() {
    let cases: &[(Language, &str, &str, &str)] = &[
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(c: boolean): number { if (c) { return 1; } }\n",
            "export function f(c: boolean): number { if (c) { return 1; } else { return 2; } }\n",
        ),
        (
            Language::Python,
            "src/a.py",
            "def f(c: bool) -> int:\n    if c:\n        return 1\n",
            "def f(c: bool) -> int:\n    if c:\n        return 1\n    return 2\n",
        ),
        (
            Language::Rust,
            "src/a.rs",
            "pub fn f(c: bool) -> i32 { if c { return 1; } }\n",
            "pub fn f(c: bool) -> i32 { if c { 1 } else { 2 } }\n",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\nfunc f(c bool) int { if c { return 1 } }\n",
            "package p\nfunc f(c bool) int { if c { return 1 }; return 2 }\n",
        ),
        (
            Language::Java,
            "src/A.java",
            "class A { int f(boolean c) { if (c) { return 1; } } }\n",
            "class A { int f(boolean c) { if (c) { return 1; } else { return 2; } } }\n",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { int F(bool c) { if (c) { return 1; } } }\n",
            "class A { int F(bool c) { if (c) { return 1; } else { return 2; } } }\n",
        ),
        (
            Language::C,
            "src/a.c",
            "int f(int c) { if (c) { return 1; } }\n",
            "int f(int c) { if (c) { return 1; } else { return 2; } }\n",
        ),
        (
            Language::Cpp,
            "src/a.cpp",
            "int f(int c) { if (c) { return 1; } }\n",
            "int f(int c) { if (c) { return 1; } else { return 2; } }\n",
        ),
        (
            Language::Vue,
            "src/a.vue",
            "<script lang=\"ts\">export function f(c: boolean): number { if (c) { return 1; } }</script>\n",
            "<script lang=\"ts\">export function f(c: boolean): number { if (c) { return 1; } else { return 2; } }</script>\n",
        ),
        (
            Language::Svelte,
            "src/a.svelte",
            "<script lang=\"ts\">export function f(c: boolean): number { if (c) { return 1; } }</script>\n",
            "<script lang=\"ts\">export function f(c: boolean): number { if (c) { return 1; } else { return 2; } }</script>\n",
        ),
    ];
    for (language, path, bad, clean) in cases {
        assert!(
            findings(*language, path, bad)
                .iter()
                .any(|(kind, name)| *kind == CheckKind::MissingReturn
                    && matches!(name.as_str(), "f" | "F")),
            "{language:?} bad findings: {:?}",
            findings(*language, path, bad)
        );
        assert!(
            findings(*language, path, clean).is_empty(),
            "{language:?} clean findings: {:?}",
            findings(*language, path, clean)
        );
    }
}

#[test]
fn unreachable_statements_detected_across_eleven_frontends() {
    let cases: &[(Language, &str, &str, &str)] = &[
        (
            Language::JavaScript,
            "src/a.js",
            "export function f() { return 1; const x = 2; }\n",
            "export function f() { const x = 2; return x; }\n",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(): number { return 1; const x = 2; }\n",
            "export function f(): number { const x = 2; return x; }\n",
        ),
        (
            Language::Python,
            "src/a.py",
            "def f():\n    return 1\n    x = 2\n",
            "def f():\n    x = 2\n    return x\n",
        ),
        (
            Language::Rust,
            "src/a.rs",
            "pub fn f() -> i32 { return 1; let x = 2; x }\n",
            "pub fn f() -> i32 { let x = 2; x }\n",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\nfunc f() int { return 1\n x := 2\n _ = x }\n",
            "package p\nfunc f() int { x := 2; return x }\n",
        ),
        (
            Language::Java,
            "src/A.java",
            "class A { int f() { return 1; int x = 2; } }\n",
            "class A { int f() { int x = 2; return x; } }\n",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { int F() { return 1; int x = 2; } }\n",
            "class A { int F() { int x = 2; return x; } }\n",
        ),
        (
            Language::C,
            "src/a.c",
            "int f(void) { return 1; int x = 2; }\n",
            "int f(void) { int x = 2; return x; }\n",
        ),
        (
            Language::Cpp,
            "src/a.cpp",
            "int f() { return 1; int x = 2; }\n",
            "int f() { int x = 2; return x; }\n",
        ),
        (
            Language::Vue,
            "src/a.vue",
            "<script lang=\"ts\">export function f(): number { return 1; const x = 2; }</script>\n",
            "<script lang=\"ts\">export function f(): number { const x = 2; return x; }</script>\n",
        ),
        (
            Language::Svelte,
            "src/a.svelte",
            "<script lang=\"ts\">export function f(): number { return 1; const x = 2; }</script>\n",
            "<script lang=\"ts\">export function f(): number { const x = 2; return x; }</script>\n",
        ),
    ];
    for (language, path, bad, clean) in cases {
        assert!(
            findings(*language, path, bad)
                .iter()
                .any(|(kind, _)| *kind == CheckKind::UnreachableCode),
            "{language:?} bad findings: {:?}",
            findings(*language, path, bad)
        );
        assert!(
            findings(*language, path, clean).is_empty(),
            "{language:?} clean findings: {:?}",
            findings(*language, path, clean)
        );
    }
}

#[test]
fn assignment_type_mismatches_detected_across_typed_languages() {
    let cases: &[(Language, &str, &str, &str, &str)] = &[
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f() { let x: number = 1; x = \"s\"; }\n",
            "export function f() { let x: number = 1; x = 2; }\n",
            "x",
        ),
        (
            Language::Python,
            "src/a.py",
            "def f(x: int):\n    x = \"s\"\n",
            "def f(x: int):\n    x = 1\n",
            "x",
        ),
        (
            Language::Rust,
            "src/a.rs",
            "pub fn f() { let mut x: i32 = 1; x = \"s\"; }\n",
            "pub fn f() { let mut x: i32 = 1; x = 2; }\n",
            "x",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\nfunc f() { var x int = 1; x = \"s\"; _ = x }\n",
            "package p\nfunc f() { var x int = 1; x = 2; _ = x }\n",
            "x",
        ),
        (
            Language::Java,
            "src/A.java",
            "class A { void f() { int x = 1; x = \"s\"; } }\n",
            "class A { void f() { int x = 1; x = 2; } }\n",
            "x",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { void F() { int x = 1; x = \"s\"; } }\n",
            "class A { void F() { int x = 1; x = 2; } }\n",
            "x",
        ),
        (
            Language::C,
            "src/a.c",
            "int f(void) { int x = 1; x = \"s\"; return x; }\n",
            "int f(void) { int x = 1; x = 2; return x; }\n",
            "x",
        ),
        (
            Language::Cpp,
            "src/a.cpp",
            "int f() { int x = 1; x = \"s\"; return x; }\n",
            "int f() { int x = 1; x = 2; return x; }\n",
            "x",
        ),
        (
            Language::Vue,
            "src/a.vue",
            "<script lang=\"ts\">let x: number = 1; x = \"s\";</script>\n",
            "<script lang=\"ts\">let x: number = 1; x = 2;</script>\n",
            "x",
        ),
        (
            Language::Svelte,
            "src/a.svelte",
            "<script lang=\"ts\">let x: number = 1; x = \"s\";</script>\n",
            "<script lang=\"ts\">let x: number = 1; x = 2;</script>\n",
            "x",
        ),
    ];
    for (language, path, bad, clean, name) in cases {
        assert!(
            has(*language, path, bad, CheckKind::WrongAssignmentType, name),
            "{language:?} bad findings: {:?}",
            findings(*language, path, bad)
        );
        assert!(
            findings(*language, path, clean).is_empty(),
            "{language:?} clean findings: {:?}",
            findings(*language, path, clean)
        );
    }
}

#[test]
fn flow_sensitive_identifier_arguments_catch_mismatches_and_respect_reassignment() {
    let cases: &[(Language, &str, &str, &str)] = &[
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(x: number): void {}\nexport function run() { const v = \"s\"; f(v); }\n",
            "export function f(x: number): void {}\nexport function run() { let v = \"s\"; v = 2; f(v); }\n",
        ),
        (
            Language::Python,
            "src/a.py",
            "def f(x: int) -> None:\n    pass\nv = \"s\"\nf(v)\n",
            "def f(x: int) -> None:\n    pass\nv = \"s\"\nv = 2\nf(v)\n",
        ),
        (
            Language::Rust,
            "src/a.rs",
            "pub fn f(x: i32) {}\npub fn run() { let v = \"s\"; f(v); }\n",
            "pub fn f(x: i32) {}\npub fn run() { let mut v = \"s\"; v = 2; f(v); }\n",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\nfunc f(x int) {}\nfunc run() { v := \"s\"; f(v) }\n",
            "package p\nfunc f(x int) {}\nfunc run() { v := \"s\"; v = 2; f(v) }\n",
        ),
        (
            Language::Java,
            "src/A.java",
            "class A { void f(int x) {} void run() { String v = \"s\"; f(v); } }\n",
            "class A { void f(int x) {} void run() { String v = \"s\"; v = \"t\"; f(2); } }\n",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { void F(int x) {} void Run() { string v = \"s\"; F(v); } }\n",
            "class A { void F(int x) {} void Run() { string v = \"s\"; v = \"t\"; F(2); } }\n",
        ),
        (
            Language::Vue,
            "src/a.vue",
            "<script lang=\"ts\">export function f(x: number): void {} const v = \"s\"; f(v);</script>\n",
            "<script lang=\"ts\">export function f(x: number): void {} let v = \"s\"; v = 2; f(v);</script>\n",
        ),
        (
            Language::Svelte,
            "src/a.svelte",
            "<script lang=\"ts\">export function f(x: number): void {} const v = \"s\"; f(v);</script>\n",
            "<script lang=\"ts\">export function f(x: number): void {} let v = \"s\"; v = 2; f(v);</script>\n",
        ),
    ];
    for (language, path, bad, clean) in cases {
        assert!(
            findings(*language, path, bad)
                .iter()
                .any(|(kind, name)| *kind == CheckKind::WrongArgumentType
                    && matches!(name.as_str(), "f" | "F")),
            "{language:?} bad findings: {:?}",
            findings(*language, path, bad)
        );
        assert!(
            findings(*language, path, clean).is_empty(),
            "{language:?} clean findings: {:?}",
            findings(*language, path, clean)
        );
    }
}

#[test]
fn flow_analysis_stays_conservative_on_complex_control_flow() {
    let clean_cases: &[(Language, &str, &str)] = &[
        (
            Language::JavaScript,
            "src/a.js",
            "export function f(x) {\n  switch (x) {\n    case 1: return 1;\n    default: return 2;\n  }\n}\n",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(x: number): number {\n  try { return x; } catch (e) { return 0; }\n}\n",
        ),
        (
            Language::Python,
            "src/a.py",
            "def f(x):\n    \"\"\"Docstring\n    return not real code\n    \"\"\"\n    return (\n        x + 1\n    )\n",
        ),
        (
            Language::Python,
            "src/a.py",
            "def f(x):\n    try:\n        return x\n    finally:\n        return 0\n",
        ),
        (
            Language::Rust,
            "src/a.rs",
            "pub fn f() -> i32 {\n    return 1;\n    #[cfg(test)]\n    fn helper() -> i32 { 2 }\n}\n",
        ),
        (
            Language::Rust,
            "src/a.rs",
            "pub fn f(x: i32) -> i32 {\n    if x > 0 { return x; } else if x < 0 { return -x; } else { return 0; }\n}\n",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\nfunc f(x int) int {\n    switch x {\n    case 1: return 1\n    default: return 2\n    }\n}\n",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\nfunc f(s string) int {\n    for {\n        if s == \"\" { return 0 }\n        s = s[1:]\n    }\n}\n",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\nfunc f(x int) int {\n    return x\nlabel:\n    return 1\n}\n",
        ),
        (
            Language::Java,
            "src/A.java",
            "class A { int f(int x) { try { return x; } catch (RuntimeException e) { return 0; } } }\n",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { int F(int x) { switch (x) { case 1: return 1; default: return 2; } } }\n",
        ),
        (
            Language::C,
            "src/a.c",
            "int f(int x) {\n#if X\n    return 1;\n#else\n    return 2;\n#endif\n}\n",
        ),
        (
            Language::Cpp,
            "src/a.cpp",
            "int f(int x) {\n#if X\n    return 1;\n#else\n    return 2;\n#endif\n}\n",
        ),
        (
            Language::Vue,
            "src/a.vue",
            "<script lang=\"ts\">export function f(x: number): number { switch (x) { case 1: return 1; default: return 2; } }</script>\n",
        ),
        (
            Language::Svelte,
            "src/a.svelte",
            "<script lang=\"ts\">export function f(x: number): number { try { return x; } catch (e) { return 0; } }</script>\n",
        ),
    ];
    for (language, path, source) in clean_cases {
        assert!(
            findings(*language, path, source).is_empty(),
            "{language:?} clean findings: {:?}",
            findings(*language, path, source)
        );
    }
}
