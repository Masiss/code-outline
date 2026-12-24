#![cfg(feature = "application")]

use code_outline::Language;
use code_outline::application::{
    BindingKind, CheckEvidence, CheckKind, CheckLimits, RelationshipLimits, RelationshipWorkspace,
    ResolvedCallTarget, SymbolSource, SymbolVisibility, resolve_call_target,
};

fn workspace_with(files: &[(&str, Language, &str)]) -> RelationshipWorkspace {
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits {
        max_workspace_files: 512,
        max_retained_bytes: 128 * 1024 * 1024,
        ..RelationshipLimits::default()
    });
    for (path, language, source) in files {
        workspace.upsert(path, *language, 1, source).unwrap();
    }
    workspace
}

fn call_usage_index(workspace: &RelationshipWorkspace, path: &str, name: &str) -> usize {
    let snapshot = workspace.snapshot(path).unwrap();
    snapshot
        .usages
        .iter()
        .position(|usage| usage.name == name && usage.form.is_call())
        .unwrap_or_else(|| panic!("missing call usage {name} in {path}"))
}

#[test]
fn foundation_facts_expose_bindings_visibility_and_signatures_across_languages() {
    let cases: &[(Language, &str, &str, SymbolVisibility, u16, u16)] = &[
        (
            Language::JavaScript,
            "export function helper(a, b = 2, ...rest) { return a + b; }\n",
            "helper",
            SymbolVisibility::Public,
            1,
            u16::MAX,
        ),
        (
            Language::TypeScript,
            "export function helper(a: number, b?: number): number { return a + (b ?? 0); }\n",
            "helper",
            SymbolVisibility::Public,
            1,
            2,
        ),
        (
            Language::Python,
            "class C:\n    def helper(self, a, b=2):\n        return a\n",
            "helper",
            SymbolVisibility::Public,
            1,
            2,
        ),
        (
            Language::Rust,
            "pub(crate) fn helper(a: i32, b: i32) -> i32 { a + b }\n",
            "helper",
            SymbolVisibility::Package,
            2,
            2,
        ),
        (
            Language::Go,
            "package p\nfunc helper(a int, b ...int) int { return a }\n",
            "helper",
            SymbolVisibility::Package,
            1,
            u16::MAX,
        ),
        (
            Language::Java,
            "public class A { protected int helper(int a, int b) { return a + b; } }\n",
            "helper",
            SymbolVisibility::Protected,
            2,
            2,
        ),
        (
            Language::CSharp,
            "public class A { private int Helper(int a, int b = 2) { return a + b; } }\n",
            "Helper",
            SymbolVisibility::Private,
            1,
            2,
        ),
        (
            Language::C,
            "static int helper(int a, int b) { return a + b; }\n",
            "helper",
            SymbolVisibility::Local,
            2,
            2,
        ),
        (
            Language::Cpp,
            "int helper(int a, int b = 2) { return a + b; }\n",
            "helper",
            SymbolVisibility::Public,
            1,
            2,
        ),
        (
            Language::Vue,
            "<script lang=\"ts\">\nexport function helper(a: number, b: number) { return a + b; }\n</script>\n",
            "helper",
            SymbolVisibility::Public,
            2,
            2,
        ),
        (
            Language::Svelte,
            "<script lang=\"ts\">\nexport function helper(a: number, b: number) { return a + b; }\n</script>\n",
            "helper",
            SymbolVisibility::Public,
            2,
            2,
        ),
    ];
    for (language, source, name, visibility, min_args, max_args) in cases {
        let workspace = workspace_with(&[("src/a", *language, source)]);
        let snapshot = workspace.snapshot("src/a").unwrap();
        let declaration = snapshot
            .declarations
            .iter()
            .find(|declaration| declaration.name == *name)
            .unwrap_or_else(|| panic!("missing declaration {name} for {language:?}"));
        assert_eq!(declaration.visibility, *visibility, "{language:?}");
        let signature = declaration
            .signature
            .unwrap_or_else(|| panic!("missing signature for {language:?}"));
        assert_eq!(signature.min_args, *min_args, "{language:?}");
        assert_eq!(signature.max_args, *max_args, "{language:?}");
    }

    let workspace = workspace_with(&[(
        "src/a.c",
        Language::C,
        "static int zero(void) { return 0; }\nint unspecified();\n",
    )]);
    let snapshot = workspace.snapshot("src/a.c").unwrap();
    let zero = snapshot
        .declarations
        .iter()
        .find(|declaration| declaration.name == "zero")
        .unwrap();
    assert_eq!(zero.signature.unwrap().max_args, 0);
    let unspecified = snapshot
        .declarations
        .iter()
        .find(|declaration| declaration.name == "unspecified")
        .unwrap();
    assert!(unspecified.signature.unwrap().is_unbounded());

    let workspace = workspace_with(&[(
        "src/a.py",
        Language::Python,
        "def outer(cls):\n    def wrap(cls):\n        return cls\n    return wrap(cls)\n",
    )]);
    let snapshot = workspace.snapshot("src/a.py").unwrap();
    let wrap = snapshot
        .declarations
        .iter()
        .find(|declaration| declaration.name == "wrap")
        .unwrap();
    assert_eq!(
        wrap.signature.unwrap().min_args,
        1,
        "nested cls parameter is not a receiver"
    );
}

