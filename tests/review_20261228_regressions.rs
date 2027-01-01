#![cfg(feature = "application")]

use code_outline::Language;
use code_outline::application::{
    RelationshipChangeKind, RelationshipIndex, RelationshipLimits, RelationshipUpdateContext,
    RelationshipWorkspace, incremental_outline_parse, relationship_snapshot,
};
use code_outline::engine::budget::ParseLimits;
#[cfg(feature = "grammar-dev")]
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::parse_outline;

fn assert_session_matches_fresh(id: &str, before: &str, old: &str, new: &str) {
    let frontend = find(id).expect("frontend");
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        before,
        ParseLimits::default(),
    )
    .expect("open");
    let at = before.find(old).expect("needle") as u32;
    let after = before.replacen(old, new, 1);
    let result = session
        .apply_edit(Edit::new(at, at + old.len() as u32, new))
        .expect("apply");
    let fresh = parse(
        frontend,
        &after,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh parse");
    let fresh_tokens = frontend.tokenize(&after).tokens;
    assert_eq!(
        result.status, fresh.status,
        "status mismatch {id} {after:?}"
    );
    assert_eq!(
        result.tree.structural_dump(),
        fresh.tree.structural_dump(),
        "tree mismatch {id} {after:?}"
    );
    assert_eq!(
        result.diagnostics, fresh.diagnostics,
        "diagnostics mismatch {id} {after:?}"
    );
    assert_eq!(
        session.lexed_tokens(),
        fresh_tokens.as_slice(),
        "token mismatch {id} {after:?}"
    );
}

#[test]
fn typescript_localized_recovery_keeps_fresh_diagnostics() {
    let frontend = find("typescript").expect("TypeScript frontend");
    let source = "function f():n{{}c=)}";
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .expect("open");
    let edit = Edit::new(14, 14, "");
    let incremental = session.apply_edit(edit).expect("no-op edit");
    let fresh = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh parse");

    assert_eq!(incremental.status, fresh.status);
    assert_eq!(
        incremental.tree.structural_dump(),
        fresh.tree.structural_dump()
    );
    assert_eq!(incremental.diagnostics, fresh.diagnostics);
}

#[test]
fn comment_and_line_break_edits_never_reuse_stale_trees() {
    for (id, source) in [
        ("javascript", "/*x*/ function f() {}\n"),
        ("typescript", "/*x*/ function f() {}\n"),
        ("python", "# x\ndef f():\n    pass\n"),
    ] {
        let marker = if id == "python" { "# x" } else { "/*x*/" };
        let replacement = if id == "python" { "# y" } else { "//xxx" };
        assert_session_matches_fresh(id, source, marker, replacement);
    }
    assert_session_matches_fresh("javascript", "function f(){return /*x*/ 1;}\n", "x", "\n");
    assert_session_matches_fresh("javascript", "function f(){return\n1;}\n", "\n", " ");
    assert_session_matches_fresh("javascript", "function f(){return //x\n1;}\n", "x", " ");
    assert_session_matches_fresh("javascript", "const x = 123;\n", "123", "456");
    assert_session_matches_fresh("python", "x = 123\n", "123", "456");
}

#[test]
fn outline_line_insert_delete_cases_match_fresh_or_fall_back() {
    let js = Language::JavaScript;
    let cases: Vec<(Language, &str, &str, &str, bool)> = vec![
        (js, "", "function f() {}\n", "const extra = 1;\n", true),
        (
            js,
            "",
            "function f() {}\n// */\nfunction g() {}\n",
            "const y=1; /*\n",
            true,
        ),
        (
            js,
            "",
            "function f() {}\n// */\nfunction g() {}\n",
            "const y=1; /*\n",
            false,
        ),
        (
            js,
            "/** doc */\n",
            "function f() {}\n",
            "const y = 1;\n",
            true,
        ),
        (
            js,
            "/** doc */\n",
            "function f() {}\n",
            "const y = 1;\n",
            false,
        ),
        (js, "", "function f() {}\n", "const y = 1\n", true),
        (js, "", "(f)();\n", "const y = 1\n", true),
        (
            js,
            "",
            "function f() {}\n// */\nfunction g() {}\n",
            "const y = 1;\n",
            false,
        ),
        (
            Language::Python,
            "",
            "def f():\n    pass\n",
            "def g(): pass\n",
            true,
        ),
        (Language::Python, "", "    x = 1\n", "class C: pass\n", true),
    ];
    for (language, pre, post, line, insert) in cases {
        let short = format!("{pre}{post}");
        let long = format!("{pre}{line}{post}");
        let (before, after, edit) = if insert {
            (
                short,
                long,
                Edit::new(pre.len() as u32, pre.len() as u32, line),
            )
        } else {
            (
                long,
                short,
                Edit::new(pre.len() as u32, (pre.len() + line.len()) as u32, ""),
            )
        };
        let before_parsed = parse_outline(&before, language).unwrap();
        let fresh = parse_outline(&after, language).unwrap();
        if let Some(patched) =
            incremental_outline_parse(language, &before, &before_parsed, &edit, &after)
        {
            assert_eq!(
                patched, fresh,
                "outline patch mismatch language={language:?} insert={insert} pre={pre:?} line={line:?} post={post:?}"
            );
        }
    }
}

fn index_transition(
    active_preexisting: bool,
    before: &str,
    after: &str,
    limits: RelationshipLimits,
    names: &[&str],
) {
    let path = "a.js";
    let provider = |_: &str| None;
    let before_parsed = parse_outline(before, Language::JavaScript).unwrap();
    let after_parsed = parse_outline(after, Language::JavaScript).unwrap();
    let mut index = RelationshipIndex::new(limits);
    if active_preexisting {
        index
            .upsert_active_parsed(
                path,
                Language::JavaScript,
                1,
                before,
                &before_parsed,
                RelationshipUpdateContext {
                    before: None,
                    source_provider: &provider,
                },
            )
            .unwrap();
    } else {
        index
            .index_snapshot_parsed(path, Language::JavaScript, 1, before, &before_parsed)
            .unwrap();
    }
    let update = index
        .upsert_active_parsed(
            path,
            Language::JavaScript,
            2,
            after,
            &after_parsed,
            RelationshipUpdateContext {
                before: Some((before, &before_parsed)),
                source_provider: &provider,
            },
        )
        .unwrap();
    let mut fresh = RelationshipIndex::new(limits);
    fresh
        .upsert_active_parsed(
            path,
            Language::JavaScript,
            2,
            after,
            &after_parsed,
            RelationshipUpdateContext {
                before: None,
                source_provider: &provider,
            },
        )
        .unwrap();
    for name in names {
        assert_eq!(
            index.files_using_name(name, 10),
            fresh.files_using_name(name, 10),
            "files_using_name({name}) active_preexisting={active_preexisting} before={before:?} after={after:?}"
        );
    }
    let expected_delta = code_outline::application::relationship_delta(
        before,
        &before_parsed,
        after,
        &after_parsed,
        Language::JavaScript,
        limits,
    );
    assert_eq!(
        update.delta, expected_delta,
        "delta mismatch active_preexisting={active_preexisting} before={before:?} after={after:?}"
    );

    let mut workspace = RelationshipWorkspace::new(limits);
    workspace
        .upsert_parsed(path, Language::JavaScript, 1, before, &before_parsed)
        .unwrap();
    workspace
        .upsert_active_parsed(
            path,
            Language::JavaScript,
            2,
            after,
            &after_parsed,
            RelationshipUpdateContext {
                before: Some((before, &before_parsed)),
                source_provider: &provider,
            },
        )
        .unwrap();
    let actual = workspace.snapshot(path).unwrap().clone();
    let fresh_snapshot = relationship_snapshot(after, Language::JavaScript, &after_parsed, limits);
    assert_eq!(
        actual, fresh_snapshot,
        "workspace snapshot mismatch active_preexisting={active_preexisting} before={before:?} after={after:?}"
    );
}

#[test]
fn active_line_insert_delete_reports_after_source_names_and_respects_budgets() {
    let src = "export function plain() { return shared_0 + shared_0; }\nexport function other() { return shared_1; }\n";
    let add = format!("const extra = 1;\n{src}");
    let limits = RelationshipLimits::default();
    for active in [true, false] {
        index_transition(active, src, &add, limits, &["shared_0", "extra"]);
        index_transition(active, &add, src, limits, &["shared_0", "extra"]);
    }

    // max_changes=1 must report truncation, not two uncounted Added changes.
    let two = format!("const extra=1; const bonus=2;\n{src}");
    let tight_changes = RelationshipLimits {
        max_changes: 1,
        ..limits
    };
    let before_parsed = parse_outline(src, Language::JavaScript).unwrap();
    let after_parsed = parse_outline(&two, Language::JavaScript).unwrap();
    let mut index = RelationshipIndex::new(tight_changes);
    let provider = |_: &str| None;
    index
        .upsert_active_parsed(
            "a.js",
            Language::JavaScript,
            1,
            src,
            &before_parsed,
            RelationshipUpdateContext {
                before: None,
                source_provider: &provider,
            },
        )
        .unwrap();
    let update = index
        .upsert_active_parsed(
            "a.js",
            Language::JavaScript,
            2,
            &two,
            &after_parsed,
            RelationshipUpdateContext {
                before: Some((src, &before_parsed)),
                source_provider: &provider,
            },
        )
        .unwrap();
    let fresh_delta = code_outline::application::relationship_delta(
        src,
        &before_parsed,
        &two,
        &after_parsed,
        Language::JavaScript,
        tight_changes,
    );
    assert_eq!(update.delta, fresh_delta);

    // max_declarations_per_file=2: insertion of a third must surface uncertainty.
    let tight_decls = RelationshipLimits {
        max_declarations_per_file: 2,
        ..limits
    };
    let mut index = RelationshipIndex::new(tight_decls);
    index
        .upsert_active_parsed(
            "a.js",
            Language::JavaScript,
            1,
            src,
            &before_parsed,
            RelationshipUpdateContext {
                before: None,
                source_provider: &provider,
            },
        )
        .unwrap();
    let update = index
        .upsert_active_parsed(
            "a.js",
            Language::JavaScript,
            2,
            &add,
            &parse_outline(&add, Language::JavaScript).unwrap(),
            RelationshipUpdateContext {
                before: Some((src, &before_parsed)),
                source_provider: &provider,
            },
        )
        .unwrap();
    assert!(
        update.delta.coverage_uncertain,
        "declaration limit overflow must surface uncertainty: {:?}",
        update.delta
    );
}

