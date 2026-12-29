#![cfg(all(feature = "application", feature = "grammar-dev"))]

//! Wave 2 vertical validation: L1 Core tree -> L2 declaration facts -> L3
//! scopes/bindings/usages -> L4 imports/cross-file relationship impact.
//! Expected roles are asserted explicitly; known representation losses are
//! recorded in docs/research/WAVE2-VERTICAL-ROLES-20261228.md.

use std::sync::Arc;

use code_outline::Language;
use code_outline::ParseResult;
use code_outline::application::{
    AppSymbolKind, ApplicationRuntime, BindingKind, EvidenceLevel, RelationshipChangeKind,
    RelationshipEvidence, RelationshipLimits, RelationshipWorkspace, RuntimeLimits, SessionBackend,
    UsageForm, relationship_snapshot,
};
use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::facts::declaration_facts_from_tree;
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::registry::find;
use code_outline::parse_outline;

fn core_artifact(language: Language, frontend_id: &str, source: &str) -> Arc<ParseResult> {
    let frontend = find(frontend_id).expect("core frontend");
    let parsed = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(parsed.status, ParseStatus::Complete);
    let facts = declaration_facts_from_tree(frontend, source, &parsed.tree)
        .unwrap_or_else(|| panic!("{frontend_id} facts missing"));
    let mut runtime = ApplicationRuntime::with_defaults();
    let opened = runtime.open(language, source.to_string()).unwrap();
    assert_eq!(opened.backend, SessionBackend::IncrementalCore);
    let _ = runtime
        .declarations(opened.document_id, opened.revision)
        .unwrap();
    let artifact = runtime
        .cached_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("Core-derived artifact materialized by declarations");
    assert_eq!(artifact.declarations.len(), facts.len(), "{frontend_id}");
    for (declaration, fact) in artifact.declarations.iter().zip(&facts) {
        assert_eq!(
            (declaration.name.start(), declaration.name.end()),
            (fact.name.start, fact.name.end)
        );
        assert_eq!(
            (declaration.range.start(), declaration.range.end()),
            (fact.range.start, fact.range.end)
        );
        assert_eq!(
            (declaration.signature.start(), declaration.signature.end()),
            (fact.signature.start, fact.signature.end)
        );
        assert_eq!(
            declaration.parent_scope.map(|scope| scope.index()),
            fact.parent
        );
    }
    artifact
}

fn fixture(path: &str) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn cached_artifact_lazily_matches_core_facts_for_all_eleven_primary_frontends() {
    let cases = [
        (
            Language::JavaScript,
            "javascript",
            "tests/fixtures/real_world/javascript_supported.js",
        ),
        (
            Language::TypeScript,
            "typescript",
            "tests/fixtures/m7/conformance/typescript/representative.ts",
        ),
        (
            Language::Python,
            "python",
            "tests/fixtures/real_world/python_supported.py",
        ),
        (
            Language::Go,
            "go-generated",
            "tests/fixtures/real_world/go_supported.go",
        ),
        (
            Language::Rust,
            "rust-generated",
            "tests/fixtures/m7/conformance/rust/representative.rs",
        ),
        (
            Language::C,
            "c-generated",
            "tests/fixtures/m9/conformance/c/representative.c",
        ),
        (
            Language::Cpp,
            "cpp-generated",
            "tests/fixtures/m9/conformance/cpp/representative.cpp",
        ),
        (
            Language::Java,
            "java-generated",
            "tests/fixtures/m9/conformance/java/Representative.java",
        ),
        (
            Language::CSharp,
            "csharp-generated",
            "tests/fixtures/m7/conformance/csharp/representative.cs",
        ),
        (
            Language::Vue,
            "vue",
            "tests/fixtures/m11/conformance/vue/Representative.vue",
        ),
        (
            Language::Svelte,
            "svelte",
            "tests/fixtures/m11/conformance/svelte/Representative.svelte",
        ),
    ];
    for (language, frontend_id, path) in cases {
        let _ = core_artifact(language, frontend_id, &fixture(path));
    }
}

