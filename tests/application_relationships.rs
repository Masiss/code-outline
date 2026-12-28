#![cfg(feature = "application")]

use code_outline::Language;
use code_outline::application::{
    RelationshipChangeKind, RelationshipError, RelationshipEvidence, RelationshipIndex,
    RelationshipLimits, RelationshipSnapshot, RelationshipUpdateContext, RelationshipWorkspace,
    UsageForm, relationship_delta, relationship_snapshot,
};
use code_outline::parse_outline;

fn snapshot(source: &str, language: Language) -> RelationshipSnapshot {
    let parsed = parse_outline(source, language).unwrap();
    relationship_snapshot(source, language, &parsed, RelationshipLimits::default())
}

fn delta(
    before: &str,
    after: &str,
    language: Language,
) -> code_outline::application::RelationshipDelta {
    let old = parse_outline(before, language).unwrap();
    let new = parse_outline(after, language).unwrap();
    relationship_delta(
        before,
        &old,
        after,
        &new,
        language,
        RelationshipLimits::default(),
    )
}

fn usage_names(
    snapshot: &RelationshipSnapshot,
    name: &str,
) -> Vec<(UsageForm, RelationshipEvidence, Option<u32>)> {
    snapshot
        .usages
        .iter()
        .filter(|usage| usage.name == name)
        .map(|usage| (usage.form, usage.evidence, usage.target))
        .collect()
}

#[test]
fn relationship_facts_cover_declarations_containment_and_lexical_candidates() {
    let rust = "struct Parser {}\nimpl Parser {\n    fn parse(&self) {}\n}\nfn caller() {\n    let p = Parser {};\n    Parser::parse();\n    p.parse();\n    parse();\n}\n";
    let snap = snapshot(rust, Language::Rust);
    assert!(snap.coverage.lexical_usages);
    assert!(!snap.coverage.truncated());
    assert_eq!(snap.source_bytes as usize, rust.len());
    let parse = snap
        .declarations
        .iter()
        .position(|d| d.name == "parse")
        .unwrap();
    let parent = snap.declarations[parse]
        .parent
        .expect("method has enclosing container");
    assert_eq!(snap.declarations[parent as usize].name, "Parser");
    assert!(snap.declarations[parse].evidence == RelationshipEvidence::SyntaxFact);
    let qualified = snap
        .usages
        .iter()
        .find(|u| u.name == "parse" && u.form == UsageForm::QualifiedCall)
        .unwrap();
    assert_eq!(qualified.evidence, RelationshipEvidence::QualifiedCandidate);
    assert_eq!(qualified.target, Some(parse as u32));
    let member_unknown = snap
        .usages
        .iter()
        .find(|u| {
            u.name == "parse"
                && u.form == UsageForm::QualifiedCall
                && u.range.start != qualified.range.start
        })
        .unwrap();
    assert_eq!(member_unknown.evidence, RelationshipEvidence::Unresolved);
    let bare = snap
        .usages
        .iter()
        .find(|u| u.name == "parse" && u.form == UsageForm::Call)
        .unwrap();
    assert_eq!(bare.evidence, RelationshipEvidence::LexicalCandidate);
    assert!(bare.enclosing.is_some());
    let declaration = &snap.declarations[parse];
    assert!(snap.usages.iter().all(|usage| {
        usage.range.start != declaration.name_range.start
            && usage.range.end != declaration.name_range.end
    }));
    assert!(snap.retained_bytes() > std::mem::size_of::<RelationshipSnapshot>());

    let qualified_reference = "struct Parser {}\nimpl Parser { fn parse(&self) {} }\nfn caller() { let f = Parser::parse; let p = Parser {}; let g = p.parse; }\n";
    let snap = snapshot(qualified_reference, Language::Rust);
    assert!(snap.usages.iter().any(|u| u.name == "parse"
        && u.form == UsageForm::Qualified
        && u.evidence == RelationshipEvidence::QualifiedCandidate));
    assert!(snap.usages.iter().any(|u| u.name == "parse"
        && u.form == UsageForm::Qualified
        && u.evidence == RelationshipEvidence::Unresolved));

    let py = "class Outer:\n    class Inner:\n        def method(self):\n            return 1\nOuter.Inner.method()\nOther.Inner.method()\n";
    let snap = snapshot(py, Language::Python);
    let method = snap
        .declarations
        .iter()
        .position(|d| d.name == "method")
        .unwrap();
    let exact = snap
        .usages
        .iter()
        .find(|u| {
            u.name == "method"
                && u.form == UsageForm::QualifiedCall
                && u.evidence == RelationshipEvidence::QualifiedCandidate
        })
        .unwrap();
    assert_eq!(exact.target, Some(method as u32));
    assert!(snap.usages.iter().any(|u| u.name == "method"
        && u.form == UsageForm::QualifiedCall
        && u.evidence == RelationshipEvidence::Unresolved));

    let js = "class Parser { parse() {} }\nconst p = new Parser();\np.parse();\nparse();\n";
    for language in [Language::JavaScript, Language::TypeScript] {
        let snap = snapshot(js, language);
        assert!(
            snap.usages
                .iter()
                .any(|u| u.name == "parse" && u.form == UsageForm::QualifiedCall)
        );
        assert!(
            snap.usages
                .iter()
                .any(|u| u.name == "parse" && u.form == UsageForm::Call)
        );
    }
    let go = "func Parse() {}\nfunc caller() { Parse() }\n";
    let snap = snapshot(go, Language::Go);
    assert!(snap.declarations.iter().any(|d| d.name == "Parse"));
    assert!(
        snap.usages
            .iter()
            .any(|u| u.name == "Parse" && u.form == UsageForm::Call)
    );

    let duplicate = "fn dup() {}\nfn dup() {}\nfn caller() { dup(); }\n";
    let snap = snapshot(duplicate, Language::Rust);
    let dup = usage_names(&snap, "dup");
    assert!(
        dup.iter()
            .any(|(form, evidence, target)| *form == UsageForm::Call
                && *evidence == RelationshipEvidence::Ambiguous
                && target.is_none())
    );

    let comments =
        "fn parse() {}\n// parse()\nconst S: &str = \"parse()\";\nfn caller() { parse(); }\n";
    let snap = snapshot(comments, Language::Rust);
    let calls: Vec<_> = snap.usages.iter().filter(|u| u.name == "parse").collect();
    assert!(calls.iter().any(|u| u.form == UsageForm::Call));
    assert!(
        calls
            .iter()
            .all(|u| !comments[u.range.start as usize..u.range.end as usize].contains("//"))
    );

    let unicode = "def tính():\n    return 1\nx = tính()\n";
    let snap = snapshot(unicode, Language::Python);
    assert!(snap.usages.iter().any(|u| u.name == "tính"
        && u.form == UsageForm::Call
        && &unicode[u.range.start as usize..u.range.end as usize] == "tính"
        && u.evidence == RelationshipEvidence::LexicalCandidate));

    let parameter_shadow = "fn helper(helper: i32) { let helper = helper; }\n";
    let snap = snapshot(parameter_shadow, Language::Rust);
    assert_eq!(
        snap.declarations
            .iter()
            .filter(|d| d.name == "helper")
            .count(),
        1
    );
    assert!(
        snap.usages
            .iter()
            .filter(|u| u.name == "helper")
            .all(|u| u.evidence == RelationshipEvidence::LocalBinding)
    );

    let import_use = "use crate::helper;\nfn caller() { helper(); }\n";
    let snap = snapshot(import_use, Language::Rust);
    assert!(!snap.declarations.iter().any(|d| d.name == "helper"));
    assert!(snap.usages.iter().any(|u| u.name == "helper"
        && u.form == UsageForm::Call
        && u.evidence == RelationshipEvidence::ImportedCandidate));
    assert!(
        snap.imports
            .iter()
            .any(|import| import.specifier == "crate::helper")
    );

    let java_source = "class Parser { void Parse() {} void Run() { Parse(); } }\n";
    let snap = snapshot(java_source, Language::Java);
    assert!(snap.coverage.lexical_usages);
    assert!(snap.usages.iter().any(|u| {
        u.name == "Parse"
            && u.form == UsageForm::Call
            && u.evidence == RelationshipEvidence::LexicalCandidate
    }));
    assert!(snap.declarations.iter().any(|d| d.name == "Parser"));
}

