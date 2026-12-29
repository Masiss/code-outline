//! Exposed/local Gate C L2 and Gate D clean-check preflight probe.
//!
//! Reads an explicitly supplied valid manifest directory (development/exposed
//! split only) and emits declaration facts plus single-file check preflight
//! aggregates. It never materializes or reads formal-reserve manifests.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use code_outline::Language;
use code_outline::application::{CheckLimits, relationship_snapshot, source_outline_artifact};
use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::facts::{
    DeclarationFact, DeclarationFactKind, declaration_facts_from_recovered_tree,
    declaration_facts_from_tree,
};
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::registry::find;
use serde_json::{Value, json};

fn language_for(name: &str) -> Option<Language> {
    Some(match name {
        "c" => Language::C,
        "cpp" => Language::Cpp,
        "csharp" => Language::CSharp,
        "go" => Language::Go,
        "java" => Language::Java,
        "javascript" => Language::JavaScript,
        "python" => Language::Python,
        "rust" => Language::Rust,
        "svelte" => Language::Svelte,
        "typescript" => Language::TypeScript,
        "vue" => Language::Vue,
        _ => return None,
    })
}

fn frontend_id(language: &str) -> &'static str {
    match language {
        "c" => "c-generated",
        "cpp" => "cpp-generated",
        "csharp" => "csharp-generated",
        "go" => "go-generated",
        "java" => "java-generated",
        "javascript" => "javascript",
        "python" => "python",
        "rust" => "rust-generated",
        "svelte" => "svelte",
        "typescript" => "typescript",
        "vue" => "vue",
        _ => "unknown",
    }
}

fn status_name(status: ParseStatus) -> &'static str {
    match status {
        ParseStatus::Complete => "complete",
        ParseStatus::Recovered => "recovered",
        ParseStatus::Partial(_) => "partial",
        ParseStatus::Cancelled => "cancelled",
        ParseStatus::Unsupported(_) => "unsupported",
        ParseStatus::ResourceExceeded(_) => "resource_exceeded",
    }
}

fn fact_kind(kind: DeclarationFactKind) -> &'static str {
    match kind {
        DeclarationFactKind::Function => "function",
        DeclarationFactKind::Class => "class",
        DeclarationFactKind::Interface => "interface",
        DeclarationFactKind::Enum => "enum",
        DeclarationFactKind::Module => "module",
        DeclarationFactKind::Value => "value",
        DeclarationFactKind::Alias => "alias",
    }
}

fn declaration_json(fact: &DeclarationFact, source: &str) -> Value {
    let name = source.get(fact.name.start as usize..fact.name.end as usize);
    json!({
        "kind": fact_kind(fact.kind),
        "name": name,
        "range": {"start": fact.range.start, "end": fact.range.end},
        "name_range": {"start": fact.name.start, "end": fact.name.end},
        "parent": fact.parent,
    })
}

fn percentile_us(values: &mut [u64], percentile: f64) -> u64 {
    if values.is_empty() {
        return 0;
    }
    values.sort_unstable();
    let index = ((values.len() - 1) as f64 * percentile).ceil() as usize;
    values[index]
}