#[test]
fn typescript_core_artifact_preserves_generic_roles_and_improves_relationship_bindings() {
    let source = fixture("tests/fixtures/m7/conformance/typescript/representative.ts");
    let core = core_artifact(Language::TypeScript, "typescript", &source);
    let legacy = parse_outline(&source, Language::TypeScript).unwrap();
    let core_snapshot = relationship_snapshot(
        &source,
        Language::TypeScript,
        &core,
        RelationshipLimits::default(),
    );
    let legacy_snapshot = relationship_snapshot(
        &source,
        Language::TypeScript,
        &legacy,
        RelationshipLimits::default(),
    );

    let run_index = core_snapshot
        .declarations
        .iter()
        .position(|declaration| declaration.name == "run")
        .expect("run declaration");
    let run = &core_snapshot.declarations[run_index];
    assert_eq!(run.kind, AppSymbolKind::Function);
    assert_eq!(
        run.signature
            .map(|signature| (signature.min_args, signature.max_args)),
        Some((2, 2))
    );
    let binding_names: Vec<&str> = core_snapshot
        .bindings
        .iter()
        .map(|binding| binding.name.as_str())
        .collect();
    assert!(binding_names.contains(&"repo"), "{binding_names:?}");
    assert!(binding_names.contains(&"id"), "{binding_names:?}");
    assert!(core_snapshot.bindings.iter().any(|binding| {
        binding.name == "repo"
            && binding.kind == BindingKind::Parameter
            && binding.scope_range.start == run.range.start
            && binding.scope_range.end == run.range.end
    }));
    let repo_at = source.find("repo.load").unwrap() as u32;
    let core_repo_usage = core_snapshot
        .usages
        .iter()
        .find(|usage| usage.name == "repo" && usage.range.start == repo_at)
        .expect("repo usage inside run body");
    assert_eq!(core_repo_usage.enclosing, Some(run_index as u32));
    assert_eq!(core_repo_usage.evidence, RelationshipEvidence::LocalBinding);
    let legacy_binding_names: Vec<&str> = legacy_snapshot
        .bindings
        .iter()
        .map(|binding| binding.name.as_str())
        .collect();
    assert!(!legacy_binding_names.contains(&"repo"));
    assert!(
        !legacy_snapshot.bindings.iter().any(|binding| {
            binding.scope_range.start == run.range.start && binding.name == "repo"
        })
    );
}

#[test]
fn typescript_core_artifact_preserves_imports_exports_and_cross_file_impact() {
    let exporter = "export function alpha(x: number) { return x + 1; }\n";
    let importer =
        "import { alpha } from './a';\nexport function run(y: number) { return alpha(y); }\n";
    let export_core = core_artifact(Language::TypeScript, "typescript", exporter);
    let import_core = core_artifact(Language::TypeScript, "typescript", importer);
    let snapshot = relationship_snapshot(
        importer,
        Language::TypeScript,
        &import_core,
        RelationshipLimits::default(),
    );
    assert_eq!(snapshot.imports.len(), 1);
    assert_eq!(snapshot.imports[0].imported_name.as_deref(), Some("alpha"));
    assert_eq!(snapshot.imports[0].local_name.as_deref(), Some("alpha"));
    assert!(
        snapshot
            .declarations
            .iter()
            .any(|declaration| declaration.name == "run" && declaration.exported)
    );

    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    workspace
        .upsert_parsed("src/a.ts", Language::TypeScript, 1, exporter, &export_core)
        .unwrap();
    workspace
        .upsert_parsed("src/b.ts", Language::TypeScript, 1, importer, &import_core)
        .unwrap();
    let renamed = "export function beta(x: number) { return x + 1; }\n";
    let renamed_core = core_artifact(Language::TypeScript, "typescript", renamed);
    let update = workspace
        .upsert_parsed("src/a.ts", Language::TypeScript, 2, renamed, &renamed_core)
        .unwrap();
    let affected = update
        .cross_file_affected
        .iter()
        .find(|usage| {
            usage.path == "src/b.ts" && usage.name == "alpha" && usage.form == UsageForm::Call
        })
        .expect("cross-file import rename call candidate");
    assert_eq!(affected.evidence, RelationshipEvidence::ImportedCandidate);
    assert_eq!(affected.change_kind, RelationshipChangeKind::Renamed);
}