#[test]
fn relationship_delta_is_conservative_and_matches_fresh_snapshots() {
    let base = "fn helper(x: i32) -> i32 { x + 1 }\nfn caller() -> i32 { helper(1) }\n";
    assert!(delta(base, &format!("{base}   \n"), Language::Rust).is_empty());
    assert!(delta(base, &format!("// note\n{base}"), Language::Rust).is_empty());

    let signature = "fn helper(x: i64) -> i32 { x + 1 }\nfn caller() -> i32 { helper(1) }\n";
    let d = delta(base, signature, Language::Rust);
    assert_eq!(d.changes.len(), 1);
    assert_eq!(d.changes[0].kind, RelationshipChangeKind::SignatureChanged);
    assert_eq!(d.changes[0].name, "helper");
    assert!(d.affected_usages.iter().any(|u| u.name == "helper"
        && u.form == UsageForm::Call
        && u.evidence == RelationshipEvidence::LexicalCandidate));

    let rename = "fn assist(x: i32) -> i32 { x + 1 }\nfn caller() -> i32 { helper(1) }\n";
    let d = delta(base, rename, Language::Rust);
    assert!(
        d.changes
            .iter()
            .any(|c| c.kind == RelationshipChangeKind::Renamed
                && c.name == "helper"
                && c.new_name.as_deref() == Some("assist"))
    );
    assert!(
        d.affected_usages
            .iter()
            .any(|u| u.name == "helper" && u.change_kind == RelationshipChangeKind::Renamed)
    );

    let removed = "fn caller() -> i32 { helper(1) }\n";
    let d = delta(base, removed, Language::Rust);
    assert!(
        d.changes
            .iter()
            .any(|c| c.kind == RelationshipChangeKind::Removed && c.name == "helper")
    );
    assert!(
        d.affected_usages
            .iter()
            .any(|u| u.name == "helper" && u.form == UsageForm::Call)
    );

    let add_before = "fn caller() { missing(); }\n";
    let add_after = "fn missing() {}\nfn caller() { missing(); }\n";
    let d = delta(add_before, add_after, Language::Rust);
    assert!(
        d.changes
            .iter()
            .any(|c| c.kind == RelationshipChangeKind::Added && c.name == "missing")
    );
    assert!(
        d.affected_usages
            .iter()
            .any(|u| u.name == "missing" && u.evidence == RelationshipEvidence::Unresolved)
    );

    let moved_before = "fn inner() {}\n";
    let moved_after = "mod holder { fn inner() {} }\n";
    let d = delta(moved_before, moved_after, Language::Rust);
    assert!(
        d.changes
            .iter()
            .any(|c| c.kind == RelationshipChangeKind::ContainerChanged && c.name == "inner")
    );

    let shadow_base = "fn helper() {}\nfn caller() { helper(); }\n";
    let shadowed = "fn helper() {}\nfn caller() { let helper = 1; helper(); }\n";
    assert!(delta(shadow_base, shadowed, Language::Rust).is_empty());
    let local_before = "fn caller() { let local = 1; local; }\n";
    let local_after = "fn caller() { let renamed = 1; renamed; }\n";
    let local_delta = delta(local_before, local_after, Language::Rust);
    assert!(local_delta.is_empty());
    assert!(!local_delta.coverage_uncertain);
    let import_delta = delta(
        "use crate::helper;\nfn caller() { helper(); }\n",
        "use crate::other;\nfn caller() { helper(); }\n",
        Language::Rust,
    );
    assert!(
        import_delta
            .changes
            .iter()
            .any(|change| change.kind == RelationshipChangeKind::ImportChanged)
    );
    assert!(import_delta.affected_usages.is_empty());

    let partial = "fn broken() {\n";
    let old = parse_outline(base, Language::Rust).unwrap();
    let new = parse_outline(partial, Language::Rust).unwrap();
    let fresh = relationship_snapshot(partial, Language::Rust, &new, RelationshipLimits::default());
    assert!(!new.diagnostics.is_empty());
    assert!(fresh.coverage.parse_uncertain);
    let d = relationship_delta(
        base,
        &old,
        partial,
        &new,
        Language::Rust,
        RelationshipLimits::default(),
    );
    assert!(d.coverage_uncertain);

    let java_before = "class Box { int value; }\n";
    let java_after = "class Box { int value; int extra; }\n";
    let old_java = parse_outline(java_before, Language::Java).unwrap();
    let new_java = parse_outline(java_after, Language::Java).unwrap();
    let java_delta = relationship_delta(
        java_before,
        &old_java,
        java_after,
        &new_java,
        Language::Java,
        RelationshipLimits::default(),
    );
    assert!(!java_delta.coverage_uncertain);
    assert!(
        relationship_snapshot(
            java_before,
            Language::Java,
            &old_java,
            RelationshipLimits::default()
        )
        .coverage
        .lexical_usages
    );
    assert!(
        relationship_snapshot(
            java_after,
            Language::Java,
            &new_java,
            RelationshipLimits::default()
        )
        .coverage
        .lexical_usages
    );
    assert!(java_delta.affected_usages.is_empty());

    let edits = [
        format!("{base}   \n"),
        format!("// note\n{base}"),
        signature.to_owned(),
        rename.to_owned(),
        removed.to_owned(),
        moved_after.to_owned(),
        shadowed.to_owned(),
        partial.to_owned(),
        base.to_owned(),
    ];
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    let mut previous = base;
    for (index, source) in edits.iter().enumerate() {
        let update = workspace
            .upsert("src/lib.rs", Language::Rust, (index + 1) as u64, source)
            .unwrap();
        let parsed = parse_outline(source, Language::Rust).unwrap();
        let fresh = relationship_snapshot(
            source,
            Language::Rust,
            &parsed,
            RelationshipLimits::default(),
        );
        assert_eq!(workspace.snapshot("src/lib.rs"), Some(&fresh));
        assert!(update.recomputed);
        assert_eq!(workspace.revision("src/lib.rs"), Some((index + 1) as u64));
        assert_eq!(
            update.delta,
            delta(previous, source, Language::Rust),
            "incremental delta differs from fresh delta for edit {index}"
        );
        previous = source;
    }
}