#[test]
fn scoped_bindings_shadow_and_resolve_symbol_targets() {
    let workspace = workspace_with(&[
        (
            "src/a.js",
            Language::JavaScript,
            "export function helper(a, b) { return a + b; }\nexport function outer(value) {\n  function inner(value) { return value; }\n  return inner(value);\n}\n",
        ),
        (
            "src/b.js",
            Language::JavaScript,
            "import { helper as h } from './a.js';\nexport function run(value) { return h(value, 1); }\n",
        ),
    ]);
    let a = workspace.snapshot("src/a.js").unwrap();
    let inner_value = a
        .usages
        .iter()
        .enumerate()
        .filter(|(_, usage)| {
            usage.name == "value" && usage.form == code_outline::application::UsageForm::Identifier
        })
        .collect::<Vec<_>>();
    assert_eq!(inner_value.len(), 2);
    let binding_kinds: Vec<BindingKind> = a.bindings.iter().map(|binding| binding.kind).collect();
    assert!(binding_kinds.contains(&BindingKind::Parameter));
    let sources_a = [SymbolSource {
        path: "src/a.js",
        language: Language::JavaScript,
        snapshot: a,
    }];
    let mut resolved_bindings = Vec::new();
    for (index, _) in &inner_value {
        match resolve_call_target("src/a.js", Language::JavaScript, a, *index, &sources_a) {
            ResolvedCallTarget::LocalBinding { binding, kind, .. } => {
                assert_eq!(kind, BindingKind::Parameter);
                resolved_bindings.push(binding);
            }
            other => panic!("expected local binding, got {other:?}"),
        }
    }
    resolved_bindings.sort_unstable();
    resolved_bindings.dedup();
    assert_eq!(
        resolved_bindings.len(),
        2,
        "inner and outer parameter shadowing must resolve distinctly"
    );

    let b = workspace.snapshot("src/b.js").unwrap();
    let sources = [
        SymbolSource {
            path: "src/a.js",
            language: Language::JavaScript,
            snapshot: a,
        },
        SymbolSource {
            path: "src/b.js",
            language: Language::JavaScript,
            snapshot: b,
        },
    ];
    let call = call_usage_index(&workspace, "src/b.js", "h");
    match resolve_call_target("src/b.js", Language::JavaScript, b, call, &sources) {
        ResolvedCallTarget::Symbol(symbol) => {
            assert_eq!(symbol.path, "src/a.js");
            assert_eq!(symbol.name, "helper");
            assert_eq!(symbol.signature.unwrap().min_args, 2);
            assert_eq!(symbol.visibility, SymbolVisibility::Public);
        }
        other => panic!("expected imported symbol, got {other:?}"),
    }
}