#[test]
fn vue_and_svelte_core_artifacts_preserve_script_roles_in_relationships() {
    for (language, path, frontend_id) in [
        (
            Language::Vue,
            "tests/fixtures/m11/conformance/vue/Representative.vue",
            "vue",
        ),
        (
            Language::Svelte,
            "tests/fixtures/m11/conformance/svelte/Representative.svelte",
            "svelte",
        ),
    ] {
        let source = fixture(path);
        let core = core_artifact(language, frontend_id, &source);
        let legacy = parse_outline(&source, language).unwrap();
        let core_snapshot =
            relationship_snapshot(&source, language, &core, RelationshipLimits::default());
        let legacy_snapshot =
            relationship_snapshot(&source, language, &legacy, RelationshipLimits::default());
        let run_index = core_snapshot
            .declarations
            .iter()
            .position(|declaration| declaration.name == "run")
            .expect("run declaration");
        let run = &core_snapshot.declarations[run_index];
        assert_eq!(
            run.signature.map(|signature| signature.param_count),
            Some(2),
            "{language:?}"
        );
        assert!(core_snapshot.bindings.iter().any(|binding| {
            binding.name == "repo"
                && binding.kind == BindingKind::Parameter
                && binding.scope_range.start == run.range.start
        }));
        let repo_at = source.find("repo.load").unwrap() as u32;
        assert!(core_snapshot.usages.iter().any(|usage| {
            usage.name == "repo"
                && usage.range.start == repo_at
                && usage.enclosing == Some(run_index as u32)
                && usage.evidence == RelationshipEvidence::LocalBinding
        }));
        assert!(
            !legacy_snapshot
                .bindings
                .iter()
                .any(|binding| binding.name == "repo")
        );
    }
}

#[test]
fn go_core_artifact_preserves_declarations_relationships_and_bindings() {
    let source = fixture("tests/fixtures/real_world/go_supported.go");
    let core = core_artifact(Language::Go, "go-generated", &source);
    let legacy = parse_outline(&source, Language::Go).unwrap();
    let core_snapshot =
        relationship_snapshot(&source, Language::Go, &core, RelationshipLimits::default());
    let legacy_snapshot = relationship_snapshot(
        &source,
        Language::Go,
        &legacy,
        RelationshipLimits::default(),
    );
    // Go Core facts currently exclude leading declaration keywords/doc trivia
    // from ranges, so compare role fields and downstream layers exactly.
    let core_roles: Vec<_> = core_snapshot
        .declarations
        .iter()
        .map(|declaration| {
            (
                declaration.name.as_str(),
                declaration.kind,
                declaration.parent,
                declaration.member,
                declaration.exported,
                declaration.visibility,
                declaration.signature,
            )
        })
        .collect();
    let legacy_roles: Vec<_> = legacy_snapshot
        .declarations
        .iter()
        .map(|declaration| {
            (
                declaration.name.as_str(),
                declaration.kind,
                declaration.parent,
                declaration.member,
                declaration.exported,
                declaration.visibility,
                declaration.signature,
            )
        })
        .collect();
    assert_eq!(core_roles, legacy_roles);
    assert_eq!(core_snapshot.usages, legacy_snapshot.usages);
    assert_eq!(core_snapshot.bindings, legacy_snapshot.bindings);
    assert_eq!(core_snapshot.imports, legacy_snapshot.imports);
    assert_eq!(core_snapshot.exports, legacy_snapshot.exports);
    let start = core_snapshot
        .declarations
        .iter()
        .find(|declaration| declaration.name == "Start")
        .expect("Start method");
    assert_eq!(start.parent, Some(1));
    assert!(start.member);
    assert!(start.exported);
}

