//! Gate E Core timing preflight on an explicit valid/incremental manifest.
//!
//! Measures full-syntax parse and incremental edit latency for the Core
//! frontends using the same files and edit sequences as the pinned Tree-sitter
//! baseline. Emits development preflight receipts only; formal Gate E remains
//! NOT_MEASURED until method/corpus freeze and full dimension coverage.

use std::collections::BTreeMap;
use std::hint::black_box;
use std::time::Instant;

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::query::{Pattern, SyntaxQuery, query};
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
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

fn char_to_byte(source: &str, char_offset: usize) -> Option<usize> {
    if char_offset == 0 {
        return Some(0);
    }
    source
        .char_indices()
        .nth(char_offset)
        .map(|(byte, _)| byte)
        .or_else(|| (source.chars().count() == char_offset).then_some(source.len()))
}

fn percentile(sorted: &[f64], fraction: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let index = (((sorted.len() - 1) as f64) * fraction).ceil() as usize;
    sorted[index]
}

fn fnv1a_digest(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn identifier_query_items(
    source: &str,
    tree: &code_outline::engine::tree::CoreTree,
    query_syntax: &SyntaxQuery,
) -> (usize, String) {
    let mut spans: Vec<(u32, u32)> = query(tree, query_syntax)
        .into_iter()
        .filter(|capture| capture.name == "id")
        .map(|capture| (capture.span.start, capture.span.end))
        .collect();
    spans.sort_unstable();
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for (start, end) in &spans {
        hash = fnv1a_digest(hash, &start.to_le_bytes());
        hash = fnv1a_digest(hash, &end.to_le_bytes());
        if let Some(text) = source.get(*start as usize..*end as usize) {
            hash = fnv1a_digest(hash, text.as_bytes());
        }
    }
    (spans.len(), format!("{hash:016x}"))
}

fn timing_summary(samples_ns: &mut [f64]) -> Value {
    samples_ns.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let total_us: f64 = samples_ns.iter().sum::<f64>() / 1000.0;
    json!({
        "samples": samples_ns.len(),
        "total_us": total_us,
        "p50_us": percentile(samples_ns, 0.50) / 1000.0,
        "p95_us": percentile(samples_ns, 0.95) / 1000.0,
    })
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 || args.len() > 4 {
        return Err(
            "usage: gate_e_core_probe <valid-manifest.json> <incremental-manifest.json> <out.json> [iterations]"
                .to_owned(),
        );
    }
    let valid_manifest_path = &args[0];
    let incremental_manifest_path = &args[1];
    let out_path = &args[2];
    let iterations: usize = if args.len() == 4 {
        args[3]
            .parse()
            .map_err(|_| "iterations must be a positive integer")?
    } else {
        5
    };
    if iterations == 0 {
        return Err("iterations must be a positive integer".to_owned());
    }

    let valid_manifest: Value = serde_json::from_str(
        &std::fs::read_to_string(valid_manifest_path).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    let valid_base = std::path::Path::new(valid_manifest_path)
        .parent()
        .ok_or("valid manifest parent missing")?
        .join("valid");
    let incremental_manifest: Value = serde_json::from_str(
        &std::fs::read_to_string(incremental_manifest_path).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let mut languages = BTreeMap::new();
    for (language, entry) in valid_manifest["languages"]
        .as_object()
        .ok_or("valid languages missing")?
    {
        let frontend =
            find(frontend_id(language)).ok_or_else(|| format!("missing frontend {language}"))?;
        let files = entry["files"].as_array().ok_or("files missing")?;
        let mut parse_ns = Vec::with_capacity(files.len() * iterations);
        let mut query_ns = Vec::with_capacity(files.len() * iterations);
        let query_syntax = SyntaxQuery::single(Pattern::any_node().with_capture("node"));
        let identifier_kind = frontend
            .spec()
            .node_kinds
            .iter()
            .find(|kind| kind.name == "identifier")
            .map(|kind| kind.id);
        let identifier_query =
            identifier_kind.map(|kind| SyntaxQuery::single(Pattern::node(kind).with_capture("id")));
        let mut identifier_files = Vec::with_capacity(files.len());
        let mut bytes = 0u64;
        for file in files {
            let relative = file["path"].as_str().ok_or("path missing")?;
            let path = valid_base.join(relative);
            let source = std::fs::read_to_string(&path)
                .map_err(|e| format!("read {}: {e}", path.display()))?;
            bytes += source.len() as u64;
            let warm = parse(
                frontend,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .map_err(|e| format!("warm parse {}: {e:?}", path.display()))?;
            black_box(warm);
            for _ in 0..iterations {
                let started = Instant::now();
                let result = parse(
                    frontend,
                    &source,
                    ParsePlan::FullSyntax,
                    ParseLimits::default(),
                )
                .map_err(|e| format!("parse {}: {e:?}", path.display()))?;
                let elapsed = started.elapsed().as_nanos() as f64;
                black_box(result);
                parse_ns.push(elapsed);
            }
            let parsed = parse(
                frontend,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .map_err(|e| format!("query parse {}: {e:?}", path.display()))?;
            if let Some(identifier_query) = identifier_query.as_ref() {
                let (count, digest) =
                    identifier_query_items(&source, &parsed.tree, identifier_query);
                identifier_files.push(json!({
                    "path": relative,
                    "identifier_count": count,
                    "identifier_digest": digest,
                }));
            }
            black_box(query(&parsed.tree, &query_syntax));
            for _ in 0..iterations {
                let started = Instant::now();
                let captures = query(&parsed.tree, &query_syntax);
                let elapsed = started.elapsed().as_nanos() as f64;
                black_box(captures);
                query_ns.push(elapsed);
            }
        }
        let full_parse = timing_summary(&mut parse_ns);
        let structural_query = timing_summary(&mut query_ns);

        let sequences = incremental_manifest["languages"][language]
            .as_array()
            .ok_or("incremental sequences missing")?;
        let mut edit_ns = Vec::with_capacity(sequences.len() * 5);
        let mut edits = 0u64;
        let mut fallbacks = 0u64;
        let mut fallback_reasons: BTreeMap<String, u64> = BTreeMap::new();
        let mut category_samples: BTreeMap<String, Vec<f64>> = BTreeMap::new();
        let mut category_fallbacks: BTreeMap<String, u64> = BTreeMap::new();
        let mut category_work: BTreeMap<String, [u64; 5]> = BTreeMap::new();
        for sequence in sequences {
            let relative = sequence["path"].as_str().ok_or("sequence path missing")?;
            let path = valid_base.join(relative);
            let source = std::fs::read_to_string(&path)
                .map_err(|e| format!("read {}: {e}", path.display()))?;
            let mut session = IncrementalSession::open(
                frontend,
                ParsePlan::FullSyntax,
                source.clone(),
                ParseLimits::default(),
            )
            .map_err(|e| format!("open session {}: {e:?}", path.display()))?;
            let mut current = source;
            for step in sequence["steps"].as_array().ok_or("steps missing")? {
                let start_char = step["start"].as_u64().ok_or("start")? as usize;
                let end_char = step["end"].as_u64().ok_or("end")? as usize;
                let replacement = step["replacement"].as_str().ok_or("replacement")?;
                let start = char_to_byte(&current, start_char)
                    .ok_or_else(|| format!("bad char start {start_char}"))?;
                let end = char_to_byte(&current, end_char)
                    .ok_or_else(|| format!("bad char end {end_char}"))?;
                let edit = Edit::new(start as u32, end as u32, replacement.to_owned());
                let next = edit
                    .apply(&current)
                    .map_err(|e| format!("edit apply: {e}"))?;
                let started = Instant::now();
                let result = session
                    .apply_edit(edit)
                    .map_err(|e| format!("incremental apply: {e:?}"))?;
                let elapsed = started.elapsed().as_nanos() as f64;
                let category = step["category"].as_str().unwrap_or("unknown").to_owned();
                let fallback = result.work.incremental_fallbacks > 0;
                if fallback {
                    fallbacks += 1;
                    *category_fallbacks.entry(category.clone()).or_default() += 1;
                    let reason = session
                        .last_fallback_reason()
                        .unwrap_or("unclassified_fallback")
                        .to_owned();
                    *fallback_reasons.entry(reason).or_default() += 1;
                }
                let work = &mut category_work.entry(category.clone()).or_default();
                work[0] = work[0].saturating_add(result.work.bytes_lexed);
                work[1] = work[1].saturating_add(result.work.bytes_reparsed);
                work[2] = work[2].saturating_add(result.work.reused_bytes);
                work[3] = work[3].saturating_add(result.work.reused_tokens);
                work[4] = work[4].saturating_add(result.work.reparsed_tokens);
                category_samples.entry(category).or_default().push(elapsed);
                edits += 1;
                edit_ns.push(elapsed);
                black_box(result);
                current = next;
            }
        }
        let incremental = timing_summary(&mut edit_ns);
        let mut categories = BTreeMap::new();
        for (category, mut samples) in category_samples {
            let summary = timing_summary(&mut samples);
            let work = category_work.remove(&category).unwrap_or([0; 5]);
            categories.insert(
                category.clone(),
                json!({
                    "samples": summary["samples"],
                    "total_us": summary["total_us"],
                    "p50_us": summary["p50_us"],
                    "p95_us": summary["p95_us"],
                    "fallbacks": category_fallbacks.get(&category).copied().unwrap_or(0),
                    "bytes_lexed": work[0],
                    "bytes_reparsed": work[1],
                    "reused_bytes": work[2],
                    "reused_tokens": work[3],
                    "reparsed_tokens": work[4],
                }),
            );
        }
        languages.insert(
            language.clone(),
            json!({
                "full_parse": full_parse,
                "structural_query": structural_query,
                "identifier_query": {
                    "supported": identifier_query.is_some(),
                    "files": identifier_files,
                },
                "incremental": {
                    "sequences": sequences.len(),
                    "edits": edits,
                    "fallbacks": fallbacks,
                    "fallback_reasons": fallback_reasons,
                    "categories": categories,
                    "timing": incremental,
                },
                "source_bytes": bytes,
                "files": files.len(),
            }),
        );
    }
    let report = json!({
        "mode": "gate_e_core_preflight",
        "valid_manifest": valid_manifest_path,
        "incremental_manifest": incremental_manifest_path,
        "iterations": iterations,
        "languages": languages,
    });
    std::fs::write(out_path, serde_json::to_string_pretty(&report).unwrap())
        .map_err(|e| e.to_string())?;
    println!("{out_path}");
    Ok(())
}
