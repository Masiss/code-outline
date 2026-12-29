#![cfg(feature = "application")]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use code_outline::application::{
    EvidenceLevel, FileRevision, IndexLimits, IndexOutcome, IndexRejection, WorkspaceError,
    WorkspaceIndex, WorkspaceRoot,
};
use code_outline::{Language, parse_outline};

#[test]
fn workspace_rejects_stale_candidates_and_invalidates_rejected_updates() {
    let root = WorkspaceRoot::new("workspace-1").unwrap();
    let mut index = WorkspaceIndex::with_defaults(root);
    let first = index
        .upsert("src/lib.rs", Language::Rust, "pub fn alpha() {}\n")
        .unwrap();
    assert!(matches!(first, IndexOutcome::Indexed { revision, .. } if revision.0 == 1));
    let initial = index.lookup("alpha");
    assert_eq!(initial.candidates.len(), 1);
    let old_candidate = initial.candidates[0].clone();
    let context = index
        .context(&old_candidate, "pub fn alpha() {}\n")
        .unwrap();
    assert_eq!(context.signature_excerpt, "pub fn alpha()");
    let mut tampered_candidate = old_candidate.clone();
    tampered_candidate.name = "forged".to_owned();
    tampered_candidate.evidence = EvidenceLevel::ConfirmedSyntax;
    assert!(matches!(
        index.context(&tampered_candidate, "pub fn alpha() {}\n"),
        Err(WorkspaceError::StaleCandidate)
    ));
    assert!(matches!(
        index.context(&old_candidate, "pub fn wrong() {}\n"),
        Err(WorkspaceError::SourceMismatch)
    ));
    assert!(matches!(
        index.context(
            &old_candidate,
            &"x".repeat(IndexLimits::default().max_source_bytes_per_file + 1),
        ),
        Err(WorkspaceError::SourceTooLarge { .. })
    ));

    let unrelated = index
        .upsert("src/other.rs", Language::Rust, "pub fn other() {}\n")
        .unwrap();
    assert!(matches!(unrelated, IndexOutcome::Indexed { .. }));
    assert!(index.context(&old_candidate, "pub fn alpha() {}\n").is_ok());

    let updated = index
        .upsert("src/lib.rs", Language::Rust, "pub fn beta() {}\n")
        .unwrap();
    assert!(matches!(updated, IndexOutcome::Indexed { revision, .. } if revision.0 == 2));
    assert!(matches!(
        index.context(&old_candidate, "pub fn alpha() {}\n"),
        Err(WorkspaceError::StaleCandidate)
    ));
    assert!(index.lookup("alpha").candidates.is_empty());
    assert_eq!(index.lookup("beta").candidates.len(), 1);

    let oversized = "x".repeat(IndexLimits::default().max_source_bytes_per_file + 1);
    let rejected = index
        .upsert("src/lib.rs", Language::Rust, &oversized)
        .unwrap();
    assert!(matches!(
        rejected,
        IndexOutcome::Rejected {
            revision: Some(FileRevision(3)),
            reason: IndexRejection::SourceLimit
        }
    ));
    assert!(index.lookup("beta").candidates.is_empty());
    assert_eq!(
        index.rejection_reason("src/lib.rs"),
        Some(IndexRejection::SourceLimit)
    );
    assert!(
        !index
            .lookup("other")
            .coverage
            .complete_for_registered_inputs
    );
    assert_eq!(index.stats().rejected_files, 1);
    let (unindexed, truncated) = index.unindexed_files(8);
    assert!(!truncated);
    assert_eq!(unindexed.len(), 1);
    assert_eq!(unindexed[0].path.as_str(), "src/lib.rs");
    assert_eq!(unindexed[0].reason, IndexRejection::SourceLimit);
    assert_eq!(index.unindexed_files(0).0.len(), 0);
    assert!(index.unindexed_files(0).1);

    let traversal = index.upsert("../outside.rs", Language::Rust, "fn no() {}\n");
    assert!(matches!(traversal, Err(WorkspaceError::InvalidPath(_))));
    assert!(index.remove("src/other.rs").unwrap());
    assert_eq!(index.stats().indexed_files, 0);
    assert_eq!(index.stats().declarations, 0);
}

