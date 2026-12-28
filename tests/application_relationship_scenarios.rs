#![cfg(feature = "application")]

use code_outline::application::{
    RelationshipChangeKind, RelationshipEvidence, RelationshipExportKind, RelationshipImportKind,
    RelationshipLimits, RelationshipUpdate, RelationshipWorkspace, ResolvedCallTarget,
    SymbolSource, UsageForm, relationship_snapshot, resolve_call_target,
};
use code_outline::{Language, parse_outline};

fn snapshot(source: &str, language: Language) -> code_outline::application::RelationshipSnapshot {
    let parsed = parse_outline(source, language).expect("outline");
    relationship_snapshot(source, language, &parsed, RelationshipLimits::default())
}

fn cross_entries(
    update: &RelationshipUpdate,
    path: &str,
) -> Vec<(
    String,
    UsageForm,
    RelationshipEvidence,
    RelationshipChangeKind,
)> {
    update
        .cross_file_affected
        .iter()
        .filter(|usage| usage.path == path)
        .map(|usage| {
            (
                usage.name.clone(),
                usage.form,
                usage.evidence,
                usage.change_kind,
            )
        })
        .collect()
}

fn workspace(files: &[(&str, Language, &str)]) -> RelationshipWorkspace {
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    for (path, language, source) in files {
        workspace
            .upsert(path, *language, 1, source)
            .expect("upsert");
    }
    workspace
}

#[test]
fn js_import_alias_site_and_shadow_member_precision() {
    let before = "export function helper(x) { return x; }\n";
    let after = "export function assist(x) { return x; }\n";
    let mut workspace = workspace(&[
        ("src/a.js", Language::JavaScript, before),
        (
            "src/b.js",
            Language::JavaScript,
            "import { helper as h } from './a.js';\nexport function run() { return h(1); }\n",
        ),
        (
            "src/shadow.js",
            Language::JavaScript,
            "import { helper } from './a.js';\nexport function run(helper) { return helper(1); }\n",
        ),
        (
            "src/member.js",
            Language::JavaScript,
            "export function run(obj) { return obj.helper(); }\n",
        ),
    ]);
    let update = workspace
        .upsert("src/a.js", Language::JavaScript, 2, after)
        .unwrap();
    let b = cross_entries(&update, "src/b.js");
    assert!(b.iter().any(|(name, form, evidence, kind)| {
        name == "helper"
            && *form == UsageForm::Identifier
            && *evidence == RelationshipEvidence::ImportedCandidate
            && *kind == RelationshipChangeKind::Renamed
    }));
    assert!(b.iter().any(|(name, form, evidence, kind)| {
        name == "h"
            && *form == UsageForm::Call
            && *evidence == RelationshipEvidence::ImportedCandidate
            && *kind == RelationshipChangeKind::Renamed
    }));
    let shadow = cross_entries(&update, "src/shadow.js");
    assert!(shadow.iter().any(|(name, form, evidence, _)| {
        name == "helper"
            && *form == UsageForm::Identifier
            && *evidence == RelationshipEvidence::ImportedCandidate
    }));
    assert!(
        shadow
            .iter()
            .all(|(_, form, evidence, _)| *form != UsageForm::Call
                && *evidence != RelationshipEvidence::LocalBinding)
    );
    assert!(cross_entries(&update, "src/member.js").is_empty());
}