#[test]
fn java_token_header_core_artifact_preserves_relationship_roles() {
    let source = fixture("tests/fixtures/m9/conformance/java/Representative.java");
    let core = core_artifact(Language::Java, "java-generated", &source);
    let snapshot = relationship_snapshot(
        &source,
        Language::Java,
        &core,
        RelationshipLimits::default(),
    );
    let class = snapshot
        .declarations
        .iter()
        .find(|declaration| declaration.name == "MemoryRepository")
        .expect("class");
    assert_eq!(class.kind, AppSymbolKind::Class);
    assert!(class.exported);
    let class_index = snapshot
        .declarations
        .iter()
        .position(|declaration| declaration.name == "MemoryRepository")
        .unwrap() as u32;
    let items = snapshot
        .declarations
        .iter()
        .find(|declaration| declaration.name == "items")
        .expect("field");
    assert_eq!(items.kind, AppSymbolKind::Value);
    assert_eq!(items.parent, Some(class_index));
    assert!(items.member);
    assert_eq!(
        items.visibility,
        code_outline::application::SymbolVisibility::Private
    );
    let find = snapshot
        .declarations
        .iter()
        .find(|declaration| declaration.name == "find" && declaration.parent == Some(class_index))
        .expect("find method");
    assert_eq!(find.kind, AppSymbolKind::Function);
    assert!(find.member);
    assert_eq!(
        find.visibility,
        code_outline::application::SymbolVisibility::Public
    );
    assert_eq!(
        find.signature.map(|signature| signature.param_count),
        Some(1)
    );
    assert_eq!(snapshot.imports.len(), 2);
    assert!(
        snapshot
            .bindings
            .iter()
            .any(|binding| binding.name == "id" && binding.kind == BindingKind::Parameter)
    );
    assert!(!snapshot.bindings.is_empty());
    assert!(!snapshot.usages.is_empty());
}

#[test]
fn c_and_cpp_token_header_core_artifacts_preserve_member_roles() {
    let c_source = fixture("tests/fixtures/m9/conformance/c/representative.c");
    let c_core = core_artifact(Language::C, "c-generated", &c_source);
    let c_snapshot = relationship_snapshot(
        &c_source,
        Language::C,
        &c_core,
        RelationshipLimits::default(),
    );
    let node_index = c_snapshot
        .declarations
        .iter()
        .position(|declaration| declaration.name == "Node")
        .unwrap() as u32;
    let value = c_snapshot
        .declarations
        .iter()
        .find(|declaration| declaration.name == "value")
        .expect("struct field");
    assert_eq!(value.kind, AppSymbolKind::Value);
    assert_eq!(value.parent, Some(node_index));
    assert!(value.member);
    let checksum = c_snapshot
        .declarations
        .iter()
        .find(|declaration| declaration.name == "checksum")
        .expect("function");
    assert_eq!(
        checksum
            .signature
            .map(|signature| (signature.min_args, signature.max_args)),
        Some((2, 2))
    );
    assert!(
        c_snapshot
            .bindings
            .iter()
            .any(|binding| binding.name == "data" && binding.kind == BindingKind::Parameter)
    );
    assert!(
        c_snapshot
            .bindings
            .iter()
            .any(|binding| binding.name == "len" && binding.kind == BindingKind::Parameter)
    );

    let cpp_source = fixture("tests/fixtures/m9/conformance/cpp/representative.cpp");
    let cpp_core = core_artifact(Language::Cpp, "cpp-generated", &cpp_source);
    let cpp_snapshot = relationship_snapshot(
        &cpp_source,
        Language::Cpp,
        &cpp_core,
        RelationshipLimits::default(),
    );
    assert!(
        cpp_snapshot
            .declarations
            .iter()
            .any(|declaration| declaration.name == "demo::inventory"
                && declaration.kind == AppSymbolKind::Module)
    );
    let store = cpp_snapshot
        .declarations
        .iter()
        .find(|declaration| declaration.name == "Store" && declaration.kind == AppSymbolKind::Class)
        .expect("Store class");
    let store_index = cpp_snapshot
        .declarations
        .iter()
        .position(|declaration| {
            declaration.name == "Store" && declaration.kind == AppSymbolKind::Class
        })
        .unwrap() as u32;
    assert_eq!(store.parent, Some(0));
    let items = cpp_snapshot
        .declarations
        .iter()
        .find(|declaration| declaration.name == "items_")
        .expect("class field");
    assert_eq!(items.parent, Some(store_index));
    assert!(items.member);
    assert!(
        cpp_snapshot
            .declarations
            .iter()
            .any(|declaration| declaration.name == "add" && declaration.member)
    );
}