#[test]
fn all_eleven_language_workspace_cases_return_exact_candidate_ranges() {
    let samples = [
        ("src/add.c", Language::C, "add", "int add() { return 1; }\n"),
        (
            "src/add.cpp",
            Language::Cpp,
            "add",
            "int add() { return 1; }\n",
        ),
        (
            "src/box.cs",
            Language::CSharp,
            "Box",
            "class Box { int value; }\n",
        ),
        (
            "src/add.go",
            Language::Go,
            "Add",
            "package p\nfunc Add() int { return 1 }\n",
        ),
        (
            "src/box.java",
            Language::Java,
            "Box",
            "class Box { int value; }\n",
        ),
        (
            "src/value.js",
            Language::JavaScript,
            "value",
            "const value = 1;\n",
        ),
        (
            "src/value.py",
            Language::Python,
            "value",
            "def value():\n    return 1\n",
        ),
        (
            "src/value.rs",
            Language::Rust,
            "value",
            "fn value() -> i32 { 1 }\n",
        ),
        (
            "src/value.ts",
            Language::TypeScript,
            "value",
            "const value: number = 1;\n",
        ),
        (
            "src/value.vue",
            Language::Vue,
            "value",
            "<script>const value = 1;</script>",
        ),
        (
            "src/value.svelte",
            Language::Svelte,
            "value",
            "<script>const value = 1;</script>",
        ),
    ];
    let mut index = WorkspaceIndex::with_defaults(WorkspaceRoot::new("all-languages").unwrap());
    for (path, language, name, source) in samples {
        assert!(matches!(
            index.upsert(path, language, source).unwrap(),
            IndexOutcome::Indexed { .. }
        ));
        let lookup = index.lookup(name);
        let candidate = lookup
            .candidates
            .iter()
            .find(|candidate| candidate.path.as_str() == path)
            .unwrap_or_else(|| panic!("missing {language:?} {name}"));
        let text = &source
            [candidate.declaration_range.start as usize..candidate.declaration_range.end as usize];
        assert!(text.contains(name), "{language:?}: {text:?}");
        assert_eq!(candidate.evidence, EvidenceLevel::Candidate);
    }
}

#[test]
fn workspace_registration_keeps_cross_file_hits_as_candidates_not_resolution() {
    let mut index = WorkspaceIndex::with_defaults(WorkspaceRoot::new("multi-file").unwrap());
    let declaration = index
        .upsert(
            "src/values.ts",
            Language::TypeScript,
            "export const sharedValue: number = 1;\n",
        )
        .unwrap();
    assert!(matches!(declaration, IndexOutcome::Indexed { .. }));
    let use_file = index
        .upsert(
            "src/use.ts",
            Language::TypeScript,
            "import { sharedValue } from './values';\nsharedValue;\n",
        )
        .unwrap();
    assert!(matches!(use_file, IndexOutcome::Indexed { .. }));
    let lookup = index.lookup("sharedValue");
    assert_eq!(lookup.candidates.len(), 1);
    assert_eq!(lookup.candidates[0].path.as_str(), "src/values.ts");
    assert!(
        lookup
            .candidates
            .iter()
            .all(|candidate| candidate.evidence == EvidenceLevel::Candidate)
    );
    assert!(
        lookup
            .candidates
            .iter()
            .all(|candidate| candidate.language_id == "typescript")
    );
    assert!(matches!(
        index
            .upsert(
                "src/values.ts",
                Language::TypeScript,
                "export const renamedValue: number = 2;\n",
            )
            .unwrap(),
        IndexOutcome::Indexed { revision, .. } if revision.0 == 2
    ));
    assert!(index.lookup("sharedValue").candidates.is_empty());
    assert_eq!(index.lookup("renamedValue").candidates.len(), 1);
    assert!(index.remove("src/use.ts").unwrap());
    let renamed_candidate = index.lookup("renamedValue").candidates[0].clone();
    assert!(index.remove("src/values.ts").unwrap());
    assert!(matches!(
        index.context(
            &renamed_candidate,
            "export const renamedValue: number = 2;\n"
        ),
        Err(WorkspaceError::StaleCandidate)
    ));
    assert!(index.lookup("renamedValue").candidates.is_empty());
}

