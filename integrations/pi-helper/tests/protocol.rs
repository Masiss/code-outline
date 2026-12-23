use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use code_outline::application::detect_language;
use code_outline_pi_helper::Service;
use serde_json::{Value, json};

static NEXT_DIR: AtomicU64 = AtomicU64::new(1);

fn workspace() -> PathBuf {
    let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "code-outline-pi-helper-{}-{id}",
        std::process::id()
    ));
    fs::create_dir_all(path.join("src")).unwrap();
    path
}

fn call(service: &mut Service, id: u64, op: &str, extra: Value) -> Value {
    let mut request = json!({"protocol": 1, "id": id, "op": op});
    request
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    service.handle(request)
}

#[test]
fn handshake_and_context_return_versioned_compact_source_evidence() {
    let root = workspace();
    fs::write(
        root.join("src/lib.rs"),
        "pub fn add(left: i32, right: i32) -> i32 { left + right }\n",
    )
    .unwrap();
    let mut service = Service::new(&root).unwrap();
    let hello = call(&mut service, 1, "hello", json!({}));
    assert_eq!(hello["ok"], true);
    assert_eq!(hello["result"]["protocol"], 1);

    let context = call(&mut service, 2, "context", json!({"path": "src/lib.rs"}));
    assert_eq!(context["ok"], true);
    assert_eq!(context["result"]["snapshot"]["revision"], 1);
    assert_eq!(context["result"]["snapshot"]["language_id"], "rust");
    assert_eq!(context["result"]["declarations"][0]["name"], "add");
    assert_eq!(context["result"]["declarations"][0]["range"]["start"], 0);
    assert!(
        context["result"]["focused_excerpt"]["text"]
            .as_str()
            .unwrap()
            .contains("pub fn add")
    );
    assert!(
        context["result"]["focused_excerpt"]["text"]
            .as_str()
            .unwrap()
            .len()
            <= 256
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn stale_preflight_does_not_advance_until_actual_disk_source_is_synced() {
    let root = workspace();
    fs::write(root.join("src/lib.rs"), "pub fn add() -> i32 { 1 }\n").unwrap();
    let mut service = Service::new(&root).unwrap();
    let opened = call(&mut service, 1, "context", json!({"path": "src/lib.rs"}));
    assert_eq!(opened["result"]["snapshot"]["revision"], 1);

    fs::write(root.join("src/lib.rs"), "pub fn add() -> i32 { 2 }\n").unwrap();
    let stale = call(
        &mut service,
        2,
        "verify",
        json!({"path": "src/lib.rs", "revision": 1}),
    );
    assert_eq!(stale["ok"], false);
    assert_eq!(stale["error"]["code"], "stale_revision");

    let synced = call(&mut service, 3, "sync", json!({"path": "src/lib.rs"}));
    assert_eq!(synced["ok"], true);
    assert_eq!(synced["result"]["snapshot"]["revision"], 2);
    assert_eq!(synced["result"]["changed"], true);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn traversal_and_symlink_paths_are_rejected_before_reading() {
    let root = workspace();
    let outside = root
        .parent()
        .unwrap()
        .join(format!("outside-{}", std::process::id()));
    fs::write(&outside, "secret").unwrap();
    let link = root.join("src/escape.rs");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&outside, &link).unwrap();

    let mut service = Service::new(&root).unwrap();
    let traversal = call(&mut service, 1, "context", json!({"path": "../outside"}));
    assert_eq!(traversal["ok"], false);
    assert_eq!(traversal["error"]["code"], "invalid_path");
    #[cfg(unix)]
    {
        let symlink = call(&mut service, 2, "context", json!({"path": "src/escape.rs"}));
        assert_eq!(symlink["ok"], false);
        assert_eq!(symlink["error"]["code"], "excluded_path");
    }

    fs::remove_file(outside).unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn protocol_mismatch_and_oversized_request_are_structured_failures() {
    let root = workspace();
    let mut service = Service::new(&root).unwrap();
    let mismatch = service.handle(json!({"protocol": 2, "id": 9, "op": "hello"}));
    assert_eq!(mismatch["ok"], false);
    assert_eq!(mismatch["error"]["code"], "protocol_mismatch");
    let oversized = service.handle_line(&"x".repeat(600_000));
    assert_eq!(oversized["ok"], false);
    assert_eq!(oversized["error"]["code"], "request_too_large");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn changed_paths_invalidate_old_facts_before_search_returns_candidates() {
    let root = workspace();
    let source_path = root.join("src/lib.rs");
    fs::write(&source_path, "pub fn old_name() -> i32 { 1 }\n").unwrap();
    let mut service = Service::new(&root).unwrap();
    let registered = call(
        &mut service,
        1,
        "register_paths",
        json!({"paths": ["src/lib.rs"]}),
    );
    assert_eq!(registered["ok"], true);

    fs::write(&source_path, "pub fn new_name() -> i32 { 2 }\n").unwrap();
    let old = call(
        &mut service,
        2,
        "search",
        json!({"name": "old_name", "changed": ["src/lib.rs"]}),
    );
    assert_eq!(old["ok"], true);
    assert_eq!(old["result"]["contexts"].as_array().unwrap().len(), 0);
    let new = call(
        &mut service,
        3,
        "search",
        json!({"name": "new_name", "changed": ["src/lib.rs"]}),
    );
    assert_eq!(new["ok"], true);
    assert_eq!(
        new["result"]["contexts"][0]["candidate"]["name"],
        "new_name"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn missing_changed_file_removes_its_index_and_live_document() {
    let root = workspace();
    let source_path = root.join("src/lib.rs");
    fs::write(&source_path, "pub fn removed() {}\n").unwrap();
    let mut service = Service::new(&root).unwrap();
    let _ = call(&mut service, 1, "context", json!({"path": "src/lib.rs"}));
    fs::remove_file(source_path).unwrap();
    let refresh = call(
        &mut service,
        2,
        "sync_paths",
        json!({"changed": ["src/lib.rs"], "deleted": []}),
    );
    assert_eq!(refresh["ok"], true);
    assert_eq!(refresh["result"]["refresh"]["removed"], 1);
    assert_eq!(refresh["result"]["stats"]["documents"]["open"], 0);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn registration_reports_file_cap_without_claiming_complete_workspace_coverage() {
    let root = workspace();
    let mut paths = Vec::new();
    for index in 0..257 {
        let relative = format!("src/file-{index:03}.rs");
        fs::write(
            root.join(&relative),
            format!("pub fn item_{index}() {{}}\n"),
        )
        .unwrap();
        paths.push(relative);
    }
    let mut service = Service::new(&root).unwrap();
    let response = call(&mut service, 1, "register_paths", json!({"paths": paths}));
    assert_eq!(response["ok"], true);
    assert_eq!(response["result"]["registration_truncated"], true);
    assert_eq!(
        response["result"]["stats"]["workspace"]["registered_files"],
        256
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn workspace_revision_preflight_rejects_a_search_candidate_after_external_change() {
    let root = workspace();
    let source_path = root.join("src/lib.rs");
    fs::write(&source_path, "pub fn original() {}\n").unwrap();
    let mut service = Service::new(&root).unwrap();
    let registered = call(
        &mut service,
        1,
        "register_paths",
        json!({"paths": ["src/lib.rs"]}),
    );
    let revision = registered["result"]["outcomes"][0]["outcome"]["revision"]
        .as_u64()
        .unwrap();
    let current = call(
        &mut service,
        2,
        "verify_index",
        json!({"path": "src/lib.rs", "revision": revision}),
    );
    assert_eq!(current["ok"], true);

    fs::write(&source_path, "pub fn replacement() {}\n").unwrap();
    let stale = call(
        &mut service,
        3,
        "verify_index",
        json!({"path": "src/lib.rs", "revision": revision}),
    );
    assert_eq!(stale["ok"], false);
    assert_eq!(stale["error"]["code"], "stale_candidate");
    let refreshed = call(&mut service, 4, "search", json!({"name": "replacement"}));
    assert_eq!(
        refreshed["result"]["contexts"][0]["candidate"]["name"],
        "replacement"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn edit_feedback_distinguishes_introduced_shifted_existing_and_resolved_observations() {
    let root = workspace();
    let source_path = root.join("src/edit.js");
    fs::write(&source_path, "export const stable = () => 1;\n").unwrap();
    let mut service = Service::new(&root).unwrap();
    let initial = call(&mut service, 1, "context", json!({"path": "src/edit.js"}));
    assert_eq!(
        initial["result"]["snapshot"]["status"]["status"],
        "complete"
    );

    fs::write(
        &source_path,
        "export const stable = () => ;\nexport function added() {}\n",
    )
    .unwrap();
    let introduced = call(&mut service, 2, "sync", json!({"path": "src/edit.js"}));
    assert_eq!(introduced["ok"], true);
    assert_eq!(
        introduced["result"]["snapshot"]["status"]["status"],
        "recovered"
    );
    assert!(
        introduced["result"]["edit_feedback"]["diagnostic_delta"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["kind"] == "introduced" || item["kind"] == "uncertain")
    );
    assert!(
        introduced["result"]["edit_feedback"]["structural_delta"]["changes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["kind"] == "added" && item["name"] == "added")
    );

    fs::write(
        &source_path,
        "export const stable = () => ;\nexport function added() {}\n// tail\n",
    )
    .unwrap();
    let existing = call(&mut service, 3, "sync", json!({"path": "src/edit.js"}));
    assert!(
        existing["result"]["edit_feedback"]["diagnostic_delta"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["kind"] == "existing" || item["kind"] == "uncertain")
    );

    fs::write(
        &source_path,
        "// header\nexport const stable = () => ;\nexport function added() {}\n// tail\n",
    )
    .unwrap();
    let shifted = call(&mut service, 4, "sync", json!({"path": "src/edit.js"}));
    assert!(
        shifted["result"]["edit_feedback"]["diagnostic_delta"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["kind"] == "shifted")
    );

    fs::write(
        &source_path,
        "// header\nexport const stable = () => 2;\nexport function added() {}\n",
    )
    .unwrap();
    let resolved = call(&mut service, 5, "sync", json!({"path": "src/edit.js"}));
    assert!(
        resolved["result"]["edit_feedback"]["diagnostic_delta"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["kind"] == "resolved" || item["kind"] == "uncertain")
    );
    fs::write(&source_path, "// header\nexport const stable = () => 2;\n").unwrap();
    let removed = call(&mut service, 6, "sync", json!({"path": "src/edit.js"}));
    assert!(
        removed["result"]["edit_feedback"]["structural_delta"]["changes"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["kind"] == "removed" && item["name"] == "added")
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn unsupported_by_core_frontend_is_reported_as_outline_only_not_empty_success() {
    let root = workspace();
    fs::write(
        root.join("src/example.cpp"),
        "class Widget { public: int value() const { return 1; } };\n",
    )
    .unwrap();
    let mut service = Service::new(&root).unwrap();
    let response = call(
        &mut service,
        1,
        "context",
        json!({"path": "src/example.cpp"}),
    );
    assert_eq!(response["ok"], true);
    assert_eq!(response["result"]["snapshot"]["backend"], "outline_only");
    assert_eq!(
        response["result"]["snapshot"]["status"]["status"],
        "outline_only"
    );
    fs::remove_dir_all(root).unwrap();
}

fn walk_corpus(path: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(path).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            if path.file_name().is_some_and(|name| name == "LICENSES") {
                continue;
            }
            walk_corpus(&path, files);
        } else if path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                matches!(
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
                )
            })
        {
            files.push(path);
        }
    }
}

#[test]
fn exact_m14_frozen_148_source_corpus_registers_with_language_counts_and_bytes() {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let mut files = Vec::new();
    for corpus in [
        "tests/fixtures/m6/corpus",
        "tests/fixtures/m7/corpus",
        "tests/fixtures/m9/corpus",
        "tests/fixtures/m11/corpus",
    ] {
        walk_corpus(&repository.join(corpus), &mut files);
    }
    files.sort();

    let mut paths = Vec::new();
    let mut source_bytes = 0usize;
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    for file in files {
        let logical = file
            .strip_prefix(&repository)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let source = fs::read_to_string(&file).unwrap();
        source_bytes += source.len();
        let language = detect_language(&logical).unwrap();
        *counts.entry(format!("{language:?}")).or_default() += 1;
        paths.push(logical);
    }
    let expected = std::collections::BTreeMap::from([
        ("C".to_owned(), 12),
        ("Cpp".to_owned(), 12),
        ("CSharp".to_owned(), 4),
        ("Go".to_owned(), 20),
        ("Java".to_owned(), 12),
        ("JavaScript".to_owned(), 20),
        ("Python".to_owned(), 20),
        ("Rust".to_owned(), 12),
        ("Svelte".to_owned(), 12),
        ("TypeScript".to_owned(), 12),
        ("Vue".to_owned(), 12),
    ]);
    assert_eq!(paths.len(), 148);
    assert_eq!(source_bytes, 2_374_855);
    assert_eq!(counts, expected);

    let mut service = Service::new(&repository).unwrap();
    let response = call(&mut service, 1, "register_paths", json!({"paths": paths}));
    assert_eq!(response["ok"], true);
    assert_eq!(response["result"]["processed"], 148);
    assert_eq!(response["result"]["indexed"], 148);
    assert_eq!(response["result"]["source_bytes"], 2_374_855);
    assert_eq!(response["result"]["registration_truncated"], false);
    assert_eq!(
        response["result"]["stats"]["workspace"]["registered_files"],
        148
    );
    assert_eq!(
        response["result"]["stats"]["workspace"]["indexed_files"],
        148
    );
    assert_eq!(
        response["result"]["stats"]["workspace"]["declarations"],
        5_629
    );
}

#[test]
fn unknown_shell_mutation_invalidation_drops_all_live_documents_and_candidates() {
    let root = workspace();
    fs::write(root.join("src/lib.rs"), "pub fn old_name() {}\n").unwrap();
    let mut service = Service::new(&root).unwrap();
    let context = call(&mut service, 1, "context", json!({"path": "src/lib.rs"}));
    assert_eq!(context["ok"], true);
    let before = call(&mut service, 2, "search", json!({"name": "old_name"}));
    assert_eq!(before["result"]["contexts"].as_array().unwrap().len(), 1);

    let invalidated = call(&mut service, 3, "invalidate_workspace", json!({}));
    assert_eq!(invalidated["ok"], true);
    assert_eq!(invalidated["result"]["invalidated"], true);
    assert_eq!(
        invalidated["result"]["stats"]["workspace"]["indexed_files"],
        0
    );
    assert_eq!(invalidated["result"]["stats"]["documents"]["open"], 0);
    let after = call(&mut service, 4, "search", json!({"name": "old_name"}));
    assert!(after["result"]["contexts"].as_array().unwrap().is_empty());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn ignored_secret_and_non_regular_paths_are_not_opened_or_indexed() {
    let root = workspace();
    fs::write(
        root.join(".env.ts"),
        "export const token = 'not-for-indexing';\n",
    )
    .unwrap();
    fs::write(root.join("src/secret.rs"), "pub fn private_key() {}\n").unwrap();
    fs::create_dir_all(root.join("target")).unwrap();
    fs::write(root.join("target/generated.rs"), "pub fn generated() {}\n").unwrap();
    fs::create_dir_all(root.join(".venv/lib/python/site-packages")).unwrap();
    fs::write(
        root.join(".venv/lib/python/site-packages/generated.rs"),
        "pub fn generated() {}\n",
    )
    .unwrap();
    fs::create_dir_all(root.join("src/not_a_file.rs")).unwrap();
    let mut service = Service::new(&root).unwrap();
    for (id, path) in [
        (1, ".env.ts"),
        (2, "src/secret.rs"),
        (3, "target/generated.rs"),
        (4, ".venv/lib/python/site-packages/generated.rs"),
        (5, "src/not_a_file.rs"),
    ] {
        let response = call(&mut service, id, "context", json!({"path": path}));
        assert_eq!(response["ok"], false, "{path}");
        assert_eq!(response["error"]["code"], "excluded_path", "{path}");
    }
    let stats = call(&mut service, 6, "stats", json!({}));
    assert_eq!(stats["result"]["workspace"]["indexed_files"], 0);
    assert_eq!(stats["result"]["documents"]["open"], 0);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn duplicate_sync_is_idempotent_and_out_of_order_preflight_stays_stale() {
    let root = workspace();
    let source_path = root.join("src/lib.rs");
    fs::write(&source_path, "pub fn item() -> u32 { 1 }\n").unwrap();
    let mut service = Service::new(&root).unwrap();
    let first = call(&mut service, 1, "context", json!({"path": "src/lib.rs"}));
    assert_eq!(first["result"]["snapshot"]["revision"], 1);
    let duplicate = call(&mut service, 2, "sync", json!({"path": "src/lib.rs"}));
    assert_eq!(duplicate["result"]["changed"], false);
    assert_eq!(duplicate["result"]["snapshot"]["revision"], 1);

    fs::write(&source_path, "pub fn item() -> u32 { 2 }\n").unwrap();
    let changed = call(&mut service, 3, "sync", json!({"path": "src/lib.rs"}));
    assert_eq!(changed["result"]["snapshot"]["revision"], 2);
    let duplicate_result = call(&mut service, 4, "sync", json!({"path": "src/lib.rs"}));
    assert_eq!(duplicate_result["result"]["changed"], false);
    assert_eq!(duplicate_result["result"]["snapshot"]["revision"], 2);
    let old_result = call(
        &mut service,
        5,
        "verify",
        json!({"path": "src/lib.rs", "revision": 1}),
    );
    assert_eq!(old_result["ok"], false);
    assert_eq!(old_result["error"]["code"], "stale_revision");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn focused_excerpt_offsets_are_utf8_boundaries_and_match_source_slice() {
    let root = workspace();
    let repeated = "é".repeat(400);
    let source = format!(
        "pub fn long_function() {{\n    let text = \"{repeated}\";\n    println!(\"{{}}\", text);\n}}\n"
    );
    let source_path = root.join("src/lib.rs");
    fs::write(&source_path, &source).unwrap();
    let mut service = Service::new(&root).unwrap();
    let response = call(
        &mut service,
        1,
        "context",
        json!({"path": "src/lib.rs", "offset": source.len() - 2}),
    );

    assert_eq!(response["ok"], true);
    let excerpt = response["result"]["focused_excerpt"]["text"]
        .as_str()
        .unwrap();
    let start = response["result"]["focused_excerpt"]["range"]["start"]
        .as_u64()
        .unwrap() as usize;
    let end = response["result"]["focused_excerpt"]["range"]["end"]
        .as_u64()
        .unwrap() as usize;
    assert!(excerpt.len() <= 256);
    assert!(source.is_char_boundary(start));
    assert!(source.is_char_boundary(end));
    assert_eq!(excerpt, &source[start..end]);
    fs::remove_dir_all(root).unwrap();
}
