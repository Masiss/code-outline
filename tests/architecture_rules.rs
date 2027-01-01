//! Automated architecture and ownership guardrails for Phase 12.
//!
//! These rules are intentionally structural and cheap: file-size budgets,
//! dependency directions between ownership layers, generated-file provenance,
//! and the no-unsafe policy for library source. Behavioral/qualification
//! suites live elsewhere; this test fails early when a refactor erodes the
//! module boundaries documented in the Developer Knowledge Base.

use std::fs;
use std::path::{Path, PathBuf};

const HARD_LIMIT_LINES: usize = 800;
const REVIEW_LIMIT_LINES: usize = 600;

/// Files in the mandatory review band (601-800 lines) with the reason they
/// remain a single responsibility file after the 2026-12-17 consolidation.
const REVIEWED_OVER_600: &[&str] = &[
    // Legacy language scanners: keep one language scanner per module until
    // legacy/engine parity decisions are finalized (documented debt P2).
    "src/c/mod.rs",
    "src/cpp/mod.rs",
    "src/cpp/tests.rs",
    "src/go/mod.rs",
    "src/go/types.rs",
    "src/java/mod.rs",
    // Analysis deep JS grammar: shared mutable parser state is split by
    // grammar concern; these files are next in line for state extraction.
    "src/analysis/js_deep/parser/control.rs",
    "src/analysis/js_deep/parser/expr/mod.rs",
    "src/analysis/js_deep/parser/expr/primary.rs",
    "src/analysis/js_deep/parser/mod.rs",
    "src/analysis/js_deep/parser/pattern.rs",
    "src/analysis/js_deep/parser/types.rs",
    // Frontend-owned JS/TS streaming declaration projection (moved from legacy
    // outline frontend) reviewed as cohesive scanner+member logic.
    "src/engine/frontends/javascript/outline_projection/members.rs",
    // Core engine: cohesive driver/schema/tokenizer/grammar sections that
    // are reviewed below 800 and remain under active profiling.
    "src/engine/frontend.rs",
    "src/engine/frontends/javascript/mod.rs",
    "src/engine/frontends/javascript/parser/decl.rs",
    "src/engine/frontends/python/lexer.rs",
    "src/engine/frontends/python/mod.rs",
    "src/engine/frontends/python/parser/expr.rs",
    "src/engine/grammar/e1_procedural/mod.rs",
    "src/engine/grammar/codegen.rs",
    "src/engine/grammar/lr/build.rs",
    // Shared grammar-dev execution kernel v0 under active profiling; split
    // after the F3 direct-CoreTree representation decision.
    "src/engine/grammar/runtime/kernel.rs",
    // CoreTree's LR action/recovery loop owns mutable GLR branch state. The
    // ASI hooks are intentionally co-located at pre-dispatch and shift points
    // so pending/rejected synthetic tokens cannot bypass fused or recovery
    // transitions; the semantic policy itself lives in coretree_asi.rs.
    "src/engine/grammar/semantics/coretree_parser.rs",
];

fn rust_files(root: &Path) -> Vec<PathBuf> {
    fn visit(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                visit(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
    }
    let mut out = Vec::new();
    visit(root, &mut out);
    out.sort();
    out
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn read(root: &Path, rel: &str) -> String {
    fs::read_to_string(root.join(rel)).unwrap_or_else(|error| panic!("read {rel}: {error}"))
}

fn line_count(text: &str) -> usize {
    text.lines().count()
}

#[test]
fn source_file_size_budget_is_enforced() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut violations = Vec::new();
    for path in rust_files(&root.join("src")) {
        let rel = relative(root, &path);
        let text = fs::read_to_string(&path).expect("read source");
        let lines = line_count(&text);
        if rel == "src/engine/grammar/generated_tables.rs" {
            assert!(
                text.starts_with("// @generated"),
                "generated table exemption requires @generated header"
            );
            continue;
        }
        if lines > HARD_LIMIT_LINES {
            violations.push(format!("{rel}: {lines} > {HARD_LIMIT_LINES} hard limit"));
        } else if lines > REVIEW_LIMIT_LINES && !REVIEWED_OVER_600.contains(&rel.as_str()) {
            violations.push(format!(
                "{rel}: {lines} lines exceeds {REVIEW_LIMIT_LINES} review band without allowlist entry"
            ));
        }
    }
    assert!(
        violations.is_empty(),
        "architecture size violations:\n{}",
        violations.join("\n")
    );
}

#[test]
fn engine_does_not_depend_on_legacy_or_frontends() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let forbidden = [
        "crate::analysis",
        "crate::frontends",
        "crate::component",
        "crate::lexer",
        "crate::outline",
        "crate::application",
    ];
    let mut violations = Vec::new();
    for path in rust_files(&root.join("src/engine")) {
        let rel = relative(root, &path);
        let text = fs::read_to_string(&path).expect("read engine source");
        for marker in forbidden {
            if text.contains(marker) {
                violations.push(format!("{rel} references {marker}"));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "engine dependency-direction violations:\n{}",
        violations.join("\n")
    );
}

#[test]
fn frontends_do_not_depend_on_analysis_and_outline_types_are_leaf() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut violations = Vec::new();
    for path in rust_files(&root.join("src/frontends")) {
        let rel = relative(root, &path);
        let text = fs::read_to_string(&path).expect("read frontends source");
        if text.contains("crate::analysis") {
            violations.push(format!("{rel} references crate::analysis"));
        }
        if text.contains("crate::component") {
            violations.push(format!("{rel} references crate::component"));
        }
    }
    let outline = read(root, "src/outline.rs");
    for marker in [
        "crate::frontends",
        "crate::component",
        "crate::engine",
        "crate::analysis",
    ] {
        if outline.contains(marker) {
            violations.push(format!("src/outline.rs references {marker}"));
        }
    }
    assert!(
        violations.is_empty(),
        "frontend/outline dependency-direction violations:\n{}",
        violations.join("\n")
    );
}

#[test]
fn library_source_contains_no_unsafe_code() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut violations = Vec::new();
    for path in rust_files(&root.join("src")) {
        let rel = relative(root, &path);
        let text = fs::read_to_string(&path).expect("read source");
        for (line_index, line) in text.lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("//") {
                continue;
            }
            if trimmed.starts_with("unsafe {")
                || trimmed.starts_with("unsafe fn")
                || trimmed.starts_with("unsafe impl")
                || trimmed.starts_with("unsafe extern")
            {
                violations.push(format!("{rel}:{}: {}", line_index + 1, trimmed));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "unsafe code is forbidden in library source:\n{}",
        violations.join("\n")
    );
}

#[test]
fn generated_grammar_tables_are_marked_generated() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = read(root, "src/engine/grammar/generated_tables.rs");
    assert!(
        text.starts_with("// @generated"),
        "generated grammar tables must keep their @generated provenance header"
    );
}