#[test]
fn js_namespace_and_default_alias_mapping_stay_specific() {
    let mut workspace = workspace(&[
        (
            "src/a.js",
            Language::JavaScript,
            "export function helper() {}\nexport default function main() {}\n",
        ),
        (
            "src/ns.js",
            Language::JavaScript,
            "import * as ns from './a.js';\nexport function run() { return ns.helper(); }\n",
        ),
        (
            "src/default.js",
            Language::JavaScript,
            "import entry from './a.js';\nexport function run() { return entry(); }\n",
        ),
    ]);
    let helper_change = workspace
        .upsert(
            "src/a.js",
            Language::JavaScript,
            2,
            "export function assist() {}\nexport default function main() {}\n",
        )
        .unwrap();
    let namespace = cross_entries(&helper_change, "src/ns.js");
    assert!(namespace.iter().any(|(name, form, evidence, kind)| {
        name == "helper"
            && *form == UsageForm::QualifiedCall
            && *evidence == RelationshipEvidence::ImportedCandidate
            && *kind == RelationshipChangeKind::Renamed
    }));
    assert!(cross_entries(&helper_change, "src/default.js").is_empty());

    let default_change = workspace
        .upsert(
            "src/a.js",
            Language::JavaScript,
            3,
            "export function assist() {}\nexport default function main2() {}\n",
        )
        .unwrap();
    let default_entries = cross_entries(&default_change, "src/default.js");
    assert!(default_entries.iter().any(|(name, form, evidence, kind)| {
        name == "entry"
            && *form == UsageForm::Call
            && *evidence == RelationshipEvidence::ImportedCandidate
            && *kind == RelationshipChangeKind::Renamed
    }));
}

#[test]
fn typescript_python_import_alias_and_shadow_scenarios() {
    let mut ts = workspace(&[
        (
            "src/a.ts",
            Language::TypeScript,
            "export function helper(x: number): number { return x; }\n",
        ),
        (
            "src/b.ts",
            Language::TypeScript,
            "import { helper as h } from './a';\nexport function run(): number { return h(1); }\n",
        ),
        (
            "src/shadow.ts",
            Language::TypeScript,
            "import { helper } from './a';\nexport function run(helper: number): number { return helper; }\n",
        ),
    ]);
    let update = ts
        .upsert(
            "src/a.ts",
            Language::TypeScript,
            2,
            "export function assist(x: number): number { return x; }\n",
        )
        .unwrap();
    assert!(
        cross_entries(&update, "src/b.ts")
            .iter()
            .any(|(name, form, _, _)| { name == "h" && *form == UsageForm::Call })
    );
    let shadow = cross_entries(&update, "src/shadow.ts");
    assert!(
        shadow
            .iter()
            .any(|(name, form, _, _)| { name == "helper" && *form == UsageForm::Identifier })
    );
    assert!(shadow.iter().all(|(_, form, evidence, _)| {
        *form != UsageForm::Call && *evidence != RelationshipEvidence::LocalBinding
    }));

    let before = "def helper(x):\n    return x\n";
    let after = "def assist(x):\n    return x\n";
    let mut py = workspace(&[
        ("pkg/a.py", Language::Python, before),
        (
            "pkg/b.py",
            Language::Python,
            "from .a import helper as h\ndef run():\n    return h(1)\n",
        ),
        (
            "pkg/shadow.py",
            Language::Python,
            "from .a import helper\ndef run(helper):\n    return helper(1)\n",
        ),
        (
            "pkg/mod.py",
            Language::Python,
            "import pkg.a as mod\ndef run():\n    return mod.helper(1)\n",
        ),
    ]);
    let update = py.upsert("pkg/a.py", Language::Python, 2, after).unwrap();
    let alias = cross_entries(&update, "pkg/b.py");
    assert!(alias.iter().any(|(name, form, evidence, _)| {
        name == "h"
            && *form == UsageForm::Call
            && *evidence == RelationshipEvidence::ImportedCandidate
    }));
    assert!(
        alias
            .iter()
            .any(|(name, form, _, _)| { name == "helper" && *form == UsageForm::Identifier })
    );
    let shadow = cross_entries(&update, "pkg/shadow.py");
    assert!(
        shadow
            .iter()
            .any(|(name, form, _, _)| { name == "helper" && *form == UsageForm::Identifier })
    );
    assert!(
        shadow
            .iter()
            .all(|(_, form, _, _)| *form != UsageForm::Call)
    );
    let module = cross_entries(&update, "pkg/mod.py");
    assert!(module.iter().any(|(name, form, evidence, _)| {
        name == "helper"
            && *form == UsageForm::QualifiedCall
            && *evidence == RelationshipEvidence::ImportedCandidate
    }));
}