#[test]
fn rust_core_artifact_relationship_declarations_have_no_generic_token_leaks() {
    let source = fixture("tests/fixtures/m7/conformance/rust/representative.rs");
    let core = core_artifact(Language::Rust, "rust-generated", &source);
    let snapshot = relationship_snapshot(
        &source,
        Language::Rust,
        &core,
        RelationshipLimits::default(),
    );
    let names: Vec<&str> = snapshot
        .declarations
        .iter()
        .map(|declaration| declaration.name.as_str())
        .collect();
    for leaked in ["K", "V", "HashMap", "usize"] {
        assert!(!names.contains(&leaked), "leaked {leaked}: {names:?}");
    }
    for expected in [
        "Store",
        "values",
        "limit",
        "Lookup",
        "get",
        "LoadError",
        "Missing",
        "Invalid",
        "code",
        "load",
        "nested",
        "LIMIT",
        "visible",
    ] {
        assert!(names.contains(&expected), "missing {expected}: {names:?}");
    }
    let store_index = snapshot
        .declarations
        .iter()
        .position(|declaration| declaration.name == "Store")
        .unwrap() as u32;
    for field in ["values", "limit"] {
        let declaration = snapshot
            .declarations
            .iter()
            .find(|declaration| declaration.name == field)
            .expect("rust struct field");
        assert_eq!(declaration.parent, Some(store_index));
        assert!(declaration.member, "{field}");
    }
    let load_error = snapshot
        .declarations
        .iter()
        .position(|declaration| declaration.name == "LoadError")
        .unwrap() as u32;
    for variant in ["Missing", "Invalid"] {
        let declaration = snapshot
            .declarations
            .iter()
            .find(|declaration| declaration.name == variant)
            .expect("rust enum variant");
        assert_eq!(declaration.parent, Some(load_error));
        assert!(declaration.member, "{variant}");
    }
    assert_eq!(
        snapshot
            .declarations
            .iter()
            .filter(|declaration| declaration.name == "get"
                && declaration.parent == Some(store_index)
                && declaration.member)
            .count(),
        1
    );
    let load = snapshot
        .declarations
        .iter()
        .find(|declaration| declaration.name == "load")
        .expect("load function");
    assert_eq!(
        load.signature.map(|signature| signature.param_count),
        Some(3)
    );
    assert!(!snapshot.bindings.is_empty());
    assert!(!snapshot.usages.is_empty());
}

#[test]
fn python_core_artifact_promotes_class_fields_without_losing_bindings() {
    let source = fixture("tests/fixtures/real_world/python_supported.py");
    let core = core_artifact(Language::Python, "python", &source);
    let legacy = parse_outline(&source, Language::Python).unwrap();
    let core_snapshot = relationship_snapshot(
        &source,
        Language::Python,
        &core,
        RelationshipLimits::default(),
    );
    let legacy_snapshot = relationship_snapshot(
        &source,
        Language::Python,
        &legacy,
        RelationshipLimits::default(),
    );
    let core_names: Vec<&str> = core_snapshot
        .declarations
        .iter()
        .map(|declaration| declaration.name.as_str())
        .collect();
    let legacy_names: Vec<&str> = legacy_snapshot
        .declarations
        .iter()
        .map(|declaration| declaration.name.as_str())
        .collect();
    assert_eq!(
        core_names,
        ["classify", "wrapped", "Service", "field", "run"]
    );
    assert_eq!(legacy_names, ["classify", "wrapped", "Service", "run"]);
    let service = core_snapshot
        .declarations
        .iter()
        .position(|declaration| declaration.name == "Service")
        .unwrap() as u32;
    let field = core_snapshot
        .declarations
        .iter()
        .find(|declaration| declaration.name == "field")
        .expect("class field declaration");
    assert_eq!(field.kind, AppSymbolKind::Value);
    assert_eq!(field.parent, Some(service));
    assert!(field.member);
    assert!(
        !core_snapshot
            .bindings
            .iter()
            .any(|binding| binding.name == "field")
    );
    let semantic_field = core_snapshot
        .semantics
        .as_ref()
        .unwrap()
        .variables
        .iter()
        .find(|variable| variable.name == "field")
        .unwrap();
    let field_index = core_snapshot
        .declarations
        .iter()
        .position(|declaration| declaration.name == "field")
        .unwrap() as u32;
    assert_eq!(semantic_field.declaration, Some(field_index));
    let core_bindings: Vec<(&str, code_outline::application::BindingKind)> = core_snapshot
        .bindings
        .iter()
        .map(|binding| (binding.name.as_str(), binding.kind))
        .filter(|(name, _)| *name != "field")
        .collect();
    let legacy_bindings: Vec<(&str, code_outline::application::BindingKind)> = legacy_snapshot
        .bindings
        .iter()
        .map(|binding| (binding.name.as_str(), binding.kind))
        .filter(|(name, _)| *name != "field")
        .collect();
    assert_eq!(core_bindings, legacy_bindings);
    let core_usages: Vec<_> = core_snapshot
        .usages
        .iter()
        .map(|usage| (usage.name.as_str(), usage.range, usage.form, usage.evidence))
        .collect();
    let legacy_usages: Vec<_> = legacy_snapshot
        .usages
        .iter()
        .map(|usage| (usage.name.as_str(), usage.range, usage.form, usage.evidence))
        .collect();
    assert_eq!(core_usages, legacy_usages);
    assert_eq!(core_snapshot.imports, legacy_snapshot.imports);
    assert_eq!(core_snapshot.exports, legacy_snapshot.exports);
}