#[test]
fn duplicate_name_candidates_stay_explicitly_ambiguous_and_path_sorted() {
    let mut index = WorkspaceIndex::with_defaults(WorkspaceRoot::new("duplicates").unwrap());
    for path in ["src/z.rs", "src/a.rs"] {
        assert!(matches!(
            index
                .upsert(path, Language::Rust, "pub fn same() {}\n")
                .unwrap(),
            IndexOutcome::Indexed { .. }
        ));
    }
    let lookup = index.lookup("same");
    assert_eq!(lookup.candidates.len(), 2);
    assert_eq!(lookup.candidates[0].path.as_str(), "src/a.rs");
    assert_eq!(lookup.candidates[1].path.as_str(), "src/z.rs");
    assert!(
        lookup
            .candidates
            .iter()
            .all(|candidate| candidate.evidence == EvidenceLevel::Candidate)
    );
    assert!(!lookup.truncated);
}

fn collect_source_files(root: &Path, folder: &str) -> Vec<PathBuf> {
    fn walk(path: &Path, output: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(path).unwrap() {
            let entry = entry.unwrap();
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name == "LICENSES") {
                    continue;
                }
                walk(&path, output);
            } else {
                let extension = path
                    .extension()
                    .and_then(|value| value.to_str())
                    .unwrap_or("");
                if matches!(
                    extension,
                    "c" | "cc"
                        | "cpp"
                        | "cs"
                        | "go"
                        | "java"
                        | "js"
                        | "py"
                        | "rs"
                        | "svelte"
                        | "ts"
                        | "vue"
                ) {
                    output.push(path);
                }
            }
        }
    }
    let mut output = Vec::new();
    walk(&root.join(folder), &mut output);
    output.sort();
    output
}

#[test]
fn frozen_eleven_language_workspace_corpus_indexes_all_148_inputs() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"));
    let corpus_folders = [
        "tests/fixtures/m6/corpus",
        "tests/fixtures/m7/corpus",
        "tests/fixtures/m9/corpus",
        "tests/fixtures/m11/corpus",
    ];
    let mut index = WorkspaceIndex::with_defaults(WorkspaceRoot::new("frozen-corpus").unwrap());
    let mut counts = BTreeMap::<&str, usize>::new();
    let mut total_bytes = 0usize;
    let mut file_count = 0usize;
    let mut first: Option<(String, String, String)> = None;
    for folder in corpus_folders {
        for path in collect_source_files(repository, folder) {
            let relative = path.strip_prefix(repository).unwrap().to_string_lossy();
            let logical_path = format!("{relative}");
            let source = fs::read_to_string(&path).unwrap_or_else(|error| {
                panic!("cannot read frozen source {}: {error}", path.display())
            });
            let extension = path.extension().unwrap().to_str().unwrap();
            let language_key = match extension {
                "c" => "c",
                "cc" | "cpp" => "cpp",
                "cs" => "csharp",
                "go" => "go",
                "java" => "java",
                "js" => "javascript",
                "py" => "python",
                "rs" => "rust",
                "ts" => "typescript",
                "vue" => "vue",
                "svelte" => "svelte",
                other => panic!("unexpected source extension {other}"),
            };
            *counts.entry(language_key).or_default() += 1;
            total_bytes += source.len();
            file_count += 1;
            if first.is_none() {
                let parsed = parse_outline(&source, extension_language(extension)).unwrap();
                if let Some(declaration) = parsed.declarations.first() {
                    first = Some((
                        logical_path.clone(),
                        source.clone(),
                        declaration.name.text(&source).unwrap().to_owned(),
                    ));
                }
            }
            let outcome = index.upsert_path(&logical_path, &source).unwrap();
            assert!(
                matches!(outcome, IndexOutcome::Indexed { .. }),
                "{}: {outcome:?}",
                path.display()
            );
        }
    }
    assert_eq!(file_count, 148);
    assert_eq!(total_bytes, 2_374_855);
    assert_eq!(
        counts,
        BTreeMap::from([
            ("c", 12),
            ("cpp", 12),
            ("csharp", 4),
            ("go", 20),
            ("java", 12),
            ("javascript", 20),
            ("python", 20),
            ("rust", 12),
            ("svelte", 12),
            ("typescript", 12),
            ("vue", 12),
        ])
    );
    assert_eq!(index.stats().registered_files, 148);
    assert_eq!(index.stats().indexed_files, 148);
    assert_eq!(index.stats().rejected_files, 0);
    assert!(
        index.stats().retained_logical_bytes <= IndexLimits::default().max_retained_logical_bytes
    );
    let (first_path, source, first_name) = first.expect("some corpus declaration");
    let candidates = index.lookup(&first_name);
    let candidate = candidates
        .candidates
        .iter()
        .find(|candidate| candidate.path.as_str() == first_path)
        .expect("known exact-name candidate is returned with its owning file");
    let context = index.context(candidate, &source).unwrap();
    assert_eq!(context.candidate.name, first_name);

    index.clear().unwrap();
    let cleared = index.stats();
    assert_eq!(cleared.registered_files, 0);
    assert_eq!(cleared.indexed_files, 0);
    assert_eq!(cleared.declarations, 0);
    assert_eq!(cleared.retained_logical_bytes, 0);
}