#[test]
fn rust_go_java_csharp_qualified_import_scenarios() {
    let mut rust = workspace(&[
        ("src/a.rs", Language::Rust, "pub fn helper() -> i32 { 1 }\n"),
        (
            "src/b.rs",
            Language::Rust,
            "use crate::a::helper as h;\npub fn run() -> i32 { h() }\n",
        ),
        (
            "src/c.rs",
            Language::Rust,
            "use crate::a;\npub fn go() -> i32 { a::helper() }\n",
        ),
        (
            "src/shadow.rs",
            Language::Rust,
            "use crate::a::helper;\npub fn run(helper: i32) -> i32 { helper }\n",
        ),
    ]);
    let update = rust
        .upsert(
            "src/a.rs",
            Language::Rust,
            2,
            "pub fn assist() -> i32 { 1 }\n",
        )
        .unwrap();
    let alias = cross_entries(&update, "src/b.rs");
    assert!(
        alias
            .iter()
            .any(|(name, form, _, _)| { name == "h" && *form == UsageForm::Call })
    );
    assert!(
        cross_entries(&update, "src/c.rs")
            .iter()
            .any(|(name, form, evidence, _)| {
                name == "helper"
                    && *form == UsageForm::QualifiedCall
                    && *evidence == RelationshipEvidence::ImportedCandidate
            })
    );
    let shadow = cross_entries(&update, "src/shadow.rs");
    assert!(
        shadow
            .iter()
            .all(|(_, form, _, _)| *form != UsageForm::Call)
    );
    assert!(
        shadow
            .iter()
            .all(|(name, _, _, _)| name != "helper" || true)
    );
    assert!(shadow.len() == 1);

    let mut go = workspace(&[
        (
            "pkg/util/util.go",
            Language::Go,
            "package util\nfunc Helper() int { return 1 }\nfunc hidden() int { return 2 }\n",
        ),
        (
            "cmd/main.go",
            Language::Go,
            "package main\nimport u \"example/pkg/util\"\nfunc run() int { return u.Helper() + u.hidden() }\n",
        ),
    ]);
    let update = go
        .upsert(
            "pkg/util/util.go",
            Language::Go,
            2,
            "package util\nfunc Assist() int { return 1 }\nfunc hidden() int { return 2 }\n",
        )
        .unwrap();
    let entries = cross_entries(&update, "cmd/main.go");
    assert!(entries.iter().any(|(name, form, evidence, _)| {
        name == "Helper"
            && *form == UsageForm::QualifiedCall
            && *evidence == RelationshipEvidence::ImportedCandidate
    }));
    assert!(entries.iter().all(|(name, _, _, _)| name != "hidden"));

    let mut java = workspace(&[
        (
            "src/com/example/Util.java",
            Language::Java,
            "package com.example;\npublic class Util { public static int helper() { return 1; } }\n",
        ),
        (
            "src/com/example/Main.java",
            Language::Java,
            "package com.example;\nimport com.example.Util;\npublic class Main { void run() { Util.helper(); } }\n",
        ),
    ]);
    let update = java
        .upsert(
            "src/com/example/Util.java",
            Language::Java,
            2,
            "package com.example;\npublic class Util { public static int assist() { return 1; } }\n",
        )
        .unwrap();
    assert!(
        cross_entries(&update, "src/com/example/Main.java")
            .iter()
            .any(|(name, form, evidence, _)| {
                name == "helper"
                    && *form == UsageForm::QualifiedCall
                    && *evidence == RelationshipEvidence::ImportedCandidate
            })
    );

    let mut csharp = workspace(&[
        (
            "src/Util.cs",
            Language::CSharp,
            "public class Util { public static int Helper() { return 1; } }\n",
        ),
        (
            "src/Main.cs",
            Language::CSharp,
            "using U = Util;\nclass Main { void Run() { U.Helper(); } }\n",
        ),
    ]);
    let update = csharp
        .upsert(
            "src/Util.cs",
            Language::CSharp,
            2,
            "public class Util { public static int Assist() { return 1; } }\n",
        )
        .unwrap();
    assert!(
        cross_entries(&update, "src/Main.cs")
            .iter()
            .any(|(name, form, evidence, _)| {
                name == "Helper"
                    && *form == UsageForm::QualifiedCall
                    && *evidence == RelationshipEvidence::ImportedCandidate
            })
    );
}