#[test]
fn core_artifact_declarations_keep_evidence_and_revision_bound_dtos() {
    let source = fixture("tests/fixtures/real_world/go_supported.go");
    let mut runtime = ApplicationRuntime::with_defaults();
    let opened = runtime.open(Language::Go, source).unwrap();
    let declarations = runtime
        .declarations(opened.document_id, opened.revision)
        .unwrap();
    let artifact = runtime
        .cached_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("materialized core artifact");
    assert!(!artifact.declarations.is_empty());
    assert!(
        declarations
            .iter()
            .all(|declaration| declaration.evidence == EvidenceLevel::Candidate)
    );
}

#[test]
fn diagnostic_summary_initial_lowering_preserves_cross_item_ownership() {
    let go = "package p\n\ntype Server struct{}\nfunc (s *Server) Start() {}\n";
    let mut runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = runtime
        .open_shared_with_declaration_lowering(Language::Go, Arc::from(go))
        .unwrap();
    let artifact = runtime
        .lower_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("go summary facts");
    let start = artifact
        .declarations
        .iter()
        .position(|declaration| {
            &go[declaration.name.start() as usize..declaration.name.end() as usize] == "Start"
        })
        .expect("Start fact");
    assert_eq!(
        artifact.declarations[start]
            .parent_scope
            .map(|scope| scope.index()),
        Some(0)
    );

    let cs = "namespace Demo.Core;\npublic class Store {}\n";
    let mut runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = runtime
        .open_shared_with_declaration_lowering(Language::CSharp, Arc::from(cs))
        .unwrap();
    let artifact = runtime
        .lower_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("csharp summary facts");
    let store = artifact
        .declarations
        .iter()
        .position(|declaration| {
            &cs[declaration.name.start() as usize..declaration.name.end() as usize] == "Store"
        })
        .expect("Store fact");
    assert_eq!(
        artifact.declarations[store]
            .parent_scope
            .map(|scope| scope.index()),
        Some(0)
    );
}

