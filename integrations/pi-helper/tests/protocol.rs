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
    assert_eq!(context["result"]["revision"], 1);
    assert_eq!(context["result"]["language_id"], "rust");
    assert_eq!(context["result"]["focus"]["name"], "add");
    assert_eq!(context["result"]["focus"]["line_range"]["start"], 1);
    assert_eq!(context["result"]["focus"]["line_range"]["end"], 1);
    assert_eq!(context["result"]["focus"]["range"]["start"], 0);
    assert!(context["result"].get("declarations").is_none());
    assert!(
        context["result"]["source"]["text"]
            .as_str()
            .unwrap()
            .contains("pub fn add")
    );
    assert!(context["result"]["source"]["text"].as_str().unwrap().len() <= 3_072);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn stale_preflight_does_not_advance_until_actual_disk_source_is_synced() {
    let root = workspace();
    fs::write(root.join("src/lib.rs"), "pub fn add() -> i32 { 1 }\n").unwrap();
    let mut service = Service::new(&root).unwrap();
    let opened = call(&mut service, 1, "context", json!({"path": "src/lib.rs"}));
    assert_eq!(opened["result"]["revision"], 1);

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
    assert_eq!(old["result"]["candidates"].as_array().unwrap().len(), 0);
    let new = call(
        &mut service,
        3,
        "search",
        json!({"name": "new_name", "changed": ["src/lib.rs"]}),
    );
    assert_eq!(new["ok"], true);
    assert_eq!(new["result"]["candidates"][0]["name"], "new_name");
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
    assert_eq!(refreshed["result"]["candidates"][0]["name"], "replacement");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn edit_feedback_distinguishes_introduced_shifted_existing_and_resolved_observations() {
    let root = workspace();
    let source_path = root.join("src/edit.js");
    fs::write(&source_path, "export const stable = () => 1;\n").unwrap();
    let mut service = Service::new(&root).unwrap();
    let initial = call(&mut service, 1, "context", json!({"path": "src/edit.js"}));
    assert_eq!(initial["result"]["status"]["status"], "complete");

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
    let (backend, status) = if cfg!(feature = "grammar-dev") {
        ("incremental_core", "complete")
    } else {
        ("outline_only", "outline_only")
    };
    assert_eq!(response["result"]["backend"], backend);
    assert_eq!(response["result"]["status"]["status"], status);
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
    assert_eq!(before["result"]["candidates"].as_array().unwrap().len(), 1);

    let invalidated = call(&mut service, 3, "invalidate_workspace", json!({}));
    assert_eq!(invalidated["ok"], true);
    assert_eq!(invalidated["result"]["invalidated"], true);
    assert_eq!(
        invalidated["result"]["stats"]["workspace"]["indexed_files"],
        0
    );
    assert_eq!(invalidated["result"]["stats"]["documents"]["open"], 0);
    let after = call(&mut service, 4, "search", json!({"name": "old_name"}));
    assert!(after["result"]["candidates"].as_array().unwrap().is_empty());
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
    assert_eq!(first["result"]["revision"], 1);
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
fn focused_source_window_is_utf8_safe_bounded_and_continuable() {
    let root = workspace();
    let repeated = "é".repeat(3_000);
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
    assert_eq!(response["result"]["focus"]["name"], "long_function");
    let source_window = &response["result"]["source"];
    let excerpt = source_window["text"].as_str().unwrap();
    let start = source_window["range"]["start"].as_u64().unwrap() as usize;
    let end = source_window["range"]["end"].as_u64().unwrap() as usize;
    assert!(excerpt.len() <= 3_072);
    assert!(source.is_char_boundary(start));
    assert!(source.is_char_boundary(end));
    assert_eq!(excerpt, &source[start..end]);
    assert_eq!(source_window["truncated"], true);
    assert_eq!(source_window["next_offset"].as_u64().unwrap() as usize, end);
    assert_eq!(source_window["line_range"]["start"], 1);

    let continuation = call(
        &mut service,
        2,
        "context",
        json!({"path": "src/lib.rs", "source_start": end, "max_bytes": 4_096}),
    );
    assert_eq!(continuation["ok"], true);
    let continued = &continuation["result"]["source"];
    assert!(continued["text"].as_str().unwrap().len() <= 4_096);
    assert_eq!(continued["range"]["start"], end);
    assert_eq!(continued["truncated"], false);
    assert!(continued["text"].as_str().unwrap().contains("println!"));
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn focused_context_has_allowlisted_fields_and_focus_beyond_truncation() {
    let root = workspace();
    let mut source = String::from("// header\n");
    for index in 0..40 {
        source.push_str(&format!("pub fn item_{index}() -> u32 {{ {index} }}\n"));
    }
    let source_path = root.join("src/lib.rs");
    fs::write(&source_path, &source).unwrap();
    let offset = source.find("pub fn item_39").unwrap();
    let mut service = Service::new(&root).unwrap();
    let response = call(
        &mut service,
        1,
        "context",
        json!({"path": "src/lib.rs", "offset": offset}),
    );
    assert_eq!(response["ok"], true);
    let result = &response["result"];
    assert_eq!(result["focus"]["name"], "item_39");
    assert_eq!(result["focus_selection"], "enclosing");
    assert_eq!(result["declaration_count"], 40);
    assert!(result.get("declarations").is_none());
    assert!(result.get("document_id").is_none());
    assert!(result.get("work").is_none());
    assert!(result.get("edit_feedback").is_none());
    assert!(result.get("index_outcome").is_none());
    assert_eq!(result["focus"]["line_range"]["start"], 41);
    assert_eq!(result["source"]["range"]["start"], offset as u64);

    let outline = call(&mut service, 2, "outline", json!({"path": "src/lib.rs"}));
    assert_eq!(outline["ok"], true);
    assert_eq!(outline["result"]["declaration_count"], 40);
    assert_eq!(
        outline["result"]["declarations"].as_array().unwrap().len(),
        32
    );
    assert_eq!(outline["result"]["declarations_truncated"], true);
    assert_eq!(outline["result"]["declarations"][0]["name"], "item_0");
    assert!(
        outline["result"]["declarations"][0]
            .get("document_id")
            .is_none()
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn offset_without_enclosing_declaration_does_not_fall_back_to_first() {
    let root = workspace();
    fs::write(
        root.join("src/lib.rs"),
        "// leading comment\npub fn only() {}\n",
    )
    .unwrap();
    let mut service = Service::new(&root).unwrap();
    let response = call(
        &mut service,
        1,
        "context",
        json!({"path": "src/lib.rs", "offset": 0}),
    );
    assert_eq!(response["ok"], true);
    assert_eq!(response["result"]["focus"], Value::Null);
    assert_eq!(response["result"]["focus_selection"], "none");
    assert_eq!(response["result"]["source"]["range"]["start"], 0);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn search_returns_compact_candidates_with_line_ranges_and_no_internal_indices() {
    let root = workspace();
    fs::write(
        root.join("src/lib.rs"),
        "struct Holder {}\nimpl Holder {\n    pub fn target(&self) -> u32 { 1 }\n}\n",
    )
    .unwrap();
    let mut service = Service::new(&root).unwrap();
    let registered = call(
        &mut service,
        1,
        "register_paths",
        json!({"paths": ["src/lib.rs"]}),
    );
    assert_eq!(registered["ok"], true);
    let result = call(&mut service, 2, "search", json!({"name": "target"}));
    assert_eq!(result["ok"], true);
    let candidate = &result["result"]["candidates"][0];
    assert_eq!(candidate["name"], "target");
    assert_eq!(candidate["path"], "src/lib.rs");
    assert_eq!(candidate["line_range"]["start"], 3);
    assert_eq!(candidate["enclosing_scopes"][0]["name"], "Holder");
    assert_eq!(candidate["enclosing_scopes"][0]["line_range"]["start"], 2);
    assert!(candidate.get("symbol_index").is_none());
    assert!(candidate.get("file_id").is_none());
    assert!(candidate.get("own_scope_index").is_none());
    assert!(candidate.get("parent_scope_index").is_none());
    assert!(result["result"].get("refresh").is_none());
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn explicit_source_ranges_and_max_bytes_are_bounded_and_validated() {
    let root = workspace();
    let source = "pub fn add() -> i32 {\n    1 + 2\n}\n";
    fs::write(root.join("src/lib.rs"), source).unwrap();
    let mut service = Service::new(&root).unwrap();
    let window = call(
        &mut service,
        1,
        "context",
        json!({"path": "src/lib.rs", "source_start": 0, "source_end": 10, "max_bytes": 4}),
    );
    assert_eq!(window["ok"], true);
    assert_eq!(window["result"]["source"]["text"], "pub ");
    assert_eq!(window["result"]["source"]["truncated"], true);
    assert_eq!(window["result"]["source"]["next_offset"], 4);

    let too_large = call(
        &mut service,
        2,
        "context",
        json!({"path": "src/lib.rs", "max_bytes": 4_097}),
    );
    assert_eq!(too_large["ok"], false);
    assert_eq!(too_large["error"]["code"], "invalid_request");
    let invalid_range = call(
        &mut service,
        3,
        "context",
        json!({"path": "src/lib.rs", "source_start": 100}),
    );
    assert_eq!(invalid_range["ok"], false);
    assert_eq!(invalid_range["error"]["code"], "invalid_request");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn qualified_search_marks_exact_suffix_and_bare_fallback_candidates() {
    let root = workspace();
    fs::write(
        root.join("src/lib.rs"),
        "struct Parser {}\nimpl Parser {\n    fn parse(&self) {}\n}\nstruct Other {}\nimpl Other {\n    fn parse(&self) {}\n}\n",
    )
    .unwrap();
    fs::write(
        root.join("src/nested.py"),
        "class Outer:\n    class Inner:\n        def method(self):\n            return 1\n",
    )
    .unwrap();
    let mut service = Service::new(&root).unwrap();
    let registered = call(
        &mut service,
        1,
        "register_paths",
        json!({"paths": ["src/lib.rs", "src/nested.py"]}),
    );
    assert_eq!(registered["ok"], true);

    let exact = call(&mut service, 2, "search", json!({"name": "Parser::parse"}));
    assert_eq!(exact["ok"], true);
    assert_eq!(exact["result"]["qualified"]["exact_candidates"], 1);
    assert_eq!(exact["result"]["candidates"][0]["qualified_match"], "exact");
    assert_eq!(exact["result"]["candidates"][0]["name"], "parse");

    let suffix = call(&mut service, 3, "search", json!({"name": "Inner.method"}));
    assert_eq!(suffix["ok"], true);
    assert_eq!(suffix["result"]["qualified"]["suffix_candidates"], 1);
    assert_eq!(
        suffix["result"]["candidates"][0]["qualified_match"],
        "suffix"
    );

    let fallback = call(&mut service, 4, "search", json!({"name": "Missing::parse"}));
    assert_eq!(fallback["ok"], true);
    assert_eq!(fallback["result"]["qualified"]["exact_candidates"], 0);
    assert_eq!(
        fallback["result"]["qualified"]["bare_fallback_candidates"],
        2
    );
    assert!(
        fallback["result"]["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .all(|candidate| candidate["qualified_match"] == "bare_fallback")
    );

    let invalid = call(
        &mut service,
        5,
        "search",
        json!({"name": "Outer::Inner.method"}),
    );
    assert_eq!(invalid["ok"], true);
    assert_eq!(
        invalid["result"]["qualified"]["syntax_issue"],
        "mixed_separators"
    );
    assert_eq!(invalid["result"]["candidates"].as_array().unwrap().len(), 0);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn live_edit_feedback_reports_relationship_candidates_and_suppresses_unrelated_edit() {
    let root = workspace();
    let file = root.join("src/lib.rs");
    let initial = "fn helper() {}\nfn caller() { helper(); }\n";
    fs::write(&file, initial).unwrap();
    let mut service = Service::new(&root).unwrap();
    let opened = call(&mut service, 1, "context", json!({"path": "src/lib.rs"}));
    assert_eq!(opened["ok"], true);
    assert_eq!(opened["result"]["focus"]["name"], "helper");

    let renamed = "fn assist() {}\nfn caller() { helper(); }\n";
    fs::write(&file, renamed).unwrap();
    let synced = call(&mut service, 2, "sync", json!({"path": "src/lib.rs"}));
    assert_eq!(synced["ok"], true);
    let relationship = &synced["result"]["edit_feedback"]["relationship_delta"];
    assert_eq!(relationship["changes"][0]["kind"], "renamed");
    assert_eq!(relationship["changes"][0]["name"], "helper");
    assert_eq!(relationship["changes"][0]["new_name"], "assist");
    assert_eq!(relationship["affected_usages"][0]["name"], "helper");
    assert_eq!(relationship["affected_usages"][0]["form"], "call");
    assert_eq!(
        relationship["affected_usages"][0]["evidence"],
        "lexical_candidate"
    );
    assert_eq!(relationship["coverage_uncertain"], false);

    let unrelated = format!("{renamed}// unrelated note\n");
    fs::write(&file, &unrelated).unwrap();
    let synced = call(&mut service, 3, "sync", json!({"path": "src/lib.rs"}));
    assert_eq!(synced["ok"], true);
    let relationship = &synced["result"]["edit_feedback"]["relationship_delta"];
    assert_eq!(relationship["changes"].as_array().unwrap().len(), 0);
    assert_eq!(relationship["affected_usages"].as_array().unwrap().len(), 0);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn live_edit_feedback_bounds_relationship_items_and_marks_truncation() {
    let root = workspace();
    let file = root.join("src/lib.rs");
    let before: String = (0..10)
        .map(|index| format!("fn helper{index}(p{index}: i32) {{}}\n"))
        .collect();
    let after: String = (0..10)
        .map(|index| format!("fn assist{index}(p{index}: i32) {{}}\n"))
        .collect();
    fs::write(&file, &before).unwrap();
    let mut service = Service::new(&root).unwrap();
    let opened = call(&mut service, 1, "context", json!({"path": "src/lib.rs"}));
    assert_eq!(opened["ok"], true);
    fs::write(&file, &after).unwrap();
    let synced = call(&mut service, 2, "sync", json!({"path": "src/lib.rs"}));
    assert_eq!(synced["ok"], true);
    let relationship = &synced["result"]["edit_feedback"]["relationship_delta"];
    assert_eq!(relationship["changes"].as_array().unwrap().len(), 8);
    assert_eq!(relationship["changes_truncated"], true);
    assert_eq!(relationship["affected_usages"].as_array().unwrap().len(), 0);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn live_cross_file_edits_report_affected_cached_usages_and_suppress_unrelated_edits() {
    let root = workspace();
    let helper_path = root.join("src/helper.rs");
    let caller_path = root.join("src/caller.rs");
    fs::write(&helper_path, "pub fn helper(x: i32) -> i32 { x }\n").unwrap();
    fs::write(&caller_path, "fn caller() { helper(1); }\n").unwrap();
    let mut service = Service::new(&root).unwrap();
    let registered = call(
        &mut service,
        1,
        "register_paths",
        json!({"paths": ["src/helper.rs", "src/caller.rs"]}),
    );
    assert_eq!(registered["ok"], true);
    let opened = call(&mut service, 2, "context", json!({"path": "src/helper.rs"}));
    assert_eq!(opened["ok"], true);

    fs::write(&helper_path, "pub fn assist(x: i32) -> i32 { x }\n").unwrap();
    let synced = call(&mut service, 3, "sync", json!({"path": "src/helper.rs"}));
    assert_eq!(synced["ok"], true);
    let relationship = &synced["result"]["edit_feedback"]["relationship_delta"];
    assert_eq!(relationship["changes"][0]["kind"], "renamed");
    let cross = relationship["cross_file_affected"].as_array().unwrap();
    assert_eq!(cross.len(), 1);
    assert_eq!(cross[0]["path"], "src/caller.rs");
    assert_eq!(cross[0]["name"], "helper");
    assert_eq!(cross[0]["change_kind"], "renamed");
    assert_eq!(cross[0]["evidence"], "unresolved");
    assert_eq!(relationship["cross_file_truncated"], false);

    let unrelated = "pub fn assist(x: i32) -> i32 { x }\n// note\n";
    fs::write(&helper_path, unrelated).unwrap();
    let synced = call(&mut service, 4, "sync", json!({"path": "src/helper.rs"}));
    assert_eq!(synced["ok"], true);
    let relationship = &synced["result"]["edit_feedback"]["relationship_delta"];
    assert!(relationship["changes"].as_array().unwrap().is_empty());
    assert!(
        relationship["cross_file_affected"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    // Externally updated caller source is refreshed before the next edit and
    // deleted paths stop contributing cached candidates.
    fs::write(&caller_path, "fn caller() { assist(1); }\n").unwrap();
    let refresh = call(
        &mut service,
        5,
        "sync_paths",
        json!({"changed": ["src/caller.rs"], "deleted": []}),
    );
    assert_eq!(refresh["ok"], true);
    let removed = call(
        &mut service,
        6,
        "sync_paths",
        json!({"changed": [], "deleted": ["src/caller.rs"]}),
    );
    assert_eq!(removed["ok"], true);
    assert_eq!(removed["result"]["refresh"]["removed"], 1);
    fs::write(&helper_path, "pub fn renamed(x: i32) -> i32 { x }\n").unwrap();
    let synced = call(&mut service, 7, "sync", json!({"path": "src/helper.rs"}));
    assert_eq!(synced["ok"], true);
    let relationship = &synced["result"]["edit_feedback"]["relationship_delta"];
    assert!(
        relationship["cross_file_affected"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    fs::remove_dir_all(root).unwrap();
}


#[test]
fn live_import_aware_impact_covers_supported_languages() {
    struct Case {
        producer: &'static str,
        before: &'static str,
        after: &'static str,
        consumer: &'static str,
        consumer_source: &'static str,
        expected: &'static str,
        expected_form: &'static str,
        expected_evidence: &'static str,
    }
    let cases = [
        Case {
            producer: "src/a.ts",
            before: "export function helper(x: number): number { return x; }\n",
            after: "export function assist(x: number): number { return x; }\n",
            consumer: "src/b.ts",
            consumer_source: "import { helper as h } from './a';\nexport function run(): number { return h(1); }\n",
            expected: "h",
            expected_form: "call",
            expected_evidence: "imported_candidate",
        },
        Case {
            producer: "pkg/a.py",
            before: "def helper(x):\n    return x\n",
            after: "def assist(x):\n    return x\n",
            consumer: "pkg/b.py",
            consumer_source: "from .a import helper as h\ndef run():\n    return h(1)\n",
            expected: "h",
            expected_form: "call",
            expected_evidence: "imported_candidate",
        },
        Case {
            producer: "src/a.rs",
            before: "pub fn helper() -> i32 { 1 }\n",
            after: "pub fn assist() -> i32 { 1 }\n",
            consumer: "src/b.rs",
            consumer_source: "use crate::a::helper as h;\npub fn run() -> i32 { h() }\n",
            expected: "h",
            expected_form: "call",
            expected_evidence: "imported_candidate",
        },
        Case {
            producer: "pkg/util/util.go",
            before: "package util\nfunc Helper() int { return 1 }\n",
            after: "package util\nfunc Assist() int { return 1 }\n",
            consumer: "cmd/main.go",
            consumer_source: "package main\nimport u \"example/pkg/util\"\nfunc run() int { return u.Helper() }\n",
            expected: "Helper",
            expected_form: "qualified_call",
            expected_evidence: "imported_candidate",
        },
        Case {
            producer: "src/com/example/Util.java",
            before: "package com.example;\npublic class Util { public static int helper() { return 1; } }\n",
            after: "package com.example;\npublic class Util { public static int assist() { return 1; } }\n",
            consumer: "src/com/example/Main.java",
            consumer_source: "package com.example;\nimport com.example.Util;\npublic class Main { void run() { Util.helper(); } }\n",
            expected: "helper",
            expected_form: "qualified_call",
            expected_evidence: "imported_candidate",
        },
        Case {
            producer: "src/Util.cs",
            before: "public class Util { public static int Helper() { return 1; } }\n",
            after: "public class Util { public static int Assist() { return 1; } }\n",
            consumer: "src/Main.cs",
            consumer_source: "using U = Util;\nclass Main { void Run() { U.Helper(); } }\n",
            expected: "Helper",
            expected_form: "qualified_call",
            expected_evidence: "imported_candidate",
        },
        Case {
            producer: "src/util.c",
            before: "int helper(int x);\n",
            after: "int assist(int x);\n",
            consumer: "src/main.c",
            consumer_source: "#include \"util.c\"\nint run() { return helper(1); }\n",
            expected: "helper",
            expected_form: "call",
            expected_evidence: "unresolved",
        },
        Case {
            producer: "src/util.cpp",
            before: "int helper(int x);\n",
            after: "int assist(int x);\n",
            consumer: "src/main.cpp",
            consumer_source: "#include \"util.cpp\"\nint run() { return helper(1); }\n",
            expected: "helper",
            expected_form: "call",
            expected_evidence: "unresolved",
        },
    ];
    for case in cases {
        let root = workspace();
        fs::create_dir_all(root.join(case.producer).parent().unwrap()).unwrap();
        fs::create_dir_all(root.join(case.consumer).parent().unwrap()).unwrap();
        fs::write(root.join(case.producer), case.before).unwrap();
        fs::write(root.join(case.consumer), case.consumer_source).unwrap();
        let mut service = Service::new(&root).unwrap();
        let registered = call(
            &mut service,
            1,
            "register_paths",
            json!({"paths": [case.producer, case.consumer]}),
        );
        assert_eq!(registered["ok"], true, "{}", case.producer);
        let opened = call(&mut service, 2, "context", json!({"path": case.producer}));
        assert_eq!(opened["ok"], true, "{}", case.producer);
        fs::write(root.join(case.producer), case.after).unwrap();
        let synced = call(&mut service, 3, "sync", json!({"path": case.producer}));
        assert_eq!(synced["ok"], true, "{}", case.producer);
        let cross = synced["result"]["edit_feedback"]["relationship_delta"]["cross_file_affected"]
            .as_array()
            .unwrap();
        assert!(
            cross.iter().any(|item| {
                item["path"] == case.consumer
                    && item["name"] == case.expected
                    && item["form"] == case.expected_form
                    && item["evidence"] == case.expected_evidence
            }),
            "{} -> {}: {cross:?}",
            case.producer,
            case.consumer
        );
        fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn live_cross_file_import_aliases_report_site_and_alias_without_shadow_false_positives() {
    for scaled in [false, true] {
        let root = workspace();
        fs::write(
            root.join("src/a.js"),
            "export function helper(x) { return x; }\n",
        )
        .unwrap();
        fs::write(
            root.join("src/b.js"),
            "import { helper as h } from './a.js';\nexport function run() { return h(1); }\n",
        )
        .unwrap();
        fs::write(
            root.join("src/shadow.js"),
            "import { helper } from './a.js';\nexport function run(helper) { return helper(1); }\n",
        )
        .unwrap();
        let mut service = if scaled {
            Service::new_scaled(&root).unwrap()
        } else {
            Service::new(&root).unwrap()
        };
        let registered = call(
            &mut service,
            1,
            "register_paths",
            json!({"paths": ["src/a.js", "src/b.js", "src/shadow.js"]}),
        );
        assert_eq!(registered["ok"], true, "scaled={scaled}");
        let opened = call(&mut service, 2, "context", json!({"path": "src/a.js"}));
        assert_eq!(opened["ok"], true);
        fs::write(
            root.join("src/a.js"),
            "export function assist(x) { return x; }\n",
        )
        .unwrap();
        let synced = call(&mut service, 3, "sync", json!({"path": "src/a.js"}));
        assert_eq!(synced["ok"], true);
        let relationship = &synced["result"]["edit_feedback"]["relationship_delta"];
        let cross = relationship["cross_file_affected"].as_array().unwrap();
        assert!(cross.iter().any(|item| {
            item["path"] == "src/b.js"
                && item["name"] == "helper"
                && item["form"] == "identifier"
                && item["evidence"] == "imported_candidate"
                && item["change_kind"] == "renamed"
        }), "scaled={scaled}: {cross:?}");
        assert!(cross.iter().any(|item| {
            item["path"] == "src/b.js"
                && item["name"] == "h"
                && item["form"] == "call"
                && item["evidence"] == "imported_candidate"
                && item["change_kind"] == "renamed"
        }), "scaled={scaled}: {cross:?}");
        assert!(cross.iter().any(|item| {
            item["path"] == "src/shadow.js"
                && item["name"] == "helper"
                && item["form"] == "identifier"
                && item["evidence"] == "imported_candidate"
        }), "scaled={scaled}: {cross:?}");
        assert!(cross.iter().all(|item| {
            !(item["path"] == "src/shadow.js"
                && (item["form"] == "call" || item["evidence"] == "local_binding"))
        }), "scaled={scaled}: {cross:?}");
        fs::remove_dir_all(root).unwrap();
    }
}

#[test]
fn scale_profile_advertises_and_registers_beyond_default_file_cap() {
    let root = workspace();
    let mut paths = Vec::new();
    for index in 0..300 {
        let relative = format!("src/scale_{index}.js");
        fs::write(root.join(&relative), format!("export function scale_{index}() {{}}\n"))
            .unwrap();
        paths.push(relative);
    }
    let mut service = Service::new_scaled(&root).unwrap();
    let hello = call(&mut service, 1, "hello", json!({}));
    assert_eq!(hello["result"]["limits"]["max_files"], 50_000);
    assert_eq!(
        hello["result"]["limits"]["max_source_bytes_per_file"],
        5 * 1024 * 1024
    );
    assert_eq!(hello["result"]["limits"]["scale_profile"], true);
    let registered = call(&mut service, 2, "register_paths", json!({"paths": paths}));
    assert_eq!(registered["ok"], true);
    assert_eq!(registered["result"]["processed"], 300);
    assert_eq!(registered["result"]["indexed"], 300);
    assert_eq!(registered["result"]["registration_truncated"], false);
    assert_eq!(
        registered["result"]["stats"]["workspace"]["registered_files"],
        300
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn scale_profile_accepts_one_megabyte_plus_source_and_reports_oversize_explicitly() {
    let root = workspace();
    let large = format!("// {}\n", "x".repeat(1_100_000));
    fs::write(root.join("src/large.js"), &large).unwrap();
    let oversized = format!("// {}\n", "x".repeat(5 * 1024 * 1024));
    fs::write(root.join("src/oversized.js"), oversized).unwrap();
    let mut service = Service::new_scaled(&root).unwrap();
    let accepted = call(
        &mut service,
        1,
        "register_paths",
        json!({"paths": ["src/large.js"]}),
    );
    assert_eq!(accepted["ok"], true);
    assert_eq!(accepted["result"]["indexed"], 1);
    assert_eq!(accepted["result"]["registration_truncated"], false);
    let rejected = call(
        &mut service,
        2,
        "register_paths",
        json!({"paths": ["src/oversized.js"]}),
    );
    assert_eq!(rejected["ok"], true);
    assert_eq!(rejected["result"]["indexed"], 0);
    assert_eq!(rejected["result"]["registration_truncated"], true);
    assert_eq!(rejected["result"]["outcomes"][0]["error"], "source_limit");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn scale_profile_evicts_least_recently_used_live_documents() {
    let root = workspace();
    for index in 0..9 {
        fs::write(
            root.join(format!("src/doc_{index}.js")),
            format!("export function doc_{index}() {{}}\n"),
        )
        .unwrap();
    }
    let mut service = Service::new_scaled(&root).unwrap();
    for index in 0..9 {
        let relative = format!("src/doc_{index}.js");
        let opened = call(&mut service, index as u64 + 1, "context", json!({"path": relative}));
        assert_eq!(opened["ok"], true);
    }
    let stats = call(&mut service, 99, "stats", json!({}));
    assert!(stats["result"]["documents"]["open"].as_u64().unwrap() <= 8);
    assert_eq!(stats["result"]["documents"]["max_live_source_bytes"], 40 * 1024 * 1024);
    let reopened = call(&mut service, 100, "context", json!({"path": "src/doc_0.js"}));
    assert_eq!(reopened["ok"], true);
    fs::remove_dir_all(root).unwrap();
}


#[test]
fn scale_profile_reports_workspace_rejected_outcomes_as_unindexed() {
    let root = workspace();
    let long_name = "n".repeat(600);
    fs::write(
        root.join("src/too_long_name.js"),
        format!("export function {long_name}() {{}}\n"),
    )
    .unwrap();
    let mut service = Service::new_scaled(&root).unwrap();
    let registered = call(
        &mut service,
        1,
        "register_paths",
        json!({"paths": ["src/too_long_name.js"]}),
    );
    assert_eq!(registered["ok"], true);
    assert_eq!(registered["result"]["processed"], 1);
    assert_eq!(registered["result"]["indexed"], 0);
    assert_eq!(registered["result"]["registration_truncated"], false);
    assert_eq!(
        registered["result"]["outcomes"][0]["outcome"]["state"],
        "rejected"
    );
    assert_eq!(
        registered["result"]["outcomes"][0]["outcome"]["reason"],
        "name_limit"
    );
    fs::remove_dir_all(root).unwrap();
}


#[test]
fn scale_profile_reports_rejected_changed_source_as_incomplete_refresh() {
    let root = workspace();
    let relative = "src/changed_reject.js";
    fs::write(
        root.join(relative),
        format!("export function {}() {{}}\n", "n".repeat(600)),
    )
    .unwrap();
    let mut service = Service::new_scaled(&root).unwrap();
    let response = call(
        &mut service,
        1,
        "sync_paths",
        json!({"changed": [relative], "deleted": []}),
    );
    assert_eq!(response["ok"], false);
    assert_eq!(response["error"]["code"], "workspace_refresh_incomplete");
    fs::remove_dir_all(root).unwrap();
}


#[test]
fn scale_profile_sync_handles_trivia_tail_comment_change() {
    let root = workspace();
    let relative = "src/trivia.js";
    let original = "export function helper(x) { return x; }\n";
    fs::write(root.join(relative), original).unwrap();
    let mut service = Service::new_scaled(&root).unwrap();
    let registered = call(
        &mut service,
        1,
        "register_paths",
        json!({"paths": [relative]}),
    );
    assert_eq!(registered["result"]["indexed"], 1);
    let opened = call(
        &mut service,
        2,
        "context",
        json!({"path": relative}),
    );
    assert_eq!(opened["ok"], true);
    fs::write(root.join(relative), format!("{original}// trailing comment\n")).unwrap();
    let synced = call(
        &mut service,
        3,
        "sync",
        json!({"path": relative}),
    );
    assert_eq!(synced["ok"], true);
    assert_eq!(synced["result"]["changed"], true);
    assert_eq!(synced["result"]["edit_feedback"]["changed"], true);
    assert_eq!(
        synced["result"]["edit_feedback"]["structural_delta"]["changes"],
        json!([])
    );
    assert_eq!(
        synced["result"]["edit_feedback"]["structural_delta"]["coverage_uncertain"],
        false
    );
    assert_eq!(
        synced["result"]["edit_feedback"]["relationship_delta"]["coverage_uncertain"],
        false
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn live_checks_surface_missing_exports_and_typos_in_feedback_and_context() {
    let root = workspace();
    let exporter = root.join("src/a.js");
    let consumer = root.join("src/b.js");
    fs::write(&exporter, "export function helper(x) { return x; }\n").unwrap();
    fs::write(
        &consumer,
        "import { helper } from './a.js';\nexport function run() { return helper(1); }\n",
    )
    .unwrap();
    let mut service = Service::new(&root).unwrap();
    let clean_a = call(&mut service, 1, "context", json!({"path": "src/a.js"}));
    assert_eq!(clean_a["ok"], true);
    assert_eq!(clean_a["result"]["checks"]["items"].as_array().unwrap().len(), 0);
    let clean_b = call(&mut service, 2, "context", json!({"path": "src/b.js"}));
    assert_eq!(clean_b["ok"], true);
    assert_eq!(clean_b["result"]["checks"]["items"].as_array().unwrap().len(), 0);

    fs::write(&exporter, "export function assist(x) { return x; }\n").unwrap();
    let renamed = call(&mut service, 3, "sync", json!({"path": "src/a.js"}));
    assert_eq!(renamed["ok"], true);
    let checks = &renamed["result"]["edit_feedback"]["checks"];
    let items = checks["items"].as_array().unwrap();
    assert!(items.iter().any(|item| {
        item["kind"] == "missing_export"
            && item["name"] == "helper"
            && item["related_path"] == "src/a.js"
    }), "{checks}");

    fs::write(&exporter, "export function helper(x) { return x; }\n").unwrap();
    let restored = call(&mut service, 4, "sync", json!({"path": "src/a.js"}));
    assert_eq!(restored["ok"], true);
    fs::write(
        &consumer,
        "import { helper } from './a.js';\nexport function run() { return helpr(1); }\n",
    )
    .unwrap();
    let typo = call(&mut service, 5, "sync", json!({"path": "src/b.js"}));
    assert_eq!(typo["ok"], true);
    let items = typo["result"]["edit_feedback"]["checks"]["items"]
        .as_array()
        .unwrap();
    assert!(items.iter().any(|item| {
        item["kind"] == "possible_typo"
            && item["name"] == "helpr"
            && item["suggestion"] == "helper"
            && item["fix"]["replacement"] == "helper"
    }), "{items:?}");

    let context = call(&mut service, 6, "context", json!({"path": "src/b.js"}));
    assert_eq!(context["ok"], true);
    let items = context["result"]["checks"]["items"].as_array().unwrap();
    assert!(items.iter().any(|item| {
        item["kind"] == "possible_typo" && item["name"] == "helpr"
    }), "{items:?}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn live_checks_surface_wrong_arity_with_signature_evidence() {
    let root = workspace();
    let exporter = root.join("src/a.js");
    let consumer = root.join("src/b.js");
    fs::write(
        &exporter,
        "export function helper(a, b) { return a + b; }\n",
    )
    .unwrap();
    fs::write(
        &consumer,
        "import { helper } from './a.js';\nexport function run() { return helper(1); }\n",
    )
    .unwrap();
    let mut service = Service::new(&root).unwrap();
    let exporter_context = call(&mut service, 10, "context", json!({"path": "src/a.js"}));
    assert_eq!(exporter_context["ok"], true);
    let context = call(&mut service, 1, "context", json!({"path": "src/b.js"}));
    assert_eq!(context["ok"], true);
    let items = context["result"]["checks"]["items"].as_array().unwrap();
    assert!(items.iter().any(|item| {
        item["kind"] == "wrong_arity"
            && item["name"] == "helper"
            && item["suggestion"] == "2 args"
            && item["evidence"] == "signature_fact"
            && item["related_path"] == "src/a.js"
    }), "{items:?}");
    fs::write(
        &consumer,
        "import { helper } from './a.js';\nexport function run() { return helper(1, 2); }\n",
    )
    .unwrap();
    let fixed = call(&mut service, 2, "sync", json!({"path": "src/b.js"}));
    assert_eq!(fixed["ok"], true);
    let items = fixed["result"]["edit_feedback"]["checks"]["items"]
        .as_array()
        .unwrap();
    assert!(items.iter().all(|item| item["kind"] != "wrong_arity"), "{items:?}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn scale_mode_checks_run_on_demand_without_retaining_full_snapshots() {
    let root = workspace();
    let exporter = root.join("src/a.js");
    let consumer = root.join("src/b.js");
    fs::write(&exporter, "export function helper(x) { return x; }\n").unwrap();
    fs::write(
        &consumer,
        "import { helper } from './a.js';\nexport function run() { return helper(1); }\n",
    )
    .unwrap();
    let reexport = root.join("src/reexport.js");
    fs::write(
        &reexport,
        "export { helper } from './a.js';\n",
    )
    .unwrap();
    let mut service = Service::new_scaled(&root).unwrap();
    let clean_a = call(&mut service, 1, "context", json!({"path": "src/a.js"}));
    assert_eq!(clean_a["ok"], true);
    let clean_b = call(&mut service, 2, "context", json!({"path": "src/b.js"}));
    assert_eq!(clean_b["ok"], true);
    assert_eq!(clean_b["result"]["checks"]["items"].as_array().unwrap().len(), 0);
    let clean_reexport = call(
        &mut service,
        20,
        "context",
        json!({"path": "src/reexport.js"}),
    );
    assert_eq!(clean_reexport["ok"], true);
    assert_eq!(
        clean_reexport["result"]["checks"]["items"]
            .as_array()
            .unwrap()
            .len(),
        0,
        "{clean_reexport}"
    );

    fs::write(
        &consumer,
        "import { helper } from './a.js';\nexport function run() { return helpr(1); }\n",
    )
    .unwrap();
    let typo = call(&mut service, 3, "sync", json!({"path": "src/b.js"}));
    assert_eq!(typo["ok"], true);
    let items = typo["result"]["edit_feedback"]["checks"]["items"]
        .as_array()
        .unwrap();
    assert!(items.iter().any(|item| {
        item["kind"] == "possible_typo"
            && item["name"] == "helpr"
            && item["suggestion"] == "helper"
            && item["fix"]["replacement"] == "helper"
    }), "{items:?}");

    let pair_consumer = root.join("src/c.js");
    fs::write(
        &exporter,
        "export function helper(x) { return x; }\nexport function pair(a, b) { return a + b; }\n",
    )
    .unwrap();
    let synced_a = call(&mut service, 30, "sync", json!({"path": "src/a.js"}));
    assert_eq!(synced_a["ok"], true);
    fs::write(
        &pair_consumer,
        "import { pair } from './a.js';\nexport function run() { return pair(1); }\n",
    )
    .unwrap();
    let arity = call(&mut service, 31, "sync", json!({"path": "src/c.js"}));
    assert_eq!(arity["ok"], true);
    let items = arity["result"]["edit_feedback"]["checks"]["items"]
        .as_array()
        .unwrap();
    assert!(items.iter().any(|item| {
        item["kind"] == "wrong_arity"
            && item["name"] == "pair"
            && item["suggestion"] == "2 args"
            && item["evidence"] == "signature_fact"
            && item["related_path"] == "src/a.js"
    }), "{items:?}");

    fs::write(&exporter, "export function assist(x) { return x; }\n").unwrap();
    let renamed = call(&mut service, 4, "sync", json!({"path": "src/a.js"}));
    assert_eq!(renamed["ok"], true);
    let items = renamed["result"]["edit_feedback"]["checks"]["items"]
        .as_array()
        .unwrap();
    assert!(items.iter().any(|item| {
        item["kind"] == "missing_export"
            && item["name"] == "helper"
            && item["related_path"] == "src/a.js"
    }), "{items:?}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn live_checks_filter_preexisting_uncertain_noise_on_unrelated_edits() {
    let root = workspace();
    let file = root.join("src/b.js");
    fs::write(
        &file,
        "import { helper } from './missing.js';\nexport function run() { return helper(1); }\n",
    )
    .unwrap();
    let mut service = Service::new(&root).unwrap();
    let opened = call(&mut service, 1, "context", json!({"path": "src/b.js"}));
    assert_eq!(opened["ok"], true);
    let context_items = opened["result"]["checks"]["items"].as_array().unwrap();
    assert!(context_items.iter().any(|item| {
        item["kind"] == "missing_module" && item["uncertain"] == true
    }));

    let unrelated = "import { helper } from './missing.js';\nexport function run() { return helper(1); }\n// note\n";
    fs::write(&file, unrelated).unwrap();
    let synced = call(&mut service, 2, "sync", json!({"path": "src/b.js"}));
    assert_eq!(synced["ok"], true);
    let items = synced["result"]["edit_feedback"]["checks"]["items"]
        .as_array()
        .unwrap();
    assert!(items.is_empty(), "unrelated edit should filter preexisting uncertain checks: {items:?}");

    let edited_import = "import { helper } from './missing2.js';\nexport function run() { return helper(1); }\n// note\n";
    fs::write(&file, edited_import).unwrap();
    let synced = call(&mut service, 3, "sync", json!({"path": "src/b.js"}));
    assert_eq!(synced["ok"], true);
    let items = synced["result"]["edit_feedback"]["checks"]["items"]
        .as_array()
        .unwrap();
    assert!(items.iter().any(|item| {
        item["kind"] == "missing_module" && item["uncertain"] == true
    }), "{items:?}");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn live_checks_surface_semantic_contract_findings() {
    let root = workspace();
    let file = root.join("src/a.ts");
    fs::write(
        &file,
        "export function wrongArg(x: number): number { return x; }\n\
         export function missing(): number { const x = 1; }\n\
         export function wrongReturn(): number { return \"s\"; }\n\
         const n: number = \"s\";\n\
         wrongArg(\"s\");\n\
         missing();\n\
         n();\n",
    )
    .unwrap();
    let mut service = Service::new(&root).unwrap();
    let context = call(&mut service, 1, "context", json!({"path": "src/a.ts"}));
    assert_eq!(context["ok"], true, "{context}");
    let items = context["result"]["checks"]["items"].as_array().unwrap();
    for (kind, name) in [
        ("wrong_argument_type", "wrongArg"),
        ("missing_return", "missing"),
        ("wrong_return_type", "wrongReturn"),
        ("wrong_initializer_type", "n"),
        ("call_non_callable", "n"),
    ] {
        assert!(
            items
                .iter()
                .any(|item| item["kind"] == kind && item["name"] == name),
            "missing {kind}:{name} in {items:?}"
        );
    }
    assert!(
        items
            .iter()
            .any(|item| item["kind"] == "wrong_return_type"
                && item["evidence"] == "type_fact"
                && item["uncertain"] == false),
        "{items:?}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn live_checks_surface_flow_heritage_and_repair_fixes() {
    let root = workspace();
    let file = root.join("src/deep.ts");
    fs::write(
        &file,
        "export function partial(c: boolean): number { if (c) { return 1; } }\n\
         export function unreachable(): number { return 1; const x = 2; }\n\
         export function assign(): void { let x: number = 1; x = \"s\"; }\n\
         interface I { run(x: number): number; }\n\
         class A implements I { }\n",
    )
    .unwrap();
    let mut service = Service::new(&root).unwrap();
    let context = call(&mut service, 1, "context", json!({"path": "src/deep.ts"}));
    assert_eq!(context["ok"], true, "{context}");
    let items = context["result"]["checks"]["items"].as_array().unwrap();
    for (kind, name) in [
        ("missing_return", "partial"),
        ("unreachable_code", "const"),
        ("wrong_assignment_type", "x"),
        ("missing_interface_member", "run"),
    ] {
        assert!(
            items
                .iter()
                .any(|item| item["kind"] == kind && item["name"] == name),
            "missing {kind}:{name} in {items:?}"
        );
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn live_check_fix_field_applies_cleanly_to_repair_a_typo() {
    let root = workspace();
    let exporter = root.join("src/a.js");
    let consumer = root.join("src/b.js");
    fs::write(&exporter, "export function helper(x) { return x; }\n").unwrap();
    let broken = "import { helper } from './a.js';\nexport function run() { return helpr(1); }\n";
    fs::write(&consumer, broken).unwrap();
    let mut service = Service::new(&root).unwrap();
    let sync = call(&mut service, 1, "sync", json!({"path": "src/b.js"}));
    assert_eq!(sync["ok"], true, "{sync}");
    let items = sync["result"]["edit_feedback"]["checks"]["items"]
        .as_array()
        .unwrap();
    let item = items
        .iter()
        .find(|item| item["kind"] == "possible_typo" && item["name"] == "helpr")
        .expect("possible typo with fix");
    let replacement = item["fix"]["replacement"].as_str().unwrap();
    let start = item["fix"]["range"]["start"].as_u64().unwrap() as usize;
    let end = item["fix"]["range"]["end"].as_u64().unwrap() as usize;
    assert_eq!(replacement, "helper");
    assert_eq!(&broken[start..end], "helpr");
    let mut repaired = broken.to_owned();
    repaired.replace_range(start..end, replacement);
    fs::write(&consumer, repaired).unwrap();
    let clean = call(&mut service, 2, "sync", json!({"path": "src/b.js"}));
    assert_eq!(clean["ok"], true, "{clean}");
    let items = clean["result"]["edit_feedback"]["checks"]["items"]
        .as_array()
        .unwrap();
    assert!(
        items.iter().all(|item| item["kind"] != "possible_typo"),
        "{items:?}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn scale_mode_checks_surface_flow_heritage_and_nullability() {
    let root = workspace();
    let file = root.join("src/deep.ts");
    fs::write(
        &file,
        "export function partial(c: boolean): number { if (c) { return 1; } }\n\
         export function unreachable(): number { return 1; const x = 2; }\n\
         export function nullable(x: string | null): number { return x.length; }\n\
         interface I { run(x: number): number; }\n\
         class A implements I { }\n",
    )
    .unwrap();
    let mut service = Service::new_scaled(&root).unwrap();
    let context = call(&mut service, 1, "context", json!({"path": "src/deep.ts"}));
    assert_eq!(context["ok"], true, "{context}");
    let items = context["result"]["checks"]["items"].as_array().unwrap();
    for (kind, name) in [
        ("missing_return", "partial"),
        ("unreachable_code", "const"),
        ("possible_null_access", "x"),
        ("missing_interface_member", "run"),
    ] {
        assert!(
            items
                .iter()
                .any(|item| item["kind"] == kind && item["name"] == name),
            "missing {kind}:{name} in {items:?}"
        );
    }
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn scale_mode_checks_surface_cross_file_type_contracts() {
    let root = workspace();
    let exporter = root.join("src/a.ts");
    let consumer = root.join("src/b.ts");
    fs::write(
        &exporter,
        "export function helper(x: number): number { return x; }\n",
    )
    .unwrap();
    fs::write(
        &consumer,
        "import { helper } from './a';\nexport function run() { return helper(\"s\"); }\n",
    )
    .unwrap();
    let mut service = Service::new_scaled(&root).unwrap();
    let exporter_context = call(&mut service, 10, "context", json!({"path": "src/a.ts"}));
    assert_eq!(exporter_context["ok"], true, "{exporter_context}");
    let context = call(&mut service, 1, "context", json!({"path": "src/b.ts"}));
    assert_eq!(context["ok"], true, "{context}");
    let items = context["result"]["checks"]["items"].as_array().unwrap();
    assert!(
        items.iter().any(|item| {
            item["kind"] == "wrong_argument_type"
                && item["name"] == "helper"
                && item["related_path"] == "src/a.ts"
        }),
        "{items:?}"
    );
    fs::write(
        &consumer,
        "import { helper } from './a';\nexport function run() { return helper(1); }\n",
    )
    .unwrap();
    let fixed = call(&mut service, 2, "sync", json!({"path": "src/b.ts"}));
    assert_eq!(fixed["ok"], true, "{fixed}");
    let items = fixed["result"]["edit_feedback"]["checks"]["items"]
        .as_array()
        .unwrap();
    assert!(
        items.iter().all(|item| item["kind"] != "wrong_argument_type"),
        "{items:?}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn scale_mode_member_signature_change_checks_typed_receiver_callers() {
    let root = workspace();
    let exporter = root.join("src/a.py");
    let consumer = root.join("src/b.py");
    fs::write(&exporter, "class A:\n    def m(self, x: int) -> int:\n        return x\n").unwrap();
    fs::write(
        &consumer,
        "from .a import A\ndef one():\n    a: A = A()\n    return a.m(1)\n",
    )
    .unwrap();
    let mut service = Service::new_scaled(&root).unwrap();
    let exporter_context = call(&mut service, 10, "context", json!({"path": "src/a.py"}));
    assert_eq!(exporter_context["ok"], true, "{exporter_context}");
    let consumer_context = call(&mut service, 11, "context", json!({"path": "src/b.py"}));
    assert_eq!(consumer_context["ok"], true, "{consumer_context}");
    fs::write(
        &exporter,
        "class A:\n    def m(self, x: int, y: int) -> int:\n        return x + y\n",
    )
    .unwrap();
    let changed = call(&mut service, 1, "sync", json!({"path": "src/a.py"}));
    assert_eq!(changed["ok"], true, "{changed}");
    let items = changed["result"]["edit_feedback"]["checks"]["items"]
        .as_array()
        .unwrap();
    assert!(
        items.iter().any(|item| {
            item["kind"] == "wrong_arity"
                && item["name"] == "m"
                && item["related_path"] == "src/a.py"
        }),
        "{items:?}"
    );
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn bounded_live_checks_surface_hidden_interface_and_return_dependents() {
    let root = workspace();
    let contract = root.join("src/contract.ts");
    let worker = root.join("src/quartz.ts");
    let exporter = root.join("src/a.ts");
    let caller = root.join("src/hidden.ts");
    fs::write(
        &contract,
        "export interface Runner {\n  run(x: number): number;\n}\n",
    )
    .unwrap();
    fs::write(
        &worker,
        "import { Runner } from \"./contract\";\nexport class Worker implements Runner {\n  run(x: number): number { return x; }\n}\n",
    )
    .unwrap();
    fs::write(&exporter, "export function value(): number { return 1; }\n").unwrap();
    fs::write(
        &caller,
        "import { value } from \"./a\";\nexport function wrap(): number { return value(); }\n",
    )
    .unwrap();
    let mut service = Service::new(&root).unwrap();
    for path in ["src/quartz.ts", "src/contract.ts", "src/hidden.ts", "src/a.ts"] {
        let context = call(&mut service, 1, "context", json!({"path": path}));
        assert_eq!(context["ok"], true, "{context}");
    }
    fs::write(
        &contract,
        "export interface Runner {\n  run(x: number): number;\n  stop(): void;\n}\n",
    )
    .unwrap();
    let interface_sync = call(&mut service, 2, "sync", json!({"path": "src/contract.ts"}));
    assert_eq!(interface_sync["ok"], true, "{interface_sync}");
    let items = interface_sync["result"]["edit_feedback"]["checks"]["items"]
        .as_array()
        .unwrap();
    assert!(
        items.iter().any(|item| {
            item["kind"] == "missing_interface_member"
                && item["name"] == "stop"
                && item["path"] == "src/quartz.ts"
        }),
        "{items:?}"
    );
    fs::write(
        &exporter,
        "export function value(): string { return \"ok\"; }\n",
    )
    .unwrap();
    let return_sync = call(&mut service, 3, "sync", json!({"path": "src/a.ts"}));
    assert_eq!(return_sync["ok"], true, "{return_sync}");
    let items = return_sync["result"]["edit_feedback"]["checks"]["items"]
        .as_array()
        .unwrap();
    assert!(
        items.iter().any(|item| {
            item["kind"] == "wrong_return_type"
                && item["name"] == "wrap"
                && item["path"] == "src/hidden.ts"
        }),
        "{items:?}"
    );
    fs::remove_dir_all(root).unwrap();
}


#[test]
fn evicted_document_keeps_source_integrity_evidence_independent_of_cache() {
    let root = workspace();
    fs::write(root.join("src/tracked.rs"), "pub fn tracked() -> i32 { 1 }\n").unwrap();
    let mut service = Service::new(&root).unwrap();
    let opened = call(&mut service, 1, "context", json!({"path": "src/tracked.rs"}));
    assert_eq!(opened["ok"], true);
    assert_eq!(opened["result"]["revision"], 1);
    for index in 0..8 {
        let path = format!("src/other_{index}.rs");
        fs::write(root.join(&path), format!("pub fn other_{index}() {{}}\n")).unwrap();
        let opened = call(&mut service, 10 + index, "context", json!({"path": path}));
        assert_eq!(opened["ok"], true);
    }
    let verified = call(
        &mut service,
        30,
        "verify",
        json!({"path": "src/tracked.rs", "revision": 1}),
    );
    assert_eq!(verified["ok"], true);
    assert_eq!(verified["result"]["current"], true);
    assert_eq!(verified["result"]["analysis_state"], "evicted");
    assert_eq!(verified["result"]["source_revalidated"], true);

    fs::write(root.join("src/tracked.rs"), "pub fn tracked() -> i32 { 2 }\n").unwrap();
    let changed = call(
        &mut service,
        31,
        "verify",
        json!({"path": "src/tracked.rs", "revision": 1}),
    );
    assert_eq!(changed["ok"], false);
    assert_eq!(changed["error"]["code"], "stale_revision");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn search_path_filter_is_applied_before_result_limit() {
    let root = workspace();
    for index in 0..33 {
        fs::write(
            root.join(format!("src/f{index:02}.js")),
            "function foo() {}\n",
        )
        .unwrap();
    }
    let mut service = Service::new(&root).unwrap();
    let paths: Vec<String> = (0..33).map(|index| format!("src/f{index:02}.js")).collect();
    let registered = call(&mut service, 1, "register_paths", json!({"paths": paths}));
    assert_eq!(registered["ok"], true);
    let filtered = call(
        &mut service,
        2,
        "search",
        json!({"name": "foo", "path": "src/f32.js"}),
    );
    assert_eq!(filtered["ok"], true);
    assert_eq!(filtered["result"]["truncated"], false);
    let candidates = filtered["result"]["candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0]["path"], "src/f32.js");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn search_freshness_metadata_verification_refreshes_unnotified_changes() {
    let root = workspace();
    let path = root.join("src/lib.rs");
    fs::write(&path, "pub fn old_name() -> i32 { 1 }\n").unwrap();
    let mut service = Service::new(&root).unwrap();
    let registered = call(
        &mut service,
        1,
        "register_paths",
        json!({"paths": ["src/lib.rs"]}),
    );
    assert_eq!(registered["ok"], true);

    fs::write(&path, "pub fn new_name() -> i32 { 22 }\n").unwrap();
    let refreshed = call(&mut service, 2, "search", json!({"name": "new_name"}));
    assert_eq!(refreshed["ok"], true);
    assert_eq!(refreshed["result"]["candidates"][0]["name"], "new_name");
    assert_eq!(refreshed["result"]["freshness"]["mode"], "verified");
    assert_eq!(refreshed["result"]["freshness"]["basis"], "metadata");
    assert!(refreshed["result"]["freshness"]["refreshed"].as_u64().unwrap() >= 1);
    assert_eq!(refreshed["result"]["coverage"]["complete_for_registered_inputs"], true);

    let old = call(&mut service, 3, "search", json!({"name": "old_name"}));
    assert_eq!(old["ok"], true);
    assert!(old["result"]["candidates"].as_array().unwrap().is_empty());
    assert_eq!(old["result"]["freshness"]["mode"], "verified");
    assert_eq!(old["result"]["freshness"]["refreshed"], 0);

    fs::remove_file(&path).unwrap();
    let removed = call(&mut service, 4, "search", json!({"name": "new_name"}));
    assert_eq!(removed["ok"], true);
    assert!(removed["result"]["candidates"].as_array().unwrap().is_empty());
    assert_eq!(removed["result"]["freshness"]["mode"], "verified");
    assert_eq!(removed["result"]["freshness"]["removed"], 1);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn search_freshness_scale_profile_requires_explicit_metadata_verification() {
    let root = workspace();
    let path = root.join("src/lib.rs");
    fs::write(&path, "pub fn before_change() {}\n").unwrap();
    let mut service = Service::new_scaled(&root).unwrap();
    let registered = call(
        &mut service,
        1,
        "register_paths",
        json!({"paths": ["src/lib.rs"]}),
    );
    assert_eq!(registered["ok"], true);

    fs::write(&path, "pub fn after_change() {}\n").unwrap();
    let unverified = call(&mut service, 2, "search", json!({"name": "after_change"}));
    assert_eq!(unverified["ok"], true);
    assert_eq!(unverified["result"]["freshness"]["mode"], "unverified");
    assert!(unverified["result"]["candidates"].as_array().unwrap().is_empty());

    let verified = call(
        &mut service,
        3,
        "search",
        json!({"name": "after_change", "verify_freshness": true}),
    );
    assert_eq!(verified["ok"], true);
    assert_eq!(verified["result"]["freshness"]["mode"], "verified");
    assert_eq!(verified["result"]["candidates"][0]["name"], "after_change");

    let invalid = call(
        &mut service,
        4,
        "search",
        json!({"name": "after_change", "verify_freshness": "yes"}),
    );
    assert_eq!(invalid["ok"], false);
    assert_eq!(invalid["error"]["code"], "invalid_request");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn rejected_index_sync_does_not_publish_candidate_revision() {
    let root = workspace();
    let relative = "src/reject.js";
    fs::write(root.join(relative), "export function alpha() {}\n").unwrap();
    let mut service = Service::new(&root).unwrap();
    let context = call(&mut service, 1, "context", json!({"path": relative}));
    assert_eq!(context["ok"], true);
    assert!(context["result"]["index_file_revision"].is_u64());

    fs::write(
        root.join(relative),
        format!("export function {}() {{}}\n", "n".repeat(513)),
    )
    .unwrap();
    let synced = call(&mut service, 2, "sync", json!({"path": relative}));
    assert_eq!(synced["ok"], true, "{synced}");
    assert_eq!(synced["result"]["index_outcome"]["state"], "rejected");
    assert!(
        synced["result"]["index_file_revision"].is_null(),
        "rejected index state must not expose a candidate revision: {}",
        synced["result"]
    );
    assert_eq!(
        synced["result"]["edit_feedback"]["relationship_delta"]["coverage_uncertain"],
        true
    );
    let stats = call(&mut service, 3, "stats", json!({}));
    assert_eq!(stats["result"]["relationships"]["complete_for_indexed_inputs"], true);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn active_python_assignment_edit_keeps_core_declarations_in_context() {
    let root = workspace();
    let path = root.join("src/a.py");
    fs::write(&path, "x = 1\n").unwrap();
    let mut service = Service::new(&root).unwrap();
    let opened = call(&mut service, 1, "context", json!({"path": "src/a.py"}));
    assert_eq!(opened["ok"], true);
    assert_eq!(opened["result"]["revision"], 1);
    assert_eq!(opened["result"]["declaration_count"], 1);
    assert_eq!(opened["result"]["focus"]["name"], "x");

    fs::write(&path, "x = 2\n").unwrap();
    let edited = call(&mut service, 2, "context", json!({"path": "src/a.py"}));
    assert_eq!(edited["ok"], true);
    assert_eq!(edited["result"]["revision"], 2);
    assert_eq!(edited["result"]["declaration_count"], 1);
    assert_eq!(edited["result"]["focus"]["name"], "x");

    fs::write(&path, "xx = 3\n").unwrap();
    let renamed = call(&mut service, 3, "context", json!({"path": "src/a.py"}));
    assert_eq!(renamed["ok"], true);
    assert_eq!(renamed["result"]["revision"], 3);
    assert_eq!(renamed["result"]["declaration_count"], 1);
    assert_eq!(renamed["result"]["focus"]["name"], "xx");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn revision_mismatch_with_reverted_source_revalidates_without_blocking() {
    let root = workspace();
    let source_path = root.join("src/lib.rs");
    let first = "pub fn item() -> u32 { 1 }\n";
    let second = "pub fn item() -> u32 { 2 }\n";
    fs::write(&source_path, first).unwrap();
    let mut service = Service::new(&root).unwrap();
    let opened = call(&mut service, 1, "context", json!({"path": "src/lib.rs"}));
    assert_eq!(opened["result"]["revision"], 1);

    fs::write(&source_path, second).unwrap();
    let changed = call(&mut service, 2, "sync", json!({"path": "src/lib.rs"}));
    assert_eq!(changed["result"]["snapshot"]["revision"], 2);
    fs::write(&source_path, first).unwrap();
    let reverted = call(&mut service, 3, "sync", json!({"path": "src/lib.rs"}));
    assert_eq!(reverted["result"]["snapshot"]["revision"], 3);

    let old_match = call(
        &mut service,
        4,
        "verify",
        json!({"path": "src/lib.rs", "revision": 1}),
    );
    assert_eq!(old_match["ok"], true);
    assert_eq!(old_match["result"]["current"], true);
    assert_eq!(old_match["result"]["revision"], 1);
    assert_eq!(old_match["result"]["current_revision"], 3);
    assert_eq!(old_match["result"]["source_revalidated"], true);

    let old_changed = call(
        &mut service,
        5,
        "verify",
        json!({"path": "src/lib.rs", "revision": 2}),
    );
    assert_eq!(old_changed["ok"], false);
    assert_eq!(old_changed["error"]["code"], "stale_revision");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn index_revision_mismatch_revalidates_matching_source_identity() {
    let root = workspace();
    let source_path = root.join("src/lib.rs");
    let first = "pub fn item() -> u32 { 1 }\n";
    let second = "pub fn item() -> u32 { 2 }\n";
    fs::write(&source_path, first).unwrap();
    let mut service = Service::new(&root).unwrap();
    let registered = call(
        &mut service,
        1,
        "register_paths",
        json!({"paths": ["src/lib.rs"]}),
    );
    let rev1 = registered["result"]["outcomes"][0]["outcome"]["revision"]
        .as_u64()
        .unwrap();

    fs::write(&source_path, second).unwrap();
    let changed = call(&mut service, 2, "sync", json!({"path": "src/lib.rs"}));
    let rev2 = changed["result"]["index_file_revision"].as_u64().unwrap();
    assert_ne!(rev1, rev2);

    fs::write(&source_path, first).unwrap();
    let reverted = call(&mut service, 3, "sync", json!({"path": "src/lib.rs"}));
    let rev3 = reverted["result"]["index_file_revision"].as_u64().unwrap();

    let old_match = call(
        &mut service,
        4,
        "verify_index",
        json!({"path": "src/lib.rs", "revision": rev1}),
    );
    assert_eq!(old_match["ok"], true);
    assert_eq!(old_match["result"]["current"], true);
    assert_eq!(old_match["result"]["file_revision"], rev3);

    let old_changed = call(
        &mut service,
        5,
        "verify_index",
        json!({"path": "src/lib.rs", "revision": rev2}),
    );
    assert_eq!(old_changed["ok"], false);
    assert_eq!(old_changed["error"]["code"], "stale_candidate");
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn deleted_source_still_blocks_document_and_index_verification() {
    let root = workspace();
    let source_path = root.join("src/deleted.rs");
    fs::write(&source_path, "pub fn deleted() {}\n").unwrap();
    let mut service = Service::new(&root).unwrap();
    let opened = call(&mut service, 1, "context", json!({"path": "src/deleted.rs"}));
    assert_eq!(opened["result"]["revision"], 1);
    let index_revision = opened["result"]["index_file_revision"]
        .as_u64()
        .unwrap();

    fs::remove_file(&source_path).unwrap();
    let document = call(
        &mut service,
        2,
        "verify",
        json!({"path": "src/deleted.rs", "revision": 1}),
    );
    assert_eq!(document["ok"], false);
    assert_eq!(document["error"]["code"], "not_found");
    let index = call(
        &mut service,
        3,
        "verify_index",
        json!({"path": "src/deleted.rs", "revision": index_revision}),
    );
    assert_eq!(index["ok"], false);
    assert_eq!(index["error"]["code"], "not_found");
    fs::remove_dir_all(root).unwrap();
}