fn extension_language(extension: &str) -> Language {
    match extension {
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
        _ => unreachable!(),
    }
}

#[test]
fn workspace_limits_mark_omissions_and_invalidate_rejected_paths() {
    let mut index = WorkspaceIndex::new(
        WorkspaceRoot::new("limits").unwrap(),
        IndexLimits {
            max_files: 1,
            max_source_bytes_per_file: 1024,
            max_declarations: 1,
            max_name_bytes: 512,
            max_retained_logical_bytes: 16 * 1024 * 1024,
            max_results: 1,
            max_context_bytes: 256,
            max_scope_depth: 32,
        },
    );
    assert!(matches!(
        index
            .upsert("a.js", Language::JavaScript, "const a = 1;\n")
            .unwrap(),
        IndexOutcome::Indexed { .. }
    ));
    let workspace_revision_before_rejection = index.stats().workspace_revision;
    assert!(matches!(
        index
            .upsert("b.js", Language::JavaScript, "const b = 1;\n")
            .unwrap(),
        IndexOutcome::Rejected {
            revision: None,
            reason: IndexRejection::FileLimit
        }
    ));
    assert!(!index.lookup("a").coverage.complete_for_registered_inputs);
    assert_eq!(
        index.stats().workspace_revision.0,
        workspace_revision_before_rejection.0 + 1
    );
    index.remove("a.js").unwrap();
    assert!(matches!(
        index
            .upsert("b.js", Language::JavaScript, "const b = 1;\n")
            .unwrap(),
        IndexOutcome::Indexed { .. }
    ));

    let long_name = format!("const {} = 1;\n", "a".repeat(513));
    let rejected = index
        .upsert("b.js", Language::JavaScript, &long_name)
        .unwrap();
    assert!(matches!(
        rejected,
        IndexOutcome::Rejected {
            reason: IndexRejection::NameLimit,
            ..
        }
    ));
    assert!(index.lookup("b").candidates.is_empty());
    let long_query = "x".repeat(4_096);
    let bounded = index.lookup(&long_query);
    assert!(bounded.query_truncated);
    assert!(bounded.query.len() <= IndexLimits::default().max_name_bytes);
    assert!(bounded.candidates.is_empty());

    let mut declaration_limited = WorkspaceIndex::new(
        WorkspaceRoot::new("declaration-limit").unwrap(),
        IndexLimits {
            max_declarations: 1,
            ..IndexLimits::default()
        },
    );
    assert!(matches!(
        declaration_limited
            .upsert(
                "src/many.js",
                Language::JavaScript,
                "const first = 1; const second = 2;\n",
            )
            .unwrap(),
        IndexOutcome::Rejected {
            reason: IndexRejection::DeclarationLimit,
            ..
        }
    ));
    assert!(declaration_limited.lookup("first").candidates.is_empty());
}

