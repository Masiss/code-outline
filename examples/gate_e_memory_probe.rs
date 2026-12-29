//! Gate E peak-memory preflight for one language's full valid corpus.
//!
//! Parses all files for the requested language while retaining their Core
//! results, then reports process VmHWM delta from a warmed parser baseline.
//! Intended to be invoked once per language by `gate_e_memory.py` alongside
//! the pinned Tree-sitter memory harness.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::registry::find;
use serde_json::{Value, json};

fn frontend_id(language: &str) -> &'static str {
    match language {
        "javascript" => "javascript",
        "typescript" => "typescript",
        "python" => "python",
        "go" => "go-generated",
        "rust" => "rust-generated",
        "c" => "c-generated",
        "cpp" => "cpp-generated",
        "java" => "java-generated",
        "csharp" => "csharp-generated",
        "vue" => "vue",
        "svelte" => "svelte",
        other => panic!("unknown language {other}"),
    }
}

fn warm_source(language: &str) -> &'static str {
    match language {
        "javascript" => "const x = 1;\n",
        "typescript" => "const x: number = 1;\n",
        "python" => "x = 1\n",
        "go" => "package p\nfunc f() int { return 1 }\n",
        "rust" => "fn f() -> i32 { 1 }\n",
        "c" => "int f(void) { return 1; }\n",
        "cpp" => "int f() { return 1; }\n",
        "java" => "class C { int f() { return 1; } }\n",
        "csharp" => "class C { int F() { return 1; } }\n",
        "vue" => "<template><div>x</div></template>\n<script>const x = 1;</script>\n",
        "svelte" => "<div>x</div>\n<script>const x = 1;</script>\n",
        _ => "",
    }
}

fn hwm_kib() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            return rest.split_whitespace().next()?.parse().ok();
        }
    }
    None
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        return Err(
            "usage: gate_e_memory_probe <valid-manifest.json> <language> <out.json>".to_owned(),
        );
    }
    let manifest_path = &args[0];
    let language = &args[1];
    let out_path = &args[2];
    let manifest: Value = serde_json::from_str(
        &std::fs::read_to_string(manifest_path).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let files = manifest["languages"][language]
        .as_object()
        .and_then(|entry| entry.get("files"))
        .and_then(Value::as_array)
        .ok_or_else(|| format!("valid manifest missing files for {language}"))?;
    let base = std::path::Path::new(manifest_path)
        .parent()
        .ok_or("manifest parent missing")?
        .join("valid");
    let frontend =
        find(frontend_id(language)).ok_or_else(|| format!("missing frontend {language}"))?;

    let warm = parse(
        frontend,
        warm_source(language),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .map_err(|error| format!("warm parse {language}: {error:?}"))?;
    drop(warm);
    let baseline_hwm_kib = hwm_kib().ok_or("VmHWM unavailable")?;

    let mut retained = Vec::with_capacity(files.len());
    let mut bytes = 0u64;
    for entry in files {
        let relative = entry["path"].as_str().ok_or("path missing")?;
        let path = base.join(relative);
        let source = std::fs::read_to_string(&path)
            .map_err(|error| format!("read {}: {error}", path.display()))?;
        bytes += source.len() as u64;
        let parsed = parse(
            frontend,
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .map_err(|error| format!("parse {}: {error:?}", path.display()))?;
        retained.push(parsed);
    }
    let peak_hwm_kib = hwm_kib().ok_or("VmHWM unavailable")?;
    drop(retained);
    let report = json!({
        "language": language,
        "files": files.len(),
        "bytes": bytes,
        "baseline_hwm_kib": baseline_hwm_kib,
        "peak_hwm_kib": peak_hwm_kib,
        "peak_delta_kib": peak_hwm_kib.saturating_sub(baseline_hwm_kib),
        "retained_trees_workload": true,
    });
    std::fs::write(out_path, serde_json::to_string_pretty(&report).unwrap())
        .map_err(|error| error.to_string())?;
    println!("{out_path}");
    Ok(())
}