#[test]
fn live_checks_detect_wrong_arity_across_all_eleven_frontends() {
    let cases: &[(Language, &str, &str, &str)] = &[
        (
            Language::JavaScript,
            "function f(a, b) { return a + b; }\nf(1);\n",
            "f",
            "function f(a, b) { return a + b; }\nf(1, 2);\n",
        ),
        (
            Language::TypeScript,
            "function f(a: number, b: number): number { return a + b; }\nf(1);\n",
            "f",
            "function f(a: number, b: number): number { return a + b; }\nf(1, 2);\n",
        ),
        (
            Language::Python,
            "def f(a, b):\n    return a + b\nf(1)\n",
            "f",
            "def f(a, b):\n    return a + b\nf(1, 2)\n",
        ),
        (
            Language::Rust,
            "fn f(a: i32, b: i32) -> i32 { a + b }\nfn main() { f(1); }\n",
            "f",
            "fn f(a: i32, b: i32) -> i32 { a + b }\nfn main() { f(1, 2); }\n",
        ),
        (
            Language::Go,
            "package p\nfunc f(a int, b int) int { return a + b }\nfunc main() { f(1) }\n",
            "f",
            "package p\nfunc f(a int, b int) int { return a + b }\nfunc main() { f(1, 2) }\n",
        ),
        (
            Language::Java,
            "class A { void f(int a, int b) {} void g() { f(1); } }\n",
            "f",
            "class A { void f(int a, int b) {} void g() { f(1, 2); } }\n",
        ),
        (
            Language::CSharp,
            "class A { void F(int a, int b) {} void G() { F(1); } }\n",
            "F",
            "class A { void F(int a, int b) {} void G() { F(1, 2); } }\n",
        ),
        (
            Language::C,
            "int f(int a, int b) { return a + b; }\nint g(void) { return f(1); }\n",
            "f",
            "int f(int a, int b) { return a + b; }\nint g(void) { return f(1, 2); }\n",
        ),
        (
            Language::Cpp,
            "int f(int a, int b) { return a + b; }\nint g() { return f(1); }\n",
            "f",
            "int f(int a, int b) { return a + b; }\nint g() { return f(1, 2); }\n",
        ),
        (
            Language::Vue,
            "<script lang=\"ts\">\nfunction f(a: number, b: number) { return a + b; }\nf(1);\n</script>\n",
            "f",
            "<script lang=\"ts\">\nfunction f(a: number, b: number) { return a + b; }\nf(1, 2);\n</script>\n",
        ),
        (
            Language::Svelte,
            "<script lang=\"ts\">\nfunction f(a: number, b: number) { return a + b; }\nf(1);\n</script>\n",
            "f",
            "<script lang=\"ts\">\nfunction f(a: number, b: number) { return a + b; }\nf(1, 2);\n</script>\n",
        ),
    ];
    for (language, broken, name, clean) in cases {
        let workspace = workspace_with(&[("src/a", *language, broken)]);
        let report = workspace.checks("src/a", CheckLimits::default()).unwrap();
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.kind == CheckKind::WrongArity && finding.name == *name)
            .unwrap_or_else(|| {
                panic!(
                    "missing wrong arity for {language:?}: {:?}",
                    report.findings
                )
            });
        assert_eq!(finding.evidence, CheckEvidence::SignatureFact);
        assert_eq!(finding.related_path.as_deref(), Some("src/a"));
        assert!(finding.related_range.is_some());

        let workspace = workspace_with(&[("src/a", *language, clean)]);
        let report = workspace.checks("src/a", CheckLimits::default()).unwrap();
        assert!(
            report
                .findings
                .iter()
                .all(|finding| finding.kind != CheckKind::WrongArity),
            "unexpected arity finding for clean {language:?}: {:?}",
            report.findings
        );
    }
}