#[test]
fn rename_dependency_closure_matches_fresh_for_active_and_full_workspaces() {
    let cases = [
        (
            "function f() {return alfa.one + beta + beta;}\n",
            "function f() {return beta.one + beta + beta;}\n",
            "beta",
        ),
        (
            "function f() {return obj.beta + alfa;}\n",
            "function f() {return obj.beta + null;}\n",
            "null",
        ),
        (
            "function f() {return alfa.one + beta.two;}\n",
            "function f() {return beta.one + beta.two;}\n",
            "beta",
        ),
        (
            "function f(beta) {return beta;}\nfunction g() {return alfa;}\n",
            "function f(beta) {return beta;}\nfunction g() {return beta;}\n",
            "beta",
        ),
        (
            "function alfa() {}\nfunction f() {return alfa.x;}\n",
            "function beta() {}\nfunction f() {return alfa.x;}\n",
            "alfa",
        ),
        (
            "export function alpha() {return 1;}\n",
            "export function gamma() {return 1;}\n",
            "gamma",
        ),
    ];
    for (before, after, name) in cases {
        for active in [true, false] {
            index_transition(
                active,
                before,
                after,
                RelationshipLimits::default(),
                &[name],
            );
        }
    }
}

#[test]
fn scale_chain_name_membership_stays_equal_to_fresh() {
    let src = "export function plain() { return shared_0 + shared_0; }\nexport function other() { return shared_1; }\n";
    let add = format!("const extra = 1;\n{src}");
    let renamed = src.replacen("shared_0", "shared_1", 1);
    let twice = renamed.replacen("shared_0", "shared_1", 1);
    let steps = [src, add.as_str(), src, &renamed, &twice, src];
    let path = "a.js";
    let provider = |_: &str| None;
    let mut chain = RelationshipIndex::new(RelationshipLimits::default());
    for (k, after) in steps.iter().enumerate() {
        let before = steps[k.saturating_sub(1)];
        let old_parsed = parse_outline(before, Language::JavaScript).unwrap();
        let new_parsed = parse_outline(after, Language::JavaScript).unwrap();
        let update = chain
            .upsert_active_parsed(
                path,
                Language::JavaScript,
                k as u64 + 1,
                after,
                &new_parsed,
                RelationshipUpdateContext {
                    before: (k > 0).then_some((before, &old_parsed)),
                    source_provider: &provider,
                },
            )
            .unwrap();
        let mut fresh = RelationshipIndex::new(RelationshipLimits::default());
        fresh
            .upsert_active_parsed(
                path,
                Language::JavaScript,
                k as u64 + 1,
                after,
                &new_parsed,
                RelationshipUpdateContext {
                    before: None,
                    source_provider: &provider,
                },
            )
            .unwrap();
        for name in ["shared_0", "shared_1", "extra"] {
            assert_eq!(
                chain.files_using_name(name, 10),
                fresh.files_using_name(name, 10),
                "step {k} name {name}"
            );
        }
        let delta = code_outline::application::relationship_delta(
            before,
            &old_parsed,
            after,
            &new_parsed,
            Language::JavaScript,
            RelationshipLimits::default(),
        );
        assert_eq!(update.delta, delta, "step {k} delta");
        assert_eq!(
            chain.revision(path),
            fresh.revision(path),
            "step {k} revision"
        );
        assert_eq!(
            chain.remote_usage_count(),
            fresh.remote_usage_count(),
            "step {k} count"
        );
    }
    // Ensure the line insertion delta names come from the new revision.
    let _ = RelationshipChangeKind::Added;
}

