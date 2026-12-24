#![cfg(feature = "application")]

use code_outline::Language;
use code_outline::application::{
    CheckKind, CheckLimits, RelationshipLimits, RelationshipWorkspace, TypeKind,
    relationship_snapshot,
};
use code_outline::parse_outline;

fn check_single(language: Language, path: &str, source: &str) -> Vec<(CheckKind, String)> {
    let mut ws = RelationshipWorkspace::new(RelationshipLimits::default());
    ws.upsert(path, language, 1, source).unwrap();
    ws.checks(path, CheckLimits::default())
        .unwrap()
        .findings
        .into_iter()
        .map(|finding| (finding.kind, finding.name))
        .collect()
}

fn assert_bad_clean(
    label: &str,
    language: Language,
    path: &str,
    bad: &str,
    clean: &str,
    expected: CheckKind,
    name: &str,
) {
    let bad_findings = check_single(language, path, bad);
    assert!(
        bad_findings
            .iter()
            .any(|(kind, finding_name)| *kind == expected && finding_name == name),
        "{label}: expected {expected:?}:{name}, got {bad_findings:?}"
    );
    let clean_findings = check_single(language, path, clean);
    assert!(
        clean_findings.is_empty(),
        "{label}: clean source produced {clean_findings:?}"
    );
}