#[cfg(feature = "application-serde")]
#[test]
fn serialized_bounded_lookup_response_stays_under_64_kib() {
    let mut index = WorkspaceIndex::with_defaults(WorkspaceRoot::new("serde-bound").unwrap());
    for number in 0..33 {
        let path = format!("src/module_{number:02}.rs");
        let source = format!("pub fn shared() -> i32 {{ {number} }}\n");
        assert!(matches!(
            index.upsert(&path, Language::Rust, &source).unwrap(),
            IndexOutcome::Indexed { .. }
        ));
    }
    let lookup = index.lookup("shared");
    assert_eq!(lookup.candidates.len(), 32);
    assert!(lookup.truncated);
    let encoded = serde_json::to_vec(&lookup).unwrap();
    println!("m14_serde_lookup_bytes={}", encoded.len());
    assert!(
        encoded.len() <= 64 * 1024,
        "{} serialized bytes",
        encoded.len()
    );
}

#[test]
fn signature_context_is_utf8_safe_and_obeys_the_per_candidate_byte_cap() {
    let mut index = WorkspaceIndex::new(
        WorkspaceRoot::new("context-cap").unwrap(),
        IndexLimits {
            max_context_bytes: 8,
            ..IndexLimits::default()
        },
    );
    let source = "pub fn longer_name() {}\n";
    assert!(matches!(
        index.upsert("src/lib.rs", Language::Rust, source).unwrap(),
        IndexOutcome::Indexed { .. }
    ));
    let candidate = index.lookup("longer_name").candidates[0].clone();
    let context = index.context(&candidate, source).unwrap();
    assert!(context.signature_truncated);
    assert!(context.signature_excerpt.len() <= 8);
    assert!(
        context
            .signature_excerpt
            .is_char_boundary(context.signature_excerpt.len())
    );
}

#[test]
fn workspace_replacement_accounts_for_new_name_index_bytes_before_acceptance() {
    let mut index = WorkspaceIndex::new(
        WorkspaceRoot::new("retained-byte-update").unwrap(),
        IndexLimits {
            max_files: 2,
            max_source_bytes_per_file: 1_024,
            max_declarations: 10,
            max_name_bytes: 512,
            max_retained_logical_bytes: 400,
            max_results: 8,
            max_context_bytes: 256,
            max_scope_depth: 8,
        },
    );
    assert!(matches!(
        index
            .upsert("a.js", Language::JavaScript, "const a = 1;\n")
            .unwrap(),
        IndexOutcome::Indexed { .. }
    ));
    let long_name = format!("const {} = 1;\n", "b".repeat(300));
    assert!(matches!(
        index
            .upsert("a.js", Language::JavaScript, &long_name)
            .unwrap(),
        IndexOutcome::Rejected {
            reason: IndexRejection::RetainedBytesLimit,
            ..
        }
    ));
    assert!(index.lookup("a").candidates.is_empty());
    assert!(index.stats().retained_logical_bytes <= 400);
    assert_eq!(
        index.rejection_reason("a.js"),
        Some(IndexRejection::RetainedBytesLimit)
    );
}