#[cfg(feature = "grammar-dev")]
#[test]
fn generated_brace_languages_flag_missing_operand_mutations() {
    let cases = [
        ("c-generated", "int f(void) { return 1 + 2; }\n"),
        ("cpp-generated", "int f() { return 1 + 2; }\n"),
        ("java-generated", "class A { int f() { return 1 + 2; } }\n"),
        (
            "csharp-generated",
            "class A { int F() { return 1 + 2; } }\n",
        ),
        ("rust-generated", "fn f() -> i32 { return 1 + 2; }\n"),
    ];
    for (id, source) in cases {
        let frontend = find(id).expect("frontend");
        let control = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("control parse");
        assert_eq!(control.status, ParseStatus::Complete, "{id} control");
        let mutated = source.replace("1 + 2", "1 +");
        let result = parse(
            frontend,
            &mutated,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("mutated parse");
        assert!(
            result.status != ParseStatus::Complete && !result.diagnostics.is_empty(),
            "{id} mutation must not be Complete/clean: status={:?} diagnostics={}",
            result.status,
            result.diagnostics.len()
        );
    }
}

#[test]
fn workspace_index_incremental_shared_name_rename_and_delete_are_atomic() {
    use code_outline::application::{WorkspaceIndex, WorkspaceRoot};
    let limits = code_outline::application::IndexLimits::default();
    let builder = || {
        let mut index = WorkspaceIndex::with_defaults(WorkspaceRoot::new("shared-name").unwrap());
        index
            .upsert_parsed(
                "src/a.js",
                Language::JavaScript,
                "export function shared() {}\nexport function other() {}\n",
                &parse_outline(
                    "export function shared() {}\nexport function other() {}\n",
                    Language::JavaScript,
                )
                .unwrap(),
            )
            .unwrap();
        index
            .upsert_parsed(
                "src/b.js",
                Language::JavaScript,
                "export function shared() {}\n",
                &parse_outline("export function shared() {}\n", Language::JavaScript).unwrap(),
            )
            .unwrap();
        index
    };
    let before = "export function shared() {}\nexport function other() {}\n";
    let before_parsed = parse_outline(before, Language::JavaScript).unwrap();
    let renamed = "export function sharex() {}\nexport function other() {}\n";
    let renamed_parsed = parse_outline(renamed, Language::JavaScript).unwrap();
    let mut index = builder();
    let update = index
        .upsert_parsed_incremental(
            "src/a.js",
            Language::JavaScript,
            renamed,
            &renamed_parsed,
            before,
            &before_parsed,
        )
        .unwrap();
    assert!(update.is_some(), "shared-name rename must patch atomically");
    let mut fresh = builder();
    fresh
        .upsert_parsed("src/a.js", Language::JavaScript, renamed, &renamed_parsed)
        .unwrap();
    assert_eq!(index.revision(), fresh.revision());
    for name in ["shared", "sharex", "other"] {
        let mut got: Vec<_> = index
            .lookup(name)
            .candidates
            .iter()
            .map(|c| (c.path.as_str().to_owned(), c.file_revision))
            .collect();
        got.sort();
        let mut expected: Vec<_> = fresh
            .lookup(name)
            .candidates
            .iter()
            .map(|c| (c.path.as_str().to_owned(), c.file_revision))
            .collect();
        expected.sort();
        assert_eq!(got, expected, "name {name}");
    }
    // Delete a trailing shared declaration from a.js while b.js still defines it.
    let delete_before = "export function other() {}\nexport function shared() {}\n";
    let delete_before_parsed = parse_outline(delete_before, Language::JavaScript).unwrap();
    let delete_after = "export function other() {}\n";
    let delete_after_parsed = parse_outline(delete_after, Language::JavaScript).unwrap();
    let mut delete_index =
        WorkspaceIndex::with_defaults(WorkspaceRoot::new("shared-name").unwrap());
    delete_index
        .upsert_parsed(
            "src/a.js",
            Language::JavaScript,
            delete_before,
            &delete_before_parsed,
        )
        .unwrap();
    delete_index
        .upsert_parsed(
            "src/b.js",
            Language::JavaScript,
            "export function shared() {}\n",
            &parse_outline("export function shared() {}\n", Language::JavaScript).unwrap(),
        )
        .unwrap();
    let update = delete_index
        .upsert_parsed_incremental(
            "src/a.js",
            Language::JavaScript,
            delete_after,
            &delete_after_parsed,
            delete_before,
            &delete_before_parsed,
        )
        .unwrap();
    assert!(update.is_some(), "shared-name delete must patch atomically");
    let shared_paths: Vec<_> = delete_index
        .lookup("shared")
        .candidates
        .iter()
        .map(|c| c.path.as_str().to_owned())
        .collect();
    assert_eq!(shared_paths, vec!["src/b.js".to_owned()]);
    let _ = limits;
}

#[cfg(feature = "grammar-dev")]
#[test]
fn holdout_incremental_recovered_and_validation_edits_match_fresh() {
    assert_session_matches_fresh(
        "c-generated",
        "#if 1\nint f(void) { return 1; }\n#endif\n",
        "endif",
        "zzzzz",
    );
    assert_session_matches_fresh(
        "c-generated",
        "static int\nNS(f)(void) { return 1; }\n",
        "int",
        "zzz",
    );
    assert_session_matches_fresh("javascript", "export const x = 1;\n", "const", "\n@@@\n");
    assert_session_matches_fresh(
        "go-generated",
        "package p\n//go:generate true\nfunc f() int { return 1 }\n",
        "go:generate",
        "zzzzzzzzzzz",
    );
}

#[cfg(feature = "grammar-dev")]
#[test]
fn local_validation_local_and_fallback_paths_match_fresh() {
    assert_session_matches_fresh("c-generated", "int f(void) { return 1; }\n", "1", "1 + @");
    assert_session_matches_fresh("c-generated", "int f(void) { return 1; }\n", "1", "1 + [");
    assert_session_matches_fresh(
        "c-generated",
        "int f(void) { return 1; }\n",
        "int f",
        "#if X\nint f",
    );
    assert_session_matches_fresh("cpp-generated", "int f() { return 1; }\n", "1", "1 +");
    assert_session_matches_fresh("cpp-generated", "int f() { return 1; }\n", "1", "1 + @");
    assert_session_matches_fresh(
        "java-generated",
        "class C { int f() { return 1; } }\n",
        "1",
        "1 +",
    );
    assert_session_matches_fresh(
        "csharp-generated",
        "class C { int F() { return 1; } }\n",
        "1",
        "1 +",
    );
    assert_session_matches_fresh("rust-generated", "fn f() -> i32 { 1 }\n", "1", "1 +");
}

#[cfg(feature = "grammar-dev")]
#[test]
fn go_incremental_local_validation_catches_new_dangling_operator() {
    let source = "package p\n\nfunc f() int { return 1 }\n";
    let frontend = find("go-generated").expect("go frontend");
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .expect("open");
    let marker = "return 1 }";
    let at = source.find(marker).expect("marker") as u32 + "return 1 ".len() as u32;
    let updated = session
        .apply_edit(Edit::new(at, at, "+".to_owned()))
        .expect("insert dangling operator");
    let fresh = parse(
        frontend,
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh parse");
    assert!(matches!(updated.status, ParseStatus::Recovered));
    assert_eq!(updated.status, fresh.status);
    assert_eq!(updated.diagnostics, fresh.diagnostics);
    assert_eq!(updated.tree.structural_dump(), fresh.tree.structural_dump());
}

#[cfg(feature = "grammar-dev")]
#[test]
fn recovered_to_complete_incremental_edit_reuses_structural_tree_without_fallback() {
    let source = "int f(int a) { return a + 1; }\n";
    let frontend = find("c-generated").expect("c frontend");
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .expect("open");
    let position = source.len() as u32;
    let inserted = "int f(int a) { return a + 1; }\n@@@";
    let recovered = session
        .apply_edit(Edit::new(position, position, "@@@".to_owned()))
        .expect("insert");
    let fresh_recovered = parse(
        frontend,
        inserted,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh recovered");
    assert!(matches!(recovered.status, ParseStatus::Recovered));
    assert_eq!(
        recovered.tree.structural_dump(),
        fresh_recovered.tree.structural_dump()
    );
    let removed = session
        .apply_edit(Edit::new(position, position + 3, String::new()))
        .expect("remove");
    let fresh = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh");
    assert_eq!(session.last_fallback_reason(), None);
    assert_eq!(removed.status, fresh.status);
    assert_eq!(removed.diagnostics, fresh.diagnostics);
    assert_eq!(removed.tree.structural_dump(), fresh.tree.structural_dump());
}

#[cfg(feature = "grammar-dev")]
#[test]
fn go_validation_neutral_identifier_edits_and_first_keyword_edit_match_fresh() {
    let source = "package p\n\nfunc f() int { return 1 }\n";
    let frontend = find("go-generated").expect("go frontend");
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .expect("open");
    let renamed = session
        .apply_edit(Edit::new(8, 9, "q".to_owned()))
        .expect("rename package name");
    let after_name = "package q\n\nfunc f() int { return 1 }\n";
    let fresh_name = parse(
        frontend,
        after_name,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh name");
    assert_eq!(renamed.status, fresh_name.status);
    assert_eq!(renamed.diagnostics, fresh_name.diagnostics);
    assert_eq!(
        renamed.tree.structural_dump(),
        fresh_name.tree.structural_dump()
    );
    let invalid = session
        .apply_edit(Edit::new(0, 7, "pachage".to_owned()))
        .expect("break package keyword");
    let after_keyword = "pachage q\n\nfunc f() int { return 1 }\n";
    let fresh_keyword = parse(
        frontend,
        after_keyword,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh keyword");
    assert!(matches!(invalid.status, ParseStatus::Recovered));
    assert_eq!(invalid.status, fresh_keyword.status);
    assert_eq!(invalid.diagnostics, fresh_keyword.diagnostics);
    assert_eq!(
        invalid.tree.structural_dump(),
        fresh_keyword.tree.structural_dump()
    );
}

#[cfg(feature = "grammar-dev")]
#[test]
fn generated_validation_rejects_invalid_tokens_directives_and_fstrings() {
    use code_outline::engine::diagnostics::ParseStatus;
    let cases = [
        ("c-generated", "@@@\nint f(void) { return 1; }\n"),
        ("cpp-generated", "#incl\nint f() { return 1; }\n"),
        ("go-generated", "// only a comment\n"),
        ("python", "x = f\"{value\"\n"),
    ];
    for (id, source) in cases {
        let frontend = find(id).expect("frontend");
        let result = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .expect("parse");
        assert!(
            result.status != ParseStatus::Complete && !result.diagnostics.is_empty(),
            "{id}: expected recovered/diagnostic result, got {:?} diags={}",
            result.status,
            result.diagnostics.len()
        );
    }
}

#[cfg(feature = "grammar-dev")]
#[test]
fn typescript_bom_is_trivia_and_truncated_conditional_is_recovered() {
    let frontend = find("typescript").expect("frontend");
    let bom = "\u{feff}const x: number = 1;\n";
    let ok = parse(frontend, bom, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    assert_eq!(ok.status, ParseStatus::Complete);
    assert!(ok.diagnostics.is_empty());
    let truncated = "type D<T> = T extends string ? T : T extends number";
    let bad = parse(
        frontend,
        truncated,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(
        bad.status != ParseStatus::Complete && !bad.diagnostics.is_empty(),
        "truncated conditional type must be recovered: {:?} diags={}",
        bad.status,
        bad.diagnostics.len()
    );
}

#[cfg(feature = "grammar-dev")]
#[test]
fn typescript_export_import_and_accessor_return_types_parse_clean() {
    use code_outline::engine::diagnostics::ParseStatus;
    let frontend = find("typescript").expect("frontend");
    let source = "export import w = require('./w1');\nexport const obj = {\n  get x(): string { return ''; },\n  set x(v: string) {},\n};\nlet definite!: number;\nOUTER: while (true) { break OUTER; }\nconst asserted = <\"foo\">\"foo\";\nconst nested = expectTypeOf<Record<string, Array<number>>>().toEqualTypeOf<Record<string, Array<number>>>();\nconst fnTyped = function(x: number): number { return x; };\nclass Decorated { @dec get #value(): number { return 1; } }\nconst build = { addAsyncThunk<Returned, ThunkArg extends object = {}>(x: Returned): ThunkArg { return x as any; } };\n";
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
}

#[cfg(feature = "grammar-dev")]
#[test]
fn csharp_record_struct_and_class_declarations_parse_clean() {
    use code_outline::engine::diagnostics::ParseStatus;
    let frontend = find("csharp-generated").expect("frontend");
    let source = "public readonly record struct Point(int X, int Y);\npublic record class Person(string Name);\n";
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
}

#[cfg(feature = "grammar-dev")]
#[test]
fn javascript_leading_empty_statement_parses_clean() {
    use code_outline::engine::diagnostics::ParseStatus;
    let frontend = find("javascript").expect("frontend");
    let source = ";(function () {\n  'use strict';\n  return 1;\n})();\n";
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
}

#[cfg(feature = "grammar-dev")]
#[test]
fn cpp_spaced_operators_qualified_returns_and_macro_function_headers_parse_clean() {
    use code_outline::engine::diagnostics::ParseStatus;
    let frontend = find("cpp-generated").expect("frontend");
    let source = "FMT_BEGIN_NAMESPACE\nnamespace N {\n  auto operator << (std::ostream& os, int value) -> std::ostream& { return os; }\n  int operator==(int a, int b) { return a == b; }\n  struct S { ~S() = default; S() : x(1) {} int x; };\n  MACRO_DEFINE(Suite, Case)(N::State& state) { return; }\n}\nFMT_END_NAMESPACE\nFMT_PRAGMA_CLANG(diagnostic ignored \"-Wfoo\")\n[[=fmt::as_identifiers]] enum class Color { Red };\nextern \"C++\" {\n  inline int inline_fn() { return 1; }\n}\nTEST_CASE(\"x\")\n{\n  return;\n}\nCATCH_REGISTER_LISTENER(MyListener)\n";
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
}

#[cfg(feature = "grammar-dev")]
#[test]
fn java_annotation_type_and_lambda_initializer_parse_clean() {
    use code_outline::engine::diagnostics::ParseStatus;
    let frontend = find("java-generated").expect("frontend");
    let source = "@Target(ElementType.TYPE)\npublic @interface After {\n  String value() default \"x\";\n}\nclass Holder {\n  private static final Consumer<String> C = name -> use(name);\n  private static final Comparator<String> R = String::compareTo;\n}\n";
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
}

#[cfg(feature = "grammar-dev")]
#[test]
fn c_attribute_directive_comments_and_unmatched_brackets_validate() {
    use code_outline::engine::diagnostics::ParseStatus;
    let frontend = find("c-generated").expect("frontend");
    let valid = "#if defined(__GNUC__)\n__attribute__((noreturn))\n#endif\nstatic void stop(void) { for (;;) {} }\n#endif /* multi\nline */\n";
    let ok = parse(
        frontend,
        valid,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(ok.status, ParseStatus::Complete);
    assert!(ok.diagnostics.is_empty(), "{:?}", ok.diagnostics);
    let bad = "void f(void) { int a[3 = {1, 2, 3}; }\n";
    let result = parse(frontend, bad, ParsePlan::FullSyntax, ParseLimits::default()).unwrap();
    assert!(
        result.status != ParseStatus::Complete && !result.diagnostics.is_empty(),
        "unmatched bracket must be diagnosed: {:?}",
        result.status
    );
}

#[cfg(feature = "grammar-dev")]
#[test]
fn rust_raw_strings_unsafe_traits_and_unions_parse_clean() {
    use code_outline::engine::diagnostics::ParseStatus;
    let frontend = find("rust-generated").expect("frontend");
    let source = "pub unsafe trait BufMut {\n    fn remaining_mut(&self) -> usize;\n    unsafe fn advance_mut(&mut self, cnt: usize);\n}\n#[derive(Deserialize)]\nunion Union { f: u8 }\nmod tests {\n    #[test] fn raw() { let s = r#\"{\"a\": \"b\"}\"#; let u = 1; }\n}\n";
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
}

#[cfg(feature = "grammar-dev")]
#[test]
fn csharp_bom_directives_property_initializers_and_tuple_returns_parse_clean() {
    use code_outline::engine::diagnostics::ParseStatus;
    let frontend = find("csharp-generated").expect("frontend");
    let source = "\u{feff}#region License\n#endregion\nnamespace Demo;\nclass C {\n  public int X { get; set; } = 1;\n  public object Y { get; set; } = new();\n  internal Item[] Items { get; set; } = [];\n  (bool Ok, int Value) TryRun() => (true, 1);\n  bool Check()\n#if NET\n    => true;\n#else\n    => false;\n#endif\n}\n";
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
}

#[cfg(feature = "grammar-dev")]
#[test]
fn typescript_tsx_jsx_is_structured_and_not_opaque() {
    use code_outline::engine::frontends::javascript::JSX_ELEMENT;
    use code_outline::engine::query::{Pattern, SyntaxQuery, query};
    let frontend = find("typescript").expect("frontend");
    let source = "const view = <section data-id={id} disabled>\n  <span>{label}</span>\n  <>{items.map((x) => <Item key={x.id} />)}</>\n</section>;\n";
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert!(
        result.opaque_regions.is_empty(),
        "{:?}",
        result.opaque_regions
    );
    let captures = query(
        &result.tree,
        &SyntaxQuery::single(Pattern::node(JSX_ELEMENT).with_capture("jsx")),
    );
    assert!(
        captures.len() >= 3,
        "expected nested JSX elements: {captures:?}"
    );
}

#[cfg(feature = "grammar-dev")]
#[test]
fn component_style_regions_are_structured_and_qualified() {
    use code_outline::engine::frontends::component::style;
    use code_outline::engine::mixed::{EmbeddedRegionKind, parse_mixed};
    let styles = [
        ".inventory { color: #333; }\n.inventory h1 { font-size: 20px; }\n",
        "$accent: red;\n.inventory { & > h1 { color: $accent; } }\n",
        "@accent: red;\n.inventory { .title { color: @accent; } }\n",
        "@layer base\n  .inventory\n    color: #333\n    h1\n      font-size: 20px\n",
    ];
    for language in ["vue", "svelte"] {
        let frontend = find(language).expect("component frontend");
        for css in styles {
            let source = if language == "vue" {
                format!("<template><div class=\"inventory\" /></template>\n<style>{css}</style>\n")
            } else {
                format!("<div class=\"inventory\" />\n<style>{css}</style>\n")
            };
            let mixed = parse_mixed(
                frontend,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .unwrap();
            assert_eq!(mixed.document.status, ParseStatus::Complete);
            assert!(mixed.document.diagnostics.is_empty());
            let region = mixed
                .regions
                .iter()
                .find(|region| region.region.kind == EmbeddedRegionKind::Style)
                .expect("style region");
            assert_eq!(region.region.language_id, Some("css"));
            assert!(region.unsupported.is_none());
            let parsed = region.result.as_ref().expect("style result");
            assert_eq!(
                parsed.status,
                ParseStatus::Complete,
                "{css:?}: {:?}",
                parsed.diagnostics
            );
            assert!(parsed.diagnostics.is_empty());
            assert!(parsed.opaque_regions.is_empty());
            parsed
                .tree
                .validate_schema(style::frontend().spec())
                .unwrap();
            let content = &source[region.region.content_span.start as usize
                ..region.region.content_span.end as usize];
            parsed.tree.validate_lossless(content).unwrap();
        }
    }
}

#[cfg(feature = "grammar-dev")]
#[test]
fn component_invalid_template_attributes_and_bare_decorators_recover() {
    use code_outline::engine::mixed::parse_mixed;
    let vue = find("vue").expect("vue");
    let invalid_vue = "<template><q-img src=\"x\"\n@@@\n></q-img></template>\n";
    let result = parse(
        vue,
        invalid_vue,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_ne!(result.status, ParseStatus::Complete);
    assert!(!result.diagnostics.is_empty());
    let mixed = parse_mixed(
        vue,
        invalid_vue,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(mixed.document.status, ParseStatus::Recovered);

    let typescript = find("typescript").expect("typescript");
    let invalid_script = "@@@\nexport default { value: 1 };\n";
    let result = parse(
        typescript,
        invalid_script,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_ne!(result.status, ParseStatus::Complete);
    assert!(!result.diagnostics.is_empty());
}

#[cfg(feature = "grammar-dev")]
#[test]
fn component_stray_tag_slash_recovers_without_stalling() {
    use code_outline::engine::diagnostics::ParseStatus;
    for id in ["vue", "svelte"] {
        let frontend = find(id).expect("component frontend");
        for (source, expect_recovered) in [
            ("<e/v>", true),
            ("<a/b>", true),
            ("<template><div/></template>", false),
            ("<template><e / ></template>", true),
            ("<template><e/ ></template>", true),
            ("<template><foo/bar></foo/bar></template>", true),
        ] {
            let result = parse(
                frontend,
                source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .unwrap();
            if expect_recovered {
                assert_eq!(result.status, ParseStatus::Recovered, "{id}: {source:?}");
                assert!(!result.diagnostics.is_empty(), "{id}: {source:?}");
                assert!(
                    result.diagnostics.iter().any(|diagnostic| {
                        diagnostic.kind
                            == code_outline::engine::diagnostics::DiagnosticKind::UnexpectedToken
                    }),
                    "{id}: {source:?}: {:?}",
                    result.diagnostics
                );
            }
            result.tree.validate_lossless(source).unwrap();
            result.tree.validate_schema(frontend.spec()).unwrap();
        }
    }
}

#[cfg(feature = "grammar-dev")]
#[test]
fn c_macro_decorated_enum_function_and_function_pointer_array_parse_clean() {
    use code_outline::engine::diagnostics::ParseStatus;
    let frontend = find("c-generated").expect("frontend");
    let source = "XML_NONTESTING_STATIC enum Result scanEntity(XML_Parser parser) { return (Result)0; }\nvoid (* const gpc_unused[])(Pixel *out, int x) = { first, second };\n";
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
}

#[cfg(feature = "grammar-dev")]
#[test]
fn go_generic_grouped_params_and_trailing_commas_parse_clean() {
    use code_outline::engine::diagnostics::ParseStatus;
    let frontend = find("go-generated").expect("frontend");
    let source = "package p\ntype K struct { F int }\nfunc f[T, U any](x T, y U,) { { z := x; _ = z }; _ = append([]int{}, []int{1}...); a := new(\"yes\"); b := new(0); c := ([]interface{})(nil); d := (func())(nil); e := map[K]int{{1}: 1}; _ = valueAs[[]string](nil); _ = a; _ = b; _ = c; _ = d; _ = e }\n";
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
}

#[cfg(feature = "grammar-dev")]
#[test]
fn structural_body_pass_structures_statements_and_expressions_across_braced_frontends() {
    use code_outline::engine::query::{Pattern, SyntaxQuery, query};
    let cases: &[(&str, &str, &[&str], &[&str])] = &[
        (
            "c-generated",
            "int f(int x) { if (x > 1) { return x + 2; } else { return 0; } }\n",
            &["if_statement", "return_statement", "binary_expression"],
            &["if_statement", "return_statement"],
        ),
        (
            "cpp-generated",
            "int f(int x) { if (x > 1) { return x + 2; } else { return 0; } }\n",
            &["if_statement", "return_statement", "binary_expression"],
            &["if_statement", "return_statement"],
        ),
        (
            "java-generated",
            "class A { int f(int x) { while (x > 0) { x = x - 1; } return x; } }\n",
            &[
                "while_statement",
                "return_statement",
                "binary_expression",
                "assignment_expression",
            ],
            &["while_statement", "return_statement"],
        ),
        (
            "csharp-generated",
            "class A { int F(int x) { if (x > 1) { return x + 2; } return 0; } }\n",
            &["if_statement", "return_statement", "binary_expression"],
            &["if_statement", "return_statement"],
        ),
        (
            "rust-generated",
            "fn f(x: i32) -> i32 { if x > 1 { return x + 2; } else { return 0; } }\n",
            &["if_expression", "return_expression", "binary_expression"],
            &["if_expression", "return_expression"],
        ),
    ];
    for (language, source, structured, distinct) in cases {
        let frontend = find(language).expect("frontend");
        let result = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(result.status, ParseStatus::Complete, "{language}");
        assert!(
            result.diagnostics.is_empty(),
            "{language}: {:?}",
            result.diagnostics
        );
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
        let node_id = |name: &str| {
            frontend
                .spec()
                .node_kinds
                .iter()
                .find(|kind| kind.name == name)
                .map(|kind| kind.id)
                .unwrap_or_else(|| panic!("{language}: missing node kind {name}"))
        };
        for name in *structured {
            let captures = query(
                &result.tree,
                &SyntaxQuery::single(Pattern::node(node_id(name)).with_capture("node")),
            );
            assert!(!captures.is_empty(), "{language}: expected {name}");
        }
        let mut found_distinct = 0usize;
        for name in *distinct {
            let captures = query(
                &result.tree,
                &SyntaxQuery::single(Pattern::node(node_id(name)).with_capture("node")),
            );
            if !captures.is_empty() {
                found_distinct += 1;
            }
        }
        assert_eq!(found_distinct, distinct.len(), "{language}");
    }

    let unsupported = "int f(int x) { switch (x) { case 1: return 1; default: return 0; } }\n";
    let frontend = find("c-generated").expect("frontend");
    let result = parse(
        frontend,
        unsupported,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    result.tree.validate_lossless(unsupported).unwrap();
    result.tree.validate_schema(frontend.spec()).unwrap();
}

#[cfg(feature = "grammar-dev")]
#[test]
fn structural_body_pass_structures_language_specific_control_flow() {
    use code_outline::engine::query::{Pattern, SyntaxQuery, query};
    let cases: &[(&str, &str, &[&str])] = &[
        (
            "c-generated",
            "int f(int x) { switch (x) { case 1: return 1; default: return 0; } do { x = x - 1; } while (x > 0); return x; }\n",
            &["switch_statement", "case_clause", "do_statement"],
        ),
        (
            "cpp-generated",
            "int f(int x) { try { x = x + 1; } catch (...) { x = 0; } switch (x) { case 1: return 1; default: return 0; } }\n",
            &[
                "try_statement",
                "catch_clause",
                "switch_statement",
                "case_clause",
            ],
        ),
        (
            "java-generated",
            "class A { int f(int x) { try { x = x + 1; } catch (Exception e) { x = 0; } finally { x = 2; } return x; } }\n",
            &["try_statement", "catch_clause", "expression_statement"],
        ),
        (
            "csharp-generated",
            "class A { int F(int x) { foreach (var y in xs) { x = y; } try { x = x + 1; } catch (Exception e) { x = 0; } return x; } }\n",
            &["for_statement", "try_statement", "catch_clause"],
        ),
        (
            "rust-generated",
            "fn f(x: i32) -> i32 { println!(\"{}\", x); if x > 0 { let y = Ok(x)?; return y; } loop { break; } match x { 1 => return 1, _ => { return 0; } } }\n",
            &[
                "macro_invocation",
                "try_expression",
                "let_declaration",
                "loop_expression",
                "match_expression",
                "match_arm",
            ],
        ),
    ];
    for (language, source, expected) in cases {
        let frontend = find(language).expect("frontend");
        let result = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(result.status, ParseStatus::Complete, "{language}");
        assert!(
            result.diagnostics.is_empty(),
            "{language}: {:?}",
            result.diagnostics
        );
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
        for name in *expected {
            let node_id = frontend
                .spec()
                .node_kinds
                .iter()
                .find(|kind| kind.name == *name)
                .map(|kind| kind.id)
                .unwrap_or_else(|| panic!("{language}: missing node kind {name}"));
            let captures = query(
                &result.tree,
                &SyntaxQuery::single(Pattern::node(node_id).with_capture("node")),
            );
            assert!(!captures.is_empty(), "{language}: expected {name}");
        }
    }
}

#[cfg(feature = "grammar-dev")]
#[test]
fn c_macro_lines_macro_arguments_and_preprocessor_continuations_validate_correctly() {
    let frontend = find("c-generated").expect("c frontend");
    for source in [
        "END_TEST\n\ntypedef struct {\n  int x;\n} Thing;\n",
        "int f(int err, int limit) { if (debugonly(err > limit ||) !(err >= 0)) { return 1; } return 0; }\n",
        "#define IT(name) \\\n  static int ITSTRUCT_##name = \\\n  #name, \\\n  1\nint f(void) { return 0; }\n",
        "#ifdef PROFORMA_TEMPLATE\nstatic void f_@_(void) {}\nIT(@);\n#endif\nint f(void) { return 0; }\n",
    ] {
        let result = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(
            result.status,
            ParseStatus::Complete,
            "{source:?}: {:?}",
            result.diagnostics
        );
        assert!(
            result.diagnostics.is_empty(),
            "{source:?}: {:?}",
            result.diagnostics
        );
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
    }
    for source in [
        "int f(int x) { if (x || ) { return 1; } return 0; }\n",
        "int f(void) { return 1 +; }\n",
        "int f(void) { return @; }\n",
    ] {
        let result = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_ne!(result.status, ParseStatus::Complete, "{source:?}");
        assert!(!result.diagnostics.is_empty(), "{source:?}");
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
    }
}

#[cfg(all(feature = "application", feature = "grammar-dev"))]
#[test]
fn diagnostics_only_typescript_generic_summary_lowers_declarations() {
    use code_outline::application::{ApplicationRuntime, RuntimeLimits};
    use std::sync::Arc;
    let source = "export async function run<T extends { id: string }>(repo: Repository<T>, id: string): Promise<Result<T>> {\n  return repo.load(id);\n}\n";
    let mut runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = runtime
        .open_shared_with_declaration_lowering(Language::TypeScript, Arc::from(source))
        .unwrap();
    let artifact = runtime
        .lower_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("typescript summary lowering");
    let mut full_runtime = ApplicationRuntime::new(RuntimeLimits::default());
    let full = full_runtime.open(Language::TypeScript, source).unwrap();
    let full_declarations = full_runtime
        .declarations(full.document_id, full.revision)
        .unwrap();
    assert_eq!(artifact.declarations.len(), full_declarations.len());
    assert!(
        artifact.declarations.iter().any(|declaration| {
            &source[declaration.name.start() as usize..declaration.name.end() as usize] == "run"
        }),
        "missing run fact: {:?}",
        artifact.declarations
    );
    for (lowered, full) in artifact.declarations.iter().zip(&full_declarations) {
        assert_eq!(
            &source[lowered.name.start() as usize..lowered.name.end() as usize],
            full.name
        );
        assert_eq!(lowered.range.start(), full.range.start);
        assert_eq!(lowered.range.end(), full.range.end);
        assert_eq!(lowered.signature.start(), full.signature_range.start);
        assert_eq!(lowered.signature.end(), full.signature_range.end);
    }
}

#[cfg(all(feature = "application", feature = "grammar-dev"))]
#[test]
fn python_chained_destructuring_and_nested_assignment_facts_match_full_and_summary() {
    use code_outline::application::{ApplicationRuntime, RuntimeLimits};
    use std::sync::Arc;
    let source = "first = second = 1\nleft, (middle, right) = pair\n[a, *rest] = items\nmember.value, holder[0] = pair\nif flag:\n    nested = 1\n\nclass C:\n    if flag:\n        class_first = class_second = 2\n    label, count = data\n    def run(self):\n        local = 1\n";
    let mut full_runtime = ApplicationRuntime::new(RuntimeLimits::default());
    let full = full_runtime.open(Language::Python, source).unwrap();
    let full_declarations = full_runtime
        .declarations(full.document_id, full.revision)
        .unwrap();
    let names: Vec<String> = full_declarations
        .iter()
        .map(|declaration| declaration.name.clone())
        .collect();
    assert_eq!(
        names,
        vec![
            "first",
            "second",
            "left",
            "middle",
            "right",
            "a",
            "rest",
            "nested",
            "C",
            "class_first",
            "class_second",
            "label",
            "count",
            "run",
        ]
    );
    let class_index = full_declarations
        .iter()
        .position(|declaration| declaration.name == "C")
        .unwrap() as u32;
    for member in ["class_first", "class_second", "label", "count", "run"] {
        let declaration = full_declarations
            .iter()
            .find(|declaration| declaration.name == member)
            .unwrap_or_else(|| panic!("missing {member}"));
        assert_eq!(
            declaration.parent_scope_index,
            Some(class_index),
            "{member}"
        );
    }
    assert!(
        !full_declarations
            .iter()
            .any(|declaration| declaration.name == "local")
    );

    let mut summary_runtime = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = summary_runtime
        .open_shared_with_declaration_lowering(Language::Python, Arc::from(source))
        .unwrap();
    let artifact = summary_runtime
        .lower_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("python summary lowering");
    assert_eq!(artifact.declarations.len(), full_declarations.len());
    for (lowered, full) in artifact.declarations.iter().zip(&full_declarations) {
        let lowered_name = &source[lowered.name.start() as usize..lowered.name.end() as usize];
        assert_eq!(lowered_name, full.name);
        assert_eq!(lowered.range.start(), full.range.start);
        assert_eq!(lowered.range.end(), full.range.end);
        assert_eq!(lowered.signature.start(), full.signature_range.start);
        assert_eq!(lowered.signature.end(), full.signature_range.end);
        assert_eq!(
            lowered.parent_scope.map(|scope| scope.index()),
            full.parent_scope_index
        );
    }
}

#[cfg(feature = "grammar-dev")]
#[test]
fn c_family_declaration_name_nodes_are_queryable_and_lossless() {
    use code_outline::engine::query::{Pattern, SyntaxQuery, query};
    let cases: &[(&str, &str, &[&str])] = &[
        (
            "c-generated",
            "int value = 1;\nstruct Point { int x; void (*cb)(int); };\nenum Mode { READY, BUSY = 2 };\nint add(int a) { return a; }\n",
            &["value", "Point", "x", "cb", "Mode", "READY", "BUSY", "add"],
        ),
        (
            "cpp-generated",
            "namespace demo::inventory { class Box { public: int value_; void add(int v); }; enum Kind { Ready, Busy = 4 }; }\n",
            &[
                "demo::inventory",
                "Box",
                "value_",
                "add",
                "Kind",
                "Ready",
                "Busy",
            ],
        ),
        (
            "java-generated",
            "class Repo { int count; void add(int v) {} }\nenum Mode { READY, BUSY(2); }\nrecord Point(int x, int y) {}\n",
            &[
                "Repo", "count", "add", "Mode", "READY", "BUSY", "Point", "x", "y",
            ],
        ),
        (
            "csharp-generated",
            "namespace Demo.Inventory;\nclass Store { int count; void Add(int v) {} int Total { get; } }\nenum Status { Ready, Busy = 2 }\nrecord Item(string Name, int Size);\npublic delegate void Complete(int code);\n",
            &[
                "Demo.Inventory",
                "Store",
                "count",
                "Add",
                "Total",
                "Status",
                "Ready",
                "Busy",
                "Item",
                "Name",
                "Size",
                "Complete",
            ],
        ),
    ];
    for (language, source, expected) in cases {
        let frontend = find(language).expect("frontend");
        let result = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(result.status, ParseStatus::Complete, "{language}");
        assert!(
            result.diagnostics.is_empty(),
            "{language}: {:?}",
            result.diagnostics
        );
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
        let spec = frontend.spec();
        let identifier = spec
            .node_kinds
            .iter()
            .find(|kind| kind.name == "identifier")
            .map(|kind| kind.id)
            .expect("identifier kind");
        let name_field = spec
            .fields
            .iter()
            .find(|field| field.name == "name")
            .map(|field| field.id)
            .expect("name field");
        let captures = query(
            &result.tree,
            &SyntaxQuery::single(
                Pattern::node(identifier)
                    .with_field(name_field)
                    .with_capture("name"),
            ),
        );
        let names: Vec<&str> = captures
            .iter()
            .map(|capture| &source[capture.span.start as usize..capture.span.end as usize])
            .collect();
        for expected_name in *expected {
            assert!(
                names.contains(expected_name),
                "{language}: missing name node {expected_name:?}; got {names:?}"
            );
        }
    }
}

#[cfg(all(feature = "application", feature = "grammar-dev"))]
#[test]
fn csharp_delegate_declaration_lowers_with_full_and_summary_parity() {
    use code_outline::application::{AppSymbolKind, ApplicationRuntime, RuntimeLimits};
    use std::sync::Arc;
    let source = "namespace Demo;\npublic delegate void Complete(int code);\n";
    let mut runtime = ApplicationRuntime::new(RuntimeLimits::default());
    let opened = runtime.open(Language::CSharp, source).unwrap();
    let declarations = runtime
        .declarations(opened.document_id, opened.revision)
        .unwrap();
    let delegate = declarations
        .iter()
        .find(|declaration| declaration.name == "Complete")
        .expect("delegate fact");
    assert_eq!(delegate.kind, AppSymbolKind::Class);
    assert_eq!(
        &source[delegate.range.start as usize..delegate.range.end as usize],
        "public delegate void Complete(int code);"
    );
    let mut summary = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let opened = summary
        .open_shared_with_declaration_lowering(Language::CSharp, Arc::from(source))
        .unwrap();
    let artifact = summary
        .lower_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("csharp summary lowering");
    let lowered = artifact
        .declarations
        .iter()
        .find(|declaration| {
            &source[declaration.name.start() as usize..declaration.name.end() as usize]
                == "Complete"
        })
        .expect("summary delegate fact");
    assert_eq!(lowered.range.start(), delegate.range.start);
    assert_eq!(lowered.range.end(), delegate.range.end);
    assert_eq!(lowered.signature.start(), delegate.signature_range.start);
    assert_eq!(lowered.signature.end(), delegate.signature_range.end);
}

#[cfg(feature = "grammar-dev")]
#[test]
fn reserve_validation_regressions_parse_clean() {
    let cases: &[(&str, &str)] = &[
        (
            "rust-generated",
            "fn f() { rgtest!(r156, |dir: Dir, mut cmd: TestCommand| { let s = r#\"#parse(\"x\") { }\"#; cmd.arg(s); }); }\n",
        ),
        (
            "python",
            "def f(left, right):\n    match (left, right):\n        case (_, Approx()):\n            yield 1\n        case (Approx(), _):\n            yield 2\n",
        ),
        (
            "typescript",
            "const enum Foo { X = 100, Y = 2., }\nlet x = Foo.Y;\n",
        ),
        (
            "typescript",
            "class A { constructor(@Inject(DOCUMENT) doc: Document) {} }\n",
        ),
        (
            "typescript",
            "class Filter { public isHttpError(err: any): err is { statusCode: number; message: string } { return true; } }\n",
        ),
        (
            "typescript",
            "function setup() { @Pipe({ name: 'x' }) class MultiplyPipe implements PipeTransform { transform(v: number): number { return v; } } return MultiplyPipe; }\n",
        ),
        (
            "java-generated",
            "class A { private non-sealed static class B extends A {} }\n",
        ),
        (
            "csharp-generated",
            "public class A { private sealed class B(DbDataReader reader) : Base(null, reader); }\n",
        ),
        (
            "cpp-generated",
            "template FMT_API auto locale_ref::get<std::locale>() const -> std::locale;\n",
        ),
        (
            "vue",
            "<template><template v-for=\"step, i in steps\" #[`step-${i}`]=\"slotProps\"></template></template>\n",
        ),
        (
            "go-generated",
            "package p\ntype intValue[T int | int8 | int16] struct {\n\tval *T\n}\nvar x = map[string][]int{{}: {}}\nvar y = .001\nvar z = (chan int)(nil)\n",
        ),
        (
            "go-generated",
            "package p\nfunc (c *Command) StringMapArgs(name string) map[string]string {\n\treturn maps.Clone(valueAs[map[string]string](c.argValue(name)))\n}\n",
        ),
        (
            "go-generated",
            "package p\nvar x = &FlagBase[[]byte, NoConfig, anyTextValue[[]byte]]{Name: \"x\"}\nfunc f() { _ = new(-1) }\n",
        ),
        (
            "go-generated",
            "package p\nfunc f() {\n\tcmd := &Command{\n\t\tFlags: []Flag{typ.make(BoolConfig{Count: &count}, ValueSourceChain{})},\n\t\tCommands: []*Command{{Name: \"sub\", Action: noop}},\n\t}\n}\n",
        ),
        (
            "go-generated",
            "package p\ntype IRoutes interface {\n\tUse(...HandlerFunc) IRoutes\n\n\tHandle(string, string, ...HandlerFunc) IRoutes\n\tMatch([]string, string, ...HandlerFunc) IRoutes\n}\n",
        ),
        ("java-generated", "module com.google.gson.dummy {}\n"),
        (
            "cpp-generated",
            "namespace {\nconstexpr int k = 1 << 16;\n}\n",
        ),
        (
            "typescript",
            "export var X;\n@dec\nimport lib = require('./x');\ndeclare function dec<T>(target: T): T;\n",
        ),
        (
            "typescript",
            "const load = async <T>(x: T): Promise<T> => { return x; };\n",
        ),
        (
            "typescript",
            "class C<T> implements A<\n T,\n B<T>\n> { m() {} }\n",
        ),
        (
            "java-generated",
            "public @interface Foo { String[] bar() default {}; }\n",
        ),
        (
            "java-generated",
            "class C { record R(int i) { R { i += 1; } } }\n",
        ),
        (
            "rust-generated",
            "#!/usr/bin/env cargo\n---\n[package]\nname = \"x\"\n---\n\nfn main() {}\n",
        ),
        (
            "rust-generated",
            "---------\n[package]\ndescription = \"\"\"\nBody\n------\n\"\"\"\n---------\nfn main() {}\n",
        ),
        ("rust-generated", "syn_dev::r#mod! { }\n"),
        (
            "python",
            "from .base import Store\nraise RuntimeError('x') from None\n",
        ),
        (
            "cpp-generated",
            "#if defined(A)\nint a;\n#elif defined(B)\n#if defined(C)\nint c;\n#endif\nint b;\n#else\nint d;\n#endif /* comment\n continuation */\nint e;\n",
        ),
        (
            "c-generated",
            "#if defined(A)\nint a;\n#elif defined(B) /* note\n continued */\nint b;\n#else\nint d;\n#endif\n",
        ),
    ];
    for (language, source) in cases {
        let frontend = find(language).expect("frontend");
        let result = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(
            result.status,
            ParseStatus::Complete,
            "{language}: {:?} {:?}",
            source,
            result.diagnostics
        );
        assert!(
            result.diagnostics.is_empty(),
            "{language}: {:?}",
            result.diagnostics
        );
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
    }
    for (language, source) in [
        (
            "cpp-generated",
            "// truncated include\n#include <catch2/matchers/catch_matchers.hpp",
        ),
        ("typescript", "declare const logger: "),
        (
            "vue",
            "<template><div v-for=\"x in [\n@@@\n'x']\"></div></template>\n",
        ),
        ("typescript", "let x: { a: string; @@@ } = f();\n"),
        ("typescript", "export namespace Baz\n"),
        (
            "vue",
            "<template><template v-if=\"a\">A</template>\n@@@\n<strong v-else>B</strong></template>\n",
        ),
        ("python", "from "),
        ("python", "from package.module imp"),
    ] {
        let frontend = find(language).expect("frontend");
        let result = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_ne!(
            result.status,
            ParseStatus::Complete,
            "{language}: {source:?}"
        );
        assert!(!result.diagnostics.is_empty(), "{language}: {source:?}");
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
    }
}

#[cfg(feature = "grammar-dev")]
#[test]
fn large_rust_block_and_csharp_attribute_context_incremental_match_fresh() {
    let rust = format!("fn f() {{\n{}\n}}\n", "let x = 1;\n".repeat(400));
    let frontend = find("rust-generated").expect("frontend");
    let result = parse(
        frontend,
        &rust,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.diagnostics.is_empty());
    result.tree.validate_lossless(&rust).unwrap();
    assert_session_matches_fresh(
        "csharp-generated",
        "class C {\r\n    [A]\r\n        [B]\r\n    void M() {}\r\n}\r\n",
        "        [B]",
        "zzzzz[B]",
    );
}

#[cfg(feature = "grammar-dev")]
#[test]
fn go_repeated_map_literals_and_new_calls_do_not_exhaust_glr_branches() {
    let mut body = String::new();
    for index in 0..100 {
        body.push_str(&format!("\t_ = map[string]int{{\"k{index}\": {index}}}\n"));
        body.push_str("\t_ = new(sync.RWMutex)\n");
    }
    let source = format!("package p\nfunc f() {{\n{body}}}\n");
    let frontend = find("go-generated").expect("frontend");
    let result = parse(
        frontend,
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.diagnostics.is_empty());
    assert!(result.ambiguity_forests.is_empty());
    result.tree.validate_lossless(&source).unwrap();
}

#[test]
fn recovered_declaration_facts_recover_intact_top_level_items() {
    use code_outline::engine::budget::ParseLimits;
    use code_outline::engine::diagnostics::ParseStatus;
    use code_outline::engine::facts::{
        declaration_facts_from_recovered_tree, declaration_facts_from_recovered_tree_with_work,
    };
    use code_outline::engine::frontend::{ParsePlan, parse};
    use code_outline::engine::registry::find;

    let frontend = find("python").expect("frontend");
    let source = "def first():\n    pass\n@@@\ndef second():\n    pass\n";
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_ne!(result.status, ParseStatus::Complete);
    let facts = declaration_facts_from_recovered_tree(frontend, source, &result.tree);
    let with_work = declaration_facts_from_recovered_tree_with_work(frontend, source, &result.tree);
    assert_eq!(with_work.facts, facts);
    assert_eq!(with_work.work.input_bytes, source.len() as u64);
    let names: Vec<&str> = facts
        .iter()
        .filter_map(|fact| source.get(fact.name.start as usize..fact.name.end as usize))
        .collect();
    assert!(names.contains(&"first"), "{names:?}");
}

#[cfg(feature = "grammar-dev")]
#[test]
fn c_prepended_broken_header_salvages_body_and_localizes_error() {
    use code_outline::engine::budget::ParseLimits;
    use code_outline::engine::diagnostics::ParseStatus;
    use code_outline::engine::facts::declaration_facts_from_recovered_tree;
    use code_outline::engine::frontend::{ParsePlan, parse};
    use code_outline::engine::registry::find;

    let frontend = find("c-generated").expect("frontend");
    let source = "int broken( {\nint ok(void) { return 1; }\n";
    let result = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, ParseStatus::Recovered);
    assert!(
        result
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.span.start < 20),
        "{:?}",
        result.diagnostics
    );
    result.tree.validate_lossless(source).unwrap();
    result.tree.validate_schema(frontend.spec()).unwrap();
    let facts = declaration_facts_from_recovered_tree(frontend, source, &result.tree);
    let names: Vec<&str> = facts
        .iter()
        .filter_map(|fact| source.get(fact.name.start as usize..fact.name.end as usize))
        .collect();
    assert!(names.contains(&"ok"), "{names:?}");
}

#[cfg(feature = "grammar-dev")]
#[test]
fn structural_body_pass_structures_multi_token_postfix_operators() {
    use code_outline::engine::query::{Pattern, SyntaxQuery, query};
    let cases: &[(&str, &str, &[&str])] = &[
        (
            "c-generated",
            "struct S { int x; }; void g(struct S *s); int f(struct S *s) { s->x++; g(s); s->x = s->x + 1; return s->x; }\n",
            &["member_expression", "call_expression", "unary_expression"],
        ),
        (
            "cpp-generated",
            "namespace N { int g(); } struct S { int x; }; int f(S *s) { s->x++; N::g(); return s->x; }\n",
            &["member_expression", "call_expression", "unary_expression"],
        ),
        (
            "java-generated",
            "class A { int f(java.util.List<String> xs) { xs.get(0).length(); return xs.size(); } }\n",
            &["call_expression", "member_expression"],
        ),
        (
            "csharp-generated",
            "class A { int F(int[] xs) { return xs.Length; } }\n",
            &["member_expression"],
        ),
        (
            "rust-generated",
            "fn f(x: i32) -> i32 { x.max(1) }\n",
            &["field_expression"],
        ),
    ];
    for (language, source, expected) in cases {
        let frontend = find(language).expect("frontend");
        let result = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(result.status, ParseStatus::Complete, "{language}");
        assert!(
            result.diagnostics.is_empty(),
            "{language}: {:?}",
            result.diagnostics
        );
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
        for name in *expected {
            let kind = frontend
                .spec()
                .node_kinds
                .iter()
                .find(|kind| kind.name == *name)
                .unwrap_or_else(|| panic!("{language}: missing node kind {name}"))
                .id;
            let captures = query(
                &result.tree,
                &SyntaxQuery::single(Pattern::node(kind).with_capture("node")),
            );
            assert!(!captures.is_empty(), "{language}: expected {name}");
        }
    }
}

#[cfg(feature = "grammar-dev")]
#[test]
fn structural_body_pass_structures_prefix_casts() {
    use code_outline::engine::query::{Pattern, SyntaxQuery, query};
    let cases: &[(&str, &str)] = &[
        (
            "c-generated",
            "int f(void *p) { void *q = (void*)p; int x = (int)p; return x; }\n",
        ),
        ("cpp-generated", "int f(double d) { return (int)d; }\n"),
        (
            "java-generated",
            "class A { int f(Object o) { int x = (int) o; return x; } }\n",
        ),
        (
            "csharp-generated",
            "class A { int F(object o) { return (int)o; } }\n",
        ),
    ];
    for (language, source) in cases {
        let frontend = find(language).expect("frontend");
        let result = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(result.status, ParseStatus::Complete, "{language}");
        assert!(
            result.diagnostics.is_empty(),
            "{language}: {:?}",
            result.diagnostics
        );
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
        let kind = frontend
            .spec()
            .node_kinds
            .iter()
            .find(|kind| kind.name == "cast_expression")
            .unwrap_or_else(|| panic!("{language}: missing cast_expression"))
            .id;
        let captures = query(
            &result.tree,
            &SyntaxQuery::single(Pattern::node(kind).with_capture("cast")),
        );
        assert!(!captures.is_empty(), "{language}: expected cast_expression");
    }
}

#[cfg(feature = "grammar-dev")]
#[test]
fn structural_body_pass_structures_generic_calls() {
    use code_outline::engine::query::{Pattern, SyntaxQuery, query};
    let cases: &[(&str, &str)] = &[
        (
            "cpp-generated",
            "void f() { auto x = std::max<int>(1, 2); }\n",
        ),
        (
            "java-generated",
            "class A { void f() { this.<String>foo(); } }\n",
        ),
        (
            "csharp-generated",
            "class A { void F() { services.GetService<IMapper>(); } }\n",
        ),
        ("rust-generated", "fn f() { AnyValueId::of::<T>(); }\n"),
    ];
    for (language, source) in cases {
        let frontend = find(language).expect("frontend");
        let result = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(result.status, ParseStatus::Complete, "{language}");
        assert!(
            result.diagnostics.is_empty(),
            "{language}: {:?}",
            result.diagnostics
        );
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
        for name in ["call_expression", "generic_arguments"] {
            let kind = frontend
                .spec()
                .node_kinds
                .iter()
                .find(|kind| kind.name == name)
                .unwrap_or_else(|| panic!("{language}: missing {name}"))
                .id;
            let captures = query(
                &result.tree,
                &SyntaxQuery::single(Pattern::node(kind).with_capture("node")),
            );
            assert!(!captures.is_empty(), "{language}: expected {name}");
        }
    }
}

#[cfg(feature = "grammar-dev")]
#[test]
fn structural_body_pass_structures_lambdas_and_closures() {
    use code_outline::engine::query::{Pattern, SyntaxQuery, query};
    let cases: &[(&str, &str, &str)] = &[
        (
            "cpp-generated",
            "void f() { auto g = [](int x) { return x + 1; }; }\n",
            "lambda_expression",
        ),
        (
            "java-generated",
            "class A { void f() { xs.forEach(x -> x + 1); } }\n",
            "lambda_expression",
        ),
        (
            "csharp-generated",
            "class A { void F() { services.Add(cfg => { cfg.Init(); }); } }\n",
            "lambda_expression",
        ),
        (
            "rust-generated",
            "fn f() { let g = |x: i32| x + 1; let h = move || { 1 }; }\n",
            "closure_expression",
        ),
    ];
    for (language, source, expected_kind) in cases {
        let frontend = find(language).expect("frontend");
        let result = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(result.status, ParseStatus::Complete, "{language}");
        assert!(
            result.diagnostics.is_empty(),
            "{language}: {:?}",
            result.diagnostics
        );
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
        let kind = frontend
            .spec()
            .node_kinds
            .iter()
            .find(|kind| kind.name == *expected_kind)
            .unwrap_or_else(|| panic!("{language}: missing {expected_kind}"))
            .id;
        let captures = query(
            &result.tree,
            &SyntaxQuery::single(Pattern::node(kind).with_capture("lambda")),
        );
        assert!(!captures.is_empty(), "{language}: expected {expected_kind}");

        let (old, new) = if *language == "csharp-generated" {
            ("cfg.Init", "cfg.Halt")
        } else {
            ("x + 1", "x + 2")
        };
        let start = source.find(old).expect("edit anchor") as u32;
        let edit = code_outline::engine::source::Edit::new(
            start,
            start + old.len() as u32,
            new.to_owned(),
        );
        let mut session = code_outline::engine::session::IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            source.to_string(),
            ParseLimits::default(),
        )
        .unwrap();
        let updated = session.apply_edit(edit.clone()).unwrap();
        let next = edit.apply(source).unwrap();
        let fresh = parse(
            frontend,
            &next,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(
            updated.tree.structural_dump(),
            fresh.tree.structural_dump(),
            "{language}: incremental/fresh divergence"
        );
        assert!(updated.tree.validate_lossless(&next).is_ok());
    }
}

#[test]
fn typescript_generic_arrows_in_class_fields_and_initializers_are_functions() {
    use code_outline::SymbolKind;
    use std::sync::Arc;
    let source = "class C { x = <U>(a: U): U => { return a; }; }\nconst f = <T>(x: T): T => x;\n";
    let mut runtime =
        code_outline::application::ApplicationRuntime::diagnostics_only(Default::default());
    let opened = runtime
        .open_shared_with_declaration_lowering(Language::TypeScript, Arc::from(source))
        .unwrap();
    let artifact = runtime
        .lower_outline_artifact(opened.document_id, opened.revision)
        .unwrap()
        .expect("lowered artifact");
    for (name, expected_kind) in [("x", SymbolKind::Function), ("f", SymbolKind::Function)] {
        let declaration = artifact
            .declarations
            .iter()
            .find(|declaration| declaration.name.text(source) == Some(name))
            .unwrap_or_else(|| panic!("missing declaration {name}"));
        assert_eq!(declaration.kind, expected_kind, "{name}");
    }
}

#[test]
fn typescript_decorated_and_ambient_modules_lower_declarations() {
    use code_outline::engine::diagnostics::ParseStatus;
    use code_outline::engine::facts::{
        declaration_facts_from_recovered_tree, declaration_facts_from_tree,
    };

    let source = "import {Component} from '@angular/core';\n\
@Component({selector: 'x'})\nexport class User {\n  logoUrl = '/logo.svg';\n  @Input()\n  set order(value: number) { this._order = value; }\n  get order(): number { return this._order; }\n}\n\
declare module \"pkg\" {\n  interface Options {\n    port: number;\n  }\n}\n\
declare global {\n  interface Window {\n    custom: string;\n  }\n}\n";
    let frontend = find("typescript").expect("frontend");
    let parsed = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("parse");
    assert_eq!(
        parsed.status,
        ParseStatus::Complete,
        "{:?}",
        parsed.diagnostics
    );
    let facts =
        declaration_facts_from_tree(frontend, source, &parsed.tree).expect("typescript lowering");
    let names: Vec<&str> = facts
        .iter()
        .filter_map(|fact| source.get(fact.name.start as usize..fact.name.end as usize))
        .collect();
    for expected in [
        "User", "logoUrl", "order", "\"pkg\"", "Options", "port", "Window", "custom",
    ] {
        assert!(names.contains(&expected), "missing {expected}: {names:?}");
    }

    let malformed = format!("{source}\n@@@\n");
    let recovered = parse(
        frontend,
        &malformed,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("recovered parse");
    assert_ne!(recovered.status, ParseStatus::Complete);
    let recovered_facts =
        declaration_facts_from_recovered_tree(frontend, &malformed, &recovered.tree);
    let recovered_names: Vec<&str> = recovered_facts
        .iter()
        .filter_map(|fact| malformed.get(fact.name.start as usize..fact.name.end as usize))
        .collect();
    for expected in ["User", "order", "Options", "port", "Window", "custom"] {
        assert!(
            recovered_names.contains(&expected),
            "missing recovered {expected}: {recovered_names:?}"
        );
    }
}

#[cfg(feature = "grammar-dev")]
#[test]
fn vue_options_api_methods_lower_from_embedded_script_regions() {
    use code_outline::engine::diagnostics::ParseStatus;
    use code_outline::engine::facts::declaration_facts_from_tree;

    let source =
        "<script>\nexport default { methods: { refresh() {}, async save() {} } };\n</script>\n";
    let frontend = find("vue").expect("Vue frontend");
    let parsed = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("parse");
    assert_eq!(
        parsed.status,
        ParseStatus::Complete,
        "{:?}",
        parsed.diagnostics
    );
    let facts = declaration_facts_from_tree(frontend, source, &parsed.tree)
        .expect("Vue script declaration lowering");
    let names: Vec<&str> = facts
        .iter()
        .filter(|fact| fact.kind == code_outline::engine::facts::DeclarationFactKind::Function)
        .filter_map(|fact| source.get(fact.name.start as usize..fact.name.end as usize))
        .collect();
    assert_eq!(names, ["refresh", "save"]);
}

#[cfg(feature = "grammar-dev")]
#[test]
fn parse_invariant_token_edits_reuse_tree_but_structural_keywords_reparse() {
    let frontend = find("go-generated").expect("go frontend");
    let source = "package p\n\nfunc f() int { return 1 }\n";
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .expect("open");
    let at = source.find("func f").expect("name") as u32 + 5;
    let updated = session
        .apply_edit(Edit::new(at, at + 1, "g"))
        .expect("apply");
    let fresh = parse(
        frontend,
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh");
    assert_eq!(updated.tree.structural_dump(), fresh.tree.structural_dump());
    assert_eq!(updated.diagnostics, fresh.diagnostics);
    assert_eq!(updated.work.bytes_reparsed, 0);
    assert_eq!(updated.work.reused_bytes, source.len() as u64);

    let literal_at = session.source().find("return 1").expect("literal") as u32 + 7;
    let literal = session
        .apply_edit(Edit::new(literal_at, literal_at + 1, "2"))
        .expect("second parse-invariant edit");
    let fresh = parse(
        frontend,
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh after second edit");
    assert_eq!(literal.work.bytes_reparsed, 0);
    assert_eq!(literal.tree.structural_dump(), fresh.tree.structural_dump());
    assert_eq!(literal.diagnostics, fresh.diagnostics);

    let expanded = session
        .apply_edit(Edit::new(literal_at, literal_at + 1, "2 + 3"))
        .expect("edit after parser-state update");
    assert!(expanded.work.bytes_reparsed > 0);
    let fresh = parse(
        frontend,
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh after structural edit");
    assert_eq!(expanded.status, fresh.status);
    assert_eq!(
        expanded.tree.structural_dump(),
        fresh.tree.structural_dump()
    );
    assert_eq!(expanded.diagnostics, fresh.diagnostics);

    assert_session_matches_fresh(
        "java-generated",
        "class A { int F(int x) { if (x > 0) { return 1; } return 0; } }\n",
        "if",
        "qq",
    );
    assert_session_matches_fresh(
        "csharp-generated",
        "class A { int F(int x) { if (x > 0) { return 1; } return 0; } }\n",
        "if",
        "qq",
    );
    assert_session_matches_fresh(
        "c-generated",
        "int f(int x) { if (x) { return 1; } return 0; }\n",
        "if",
        "qq",
    );

    let java = find("java-generated").expect("java frontend");
    let source =
        "class A {\n    int F(int x) {\n        int y = x + 1;\n        return y;\n    }\n}\n";
    let mut session =
        IncrementalSession::open(java, ParsePlan::FullSyntax, source, ParseLimits::default())
            .expect("open java");
    let at = source.find("int F").expect("method") as u32 + 4;
    let renamed = session
        .apply_edit(Edit::new(at, at + 1, "G"))
        .expect("rename");
    assert_eq!(renamed.work.bytes_reparsed, 0);
    let at = session.source().find("int y").expect("local") as u32;
    let resized = session
        .apply_edit(Edit::new(at, at + 5, "int value"))
        .expect("resize");
    let fresh = parse(
        java,
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh java");
    assert_eq!(resized.status, fresh.status);
    assert_eq!(resized.diagnostics, fresh.diagnostics);
    assert_eq!(resized.tree.structural_dump(), fresh.tree.structural_dump());
    assert!(resized.work.bytes_reparsed > 0);
    assert!(resized.work.bytes_reparsed < session.source().len() as u64);

    let csharp = find("csharp-generated").expect("csharp frontend");
    let source = "namespace N {\n    class A {\n        int F(int x) {\n            int y = x + 1;\n            return y;\n        }\n    }\n}\n";
    let mut session = IncrementalSession::open(
        csharp,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .expect("open csharp");
    let at = source.find("int y").expect("local") as u32;
    let resized = session
        .apply_edit(Edit::new(at, at + 5, "int value"))
        .expect("resize csharp");
    let fresh = parse(
        csharp,
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh csharp");
    assert_eq!(resized.status, fresh.status);
    assert_eq!(resized.diagnostics, fresh.diagnostics);
    assert_eq!(resized.tree.structural_dump(), fresh.tree.structural_dump());
    assert!(resized.work.bytes_reparsed > 0);
    assert!(resized.work.bytes_reparsed < session.source().len() as u64);
}
