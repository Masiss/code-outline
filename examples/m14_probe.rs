//! Reproducible M14 workspace-index, lookup and bounded edit probe.
//!
//! Run after compiling the release example once, with corpus sources already
//! resident: `target/release/examples/m14_probe`. Pair with `/usr/bin/time -v`
//! and the host-state capture required by `docs/M14-SCOPE.md`.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use code_outline::application::{
    ApplicationRuntime, IndexOutcome, WorkspaceIndex, WorkspaceRoot, detect_language,
};
use code_outline::engine::source::Edit;
use code_outline::{Language, parse_outline};

const CORPORA: [&str; 4] = [
    "tests/fixtures/m6/corpus",
    "tests/fixtures/m7/corpus",
    "tests/fixtures/m9/corpus",
    "tests/fixtures/m11/corpus",
];
const FROZEN_FILES: usize = 148;
const FROZEN_BYTES: usize = 2_374_855;

fn walk(path: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(path).map_err(|error| format!("{}: {error}", path.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let child = entry.path();
        if child.is_dir() {
            if child.file_name().is_some_and(|name| name == "LICENSES") {
                continue;
            }
            walk(&child, files)?;
        } else if child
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
            files.push(child);
        }
    }
    Ok(())
}

fn percentile(values: &mut [Duration], percentile: f64) -> Duration {
    values.sort_unstable();
    let index = ((values.len() - 1) as f64 * percentile).ceil() as usize;
    values[index]
}

fn main() -> Result<(), String> {
    let repository = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut paths = Vec::new();
    for corpus in CORPORA {
        walk(&repository.join(corpus), &mut paths)?;
    }
    paths.sort();

    // Load all bytes before starting the cold index timer. The index does not
    // own these sources; the caller does for this controlled measurement.
    let mut inputs = Vec::with_capacity(paths.len());
    let mut source_bytes = 0usize;
    let mut first_symbol: Option<(String, String, String)> = None;
    for path in paths {
        let logical_path = path
            .strip_prefix(repository)
            .map_err(|error| error.to_string())?
            .to_string_lossy()
            .into_owned();
        let source =
            fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
        source_bytes += source.len();
        let language = detect_language(&logical_path).map_err(|error| error.to_string())?;
        if first_symbol.is_none() {
            let parsed = parse_outline(&source, language).map_err(|error| error.to_string())?;
            if let Some(declaration) = parsed.declarations.first() {
                let name = declaration
                    .name
                    .text(&source)
                    .ok_or_else(|| format!("invalid declaration range: {logical_path}"))?
                    .to_owned();
                first_symbol = Some((logical_path.clone(), source.clone(), name));
            }
        }
        inputs.push((logical_path, source));
    }
    if inputs.len() != FROZEN_FILES || source_bytes != FROZEN_BYTES {
        return Err(format!(
            "frozen corpus mismatch: files={} bytes={source_bytes}",
            inputs.len()
        ));
    }

    let mut index = WorkspaceIndex::with_defaults(
        WorkspaceRoot::new("m14-frozen-corpus").map_err(|e| e.to_string())?,
    );
    let index_start = Instant::now();
    for (path, source) in &inputs {
        if !matches!(
            index
                .upsert_path(path, source)
                .map_err(|error| error.to_string())?,
            IndexOutcome::Indexed { .. }
        ) {
            return Err(format!("corpus input rejected: {path}"));
        }
    }
    let index_elapsed = index_start.elapsed();
    let stats = index.stats();
    if stats.registered_files != FROZEN_FILES || stats.indexed_files != FROZEN_FILES {
        return Err(format!("index coverage mismatch: {stats:?}"));
    }
    let (known_path, known_source, name) =
        first_symbol.ok_or_else(|| "frozen corpus contains no declaration".to_owned())?;
    let lookup = index.lookup(&name);
    let candidate = lookup
        .candidates
        .iter()
        .find(|candidate| candidate.path.as_str() == known_path)
        .ok_or_else(|| format!("exact-name lookup missed {known_path}:{name}"))?;
    let context = index
        .context(candidate, &known_source)
        .map_err(|error| error.to_string())?;
    if context.signature_excerpt.len() > 256 {
        return Err("context excerpt exceeded the frozen bound".to_owned());
    }

    let lookup_start = Instant::now();
    let mut lookup_samples = Vec::with_capacity(1_000);
    for _ in 0..1_000 {
        let start = Instant::now();
        std::hint::black_box(index.lookup(std::hint::black_box(&name)));
        lookup_samples.push(start.elapsed());
    }
    let lookup_elapsed = lookup_start.elapsed();
    let lookup_p50 = percentile(&mut lookup_samples.clone(), 0.50);
    let lookup_p95 = percentile(&mut lookup_samples, 0.95);

    let mut runtime = ApplicationRuntime::with_defaults();
    let mut edit_source = String::from("const sample = 1;\n");
    while edit_source.len() < 1_024 {
        edit_source.push_str("// pad\n");
    }
    edit_source.truncate(1_024);
    let digit = edit_source
        .find('1')
        .ok_or_else(|| "edit digit missing".to_owned())?;
    let opened = runtime
        .open(Language::JavaScript, edit_source)
        .map_err(|error| error.to_string())?;
    let edit_start = Instant::now();
    let mut edit_samples = Vec::with_capacity(100);
    let mut revision = opened.revision;
    for iteration in 0..100 {
        let replacement = if iteration % 2 == 0 { "2" } else { "1" };
        let start = Instant::now();
        let snapshot = runtime
            .apply_edit(
                opened.document_id,
                revision,
                Edit::new(digit as u32, digit as u32 + 1, replacement),
            )
            .map_err(|error| error.to_string())?;
        edit_samples.push(start.elapsed());
        revision = snapshot.revision;
    }
    let edit_elapsed = edit_start.elapsed();
    let edit_p50 = percentile(&mut edit_samples.clone(), 0.50);
    let edit_p95 = percentile(&mut edit_samples, 0.95);
    let runtime_stats = runtime.stats();
    runtime
        .close(opened.document_id, revision)
        .map_err(|error| error.to_string())?;

    println!(
        "m14_index files={} source_bytes={} declarations={} retained_logical_bytes={} cold_index_ns={}",
        stats.indexed_files,
        source_bytes,
        stats.declarations,
        stats.retained_logical_bytes,
        index_elapsed.as_nanos()
    );
    println!(
        "m14_lookup name_bytes={} iterations=1000 total_ns={} p50_ns={} p95_ns={} result_cap={}",
        name.len(),
        lookup_elapsed.as_nanos(),
        lookup_p50.as_nanos(),
        lookup_p95.as_nanos(),
        lookup.candidates.len()
    );
    println!(
        "m14_edit source_bytes=1024 iterations=100 total_ns={} p50_ns={} p95_ns={} open_documents={} live_source_bytes={}",
        edit_elapsed.as_nanos(),
        edit_p50.as_nanos(),
        edit_p95.as_nanos(),
        runtime_stats.open_documents,
        runtime_stats.live_source_bytes
    );
    println!(
        "m14_context path_bytes={} excerpt_bytes={} scope_frames={} source_not_owned_by_index=true",
        candidate.path.as_str().len(),
        context.signature_excerpt.len(),
        context.enclosing_scopes.len()
    );
    Ok(())
}