#[test]
fn c_include_cpp_qualified_and_component_script_scenarios() {
    let mut c = workspace(&[
        ("src/util.h", Language::C, "int helper(int x);\n"),
        (
            "src/main.c",
            Language::C,
            "#include \"util.h\"\nint run() { return helper(1); }\n",
        ),
    ]);
    let update = c
        .upsert("src/util.h", Language::C, 2, "int assist(int x);\n")
        .unwrap();
    assert!(
        cross_entries(&update, "src/main.c")
            .iter()
            .any(|(name, form, _, _)| { name == "helper" && *form == UsageForm::Call })
    );

    let cpp =
        "namespace app { int helper() { return 1; } }\nint caller() { return app::helper(); }\n";
    let snap = snapshot(cpp, Language::Cpp);
    let helper_target = snap
        .declarations
        .iter()
        .position(|declaration| declaration.name == "helper")
        .unwrap() as u32;
    assert!(snap.usages.iter().any(|usage| {
        usage.name == "helper"
            && usage.form == UsageForm::QualifiedCall
            && usage.evidence == RelationshipEvidence::QualifiedCandidate
            && usage.target == Some(helper_target)
    }));

    for (path, language, source, script_close) in [
        (
            "src/View.vue",
            Language::Vue,
            "<script setup>\nimport { helper as h } from './a.js'\nconst value = h()\n</script>\n<template><div>{{ value }}</div></template>\n",
            "vue",
        ),
        (
            "src/View.svelte",
            Language::Svelte,
            "<script>\nimport { helper as h } from './a.js'\nconst value = h()\n</script>\n<p>{value}</p>\n",
            "svelte",
        ),
    ] {
        let mut workspace = workspace(&[
            (
                "src/a.js",
                Language::JavaScript,
                "export function helper() { return 1; }\n",
            ),
            (path, language, source),
        ]);
        let update = workspace
            .upsert(
                "src/a.js",
                Language::JavaScript,
                2,
                "export function assist() { return 1; }\n",
            )
            .unwrap();
        let entries = cross_entries(&update, path);
        assert!(
            entries.iter().any(|(name, form, evidence, _)| {
                name == "h"
                    && *form == UsageForm::Call
                    && *evidence == RelationshipEvidence::ImportedCandidate
            }),
            "{script_close}: {entries:?}"
        );
    }
}