#[test]
fn wrong_arity_resolves_imports_namespaces_reexports_and_spreads() {
    let workspace = workspace_with(&[
        (
            "src/a.js",
            Language::JavaScript,
            "export function helper(a, b) { return a + b; }\n",
        ),
        (
            "src/b.js",
            Language::JavaScript,
            "export { helper } from './a.js';\n",
        ),
        (
            "src/c.js",
            Language::JavaScript,
            "import { helper } from './b.js';\nimport * as ns from './a.js';\nexport function run() { return helper(1) + ns.helper(1); }\n",
        ),
    ]);
    let report = workspace
        .checks("src/c.js", CheckLimits::default())
        .unwrap();
    let wrong: Vec<_> = report
        .findings
        .iter()
        .filter(|finding| finding.kind == CheckKind::WrongArity)
        .collect();
    assert_eq!(wrong.len(), 2, "{:?}", report.findings);
    assert!(
        wrong
            .iter()
            .all(|finding| finding.related_path.as_deref() == Some("src/a.js"))
    );

    let mut spread = workspace_with(&[(
        "src/a.js",
        Language::JavaScript,
        "function f(a, b) { return a + b; }\nf(...items);\n",
    )]);
    spread
        .upsert("src/b.js", Language::JavaScript, 1, "function f(a, b) {}\n")
        .unwrap();
    let snapshot = spread.snapshot("src/a.js").unwrap();
    let call = call_usage_index(&spread, "src/a.js", "f");
    assert_eq!(snapshot.usages[call].argument_count, None);
}

#[test]
fn missing_export_exposes_private_declaration_range_from_visibility_facts() {
    let workspace = workspace_with(&[
        ("src/a.rs", Language::Rust, "fn helper() -> i32 { 1 }\n"),
        (
            "src/b.rs",
            Language::Rust,
            "use crate::a::helper;\nfn main() { helper(); }\n",
        ),
    ]);
    let target = workspace.snapshot("src/a.rs").unwrap();
    let private_range = target
        .declarations
        .iter()
        .find(|declaration| declaration.name == "helper")
        .unwrap()
        .name_range;
    assert_eq!(
        target
            .declarations
            .iter()
            .find(|declaration| declaration.name == "helper")
            .unwrap()
            .visibility,
        SymbolVisibility::Private
    );
    let report = workspace
        .checks("src/b.rs", CheckLimits::default())
        .unwrap();
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.kind == CheckKind::MissingExport && finding.name == "helper")
        .unwrap_or_else(|| panic!("missing export finding: {:?}", report.findings));
    assert_eq!(finding.related_path.as_deref(), Some("src/a.rs"));
    assert_eq!(finding.related_range, Some(private_range));
}

#[test]
fn wrong_arity_resolves_cross_file_python_rust_typescript_and_self_methods() {
    let cases: &[(&str, Language, &str, &str, &str, &str)] = &[
        (
            "src/a.py",
            Language::Python,
            "def helper(a, b):\n    return a + b\n",
            "src/b.py",
            "from .a import helper\nhelper(1)\n",
            "helper",
        ),
        (
            "src/a.rs",
            Language::Rust,
            "pub fn helper(a: i32, b: i32) -> i32 { a + b }\n",
            "src/b.rs",
            "use crate::a::helper;\nfn main() { helper(1); }\n",
            "helper",
        ),
        (
            "src/a.ts",
            Language::TypeScript,
            "export function helper(a: number, b: number) { return a + b; }\n",
            "src/b.ts",
            "import { helper } from './a';\nhelper(1);\n",
            "helper",
        ),
        (
            "src/a.py",
            Language::Python,
            "class C:\n    def helper(self, a, b):\n        return a + b\n    def run(self):\n        return self.helper(1)\n",
            "",
            "",
            "helper",
        ),
        (
            "src/a.js",
            Language::JavaScript,
            "class C { helper(a, b) { return a + b; } run() { return this.helper(1); } }\n",
            "",
            "",
            "helper",
        ),
    ];
    for (exporter, language, source, consumer, consumer_source, name) in cases {
        let mut files = vec![(*exporter, *language, *source)];
        let check_path = if consumer.is_empty() {
            *exporter
        } else {
            files.push((*consumer, *language, *consumer_source));
            *consumer
        };
        let workspace = workspace_with(&files);
        let report = workspace
            .checks(check_path, CheckLimits::default())
            .unwrap();
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.kind == CheckKind::WrongArity && finding.name == *name)
            .unwrap_or_else(|| {
                panic!(
                    "missing wrong arity for {language:?} {check_path}: {:?}",
                    report.findings
                )
            });
        assert_eq!(finding.related_path.as_deref(), Some(*exporter));
    }
}