#[test]
#[allow(clippy::type_complexity)]
fn primitive_argument_and_return_contracts_across_typed_languages() {
    let cases: &[(Language, &str, &str, &str, &str, &str, &str, &str)] = &[
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(x: number): number { return x; }\nf(\"s\");\n",
            "export function f(x: number): number { return x; }\nf(1);\n",
            "export function f(): number { return \"s\"; }\n",
            "export function f(): number { return 1; }\n",
            "f",
            "f",
        ),
        (
            Language::Python,
            "src/a.py",
            "def f(x: int) -> int:\n    return x\nf(\"s\")\n",
            "def f(x: int) -> int:\n    return x\nf(1)\n",
            "def f() -> int:\n    return \"s\"\n",
            "def f() -> int:\n    return 1\n",
            "f",
            "f",
        ),
        (
            Language::Rust,
            "src/a.rs",
            "pub fn f(x: i32) -> i32 { x }\npub fn run() { let _ = f(\"s\"); }\n",
            "pub fn f(x: i32) -> i32 { x }\npub fn run() { let _ = f(1); }\n",
            "pub fn f() -> i32 { \"s\" }\n",
            "pub fn f() -> i32 { 1 }\n",
            "f",
            "f",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\nfunc f(x int) int { return x }\nfunc run() { _ = f(\"s\") }\n",
            "package p\nfunc f(x int) int { return x }\nfunc run() { _ = f(1) }\n",
            "package p\nfunc f() int { return \"s\" }\n",
            "package p\nfunc f() int { return 1 }\n",
            "f",
            "f",
        ),
        (
            Language::Java,
            "src/A.java",
            "class A { int f(int x) { return x; } void run() { f(\"s\"); } }\n",
            "class A { int f(int x) { return x; } void run() { f(1); } }\n",
            "class A { int f() { return \"s\"; } }\n",
            "class A { int f() { return 1; } }\n",
            "f",
            "f",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { int F(int x) { return x; } void Run() { F(\"s\"); } }\n",
            "class A { int F(int x) { return x; } void Run() { F(1); } }\n",
            "class A { int F() { return \"s\"; } }\n",
            "class A { int F() { return 1; } }\n",
            "F",
            "F",
        ),
        (
            Language::C,
            "src/a.c",
            "int f(int x) { return x; }\nint run(void) { return f(\"s\"); }\n",
            "int f(int x) { return x; }\nint run(void) { return f(1); }\n",
            "int f(void) { return \"s\"; }\n",
            "int f(void) { return 1; }\n",
            "f",
            "f",
        ),
        (
            Language::Cpp,
            "src/a.cpp",
            "int f(int x) { return x; }\nint run() { return f(\"s\"); }\n",
            "int f(int x) { return x; }\nint run() { return f(1); }\n",
            "int f() { return \"s\"; }\n",
            "int f() { return 1; }\n",
            "f",
            "f",
        ),
        (
            Language::Vue,
            "src/a.vue",
            "<script lang=\"ts\">export function f(x: number): number { return x; } f(\"s\");</script>\n",
            "<script lang=\"ts\">export function f(x: number): number { return x; } f(1);</script>\n",
            "<script lang=\"ts\">export function f(): number { return \"s\"; }</script>\n",
            "<script lang=\"ts\">export function f(): number { return 1; }</script>\n",
            "f",
            "f",
        ),
        (
            Language::Svelte,
            "src/a.svelte",
            "<script lang=\"ts\">export function f(x: number): number { return x; } f(\"s\");</script>\n",
            "<script lang=\"ts\">export function f(x: number): number { return x; } f(1);</script>\n",
            "<script lang=\"ts\">export function f(): number { return \"s\"; }</script>\n",
            "<script lang=\"ts\">export function f(): number { return 1; }</script>\n",
            "f",
            "f",
        ),
    ];
    for (language, path, arg_bad, arg_clean, ret_bad, ret_clean, arg_name, ret_name) in cases {
        assert_bad_clean(
            "wrong argument type",
            *language,
            path,
            arg_bad,
            arg_clean,
            CheckKind::WrongArgumentType,
            arg_name,
        );
        assert_bad_clean(
            "wrong return type",
            *language,
            path,
            ret_bad,
            ret_clean,
            CheckKind::WrongReturnType,
            ret_name,
        );
    }
}

#[test]
#[allow(clippy::type_complexity)]
fn return_flow_contracts_across_typed_languages() {
    let cases: &[(Language, &str, &str, &str, &str, &str, &str)] = &[
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(): number { const x = 1; }\n",
            "export function f(): number { return 1; }\n",
            "export function f(): void { return 1; }\n",
            "export function f(): void { return; }\n",
            "f",
        ),
        (
            Language::Python,
            "src/a.py",
            "def f() -> int:\n    x = 1\n",
            "def f() -> int:\n    return 1\n",
            "def f() -> None:\n    return 1\n",
            "def f() -> None:\n    return\n",
            "f",
        ),
        (
            Language::Rust,
            "src/a.rs",
            "pub fn f() -> i32 { let x = 1; }\n",
            "pub fn f() -> i32 { 1 }\n",
            "pub fn f() { return 1; }\n",
            "pub fn f() { return; }\n",
            "f",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\nfunc f() int { x := 1; _ = x }\n",
            "package p\nfunc f() int { return 1 }\n",
            "package p\nfunc f() { return 1 }\n",
            "package p\nfunc f() { return }\n",
            "f",
        ),
        (
            Language::Java,
            "src/A.java",
            "class A { int f() { int x = 1; } }\n",
            "class A { int f() { return 1; } }\n",
            "class A { void f() { return 1; } }\n",
            "class A { void f() { return; } }\n",
            "f",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { int F() { int x = 1; } }\n",
            "class A { int F() { return 1; } }\n",
            "class A { void F() { return 1; } }\n",
            "class A { void F() { return; } }\n",
            "F",
        ),
        (
            Language::C,
            "src/a.c",
            "int f(void) { int x = 1; }\n",
            "int f(void) { return 1; }\n",
            "void f(void) { return 1; }\n",
            "void f(void) { return; }\n",
            "f",
        ),
        (
            Language::Cpp,
            "src/a.cpp",
            "int f() { int x = 1; }\n",
            "int f() { return 1; }\n",
            "void f() { return 1; }\n",
            "void f() { return; }\n",
            "f",
        ),
        (
            Language::Vue,
            "src/a.vue",
            "<script lang=\"ts\">export function f(): number { const x = 1; }</script>\n",
            "<script lang=\"ts\">export function f(): number { return 1; }</script>\n",
            "<script lang=\"ts\">export function f(): void { return 1; }</script>\n",
            "<script lang=\"ts\">export function f(): void { return; }</script>\n",
            "f",
        ),
        (
            Language::Svelte,
            "src/a.svelte",
            "<script lang=\"ts\">export function f(): number { const x = 1; }</script>\n",
            "<script lang=\"ts\">export function f(): number { return 1; }</script>\n",
            "<script lang=\"ts\">export function f(): void { return 1; }</script>\n",
            "<script lang=\"ts\">export function f(): void { return; }</script>\n",
            "f",
        ),
    ];
    for (language, path, missing_bad, missing_clean, void_bad, void_clean, name) in cases {
        assert_bad_clean(
            "missing return",
            *language,
            path,
            missing_bad,
            missing_clean,
            CheckKind::MissingReturn,
            name,
        );
        assert_bad_clean(
            "unexpected return value",
            *language,
            path,
            void_bad,
            void_clean,
            CheckKind::UnexpectedReturnValue,
            name,
        );
    }
}

#[test]
fn typed_receiver_arity_resolution_across_languages() {
    let cases: &[(Language, &str, &str, &str, &str)] = &[
        (
            Language::TypeScript,
            "src/a.ts",
            "class A { m(x: number): number { return x; } }\nconst a: A = new A();\na.m(1, 2);\n",
            "class A { m(x: number): number { return x; } }\nconst a: A = new A();\na.m(1);\n",
            "m",
        ),
        (
            Language::JavaScript,
            "src/a.js",
            "class A { m(x) { return x; } }\nconst a = new A();\na.m();\n",
            "class A { m(x) { return x; } }\nconst a = new A();\na.m(1);\n",
            "m",
        ),
        (
            Language::Python,
            "src/a.py",
            "class A:\n    def m(self, x: int) -> int:\n        return x\na: A = A()\na.m()\n",
            "class A:\n    def m(self, x: int) -> int:\n        return x\na: A = A()\na.m(1)\n",
            "m",
        ),
        (
            Language::Java,
            "src/A.java",
            "class A { int m(int x) { return x; } void run() { A a = new A(); a.m(); } }\n",
            "class A { int m(int x) { return x; } void run() { A a = new A(); a.m(1); } }\n",
            "m",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { int M(int x) { return x; } void Run() { A a = new A(); a.M(); } }\n",
            "class A { int M(int x) { return x; } void Run() { A a = new A(); a.M(1); } }\n",
            "M",
        ),
        (
            Language::Rust,
            "src/a.rs",
            "struct A;\nimpl A { fn m(&self, x: i32) -> i32 { x } }\npub fn run(a: A) { a.m(); }\n",
            "struct A;\nimpl A { fn m(&self, x: i32) -> i32 { x } }\npub fn run(a: A) { a.m(1); }\n",
            "m",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\ntype A struct{}\nfunc (a A) M(x int) int { return x }\nfunc run(a A) { a.M() }\n",
            "package p\ntype A struct{}\nfunc (a A) M(x int) int { return x }\nfunc run(a A) { a.M(1) }\n",
            "M",
        ),
        (
            Language::Cpp,
            "src/a.cpp",
            "class A { public: int m(int x) { return x; } };\nint run() { A a; return a.m(); }\n",
            "class A { public: int m(int x) { return x; } };\nint run() { A a; return a.m(1); }\n",
            "m",
        ),
    ];
    for (language, path, bad, clean, name) in cases {
        assert_bad_clean(
            "typed receiver arity",
            *language,
            path,
            bad,
            clean,
            CheckKind::WrongArity,
            name,
        );
    }
}

#[test]
fn nested_callable_signatures_and_outer_return_isolation() {
    let cases: &[(Language, &str, &str, &str, &str)] = &[
        (
            Language::JavaScript,
            "src/a.js",
            "export function outer() { function inner(a, b) { return a + b; } return inner(1); }\n",
            "export function outer() { function inner(a, b) { return a + b; } return inner(1, 2); }\n",
            "inner",
        ),
        (
            Language::JavaScript,
            "src/a.js",
            "export function outer() { const inner = (a, b) => a + b; return inner(1); }\n",
            "export function outer() { const inner = (a, b) => a + b; return inner(1, 2); }\n",
            "inner",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "export function outer(): number { const inner = (a: number, b: number): number => a + b; return inner(1); }\n",
            "export function outer(): number { const inner = (a: number, b: number): number => a + b; return inner(1, 2); }\n",
            "inner",
        ),
        (
            Language::Python,
            "src/a.py",
            "def outer():\n    def inner(a, b):\n        return a + b\n    return inner(1)\n",
            "def outer():\n    def inner(a, b):\n        return a + b\n    return inner(1, 2)\n",
            "inner",
        ),
        (
            Language::Rust,
            "src/a.rs",
            "pub fn outer() -> i32 { fn inner(a: i32, b: i32) -> i32 { a + b } inner(1) }\n",
            "pub fn outer() -> i32 { fn inner(a: i32, b: i32) -> i32 { a + b } inner(1, 2) }\n",
            "inner",
        ),
    ];
    for (language, path, bad, clean, name) in cases {
        assert_bad_clean(
            "nested callable arity",
            *language,
            path,
            bad,
            clean,
            CheckKind::WrongArity,
            name,
        );
    }
    // A return inside a nested JS function must not satisfy or contaminate the
    // outer function's return contract.
    let outer_missing = check_single(
        Language::JavaScript,
        "src/a.js",
        "export function outer() { function inner() { return 1; } }\n",
    );
    assert!(outer_missing.is_empty(), "{outer_missing:?}");
    let nested_return = check_single(
        Language::TypeScript,
        "src/a.ts",
        "export function outer(): number { const inner = (): string => { return \"s\"; }; inner(); return 1; }\n",
    );
    assert!(nested_return.is_empty(), "{nested_return:?}");
}

#[test]
fn semantic_contracts_stay_conservative_on_implicit_and_incomplete_types() {
    let clean_cases: &[(Language, &str, &str)] = &[
        (
            Language::Python,
            "src/a.py",
            "def f(x: int) -> bool:\n    return True\nf(True)\n",
        ),
        (
            Language::C,
            "src/a.c",
            "int f(int x) { return x; }\nint run(void) { return f(1); }\n",
        ),
        (
            Language::Cpp,
            "src/a.cpp",
            "int f(bool x) { return x; }\nint run() { return f(1); }\n",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(x: number | null): number { return x ?? 0; }\nf(\"s\");\n",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(x: Array<Array<number>>): number { return x.length; }\nf(\"s\");\n",
        ),
        (Language::C, "src/a.c", "int f(int x);\n"),
        (Language::Java, "src/A.java", "interface A { int f(); }\n"),
        (
            Language::Rust,
            "src/a.rs",
            "pub trait T { fn f(&self) -> i32; }\n",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\nfunc f() (n int) { n = 1; return }\n",
        ),
        (
            Language::Java,
            "src/A.java",
            "class A { A(int x) { } void run() { new A(1); } }\n",
        ),
        (
            Language::TypeScript,
            "src/a.ts",
            "export function f(x: number, y = 2): number { return x + y; }\nf(1);\n",
        ),
        (
            Language::Rust,
            "src/a.rs",
            "pub fn f(c: bool) -> i32 { if c { 1 } else { 2 } }\n",
        ),
    ];
    for (language, path, source) in clean_cases {
        let findings = check_single(*language, path, source);
        assert!(
            findings.is_empty(),
            "{language:?} {source:?} -> {findings:?}"
        );
    }
    // TypeScript bool/number mismatch is real; Python/C/C++ implicit numeric
    // compatibility is intentionally accepted above.
    let ts_bool_number = check_single(
        Language::TypeScript,
        "src/a.ts",
        "export function f(x: number): number { return x; }\nf(true);\n",
    );
    assert!(
        ts_bool_number
            .iter()
            .any(|(kind, name)| *kind == CheckKind::WrongArgumentType && name == "f"),
        "{ts_bool_number:?}"
    );
}

#[test]
fn cross_file_type_contracts_and_imported_typed_receivers() {
    let mut ws = RelationshipWorkspace::new(RelationshipLimits::default());
    ws.upsert(
        "src/a.ts",
        Language::TypeScript,
        1,
        "export class A { m(x: number): number { return x; } }\nexport function f(x: number): number { return x; }\n",
    )
    .unwrap();
    ws.upsert(
        "src/reexport.ts",
        Language::TypeScript,
        1,
        "export { A, f } from \"./a\";\n",
    )
    .unwrap();
    ws.upsert(
        "src/b.ts",
        Language::TypeScript,
        1,
        "import { A, f } from \"./reexport\";\nconst a: A = new A();\na.m(1, 2);\nf(\"s\");\n",
    )
    .unwrap();
    let report = ws.checks("src/b.ts", CheckLimits::default()).unwrap();
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.kind == CheckKind::WrongArity && finding.name == "m"),
        "{report:?}"
    );
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.kind == CheckKind::WrongArgumentType && finding.name == "f"),
        "{report:?}"
    );
    assert!(
        report
            .findings
            .iter()
            .all(|finding| finding.related_path.is_some()),
        "{report:?}"
    );
    ws.upsert(
        "src/b.ts",
        Language::TypeScript,
        2,
        "import { A, f } from \"./reexport\";\nconst a: A = new A();\na.m(1);\nf(1);\n",
    )
    .unwrap();
    let clean = ws.checks("src/b.ts", CheckLimits::default()).unwrap();
    assert!(clean.findings.is_empty(), "{clean:?}");
}

#[test]
fn relationship_snapshot_exposes_contracts_returns_and_receiver_facts() {
    let source = "export function f(x: number): string { return \"s\"; }\nclass A { m(x: number): number { return x; } }\nconst a: A = new A();\na.m(1);\n";
    let parsed = parse_outline(source, Language::TypeScript).unwrap();
    let snapshot = relationship_snapshot(
        source,
        Language::TypeScript,
        &parsed,
        RelationshipLimits::default(),
    );
    let function = snapshot
        .declarations
        .iter()
        .position(|declaration| declaration.name == "f")
        .unwrap();
    let contract = snapshot.contract_for_declaration(function as u32).unwrap();
    assert_eq!(contract.return_type, TypeKind::String);
    assert_eq!(contract.parameter_types, vec![TypeKind::Number]);
    assert!(contract.has_body);
    let returns: Vec<_> = snapshot.returns_for_declaration(function as u32).collect();
    assert_eq!(returns.len(), 1);
    assert!(
        snapshot
            .declarations
            .iter()
            .enumerate()
            .any(|(index, declaration)| {
                declaration.name == "a" && snapshot.declaration_type_name(index as u32) == Some("A")
            })
    );
    let nested = "export function outer() { const inner = (a, b) => a + b; return inner(1, 2); }\n";
    let parsed = parse_outline(nested, Language::JavaScript).unwrap();
    let snapshot = relationship_snapshot(
        nested,
        Language::JavaScript,
        &parsed,
        RelationshipLimits::default(),
    );
    assert!(
        snapshot
            .bindings
            .iter()
            .any(|binding| binding.name == "inner" && binding.callable.is_some())
    );
}

#[test]
fn variable_initializer_contracts_and_non_callable_calls() {
    let initializer_cases: &[(Language, &str, &str, &str, &str)] = &[
        (
            Language::TypeScript,
            "src/a.ts",
            "const x: number = \"s\";\n",
            "const x: number = 1;\n",
            "x",
        ),
        (
            Language::Python,
            "src/a.py",
            "x: int = \"s\"\n",
            "x: int = 1\n",
            "x",
        ),
        (
            Language::Rust,
            "src/a.rs",
            "pub fn run() { let x: i32 = \"s\"; }\n",
            "pub fn run() { let x: i32 = 1; }\n",
            "x",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\nfunc run() { var x int = \"s\"; _ = x }\n",
            "package p\nfunc run() { var x int = 1; _ = x }\n",
            "x",
        ),
        (
            Language::Java,
            "src/A.java",
            "class A { void run() { int x = \"s\"; } }\n",
            "class A { void run() { int x = 1; } }\n",
            "x",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { void Run() { int x = \"s\"; } }\n",
            "class A { void Run() { int x = 1; } }\n",
            "x",
        ),
        (
            Language::C,
            "src/a.c",
            "int run(void) { int x = \"s\"; return x; }\n",
            "int run(void) { int x = 1; return x; }\n",
            "x",
        ),
        (
            Language::Cpp,
            "src/a.cpp",
            "int run() { int x = \"s\"; return x; }\n",
            "int run() { int x = 1; return x; }\n",
            "x",
        ),
        (
            Language::Vue,
            "src/a.vue",
            "<script lang=\"ts\">const x: number = \"s\";</script>\n",
            "<script lang=\"ts\">const x: number = 1;</script>\n",
            "x",
        ),
        (
            Language::Svelte,
            "src/a.svelte",
            "<script lang=\"ts\">const x: number = \"s\";</script>\n",
            "<script lang=\"ts\">const x: number = 1;</script>\n",
            "x",
        ),
    ];
    for (language, path, bad, clean, name) in initializer_cases {
        assert_bad_clean(
            "wrong initializer type",
            *language,
            path,
            bad,
            clean,
            CheckKind::WrongInitializerType,
            name,
        );
    }

    let callable_cases: &[(Language, &str, &str, &str, &str)] = &[
        (
            Language::TypeScript,
            "src/a.ts",
            "const x: number = 1;\nx();\n",
            "const x: number = 1;\n",
            "x",
        ),
        (
            Language::Python,
            "src/a.py",
            "x: int = 1\nx()\n",
            "x: int = 1\n",
            "x",
        ),
        (
            Language::Rust,
            "src/a.rs",
            "pub fn run() { let x: i32 = 1; x(); }\n",
            "pub fn run() { let x: i32 = 1; }\n",
            "x",
        ),
        (
            Language::Go,
            "src/a.go",
            "package p\nfunc run() { var x int = 1; x() }\n",
            "package p\nfunc run() { var x int = 1; _ = x }\n",
            "x",
        ),
        (
            Language::Java,
            "src/A.java",
            "class A { void run() { int x = 1; x(); } }\n",
            "class A { void run() { int x = 1; } }\n",
            "x",
        ),
        (
            Language::CSharp,
            "src/A.cs",
            "class A { void Run() { int x = 1; x(); } }\n",
            "class A { void Run() { int x = 1; } }\n",
            "x",
        ),
        (
            Language::Cpp,
            "src/a.cpp",
            "int run() { int x = 1; return x(); }\n",
            "int run() { int x = 1; return x; }\n",
            "x",
        ),
    ];
    for (language, path, bad, clean, name) in callable_cases {
        assert_bad_clean(
            "call non-callable",
            *language,
            path,
            bad,
            clean,
            CheckKind::CallNonCallable,
            name,
        );
    }
}
