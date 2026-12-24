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
fn return_call_type_propagation_same_file_across_languages() {
    let cases: &[(Language, &str, &str, &str, &str)] = &[
        (
            Language::TypeScript,
            "src/a.ts",
            "export function get(): number { return 1; }\nexport function use(): string { return get(); }\n",
            "export function get(): number { return 1; }\nexport function use(): number { return get(); }\n",
            "use",
        ),
        (
            Language::Python,
            "src/a.py",
            "def get() -> int:\n    return 1\ndef use() -> str:\n    return get()\n",
            "def get() -> int:\n    return 1\ndef use() -> int:\n    return get()\n",
            "use",
        ),
        (
            Language::Rust,
            "src/a.rs",
            "pub fn get() -> i32 { 1 }\npub fn run() -> String { return get(); }\n",
            "pub fn get() -> i32 { 1 }\npub fn run() -> i32 { return get(); }\n",
            "run",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\nfunc get() int { return 1 }\nfunc use() string { return get() }\n",
            "package p\nfunc get() int { return 1 }\nfunc use() int { return get() }\n",
            "use",
        ),
        (
            Language::Java,
            "src/A.java",
            "class A { int get() { return 1; } String use() { return get(); } }\n",
            "class A { int get() { return 1; } int use() { return get(); } }\n",
            "use",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { int Get() { return 1; } string Use() { return Get(); } }\n",
            "class A { int Get() { return 1; } int Use() { return Get(); } }\n",
            "Use",
        ),
        (
            Language::C,
            "src/a.c",
            "int get(void) { return 1; }\nstring use(void) { return get(); }\n",
            "int get(void) { return 1; }\nint use(void) { return get(); }\n",
            "use",
        ),
        (
            Language::Cpp,
            "src/a.cpp",
            "int get() { return 1; }\nstring use() { return get(); }\n",
            "int get() { return 1; }\nint use() { return get(); }\n",
            "use",
        ),
        (
            Language::Vue,
            "src/a.vue",
            "<script lang=\"ts\">export function get(): number { return 1; } export function use(): string { return get(); }</script>\n",
            "<script lang=\"ts\">export function get(): number { return 1; } export function use(): number { return get(); }</script>\n",
            "use",
        ),
        (
            Language::Svelte,
            "src/a.svelte",
            "<script lang=\"ts\">export function get(): number { return 1; } export function use(): string { return get(); }</script>\n",
            "<script lang=\"ts\">export function get(): number { return 1; } export function use(): number { return get(); }</script>\n",
            "use",
        ),
    ];
    for (language, path, bad, clean, name) in cases {
        assert!(
            has(*language, path, bad, CheckKind::WrongReturnType, name),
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
fn return_identifier_flow_and_cross_file_return_contracts() {
    let source = "export function use(x: number): string { const y = \"s\"; return x; }\n";
    assert!(
        has(
            Language::TypeScript,
            "src/a.ts",
            source,
            CheckKind::WrongReturnType,
            "use"
        ),
        "{:?}",
        findings(Language::TypeScript, "src/a.ts", source)
    );
    let clean = "export function use(x: string): string { const y = \"s\"; return x; }\n";
    assert!(
        findings(Language::TypeScript, "src/a.ts", clean).is_empty(),
        "{:?}",
        findings(Language::TypeScript, "src/a.ts", clean)
    );

    let mut ws = RelationshipWorkspace::new(RelationshipLimits::default());
    ws.upsert(
        "src/a.ts",
        Language::TypeScript,
        1,
        "export function get(): number { return 1; }\n",
    )
    .unwrap();
    ws.upsert(
        "src/b.ts",
        Language::TypeScript,
        1,
        "import { get } from \"./a\";\nexport function use(): string { return get(); }\n",
    )
    .unwrap();
    let report = ws.checks("src/b.ts", CheckLimits::default()).unwrap();
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.kind == CheckKind::WrongReturnType && finding.name == "use"),
        "{report:?}"
    );
    ws.upsert(
        "src/b.ts",
        Language::TypeScript,
        2,
        "import { get } from \"./a\";\nexport function use(): number { return get(); }\n",
    )
    .unwrap();
    assert!(
        ws.checks("src/b.ts", CheckLimits::default())
            .unwrap()
            .findings
            .is_empty()
    );
}

#[test]
fn overload_sets_accept_valid_calls_and_report_invalid_arity_or_types() {
    let cases: &[(Language, &str, &str, &str, &str, &str)] = &[
        (
            Language::Java,
            "src/A.java",
            "class A { int f(int x) { return x; } int f(int x, int y) { return x + y; } void run() { A a = new A(); a.f(); } }\n",
            "class A { int f(int x) { return x; } int f(int x, int y) { return x + y; } void run() { A a = new A(); a.f(1); a.f(1, 2); } }\n",
            "WrongArity",
            "f",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { int F(int x) { return x; } int F(int x, int y) { return x + y; } void Run() { A a = new A(); a.F(\"s\"); } }\n",
            "class A { int F(int x) { return x; } int F(int x, int y) { return x + y; } void Run() { A a = new A(); a.F(1); a.F(1, 2); } }\n",
            "WrongArgumentType",
            "F",
        ),
        (
            Language::Cpp,
            "src/a.cpp",
            "int f(int x) { return x; }\nint f(int x, int y) { return x + y; }\nint run() { return f(1, 2, 3); }\n",
            "int f(int x) { return x; }\nint f(int x, int y) { return x + y; }\nint run() { return f(1) + f(1, 2); }\n",
            "WrongArity",
            "f",
        ),
    ];
    for (language, path, bad, clean, kind, name) in cases {
        let expected = match *kind {
            "WrongArity" => CheckKind::WrongArity,
            _ => CheckKind::WrongArgumentType,
        };
        assert!(
            has(*language, path, bad, expected, name),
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
fn semantic_depth_stays_conservative_on_compound_return_expressions() {
    let source = "package p\ntype B []byte\nfunc Index(b []byte, sep byte) int { return -1 }\nfunc Contains(b []byte, sep byte) bool { return Index(b, sep) != -1 }\n";
    assert!(
        findings(Language::Go, "src/a.go", source).is_empty(),
        "{:?}",
        findings(Language::Go, "src/a.go", source)
    );
}

#[test]
fn inherited_member_resolution_and_override_checks_across_languages() {
    let inherited_cases: &[(Language, &str, &str, &str)] = &[
        (
            Language::Java,
            "src/A.java",
            "class A { int m(int x) { return x; } }\nclass B extends A { int run() { B b = new B(); return b.m(); } }\n",
            "class A { int m(int x) { return x; } }\nclass B extends A { int run() { B b = new B(); return b.m(1); } }\n",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "class A { m(x: number): number { return x; } }\nclass B extends A { run(): number { const b: B = new B(); return b.m(); } }\n",
            "class A { m(x: number): number { return x; } }\nclass B extends A { run(): number { const b: B = new B(); return b.m(1); } }\n",
        ),
        (
            Language::JavaScript,
            "src/a.js",
            "class A { m(x) { return x; } }\nclass B extends A { run() { const b = new B(); return b.m(); } }\n",
            "class A { m(x) { return x; } }\nclass B extends A { run() { const b = new B(); return b.m(1); } }\n",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { int M(int x) { return x; } }\nclass B : A { int Run() { B b = new B(); return b.M(); } }\n",
            "class A { int M(int x) { return x; } }\nclass B : A { int Run() { B b = new B(); return b.M(1); } }\n",
        ),
        (
            Language::Cpp,
            "src/a.cpp",
            "class A { public: int m(int x) { return x; } };\nclass B : public A { int run() { B b; return b.m(); } };\n",
            "class A { public: int m(int x) { return x; } };\nclass B : public A { int run() { B b; return b.m(1); } };\n",
        ),
        (
            Language::Vue,
            "src/a.vue",
            "<script lang=\"ts\">class A { m(x: number): number { return x; } } class B extends A { run(): number { const b: B = new B(); return b.m(); } }</script>\n",
            "<script lang=\"ts\">class A { m(x: number): number { return x; } } class B extends A { run(): number { const b: B = new B(); return b.m(1); } }</script>\n",
        ),
        (
            Language::Svelte,
            "src/a.svelte",
            "<script lang=\"ts\">class A { m(x: number): number { return x; } } class B extends A { run(): number { const b: B = new B(); return b.m(); } }</script>\n",
            "<script lang=\"ts\">class A { m(x: number): number { return x; } } class B extends A { run(): number { const b: B = new B(); return b.m(1); } }</script>\n",
        ),
    ];
    for (language, path, bad, clean) in inherited_cases {
        assert!(
            has(*language, path, bad, CheckKind::WrongArity, "m")
                || has(*language, path, bad, CheckKind::WrongArity, "M"),
            "{language:?} bad findings: {:?}",
            findings(*language, path, bad)
        );
        assert!(
            findings(*language, path, clean).is_empty(),
            "{language:?} clean findings: {:?}",
            findings(*language, path, clean)
        );
    }
    let override_cases: &[(Language, &str, &str, &str)] = &[
        (
            Language::Java,
            "src/A.java",
            "class A { int m(int x) { return x; } }\nclass B extends A { int m() { return 1; } }\n",
            "class A { int m(int x) { return x; } }\nclass B extends A { int m(int x) { return x; } }\n",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "class A { m(x: number): number { return x; } }\nclass B extends A { m(): number { return 1; } }\n",
            "class A { m(x: number): number { return x; } }\nclass B extends A { m(x: number): number { return x; } }\n",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { int M(int x) { return x; } }\nclass B : A { int M() { return 1; } }\n",
            "class A { int M(int x) { return x; } }\nclass B : A { int M(int x) { return x; } }\n",
        ),
    ];
    for (language, path, bad, clean) in override_cases {
        assert!(
            has(*language, path, bad, CheckKind::IncompatibleOverride, "m")
                || has(*language, path, bad, CheckKind::IncompatibleOverride, "M"),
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
fn interface_conformance_and_missing_self_member_checks() {
    let interface_cases: &[(Language, &str, &str, &str)] = &[
        (
            Language::Java,
            "src/A.java",
            "interface I { int m(int x); }\nclass A implements I { }\n",
            "interface I { int m(int x); }\nclass A implements I { public int m(int x) { return x; } }\n",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "interface I { m(x: number): number; }\nclass A implements I { }\n",
            "interface I { m(x: number): number; }\nclass A implements I { m(x: number): number { return x; } }\n",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "interface I { int M(int x); }\nclass A : I { }\n",
            "interface I { int M(int x); }\nclass A : I { public int M(int x) { return x; } }\n",
        ),
    ];
    for (language, path, bad, clean) in interface_cases {
        assert!(
            has(*language, path, bad, CheckKind::MissingInterfaceMember, "m")
                || has(*language, path, bad, CheckKind::MissingInterfaceMember, "M"),
            "{language:?} bad findings: {:?}",
            findings(*language, path, bad)
        );
        assert!(
            findings(*language, path, clean).is_empty(),
            "{language:?} clean findings: {:?}",
            findings(*language, path, clean)
        );
    }
    let missing_cases: &[(Language, &str, &str, &str)] = &[
        (
            Language::TypeScript,
            "src/a.ts",
            "class A { m() {} n() { this.missing(); } }\n",
            "class A { m() {} n() { this.m(); this.toString(); } }\n",
        ),
        (
            Language::Java,
            "src/A.java",
            "class A { void m() {} void n() { this.missing(); } }\n",
            "class A { void m() {} void n() { this.m(); this.toString(); } }\n",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { void M() {} void N() { this.Missing(); } }\n",
            "class A { void M() {} void N() { this.M(); this.ToString(); } }\n",
        ),
    ];
    for (language, path, bad, clean) in missing_cases {
        assert!(
            has(*language, path, bad, CheckKind::MissingMember, "missing")
                || has(*language, path, bad, CheckKind::MissingMember, "Missing"),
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
fn cross_file_heritage_interface_and_inherited_member_contracts() {
    let mut ws = RelationshipWorkspace::new(RelationshipLimits::default());
    ws.upsert(
        "src/base.ts",
        Language::TypeScript,
        1,
        "export class Base { m(x: number): number { return x; } }\nexport interface I { n(x: number): number; }\n",
    )
    .unwrap();
    ws.upsert(
        "src/child.ts",
        Language::TypeScript,
        1,
        "import { Base, I } from \"./base\";\nclass A implements I { }\nclass B extends Base { run(): number { const b: B = new B(); return b.m(); } }\n",
    )
    .unwrap();
    let report = ws.checks("src/child.ts", CheckLimits::default()).unwrap();
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.kind == CheckKind::MissingInterfaceMember && finding.name == "n"),
        "{report:?}"
    );
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.kind == CheckKind::WrongArity && finding.name == "m"),
        "{report:?}"
    );
    ws.upsert(
        "src/child.ts",
        Language::TypeScript,
        2,
        "import { Base, I } from \"./base\";\nclass A implements I { n(x: number): number { return x; } }\nclass B extends Base { run(): number { const b: B = new B(); return b.m(1); } }\n",
    )
    .unwrap();
    assert!(
        ws.checks("src/child.ts", CheckLimits::default())
            .unwrap()
            .findings
            .iter()
            .all(|finding| finding.kind == CheckKind::MissingModule),
        "{:?}",
        ws.checks("src/child.ts", CheckLimits::default())
            .unwrap()
            .findings
    );
}

#[test]
fn container_element_types_detect_mismatched_array_literals() {
    let cases: &[(Language, &str, &str, &str)] = &[
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(x: Array<number>): number { return x.length; }\nf([\"s\"]);\n",
            "export function f(x: number[]): number { return x.length; }\nf([1]);\n",
        ),
        (
            Language::Python,
            "src/a.py",
            "def f(x: List[int]) -> int:\n    return len(x)\nf([\"s\"])\n",
            "def f(x: list[int]) -> int:\n    return len(x)\nf([1])\n",
        ),
        (
            Language::Rust,
            "src/a.rs",
            "pub fn f(x: Vec<i32>) -> i32 { 0 }\npub fn run() { f(vec![\"s\"]); }\n",
            "pub fn f(x: Vec<i32>) -> i32 { 0 }\npub fn run() { f(vec![1]); }\n",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\nfunc f(x []int) int { return len(x) }\nfunc run() { _ = f(\"s\") }\n",
            "package p\nfunc f(x []int) int { return len(x) }\nfunc run() { _ = f(nil) }\n",
        ),
        (
            Language::Java,
            "src/A.java",
            "class A { int f(int[] x) { return x.length; } int run() { return f(\"s\"); } }\n",
            "class A { int f(int[] x) { return x.length; } int run() { int[] a = null; return f(a); } }\n",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { int F(int[] x) { return x.Length; } int Run() { return F(\"s\"); } }\n",
            "class A { int F(int[] x) { return x.Length; } int Run() { int[] a = null; return F(a); } }\n",
        ),
    ];
    for (language, path, bad, clean) in cases {
        // Some clean cases pass unknown array variables; only assert bad
        // detection and no false positives on the clean source.
        assert!(
            findings(*language, path, bad)
                .iter()
                .any(|(kind, _)| matches!(
                    kind,
                    CheckKind::WrongArgumentType | CheckKind::WrongArity
                )),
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
fn rust_tail_expression_after_loop_is_not_missing_return() {
    let source = "pub fn shell_unescape(escaped: &[u8]) -> Vec<u8> {\n    let mut out: Vec<u8> = Vec::new();\n    while let Some(b) = escaped.iter().next() {\n        out.push(*b);\n    }\n    out\n}\n";
    assert!(
        findings(Language::Rust, "src/a.rs", source).is_empty(),
        "{:?}",
        findings(Language::Rust, "src/a.rs", source)
    );
}

#[test]
fn conservative_nullable_access_checks() {
    let bad_cases: &[(Language, &str, &str)] = &[
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(x: string | null): number { return x.length; }\n",
        ),
        (
            Language::Vue,
            "src/a.vue",
            "<script lang=\"ts\">export function f(x: string | null): number { return x.length; }</script>\n",
        ),
        (
            Language::Svelte,
            "src/a.svelte",
            "<script lang=\"ts\">export function f(x: string | null): number { return x.length; }</script>\n",
        ),
        (
            Language::Python,
            "src/a.py",
            "from typing import Optional\ndef f(x: Optional[str]) -> int:\n    return len(x.upper())\n",
        ),
    ];
    for (language, path, source) in bad_cases {
        assert!(
            findings(*language, path, source)
                .iter()
                .any(|(kind, name)| *kind == CheckKind::PossibleNullAccess && name == "x"),
            "{language:?} bad findings: {:?}",
            findings(*language, path, source)
        );
    }
    let clean_cases: &[(Language, &str, &str)] = &[
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(x: string | null): number { if (x == null) return 0; return x.length; }\n",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(x: string | null): number { return x?.length ?? 0; }\n",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(x: string): number { return x.length; }\n",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(): number { let x: string | null = \"a\"; return x.length; }\n",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(): number { let x: string | null = null; x = \"a\"; return x.length; }\n",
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