#[test]
fn workspace_context_reports_nested_scope_and_path_depth_limits() {
    let source =
        "class Outer:\n    class Inner:\n        def method(self):\n            return 1\n";
    let limits = IndexLimits {
        max_scope_depth: 1,
        ..IndexLimits::default()
    };
    let mut index = WorkspaceIndex::new(WorkspaceRoot::new("nested-context").unwrap(), limits);
    index.upsert_path("src/nested.py", source).unwrap();
    let candidate = index.lookup("method").candidates.remove(0);
    let context = index.context(&candidate, source).unwrap();
    assert_eq!(context.enclosing_scopes.len(), 1);
    assert_eq!(context.enclosing_scopes[0].name, "Inner");
    assert!(context.scope_path_truncated);

    let revision = index.stats().workspace_revision;
    let long_path = format!("src/{}.py", "x".repeat(256));
    assert!(matches!(
        index.upsert_path(&long_path, source),
        Err(WorkspaceError::InvalidPath(_))
    ));
    assert_eq!(index.stats().workspace_revision, revision);
}

#[test]
fn qualified_lookup_uses_recorded_container_chain_and_preserves_uncertainty() {
    let root = WorkspaceRoot::new("qualified-workspace").unwrap();
    let mut index = WorkspaceIndex::with_defaults(root);
    index
        .upsert_path(
            "src/rust.rs",
            "struct Parser {}\nimpl Parser {\n    fn parse(&self) {}\n}\nstruct Other {}\nimpl Other {\n    fn parse(&self) {}\n}\n",
        )
        .unwrap();
    index
        .upsert_path(
            "src/python.py",
            "class Parser:\n    def parse(self):\n        pass\n",
        )
        .unwrap();
    index
        .upsert_path(
            "src/nested.py",
            "class Outer:\n    class Inner:\n        def method(self):\n            return 1\n",
        )
        .unwrap();

    let exact = index.lookup_query("Parser::parse");
    assert!(exact.qualified);
    assert_eq!(exact.candidates.len(), 1);
    assert_eq!(
        exact.candidates[0].match_kind,
        Some(code_outline::application::QualifiedMatchKind::Exact)
    );
    assert_eq!(exact.candidates[0].candidate.path.as_str(), "src/rust.rs");
    assert_eq!(exact.candidates[0].candidate.name, "parse");

    let wrong_container = index.lookup_query("Missing::parse");
    assert_eq!(wrong_container.candidates.len(), 3);
    assert!(
        wrong_container
            .candidates
            .iter()
            .all(|candidate| candidate.match_kind
                == Some(code_outline::application::QualifiedMatchKind::BareFallback))
    );
    assert!(
        !wrong_container
            .candidates
            .iter()
            .any(|candidate| candidate.match_kind
                == Some(code_outline::application::QualifiedMatchKind::Exact))
    );

    let nested_exact = index.lookup_query("Outer.Inner.method");
    assert_eq!(nested_exact.candidates.len(), 1);
    assert_eq!(
        nested_exact.candidates[0].match_kind,
        Some(code_outline::application::QualifiedMatchKind::Exact)
    );
    let nested_suffix = index.lookup_query("Inner.method");
    assert_eq!(nested_suffix.candidates.len(), 1);
    assert_eq!(
        nested_suffix.candidates[0].match_kind,
        Some(code_outline::application::QualifiedMatchKind::Suffix)
    );
    let python_exact = index.lookup_query("Parser.parse");
    assert_eq!(python_exact.candidates.len(), 1);
    assert_eq!(
        python_exact.candidates[0].match_kind,
        Some(code_outline::application::QualifiedMatchKind::Exact)
    );
    assert_eq!(
        python_exact.candidates[0].candidate.path.as_str(),
        "src/python.py"
    );

    let mixed = index.lookup_query("Outer::Inner.method");
    assert_eq!(
        mixed.syntax_issue,
        Some(code_outline::application::QualifiedSyntaxIssue::MixedSeparators)
    );
    assert!(mixed.candidates.is_empty());
    let empty = index.lookup_query("Outer..method");
    assert_eq!(
        empty.syntax_issue,
        Some(code_outline::application::QualifiedSyntaxIssue::EmptySegment)
    );
    assert!(empty.candidates.is_empty());

    let shallow_limits = IndexLimits {
        max_scope_depth: 1,
        ..IndexLimits::default()
    };
    let mut shallow = WorkspaceIndex::new(WorkspaceRoot::new("shallow").unwrap(), shallow_limits);
    shallow
        .upsert_path(
            "src/nested.py",
            "class Outer:\n    class Inner:\n        def method(self):\n            return 1\n",
        )
        .unwrap();
    let truncated_exact = shallow.lookup_query("Outer.Inner.method");
    assert!(truncated_exact.candidates.is_empty() || truncated_exact.candidates.iter().all(|c| c.match_kind != Some(code_outline::application::QualifiedMatchKind::Exact)));
    let truncated_suffix = shallow.lookup_query("Inner.method");
    assert_eq!(truncated_suffix.candidates.len(), 1);
    assert_eq!(
        truncated_suffix.candidates[0].match_kind,
        Some(code_outline::application::QualifiedMatchKind::Suffix)
    );
}