#[test]
fn workspace_reuses_unchanged_facts_and_reports_cross_file_candidates() {
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    let caller = "fn caller() { helper(1); other(); }\n";
    let helper = "pub fn helper(x: i32) -> i32 { x }\npub fn other() {}\n";
    let first = workspace
        .upsert("src/caller.rs", Language::Rust, 1, caller)
        .unwrap();
    assert!(first.changed && first.recomputed);
    assert_eq!(
        workspace.retained_bytes(),
        workspace
            .snapshot("src/caller.rs")
            .unwrap()
            .retained_bytes()
    );
    let helper_update = workspace
        .upsert("src/helper.rs", Language::Rust, 1, helper)
        .unwrap();
    assert!(helper_update.changed);
    assert_eq!(helper_update.cached_other_files, 1);
    let second_helper = "pub fn helper(y: i64) -> i64 { y }\n";
    let duplicate_update = workspace
        .upsert("src/second_helper.rs", Language::Rust, 1, second_helper)
        .unwrap();
    assert!(duplicate_update.changed);
    assert_eq!(duplicate_update.cached_other_files, 2);
    assert_eq!(
        workspace
            .snapshot("src/helper.rs")
            .unwrap()
            .declarations
            .iter()
            .filter(|d| d.name == "helper")
            .count(),
        1
    );
    assert_eq!(
        workspace
            .snapshot("src/second_helper.rs")
            .unwrap()
            .declarations
            .iter()
            .filter(|d| d.name == "helper")
            .count(),
        1
    );

    let unchanged = workspace
        .upsert("src/helper.rs", Language::Rust, 2, helper)
        .unwrap();
    assert!(!unchanged.changed && !unchanged.recomputed);
    assert_eq!(unchanged.revision, 2);
    assert!(unchanged.delta.is_empty());
    assert!(workspace.matches_source("src/helper.rs", helper));
    assert!(!workspace.matches_source("src/helper.rs", "pub fn changed() {}\n"));

    let renamed = "pub fn assist(x: i32) -> i32 { x }\npub fn other() {}\n";
    let updated = workspace
        .upsert("src/helper.rs", Language::Rust, 3, renamed)
        .unwrap();
    assert!(updated.changed && updated.recomputed);
    assert!(
        updated
            .delta
            .changes
            .iter()
            .any(|c| c.kind == RelationshipChangeKind::Renamed
                && c.name == "helper"
                && c.new_name.as_deref() == Some("assist"))
    );
    assert_eq!(updated.cached_other_files, 2);
    assert!(
        updated
            .cross_file_affected
            .iter()
            .any(|u| u.path == "src/caller.rs"
                && u.name == "helper"
                && u.change_kind == RelationshipChangeKind::Renamed)
    );
    let caller_rev2 = workspace
        .upsert(
            "src/caller.rs",
            Language::Rust,
            2,
            "fn caller() { assist(1); other(); }\n",
        )
        .unwrap();
    assert!(caller_rev2.changed && caller_rev2.recomputed);
    assert_eq!(caller_rev2.revision, 2);
    assert_eq!(caller_rev2.cached_other_files, 2);
    assert_eq!(workspace.revision("src/caller.rs"), Some(2));

    // External mutation: cache remains bound to the prior source fingerprint.
    let mutated = "pub fn assist(x: i64) -> i32 { x }\npub fn other() {}\n";
    assert!(!workspace.matches_source("src/helper.rs", mutated));
    let update = workspace
        .upsert("src/helper.rs", Language::Rust, 4, mutated)
        .unwrap();
    assert!(update.changed && update.recomputed);
    assert!(
        update
            .delta
            .changes
            .iter()
            .any(|c| c.kind == RelationshipChangeKind::SignatureChanged)
    );
    assert!(workspace.remove("src/caller.rs"));
    assert!(workspace.snapshot("src/caller.rs").is_none());
    assert!(!workspace.remove("src/caller.rs"));
    let renamed_path = workspace
        .upsert("src/helper_renamed.rs", Language::Rust, 4, mutated)
        .unwrap();
    assert!(renamed_path.changed);
    assert!(workspace.remove("src/helper.rs"));
    assert_eq!(workspace.file_count(), 2);
    workspace.clear();
    assert_eq!(workspace.file_count(), 0);
    assert_eq!(workspace.retained_bytes(), 0);

    let mut limited = RelationshipWorkspace::new(RelationshipLimits {
        max_workspace_files: 1,
        ..RelationshipLimits::default()
    });
    limited
        .upsert("src/a.rs", Language::Rust, 1, "fn a() {}\n")
        .unwrap();
    assert_eq!(
        limited.upsert("src/b.rs", Language::Rust, 1, "fn b() {}\n"),
        Err(RelationshipError::FileLimit)
    );
    assert_eq!(
        limited.upsert("../bad.rs", Language::Rust, 1, "fn b() {}\n"),
        Err(RelationshipError::InvalidPath)
    );
    let tiny = RelationshipLimits {
        max_retained_bytes: 1,
        ..RelationshipLimits::default()
    };
    let mut bytes_limited = RelationshipWorkspace::new(tiny);
    assert_eq!(
        bytes_limited.upsert("src/a.rs", Language::Rust, 1, "fn a() {}\n"),
        Err(RelationshipError::RetainedBytesLimit)
    );
}