#[test]
fn enum_record_and_rust_member_facts_survive_into_relationships() {
    let java_source = "enum Mode { READY, BUSY(2); private int v; int code() { return v; } }\nrecord Point(int x, int y) { int sum() { return x + y; } }\n";
    let java = core_artifact(Language::Java, "java-generated", java_source);
    let java_snapshot = relationship_snapshot(
        java_source,
        Language::Java,
        &java,
        RelationshipLimits::default(),
    );
    let mode = java_snapshot
        .declarations
        .iter()
        .position(|declaration| declaration.name == "Mode")
        .expect("Mode enum") as u32;
    for member in ["READY", "BUSY", "v", "code"] {
        let declaration = java_snapshot
            .declarations
            .iter()
            .find(|declaration| declaration.name == member)
            .unwrap_or_else(|| panic!("missing Java member {member}"));
        assert_eq!(declaration.parent, Some(mode), "{member}");
        assert!(declaration.member, "{member}");
    }
    let point = java_snapshot
        .declarations
        .iter()
        .position(|declaration| declaration.name == "Point")
        .expect("Point record") as u32;
    for member in ["x", "y", "sum"] {
        let declaration = java_snapshot
            .declarations
            .iter()
            .find(|declaration| declaration.name == member)
            .unwrap_or_else(|| panic!("missing Java record member {member}"));
        assert_eq!(declaration.parent, Some(point), "{member}");
        assert!(declaration.member, "{member}");
    }

    let cs_source = "namespace N;\npublic enum Status { Ready, Busy = 2 }\npublic record Item(string Name, int Size);\n";
    let csharp = core_artifact(Language::CSharp, "csharp-generated", cs_source);
    let cs_snapshot = relationship_snapshot(
        cs_source,
        Language::CSharp,
        &csharp,
        RelationshipLimits::default(),
    );
    let status = cs_snapshot
        .declarations
        .iter()
        .position(|declaration| declaration.name == "Status")
        .expect("Status enum") as u32;
    for member in ["Ready", "Busy"] {
        let declaration = cs_snapshot
            .declarations
            .iter()
            .find(|declaration| declaration.name == member)
            .unwrap_or_else(|| panic!("missing C# enum member {member}"));
        assert_eq!(declaration.parent, Some(status), "{member}");
        assert!(declaration.member, "{member}");
    }
    let item = cs_snapshot
        .declarations
        .iter()
        .position(|declaration| declaration.name == "Item")
        .expect("Item record") as u32;
    for member in ["Name", "Size"] {
        let declaration = cs_snapshot
            .declarations
            .iter()
            .find(|declaration| declaration.name == member)
            .unwrap_or_else(|| panic!("missing C# record member {member}"));
        assert_eq!(declaration.parent, Some(item), "{member}");
        assert!(declaration.member, "{member}");
    }

    let c_source = "enum Status { STATUS_OK, STATUS_BUSY = 2 };\n";
    let c = core_artifact(Language::C, "c-generated", c_source);
    let c_snapshot =
        relationship_snapshot(c_source, Language::C, &c, RelationshipLimits::default());
    let c_status = c_snapshot
        .declarations
        .iter()
        .position(|declaration| declaration.name == "Status")
        .expect("C enum") as u32;
    for member in ["STATUS_OK", "STATUS_BUSY"] {
        let declaration = c_snapshot
            .declarations
            .iter()
            .find(|declaration| declaration.name == member)
            .unwrap();
        assert_eq!(declaration.parent, Some(c_status), "{member}");
        assert!(declaration.member, "{member}");
    }
}

#[test]
fn python_chained_destructuring_and_nested_assignment_facts_reach_relationships() {
    let source = "left, (middle, right) = values\nclass C:\n    if flag:\n        first = second = 1\n    label, count = data\n";
    let core = core_artifact(Language::Python, "python", source);
    let snapshot = relationship_snapshot(
        source,
        Language::Python,
        &core,
        RelationshipLimits::default(),
    );
    let names: Vec<&str> = snapshot
        .declarations
        .iter()
        .map(|declaration| declaration.name.as_str())
        .collect();
    for expected in [
        "left", "middle", "right", "C", "first", "second", "label", "count",
    ] {
        assert!(names.contains(&expected), "missing Python fact {expected}");
    }
    for module_name in ["left", "middle", "right"] {
        let declaration = snapshot
            .declarations
            .iter()
            .find(|declaration| declaration.name == module_name)
            .unwrap();
        assert_eq!(declaration.kind, AppSymbolKind::Value);
        assert_eq!(declaration.parent, None, "{module_name}");
        assert!(!declaration.member, "{module_name}");
    }
    let class_index = snapshot
        .declarations
        .iter()
        .position(|declaration| declaration.name == "C")
        .unwrap() as u32;
    for member in ["first", "second", "label", "count"] {
        let declaration = snapshot
            .declarations
            .iter()
            .find(|declaration| declaration.name == member)
            .unwrap();
        assert_eq!(declaration.kind, AppSymbolKind::Value, "{member}");
        assert_eq!(declaration.parent, Some(class_index), "{member}");
        assert!(declaration.member, "{member}");
    }
}