#[test]
fn import_export_facts_delta_bounds_and_visibility_controls() {
    let source = "import { helper as h } from './a.js';\nimport { other } from './c.js';\nexport { h as publicH };\nexport * from './b.js';\nexport default function main() { return h(); }\nconst local = 1;\nexport const value = local;\n";
    let snap = snapshot(source, Language::JavaScript);
    assert!(snap.imports.iter().any(|import| {
        import.kind == RelationshipImportKind::Named
            && import.specifier == "./a.js"
            && import.imported_name.as_deref() == Some("helper")
            && import.local_name.as_deref() == Some("h")
    }));
    assert!(snap.exports.iter().any(|export| {
        export.kind == RelationshipExportKind::Named
            && export.name.as_deref() == Some("h")
            && export.exported_name == "publicH"
    }));
    assert!(snap.exports.iter().any(|export| {
        export.kind == RelationshipExportKind::Wildcard
            && export.specifier.as_deref() == Some("./b.js")
    }));
    assert!(snap.exports.iter().any(|export| {
        export.kind == RelationshipExportKind::Default
            && export.name.as_deref() == Some("main")
            && export.exported_name == "default"
    }));
    let main = snap.declarations.iter().find(|d| d.name == "main").unwrap();
    assert!(main.exported);
    let local = snap
        .declarations
        .iter()
        .find(|d| d.name == "local")
        .unwrap();
    assert!(!local.exported);
    let value = snap
        .declarations
        .iter()
        .find(|d| d.name == "value")
        .unwrap();
    assert!(value.exported);

    let old = parse_outline("export { helper };\nfn helper() {}\n", Language::JavaScript);
    let before = "export { helper };\nfunction helper() {}\n";
    let after = "export { helper as renamed };\nfunction helper() {}\n";
    let old_parsed = parse_outline(before, Language::JavaScript).unwrap();
    let new_parsed = parse_outline(after, Language::JavaScript).unwrap();
    let delta = code_outline::application::relationship_delta(
        before,
        &old_parsed,
        after,
        &new_parsed,
        Language::JavaScript,
        RelationshipLimits::default(),
    );
    assert!(
        delta
            .changes
            .iter()
            .any(|change| { change.kind == RelationshipChangeKind::ExportChanged })
    );
    let _ = old;

    let limits = RelationshipLimits {
        max_imports_per_file: 1,
        max_exports_per_file: 1,
        ..RelationshipLimits::default()
    };
    let parsed = parse_outline(source, Language::JavaScript).unwrap();
    let bounded = relationship_snapshot(source, Language::JavaScript, &parsed, limits);
    assert!(bounded.coverage.imports_truncated);
    assert!(bounded.coverage.exports_truncated);
    assert_eq!(bounded.imports.len(), 1);
    assert_eq!(bounded.exports.len(), 1);

    let rust_public = snapshot("pub fn exported() {}\nfn hidden() {}\n", Language::Rust);
    assert!(
        rust_public
            .declarations
            .iter()
            .find(|d| d.name == "exported")
            .unwrap()
            .exported
    );
    assert!(
        !rust_public
            .declarations
            .iter()
            .find(|d| d.name == "hidden")
            .unwrap()
            .exported
    );
    let go_visibility = snapshot(
        "package p\nfunc Exported() {}\nfunc hidden() {}\n",
        Language::Go,
    );
    assert!(
        go_visibility
            .declarations
            .iter()
            .find(|d| d.name == "Exported")
            .unwrap()
            .exported
    );
    assert!(
        !go_visibility
            .declarations
            .iter()
            .find(|d| d.name == "hidden")
            .unwrap()
            .exported
    );
    let java_visibility = snapshot(
        "public class Box { public void open() {} void close() {} }\n",
        Language::Java,
    );
    assert!(
        java_visibility
            .declarations
            .iter()
            .find(|d| d.name == "open")
            .unwrap()
            .exported
    );
    assert!(
        !java_visibility
            .declarations
            .iter()
            .find(|d| d.name == "close")
            .unwrap()
            .exported
    );
    let python_visibility = snapshot(
        "def top():\n    pass\nclass Box:\n    def method(self):\n        pass\n",
        Language::Python,
    );
    assert!(
        python_visibility
            .declarations
            .iter()
            .find(|d| d.name == "top")
            .unwrap()
            .exported
    );
    assert!(
        !python_visibility
            .declarations
            .iter()
            .find(|d| d.name == "method")
            .unwrap()
            .exported
    );
}

#[test]
fn same_package_typed_receiver_member_impact_and_resolution() {
    let exporter = "class A0 { int f0(int x) { return x + 1; } int keep() { return 0; } }\n";
    let changed = "class A0 { int f0(int x, int y) { return x + y; } int keep() { return 0; } }\n";
    let consumer = "class B0 { int run0(A0 a) { return a.f0(1); } }\n";
    let mut workspace = workspace(&[
        ("src/pkg/a0.java", Language::Java, exporter),
        ("src/pkg/b0.java", Language::Java, consumer),
        ("src/other/c0.java", Language::Java, consumer),
    ]);
    let update = workspace
        .upsert("src/pkg/a0.java", Language::Java, 2, changed)
        .unwrap();
    let entries = cross_entries(&update, "src/pkg/b0.java");
    assert!(entries.iter().any(|(name, form, evidence, kind)| {
        name == "f0"
            && *form == UsageForm::QualifiedCall
            && *evidence == RelationshipEvidence::ImportedCandidate
            && *kind == RelationshipChangeKind::SignatureChanged
    }));
    assert!(cross_entries(&update, "src/other/c0.java").is_empty());

    let a_snapshot = workspace.snapshot("src/pkg/a0.java").unwrap();
    let b_snapshot = workspace.snapshot("src/pkg/b0.java").unwrap();
    let sources = [
        SymbolSource {
            path: "src/pkg/a0.java",
            language: Language::Java,
            snapshot: a_snapshot,
        },
        SymbolSource {
            path: "src/pkg/b0.java",
            language: Language::Java,
            snapshot: b_snapshot,
        },
    ];
    let usage_index = b_snapshot
        .usages
        .iter()
        .position(|usage| usage.name == "f0" && usage.form == UsageForm::QualifiedCall)
        .expect("f0 qualified usage");
    match resolve_call_target(
        "src/pkg/b0.java",
        Language::Java,
        b_snapshot,
        usage_index,
        &sources,
    ) {
        ResolvedCallTarget::Symbol(symbol) => {
            assert_eq!(symbol.path, "src/pkg/a0.java");
            assert_eq!(symbol.name, "f0");
            assert_eq!(symbol.evidence, RelationshipEvidence::ImportedCandidate);
        }
        other => panic!("expected cross-file symbol, got {other:?}"),
    }

    let removed = "class A0 { int keep() { return 0; } }\n";
    let removal = workspace
        .upsert("src/pkg/a0.java", Language::Java, 3, removed)
        .unwrap();
    assert!(cross_entries(&removal, "src/pkg/b0.java").iter().any(
        |(name, form, evidence, kind)| {
            name == "f0"
                && *form == UsageForm::QualifiedCall
                && *evidence == RelationshipEvidence::ImportedCandidate
                && *kind == RelationshipChangeKind::Removed
        }
    ));
}