#[test]
fn relationship_bounds_and_syntax_coverage_are_explicit() {
    let small = RelationshipLimits {
        max_usages_per_file: 1,
        ..RelationshipLimits::default()
    };
    let source = "fn a() {}\nfn b() { a(); a(); }\n";
    let parsed = parse_outline(source, Language::Rust).unwrap();
    let snap = relationship_snapshot(source, Language::Rust, &parsed, small);
    assert_eq!(snap.usages.len(), 1);
    assert!(snap.coverage.usages_truncated);
    assert!(snap.coverage.truncated());

    let tiny_names = RelationshipLimits {
        max_name_bytes: 2,
        ..RelationshipLimits::default()
    };
    let parsed = parse_outline("fn long_name() {}\n", Language::Rust).unwrap();
    let snap = relationship_snapshot("fn long_name() {}\n", Language::Rust, &parsed, tiny_names);
    assert!(snap.declarations.is_empty());
    assert!(snap.coverage.declarations_truncated);

    let partial = "fn broken() {\n";
    let parsed = parse_outline(partial, Language::Rust).unwrap();
    let snap = relationship_snapshot(
        partial,
        Language::Rust,
        &parsed,
        RelationshipLimits::default(),
    );
    assert!(!parsed.diagnostics.is_empty());
    assert!(snap.coverage.parse_uncertain);
    assert!(snap.coverage.truncated());
}

#[test]
fn mixed_language_declaration_facts_and_unsupported_lexical_coverage_are_explicit() {
    let samples = [
        (
            "src/a.c",
            Language::C,
            "add",
            "int add() { return 1; }\n",
            true,
        ),
        (
            "src/a.cpp",
            Language::Cpp,
            "add",
            "int add() { return 1; }\n",
            true,
        ),
        (
            "src/a.cs",
            Language::CSharp,
            "Box",
            "class Box { int value; }\n",
            true,
        ),
        (
            "src/a.go",
            Language::Go,
            "Add",
            "package p\nfunc Add() int { return 1 }\n",
            true,
        ),
        (
            "src/a.java",
            Language::Java,
            "Box",
            "class Box { int value; }\n",
            true,
        ),
        (
            "src/a.js",
            Language::JavaScript,
            "value",
            "const value = 1;\n",
            true,
        ),
        (
            "src/a.py",
            Language::Python,
            "value",
            "def value():\n    return 1\n",
            true,
        ),
        (
            "src/a.rs",
            Language::Rust,
            "value",
            "fn value() -> i32 { 1 }\n",
            true,
        ),
        (
            "src/a.ts",
            Language::TypeScript,
            "value",
            "const value: number = 1;\n",
            true,
        ),
        (
            "src/a.vue",
            Language::Vue,
            "value",
            "<script>const value = 1;</script>",
            true,
        ),
        (
            "src/a.svelte",
            Language::Svelte,
            "value",
            "<script>const value = 1;</script>",
            true,
        ),
    ];
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    for (index, (path, language, name, source, lexical)) in samples.into_iter().enumerate() {
        let update = workspace.upsert(path, language, 1, source).unwrap();
        assert!(update.changed && update.recomputed, "{path}");
        let snap = workspace.snapshot(path).unwrap();
        assert!(snap.declarations.iter().any(|d| d.name == name), "{path}");
        assert_eq!(snap.coverage.lexical_usages, lexical, "{path}");
        assert!(lexical, "{path}: M27 lexical coverage");
        assert_eq!(workspace.revision(path), Some(1), "{path}");
        assert_eq!(workspace.file_count(), index + 1, "{path}");
    }
    assert_eq!(workspace.file_count(), 11);
}

#[test]
fn relationship_delta_and_cross_file_candidates_are_bounded() {
    let before = "fn helper() {}\nfn caller() { helper(); helper(); }\n";
    let after = "fn a() {}\nfn b() {}\nfn caller() { a(); b(); }\n";
    let old = parse_outline(before, Language::Rust).unwrap();
    let new = parse_outline(after, Language::Rust).unwrap();
    let tiny = RelationshipLimits {
        max_changes: 1,
        max_affected_usages: 1,
        ..RelationshipLimits::default()
    };
    let delta = relationship_delta(before, &old, after, &new, Language::Rust, tiny);
    assert_eq!(delta.changes.len(), 1);
    assert!(delta.changes_truncated);
    assert_eq!(delta.affected_usages.len(), 1);
    assert!(delta.affected_truncated);

    let mut workspace = RelationshipWorkspace::new(tiny);
    workspace
        .upsert("src/caller.rs", Language::Rust, 1, before)
        .unwrap();
    let changed = workspace
        .upsert(
            "src/caller.rs",
            Language::Rust,
            2,
            "fn helper() {}\nfn caller() { helper(1); helper(2); }\n",
        )
        .unwrap();
    assert!(changed.recomputed);
    let mut limited_workspace = RelationshipWorkspace::new(RelationshipLimits {
        max_affected_usages: 1,
        ..RelationshipLimits::default()
    });
    limited_workspace
        .upsert(
            "src/caller.rs",
            Language::Rust,
            1,
            "fn caller() { helper(); helper(); }\n",
        )
        .unwrap();
    limited_workspace
        .upsert("src/helper.rs", Language::Rust, 1, "fn helper() {}\n")
        .unwrap();
    let update = limited_workspace
        .upsert("src/helper.rs", Language::Rust, 2, "fn assist() {}\n")
        .unwrap();
    assert_eq!(update.cross_file_affected.len(), 1);
    assert!(update.cross_file_truncated);
}