#[test]
fn qualified_lookup_covers_supported_language_separators() {
    let mut index =
        WorkspaceIndex::with_defaults(WorkspaceRoot::new("qualified-languages").unwrap());
    let fixtures = [
        (
            "src/parser.cpp",
            "class Parser {\npublic:\n    void parse() {}\n};\n",
            "Parser::parse",
        ),
        (
            "src/parser.py",
            "class Parser:\n    def parse(self):\n        pass\n",
            "Parser.parse",
        ),
        (
            "src/parser.js",
            "class Parser {\n    parse() {}\n}\n",
            "Parser.parse",
        ),
        (
            "src/parser.ts",
            "class Parser {\n    parse(): void {}\n}\n",
            "Parser.parse",
        ),
        (
            "src/Parser.java",
            "class Parser {\n    void Parse() {}\n}\n",
            "Parser.Parse",
        ),
        (
            "src/Parser.cs",
            "class Parser {\n    void Parse() {}\n}\n",
            "Parser.Parse",
        ),
    ];
    for (path, source, query) in fixtures {
        index.upsert_path(path, source).unwrap();
        let result = index.lookup_query(query);
        assert!(
            result.candidates.iter().any(|candidate| {
                candidate.candidate.path.as_str() == path
                    && candidate.match_kind
                        == Some(code_outline::application::QualifiedMatchKind::Exact)
            }),
            "missing exact qualified candidate for {path} query {query}: {:?}",
            result
                .candidates
                .iter()
                .map(|c| (
                    c.candidate.path.as_str(),
                    c.candidate.name.clone(),
                    c.match_kind
                ))
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn compact_workspace_fast_path_preserves_metadata_and_text_changes() {
    let mut index = WorkspaceIndex::with_defaults(WorkspaceRoot::new("compact-fast-path").unwrap());
    let mut source = String::new();
    for number in 0..1_500 {
        source.push_str(&format!(
            "pub fn item_{number}(value: i32) -> i32 {{ value + {number} }}\n"
        ));
    }
    assert!(matches!(
        index.upsert("src/lib.rs", Language::Rust, &source).unwrap(),
        IndexOutcome::Indexed {
            declarations: 1_500,
            ..
        }
    ));
    let initial_stats = index.stats();
    let first_candidate = index.lookup("item_1234").candidates.remove(0);
    let with_comment = format!("{source}// trailing comment\n");
    assert!(matches!(
        index
            .upsert("src/lib.rs", Language::Rust, &with_comment)
            .unwrap(),
        IndexOutcome::Indexed {
            declarations: 1_500,
            ..
        }
    ));
    let after_comment = index.stats();
    assert_eq!(after_comment.declarations, initial_stats.declarations);
    assert_eq!(
        after_comment.retained_logical_bytes,
        initial_stats.retained_logical_bytes
    );
    assert_eq!(index.lookup("item_1234").candidates.len(), 1);
    let current_candidate = index.lookup("item_1234").candidates.remove(0);
    assert!(index.context(&first_candidate, &with_comment).is_err());
    assert_eq!(
        index
            .context(&current_candidate, &with_comment)
            .unwrap()
            .candidate,
        current_candidate
    );

    // Same-length identifier text change must not take the metadata fast path.
    let renamed = source.replace("item_1234", "item_9999");
    assert!(matches!(
        index
            .upsert("src/lib.rs", Language::Rust, &renamed)
            .unwrap(),
        IndexOutcome::Indexed {
            declarations: 1_500,
            ..
        }
    ));
    assert!(index.lookup("item_1234").candidates.is_empty());
    assert_eq!(index.lookup("item_9999").candidates.len(), 1);
}

#[test]
fn workspace_adaptive_symbol_tiers_preserve_names_ranges_and_context() {
    let limits = IndexLimits {
        max_files: 8,
        max_source_bytes_per_file: 120_000,
        max_declarations: 100,
        max_name_bytes: 512,
        max_retained_logical_bytes: 4 * 1024 * 1024,
        max_results: 8,
        max_context_bytes: 256,
        max_scope_depth: 8,
    };
    let mut index = WorkspaceIndex::new(WorkspaceRoot::new("adaptive-tiers").unwrap(), limits);
    let tiny = "export function short(x) { return x + 1; }\n".to_owned();
    let long_name = "a_very_long_declaration_name_here";
    let compact = format!("export function {long_name}(x) {{ return x; }}\n");
    let medium = format!("// {}\nconst mediumDecl = 1;\n", "x".repeat(17_000));
    let wide = format!("// {}\nconst lateWide = 2;\n", "y".repeat(70_000));
    let cases = [
        ("src/tiny.js", &tiny, "short"),
        ("src/compact-name.js", &compact, long_name),
        ("src/compact-range.js", &medium, "mediumDecl"),
        ("src/wide.js", &wide, "lateWide"),
    ];
    for (path, source, _) in cases {
        assert!(matches!(
            index.upsert(path, Language::JavaScript, source).unwrap(),
            IndexOutcome::Indexed { .. }
        ));
    }
    for (_, source, name) in cases {
        let result = index.lookup(name);
        assert_eq!(result.candidates.len(), 1, "tier lookup for {name}");
        let candidate = &result.candidates[0];
        assert_eq!(candidate.name, name);
        let start = candidate.declaration_range.start as usize;
        let end = candidate.declaration_range.end as usize;
        assert!(end <= source.len());
        assert!(source[start..end].contains(name));
        let context = index.context(candidate, source).unwrap();
        assert_eq!(context.candidate.name, name);
        assert_eq!(context.enclosing_scopes.len(), 0);
    }
    assert_eq!(index.stats().declarations, 4);
    assert!(index.stats().retained_logical_bytes <= limits.max_retained_logical_bytes);
}

#[test]
fn workspace_propagates_artifact_coverage_uncertainty() {
    let root = WorkspaceRoot::new("coverage-uncertain").unwrap();
    let mut index = WorkspaceIndex::with_defaults(root);
    let source = "pub fn alpha() {}\n";
    let mut parsed = parse_outline(source, Language::Rust).unwrap();
    parsed.coverage_uncertain = true;
    index
        .upsert_parsed("src/lib.rs", Language::Rust, source, &parsed)
        .unwrap();
    let lookup = index.lookup("alpha");
    assert_eq!(lookup.coverage.uncertain_files, 1);
    assert!(lookup.candidates[0].coverage_uncertain);
    let context = index.context(&lookup.candidates[0], source).unwrap();
    assert!(context.candidate.coverage_uncertain);
    let clean = parse_outline(source, Language::Rust).unwrap();
    index
        .upsert_parsed("src/lib.rs", Language::Rust, source, &clean)
        .unwrap();
    let lookup = index.lookup("alpha");
    assert_eq!(lookup.coverage.uncertain_files, 0);
    assert!(!lookup.candidates[0].coverage_uncertain);
    index.remove("src/lib.rs").unwrap();
    assert_eq!(index.lookup("alpha").coverage.uncertain_files, 0);
}