fn elapsed_us(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        return Err("usage: gate_preflight_probe <valid-manifest.json> <out.json>".to_owned());
    }
    let manifest_path = &args[0];
    let out_path = &args[1];
    let manifest: Value = serde_json::from_str(
        &std::fs::read_to_string(manifest_path).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let base = std::path::Path::new(manifest_path)
        .parent()
        .ok_or("manifest parent missing")?;
    let mut languages = BTreeMap::new();

    for (language_name, entry) in manifest["languages"]
        .as_object()
        .ok_or("languages missing")?
    {
        let language = language_for(language_name)
            .ok_or_else(|| format!("unknown language {language_name}"))?;
        let frontend = find(frontend_id(language_name))
            .ok_or_else(|| format!("missing frontend for {language_name}"))?;
        let files = entry["files"].as_array().ok_or("files missing")?;
        let mut file_reports = Vec::with_capacity(files.len());
        let mut parse_times = Vec::with_capacity(files.len());
        let mut snapshot_times = Vec::with_capacity(files.len());
        let mut check_times = Vec::with_capacity(files.len());
        let mut check_only_times = Vec::with_capacity(files.len());
        let mut certain_findings = 0u64;
        let mut uncertain_findings = 0u64;
        let mut files_with_certain = 0u64;
        let mut coverage_uncertain_files = 0u64;
        let mut check_errors = 0u64;
        let mut finding_kinds = BTreeMap::<String, u64>::new();
        let mut declaration_count = 0u64;
        let mut clean_parse = 0u64;

        for file in files {
            let relative = file["path"].as_str().ok_or("path missing")?;
            let path = base.join("valid").join(relative);
            let source = std::fs::read_to_string(&path)
                .map_err(|error| format!("read {}: {error}", path.display()))?;
            let started = Instant::now();
            let parsed = parse(
                frontend,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .map_err(|error| format!("parse {}: {error:?}", path.display()))?;
            parse_times.push(elapsed_us(started.elapsed()));
            let status = status_name(parsed.status);
            if parsed.status == ParseStatus::Complete && parsed.diagnostics.is_empty() {
                clean_parse += 1;
            }
            let facts = declaration_facts_from_tree(frontend, &source, &parsed.tree)
                .or_else(|| {
                    Some(declaration_facts_from_recovered_tree(
                        frontend,
                        &source,
                        &parsed.tree,
                    ))
                })
                .unwrap_or_default();
            declaration_count += facts.len() as u64;
            let declarations: Vec<Value> = facts
                .iter()
                .map(|fact| declaration_json(fact, &source))
                .collect();

            let started = Instant::now();
            let mut check_findings = Vec::new();
            let mut check_coverage_uncertain = false;
            let mut check_truncated = false;
            match source_outline_artifact(language, &source) {
                Ok(artifact) => {
                    let snapshot = relationship_snapshot(
                        &source,
                        language,
                        artifact.as_ref(),
                        code_outline::application::RelationshipLimits::default(),
                    );
                    let snapshot_elapsed = elapsed_us(started.elapsed());
                    snapshot_times.push(snapshot_elapsed);
                    let started_check = Instant::now();
                    let report = code_outline::application::check_file(
                        relative,
                        language,
                        &snapshot,
                        &[],
                        CheckLimits::default(),
                    );
                    let check_only_elapsed = elapsed_us(started_check.elapsed());
                    check_only_times.push(check_only_elapsed);
                    check_times.push(elapsed_us(started.elapsed()));
                    check_coverage_uncertain = report.coverage_uncertain;
                    check_truncated = report.truncated;
                    if report.coverage_uncertain {
                        coverage_uncertain_files += 1;
                    }
                    let mut file_certain = 0u64;
                    for finding in &report.findings {
                        if finding.uncertain {
                            uncertain_findings += 1;
                        } else {
                            certain_findings += 1;
                            file_certain += 1;
                        }
                        let kind = format!("{:?}", finding.kind);
                        *finding_kinds.entry(kind.clone()).or_default() += 1;
                        check_findings.push(json!({
                            "kind": kind,
                            "name": finding.name,
                            "range": {
                                "start": finding.range.start,
                                "end": finding.range.end,
                            },
                            "uncertain": finding.uncertain,
                            "related_path": finding.related_path,
                            "related_range": finding.related_range.map(|range| json!({
                                "start": range.start,
                                "end": range.end,
                            })),
                        }));
                    }
                    if file_certain > 0 {
                        files_with_certain += 1;
                    }
                }
                Err(_) => {
                    check_errors += 1;
                }
            }

            file_reports.push(json!({
                "path": relative,
                "status": status,
                "diagnostics": parsed.diagnostics.len(),
                "opaque": parsed.opaque_regions.len(),
                "declarations": declarations,
                "findings": check_findings,
                "check_coverage_uncertain": check_coverage_uncertain,
                "check_truncated": check_truncated,
            }));
        }
        let parse_p50 = percentile_us(&mut parse_times, 0.50);
        let parse_p95 = percentile_us(&mut parse_times, 0.95);
        let snapshot_p50 = percentile_us(&mut snapshot_times, 0.50);
        let snapshot_p95 = percentile_us(&mut snapshot_times, 0.95);
        let check_p50 = percentile_us(&mut check_times, 0.50);
        let check_p95 = percentile_us(&mut check_times, 0.95);
        let check_only_p50 = percentile_us(&mut check_only_times, 0.50);
        let check_only_p95 = percentile_us(&mut check_only_times, 0.95);
        languages.insert(
            language_name.clone(),
            json!({
                "files": file_reports,
                "summary": {
                    "files": files.len(),
                    "clean_parse": clean_parse,
                    "declarations": declaration_count,
                    "parse_us": {
                        "p50": parse_p50,
                        "p95": parse_p95,
                    },
                    "checks": {
                        "files": check_times.len(),
                        "errors": check_errors,
                        "certain_findings": certain_findings,
                        "uncertain_findings": uncertain_findings,
                        "files_with_certain_findings": files_with_certain,
                        "coverage_uncertain_files": coverage_uncertain_files,
                        "kinds": finding_kinds,
                        "snapshot_us": {
                            "p50": snapshot_p50,
                            "p95": snapshot_p95,
                        },
                        "check_only_us": {
                            "p50": check_only_p50,
                            "p95": check_only_p95,
                        },
                        "check_us": {
                            "p50": check_p50,
                            "p95": check_p95,
                        }
                    }
                }
            }),
        );
    }
    let report = json!({
        "mode": "gate_c_l2_gate_d_clean_preflight",
        "manifest": manifest_path,
        "formal_status": "NOT_MEASURED",
        "languages": languages,
    });
    std::fs::write(out_path, serde_json::to_string_pretty(&report).unwrap())
        .map_err(|error| error.to_string())?;
    println!("{out_path}");
    Ok(())
}