#[test]
fn workspace_cross_file_impact_is_local_target_aware_and_tracks_passive_refresh() {
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    workspace
        .index_snapshot(
            "src/caller.rs",
            Language::Rust,
            1,
            "fn caller() { helper(1); }\n",
        )
        .unwrap();
    workspace
        .index_snapshot(
            "src/local.rs",
            Language::Rust,
            1,
            "fn helper() {}\nfn caller() { helper(); }\n",
        )
        .unwrap();
    let added = workspace
        .upsert("src/helper.rs", Language::Rust, 1, "fn helper(x: i32) {}\n")
        .unwrap();
    assert!(added.delta.is_empty());
    assert_eq!(added.cross_file_affected.len(), 1);
    assert_eq!(added.cross_file_affected[0].path, "src/caller.rs");
    assert_eq!(added.cross_file_affected[0].name, "helper");
    assert_eq!(
        added.cross_file_affected[0].change_kind,
        RelationshipChangeKind::Added
    );
    assert!(
        added
            .cross_file_affected
            .iter()
            .all(|usage| usage.path != "src/local.rs")
    );

    let signature = workspace
        .upsert("src/helper.rs", Language::Rust, 2, "fn helper(x: i64) {}\n")
        .unwrap();
    assert!(
        signature
            .delta
            .changes
            .iter()
            .any(|change| change.kind == RelationshipChangeKind::SignatureChanged)
    );
    assert_eq!(signature.cross_file_affected.len(), 1);
    assert_eq!(signature.cross_file_affected[0].path, "src/caller.rs");

    // Passive refresh reflects an external mutation without emitting impact.
    workspace
        .index_snapshot(
            "src/caller.rs",
            Language::Rust,
            2,
            "fn caller() { assist(1); }\n",
        )
        .unwrap();
    assert!(workspace.matches_source("src/caller.rs", "fn caller() { assist(1); }\n"));
    assert!(
        workspace
            .upsert("src/helper.rs", Language::Rust, 3, "fn assist(x: i64) {}\n")
            .unwrap()
            .cross_file_affected
            .iter()
            .all(|usage| usage.name == "assist")
    );
    assert!(workspace.remove("src/caller.rs"));
    assert!(
        workspace
            .upsert(
                "src/helper.rs",
                Language::Rust,
                4,
                "fn renamed(x: i64) {}\n"
            )
            .unwrap()
            .cross_file_affected
            .iter()
            .all(|usage| usage.path != "src/caller.rs")
    );

    let passive_parsed = parse_outline("fn passive() {}\n", Language::Rust).unwrap();
    workspace
        .index_snapshot_parsed(
            "src/passive.rs",
            Language::Rust,
            1,
            "fn passive() {}\n",
            &passive_parsed,
        )
        .unwrap();
    assert_eq!(
        workspace.snapshot("src/passive.rs").unwrap().declarations[0].name,
        "passive"
    );
    assert!(
        workspace
            .snapshot("src/passive.rs")
            .unwrap()
            .usages
            .is_empty()
    );
    let parsed = parse_outline("fn parsed() {}\n", Language::Rust).unwrap();
    let parsed_update = workspace
        .upsert_parsed(
            "src/parsed.rs",
            Language::Rust,
            1,
            "fn parsed() {}\n",
            &parsed,
        )
        .unwrap();
    assert!(parsed_update.changed);
    let same = workspace
        .upsert_parsed(
            "src/parsed.rs",
            Language::Rust,
            2,
            "fn parsed() {}\n",
            &parsed,
        )
        .unwrap();
    assert!(!same.changed && !same.recomputed);
    assert_eq!(same.revision, 2);
}

#[test]
fn cross_file_precision_excludes_qualified_members_and_local_bindings() {
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    workspace
        .upsert("src/a.rs", Language::Rust, 1, "pub fn helper() {}\n")
        .unwrap();
    workspace
        .upsert(
            "src/b.rs",
            Language::Rust,
            1,
            "struct Other;\nimpl Other { fn helper(&self) {} }\nfn caller(o: Other) { o.helper(); }\n",
        )
        .unwrap();
    workspace
        .upsert("src/c.rs", Language::Rust, 1, "fn remote() { helper(); }\n")
        .unwrap();
    let renamed = workspace
        .upsert("src/a.rs", Language::Rust, 2, "pub fn assist() {}\n")
        .unwrap();
    let cross: Vec<_> = renamed
        .cross_file_affected
        .iter()
        .map(|usage| (usage.path.as_str(), usage.form))
        .collect();
    assert_eq!(cross, vec![("src/c.rs", UsageForm::Call)]);

    let mut local_workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    local_workspace
        .upsert(
            "src/a.js",
            Language::JavaScript,
            1,
            "export function helper(x) { return x; }\n",
        )
        .unwrap();
    local_workspace
        .upsert(
            "src/b.js",
            Language::JavaScript,
            1,
            "export function local() { const helper = (x) => x + 1; return helper(1); }\nexport function remote() { return helper(2); }\n",
        )
        .unwrap();
    assert!(
        local_workspace
            .snapshot("src/b.js")
            .unwrap()
            .usages
            .iter()
            .any(|usage| usage.name == "helper"
                && usage.evidence == RelationshipEvidence::LocalBinding)
    );
    let local_renamed = local_workspace
        .upsert(
            "src/a.js",
            Language::JavaScript,
            2,
            "export function assist(x) { return x; }\n",
        )
        .unwrap();
    assert_eq!(local_renamed.cross_file_affected.len(), 1);
    let only = &local_renamed.cross_file_affected[0];
    assert_eq!(only.path, "src/b.js");
    assert_eq!(only.form, UsageForm::Call);
    assert_eq!(only.evidence, RelationshipEvidence::Unresolved);
    assert!(only.range.start > 90);

    let before = "export function helper(x) { return x; }\nexport function local() { const helper = (x) => x + 1; return helper(1); }\nexport function remote() { return helper(2); }\n";
    let after = "export function assist(x) { return x; }\nexport function local() { const helper = (x) => x + 1; return helper(1); }\nexport function remote() { return helper(2); }\n";
    let delta = delta(before, after, Language::JavaScript);
    assert!(!delta.affected_usages.is_empty());
    assert!(
        delta
            .affected_usages
            .iter()
            .all(|usage| usage.evidence != RelationshipEvidence::LocalBinding)
    );
}