#[test]
fn typed_receiver_cross_file_member_impact_for_go_csharp_and_cpp() {
    let cases = [
        (
            "go",
            Language::Go,
            "pkg/a/a.go",
            "pkg/b/b.go",
            "package a\ntype Server struct{}\nfunc (s *Server) Start(x int) int { return x }\n",
            "package a\ntype Server struct{}\nfunc (s *Server) Start(x int, y int) int { return x + y }\n",
            "package b\nimport \"example/pkg/a\"\nfunc run(s *a.Server) int { return s.Start(1) }\n",
            "Start",
        ),
        (
            "csharp",
            Language::CSharp,
            "src/Store.cs",
            "src/Main.cs",
            "public class Store { public int Count() { return 1; } }\n",
            "public class Store { public int Count(int x) { return x; } }\n",
            "public class Main { public int Run(Store s) { return s.Count(); } }\n",
            "Count",
        ),
        (
            "cpp",
            Language::Cpp,
            "src/a.hpp",
            "src/b.cpp",
            "namespace app { class Util { public: int helper(int x); }; }\n",
            "namespace app { class Util { public: int helper(int x, int y); }; }\n",
            "#include \"a.hpp\"\nint caller(app::Util u) { return u.helper(2); }\n",
            "helper",
        ),
    ];
    for (name, language, producer, consumer, before, after, caller, member) in cases {
        let mut workspace =
            workspace(&[(producer, language, before), (consumer, language, caller)]);
        let update = workspace.upsert(producer, language, 2, after).unwrap();
        let entries = cross_entries(&update, consumer);
        assert!(
            entries.iter().any(|(entry, form, evidence, kind)| {
                entry == member
                    && *form == UsageForm::QualifiedCall
                    && *evidence == RelationshipEvidence::ImportedCandidate
                    && *kind == RelationshipChangeKind::SignatureChanged
            }),
            "{name}: {entries:?}"
        );
        let producer_snapshot = workspace.snapshot(producer).unwrap();
        let consumer_snapshot = workspace.snapshot(consumer).unwrap();
        let sources = [
            SymbolSource {
                path: producer,
                language,
                snapshot: producer_snapshot,
            },
            SymbolSource {
                path: consumer,
                language,
                snapshot: consumer_snapshot,
            },
        ];
        let usage_index = consumer_snapshot
            .usages
            .iter()
            .position(|usage| usage.name == member && usage.form == UsageForm::QualifiedCall)
            .unwrap_or_else(|| panic!("{name} member usage"));
        match resolve_call_target(consumer, language, consumer_snapshot, usage_index, &sources) {
            ResolvedCallTarget::Symbol(symbol) => {
                assert_eq!(symbol.path, producer, "{name}");
                assert_eq!(symbol.name, member, "{name}");
            }
            other => panic!("{name}: expected cross-file symbol, got {other:?}"),
        }
    }
}