fn scaled_relationship_limits() -> RelationshipLimits {
    RelationshipLimits {
        max_source_bytes: 5 * 1024 * 1024,
        max_declarations_per_file: 131_072,
        max_usages_per_file: 1_048_576,
        max_workspace_files: 1_000,
        max_retained_bytes: 64 * 1024 * 1024,
        ..RelationshipLimits::default()
    }
}

#[test]
fn compact_scale_index_patches_line_insert_delete_and_usage_rename() {
    use std::collections::HashMap;

    let limits = scaled_relationship_limits();
    let source = "export function plain() { return shared_0 + shared_0; }\nexport function other() { return shared_1; }\n";
    let inserted_line = "const extra = 1;\n";
    let inserted = format!("{inserted_line}{source}");
    let renamed = source.replacen("shared_0 + shared_0", "shared_0 + shared_1", 1);
    let renamed_twice = source.replacen("shared_0 + shared_0", "shared_1 + shared_1", 1);
    let parsed = parse_outline(source, Language::JavaScript).unwrap();
    let parsed_inserted = parse_outline(&inserted, Language::JavaScript).unwrap();
    let parsed_renamed = parse_outline(&renamed, Language::JavaScript).unwrap();
    let parsed_twice = parse_outline(&renamed_twice, Language::JavaScript).unwrap();
    let mut index = RelationshipIndex::new(limits);
    index
        .index_snapshot_parsed("src/a.js", Language::JavaScript, 1, source, &parsed)
        .unwrap();
    let provider_map = HashMap::<String, String>::new();
    let provider = |path: &str| provider_map.get(path).cloned();

    let insert_update = index
        .upsert_active_parsed(
            "src/a.js",
            Language::JavaScript,
            2,
            &inserted,
            &parsed_inserted,
            RelationshipUpdateContext {
                before: Some((source, &parsed)),
                source_provider: &provider,
            },
        )
        .unwrap();
    assert!(
        insert_update.delta.changes.iter().any(|change| {
            change.kind == RelationshipChangeKind::Added && change.name == "extra"
        })
    );
    assert!(insert_update.recomputed);

    let delete_update = index
        .upsert_active_parsed(
            "src/a.js",
            Language::JavaScript,
            3,
            source,
            &parsed,
            RelationshipUpdateContext {
                before: Some((&inserted, &parsed_inserted)),
                source_provider: &provider,
            },
        )
        .unwrap();
    assert!(delete_update.delta.changes.iter().any(|change| {
        change.kind == RelationshipChangeKind::Removed && change.name == "extra"
    }));

    let rename_update = index
        .upsert_active_parsed(
            "src/a.js",
            Language::JavaScript,
            4,
            &renamed,
            &parsed_renamed,
            RelationshipUpdateContext {
                before: Some((source, &parsed)),
                source_provider: &provider,
            },
        )
        .unwrap();
    assert!(rename_update.changed);
    let rename_back = index
        .upsert_active_parsed(
            "src/a.js",
            Language::JavaScript,
            5,
            &renamed_twice,
            &parsed_twice,
            RelationshipUpdateContext {
                before: Some((&renamed, &parsed_renamed)),
                source_provider: &provider,
            },
        )
        .unwrap();
    assert!(rename_back.changed);
    assert!(rename_back.recomputed);
}

#[test]
fn compact_scale_index_matches_full_delta_and_lazy_cross_file_semantics() {
    use std::collections::HashMap;

    let limits = scaled_relationship_limits();
    let sources: HashMap<String, String> = [
        (
            "src/a.js",
            "export function helper(x) { return x; }\n".to_owned(),
        ),
        (
            "src/b.js",
            "export function caller() { return helper(1); }\n".to_owned(),
        ),
        (
            "src/c.js",
            "export function shadow() { let helper = 1; return helper; }\n".to_owned(),
        ),
        (
            "src/d.js",
            "export function member(obj) { return obj.helper(); }\n".to_owned(),
        ),
    ]
    .into_iter()
    .map(|(path, source)| (path.to_owned(), source))
    .collect();
    let mut full = RelationshipWorkspace::new(limits);
    let mut compact = RelationshipIndex::new(limits);
    for (number, (path, source)) in sources.iter().enumerate() {
        let parsed = parse_outline(source, Language::JavaScript).unwrap();
        full.upsert_parsed(
            path,
            Language::JavaScript,
            number as u64 + 1,
            source,
            &parsed,
        )
        .unwrap();
        compact
            .index_snapshot_parsed(
                path,
                Language::JavaScript,
                number as u64 + 1,
                source,
                &parsed,
            )
            .unwrap();
    }
    assert_eq!(compact.file_count(), 4);
    assert!(compact.name_count() > 0);
    assert!(compact.remote_usage_count() >= 1);
    assert!(compact.matches_source("src/a.js", &sources["src/a.js"]));

    let mut updated = sources.clone();
    updated.insert(
        "src/a.js".to_owned(),
        "export function assist(x) { return x; }\n".to_owned(),
    );
    let old_source = &sources["src/a.js"];
    let new_source = &updated["src/a.js"];
    let old_parsed = parse_outline(old_source, Language::JavaScript).unwrap();
    let new_parsed = parse_outline(new_source, Language::JavaScript).unwrap();
    let full_update = full
        .upsert_parsed("src/a.js", Language::JavaScript, 5, new_source, &new_parsed)
        .unwrap();
    let compact_update = compact
        .upsert_active_parsed(
            "src/a.js",
            Language::JavaScript,
            5,
            new_source,
            &new_parsed,
            RelationshipUpdateContext {
                before: Some((old_source, &old_parsed)),
                source_provider: &|path| updated.get(path).cloned(),
            },
        )
        .unwrap();
    assert_eq!(compact_update.delta, full_update.delta);
    assert_eq!(
        compact_update.cross_file_affected,
        full_update.cross_file_affected
    );
    assert!(!compact_update.cross_file_truncated);
    assert_eq!(compact_update.cross_file_affected.len(), 1);
    assert_eq!(compact_update.cross_file_affected[0].path, "src/b.js");
    assert_eq!(compact_update.cross_file_affected[0].name, "helper");
    assert_eq!(
        compact_update.cross_file_affected[0].evidence,
        RelationshipEvidence::Unresolved
    );
    assert_eq!(
        compact_update.cross_file_affected[0].change_kind,
        RelationshipChangeKind::Renamed
    );

    // Lazy source verification: externally changed candidate source is not
    // reported from stale cached positions and is explicitly marked truncated.
    let mut stale_index = RelationshipIndex::new(limits);
    for (number, (path, source)) in sources.iter().enumerate() {
        let parsed = parse_outline(source, Language::JavaScript).unwrap();
        stale_index
            .index_snapshot_parsed(
                path,
                Language::JavaScript,
                number as u64 + 1,
                source,
                &parsed,
            )
            .unwrap();
    }
    let mut stale = sources.clone();
    stale.insert(
        "src/b.js".to_owned(),
        "export function caller() { return helper(2); }\n// shifted\n".to_owned(),
    );
    let stale_update = stale_index
        .upsert_active_parsed(
            "src/a.js",
            Language::JavaScript,
            6,
            &updated["src/a.js"],
            &new_parsed,
            RelationshipUpdateContext {
                before: Some((old_source, &old_parsed)),
                source_provider: &|path| stale.get(path).cloned(),
            },
        )
        .unwrap();
    assert!(stale_update.cross_file_affected.is_empty());
    assert!(stale_update.cross_file_truncated);

    assert!(compact.remove("src/b.js"));
    assert!(!compact.remove("src/b.js"));
    let mut tight = RelationshipIndex::new(RelationshipLimits {
        max_retained_bytes: 1,
        ..limits
    });
    assert_eq!(
        tight.index_snapshot_parsed(
            "src/a.js",
            Language::JavaScript,
            1,
            &sources["src/a.js"],
            &parse_outline(&sources["src/a.js"], Language::JavaScript).unwrap(),
        ),
        Err(RelationshipError::RetainedBytesLimit)
    );
    assert_eq!(tight.file_count(), 0);
    let mut tiny = RelationshipIndex::new(RelationshipLimits {
        max_source_bytes: 8,
        ..limits
    });
    assert_eq!(
        tiny.index_snapshot("src/a.js", Language::JavaScript, 1, &sources["src/a.js"]),
        Err(RelationshipError::SourceTooLarge)
    );
    compact.clear();
    assert_eq!(compact.file_count(), 0);
    assert_eq!(compact.retained_bytes(), 0);
}

#[test]
fn compact_scale_index_reuses_exact_remote_names_for_trivia_only_appends() {
    let limits = scaled_relationship_limits();
    let old_a = "export function helper(x) { return x; }\n";
    let new_a = "export function helper(x) { return x; }\n// trailing comment\n";
    let caller = "export function caller() { return helper(1); }\n";
    let old_parsed = parse_outline(old_a, Language::JavaScript).unwrap();
    let new_parsed = parse_outline(new_a, Language::JavaScript).unwrap();
    let caller_parsed = parse_outline(caller, Language::JavaScript).unwrap();
    let mut compact = RelationshipIndex::new(limits);
    let mut full = RelationshipWorkspace::new(limits);
    compact
        .index_snapshot_parsed("src/a.js", Language::JavaScript, 1, old_a, &old_parsed)
        .unwrap();
    full.upsert_parsed("src/a.js", Language::JavaScript, 1, old_a, &old_parsed)
        .unwrap();
    compact
        .index_snapshot_parsed(
            "src/caller.js",
            Language::JavaScript,
            1,
            caller,
            &caller_parsed,
        )
        .unwrap();
    full.upsert_parsed(
        "src/caller.js",
        Language::JavaScript,
        1,
        caller,
        &caller_parsed,
    )
    .unwrap();
    let remote_before = compact.remote_usage_count();
    let retained_before = compact.retained_bytes();
    let provider = |path: &str| match path {
        "src/a.js" => Some(new_a.to_owned()),
        "src/caller.js" => Some(caller.to_owned()),
        _ => None,
    };
    let compact_update = compact
        .upsert_active_parsed(
            "src/a.js",
            Language::JavaScript,
            2,
            new_a,
            &new_parsed,
            RelationshipUpdateContext {
                before: Some((old_a, &old_parsed)),
                source_provider: &provider,
            },
        )
        .unwrap();
    let full_update = full
        .upsert_parsed("src/a.js", Language::JavaScript, 2, new_a, &new_parsed)
        .unwrap();
    assert_eq!(compact_update.delta, full_update.delta);
    assert_eq!(compact.remote_usage_count(), remote_before);
    assert_eq!(compact.retained_bytes(), retained_before);
    assert!(compact.matches_source("src/a.js", new_a));
    assert_eq!(
        compact_update.cross_file_affected,
        full_update.cross_file_affected
    );

    // Non-trivia appended source must not reuse cached name facts.
    let changed_a = format!("{new_a}export function extra() {{ return 1; }}\n");
    let changed_parsed = parse_outline(&changed_a, Language::JavaScript).unwrap();
    let changed_update = compact
        .upsert_active_parsed(
            "src/a.js",
            Language::JavaScript,
            3,
            &changed_a,
            &changed_parsed,
            RelationshipUpdateContext {
                before: Some((new_a, &new_parsed)),
                source_provider: &provider,
            },
        )
        .unwrap();
    assert_eq!(
        changed_update.delta.changes.len(),
        full.upsert_parsed(
            "src/a.js",
            Language::JavaScript,
            3,
            &changed_a,
            &changed_parsed
        )
        .unwrap()
        .delta
        .changes
        .len()
    );
}

#[test]
fn compact_scale_index_reuses_owned_name_and_path_slots_across_updates() {
    let limits = RelationshipLimits {
        max_source_bytes: 4096,
        max_usages_per_file: 1024,
        max_declarations_per_file: 1024,
        max_workspace_files: 4,
        max_retained_bytes: 256 * 1024,
        ..RelationshipLimits::default()
    };
    let mut index = RelationshipIndex::new(limits);
    let mut expected_retained = None;
    for step in 0..100u32 {
        let name = format!("shared_{step:03}");
        let source = format!("export function caller() {{ return {name}(1); }}\n");
        let parsed = parse_outline(&source, Language::JavaScript).unwrap();
        index
            .index_snapshot_parsed(
                "src/stable.js",
                Language::JavaScript,
                u64::from(step) + 1,
                &source,
                &parsed,
            )
            .unwrap();
        assert_eq!(index.file_count(), 1);
        assert_eq!(index.name_count(), 1);
        let retained = index.retained_bytes();
        if let Some(expected) = expected_retained {
            assert_eq!(retained, expected);
        } else {
            expected_retained = Some(retained);
        }
        assert!(retained <= limits.max_retained_bytes);
    }
    assert!(index.remove("src/stable.js"));
    assert_eq!(index.file_count(), 0);
    assert_eq!(index.name_count(), 0);
    assert_eq!(index.retained_bytes(), 0);
    let source = "export function caller() { return shared_000(1); }\n";
    let parsed = parse_outline(source, Language::JavaScript).unwrap();
    index
        .index_snapshot_parsed("src/stable.js", Language::JavaScript, 1, source, &parsed)
        .unwrap();
    assert_eq!(index.file_count(), 1);
    assert_eq!(index.name_count(), 1);
    assert_eq!(index.retained_bytes(), expected_retained.unwrap());
}

#[test]
fn compact_remote_name_index_preserves_imported_and_unresolved_names() {
    let source = "import { ext } from './x';\nexport function helper(a) {\n  const local = a;\n  local();\n  helper(a);\n  ext();\n  missingName();\n  obj.method();\n  return local + a;\n}\n";
    let parsed = parse_outline(source, Language::JavaScript).unwrap();
    let mut index = RelationshipIndex::new(RelationshipLimits::default());
    index
        .index_snapshot_parsed("src/a.js", Language::JavaScript, 1, source, &parsed)
        .unwrap();
    for name in ["ext", "missingName", "obj"] {
        assert_eq!(
            index.files_using_name(name, 8),
            vec!["src/a.js".to_owned()],
            "remote name {name} must be indexed"
        );
    }
    for name in ["local", "a", "helper", "method"] {
        assert!(
            index.files_using_name(name, 8).is_empty(),
            "non-remote name {name} must not be indexed"
        );
    }
}

#[test]
fn compact_scale_index_retained_bytes_match_fresh_after_name_set_changes() {
    let limits = RelationshipLimits::default();
    let mut index = RelationshipIndex::new(limits);
    index
        .index_snapshot("src/a.js", Language::JavaScript, 1, "shared(); only_a();\n")
        .unwrap();
    index
        .index_snapshot("src/b.js", Language::JavaScript, 1, "shared(); only_b();\n")
        .unwrap();
    index
        .index_snapshot("src/c.js", Language::JavaScript, 1, "only_c();\n")
        .unwrap();
    // Rename a unique usage in a.js.
    index
        .index_snapshot("src/a.js", Language::JavaScript, 2, "shared(); only_x();\n")
        .unwrap();
    // Remove a shared name from a.js without freeing it (b.js still owns it).
    index
        .index_snapshot("src/a.js", Language::JavaScript, 3, "only_x();\n")
        .unwrap();
    // Remove the last reference to a name in c.js.
    index
        .index_snapshot("src/c.js", Language::JavaScript, 2, "only_y();\n")
        .unwrap();

    let mut fresh = RelationshipIndex::new(limits);
    fresh
        .index_snapshot("src/a.js", Language::JavaScript, 3, "only_x();\n")
        .unwrap();
    fresh
        .index_snapshot("src/b.js", Language::JavaScript, 1, "shared(); only_b();\n")
        .unwrap();
    fresh
        .index_snapshot("src/c.js", Language::JavaScript, 2, "only_y();\n")
        .unwrap();
    assert_eq!(index.retained_bytes(), fresh.retained_bytes());
    assert_eq!(index.name_count(), fresh.name_count());
    assert!(index.files_using_name("only_a", 8).is_empty());
    assert_eq!(
        index.files_using_name("shared", 8),
        vec!["src/b.js".to_owned()]
    );
    assert_eq!(
        index.files_using_name("only_x", 8),
        vec!["src/a.js".to_owned()]
    );
}

#[test]
fn compact_scale_index_accounts_active_snapshot_and_bounds_retention() {
    let source = "export function alpha(x) { return x + missing; }\n";
    let parsed = parse_outline(source, Language::JavaScript).unwrap();
    let limits = RelationshipLimits::default();
    let mut passive = RelationshipIndex::new(limits);
    passive
        .index_snapshot_parsed("src/a.js", Language::JavaScript, 1, source, &parsed)
        .unwrap();
    let passive_bytes = passive.retained_bytes();

    let mut active = RelationshipIndex::new(limits);
    active
        .upsert_active_parsed(
            "src/a.js",
            Language::JavaScript,
            1,
            source,
            &parsed,
            RelationshipUpdateContext {
                before: None,
                source_provider: &|_| None,
            },
        )
        .unwrap();
    let active_bytes = active.retained_bytes();
    assert!(active_bytes > passive_bytes);
    assert!(active_bytes - passive_bytes >= 64);
    assert!(active_bytes <= limits.max_retained_bytes);

    let tight_limits = RelationshipLimits {
        max_retained_bytes: passive_bytes + 1,
        ..limits
    };
    let mut tight = RelationshipIndex::new(tight_limits);
    tight
        .upsert_active_parsed(
            "src/a.js",
            Language::JavaScript,
            1,
            source,
            &parsed,
            RelationshipUpdateContext {
                before: None,
                source_provider: &|_| None,
            },
        )
        .unwrap();
    assert_eq!(tight.retained_bytes(), passive_bytes);
    assert!(tight.retained_bytes() <= tight_limits.max_retained_bytes);

    let next = "export function omega(x) { return x + missing; }\n";
    let next_parsed = parse_outline(next, Language::JavaScript).unwrap();
    active
        .index_snapshot_parsed("src/a.js", Language::JavaScript, 2, next, &next_parsed)
        .unwrap();
    let mut fresh = RelationshipIndex::new(limits);
    fresh
        .index_snapshot_parsed("src/a.js", Language::JavaScript, 2, next, &next_parsed)
        .unwrap();
    assert_eq!(active.retained_bytes(), fresh.retained_bytes());
    assert!(active.remove("src/a.js"));
    assert_eq!(active.retained_bytes(), 0);
}
