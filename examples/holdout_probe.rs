//! Qualification probe for materialized Wave 8 holdout B manifests.
use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::facts::{
    DeclarationFactKind, declaration_facts_from_recovered_tree, declaration_facts_from_tree,
};
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::mixed::{map_selected_span, parse_mixed};
use code_outline::engine::query::{Pattern, SyntaxQuery, query};
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use serde_json::{Value, json};
use std::collections::BTreeMap;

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

fn text_preview(source: &str, start: usize, end: usize) -> String {
    let snippet = source.get(start..end).unwrap_or("");
    let mut preview: String = snippet.chars().take(80).collect();
    if snippet.chars().count() > 80 {
        preview.push('…');
    }
    preview
}

fn fact_role(kind: DeclarationFactKind) -> &'static str {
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

fn declaration_inventory(
    frontend: &'static dyn code_outline::engine::frontend::Frontend,
    source: &str,
    tree: &code_outline::engine::tree::CoreTree,
) -> Vec<Value> {
    declaration_facts_from_recovered_tree(frontend, source, tree)
        .into_iter()
        .map(|fact| {
            let name = source
                .get(fact.name.start as usize..fact.name.end as usize)
                .filter(|text| !text.is_empty());
            json!({
                "role": fact_role(fact.kind),
                "start": fact.range.start,
                "end": fact.range.end,
                "name": name,
                "name_start": fact.name.start,
                "name_end": fact.name.end,
            })
        })
        .collect()
}

fn embedded_declaration_inventory(
    source: &str,
    mixed: &code_outline::engine::mixed::MixedDocument,
) -> Vec<Value> {
    let mut out = Vec::new();
    for embedded in &mixed.regions {
        let Some(region) = &embedded.result else {
            continue;
        };
        let Some(language_id) = embedded.region.language_id else {
            continue;
        };
        let Some(embedded_frontend) = find(language_id) else {
            continue;
        };
        let start = embedded.region.content_span.start as usize;
        let end = embedded.region.content_span.end as usize;
        let Some(selected) = source.get(start..end) else {
            continue;
        };
        for fact in declaration_facts_from_recovered_tree(embedded_frontend, selected, &region.tree)
        {
            let Some(range) = map_selected_span(&region.source_map, fact.range) else {
                continue;
            };
            let Some(name_span) = map_selected_span(&region.source_map, fact.name) else {
                continue;
            };
            let name = selected
                .get(fact.name.start as usize..fact.name.end as usize)
                .filter(|text| !text.is_empty());
            out.push(json!({
                "role": fact_role(fact.kind),
                "start": range.start,
                "end": range.end,
                "name": name,
                "name_start": name_span.start,
                "name_end": name_span.end,
            }));
        }
    }
    out
}

fn probe_valid(manifest_path: &str, out_path: &str) -> Result<(), String> {
    let manifest: Value =
        serde_json::from_str(&std::fs::read_to_string(manifest_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let base = std::path::Path::new(manifest_path)
        .parent()
        .ok_or("manifest parent missing")?;
    let mut languages = BTreeMap::new();
    for (language, entry) in manifest["languages"]
        .as_object()
        .ok_or("languages missing")?
    {
        let id = frontend_id(language);
        let frontend = find(id).ok_or_else(|| format!("frontend {id} missing"))?;
        let files = entry["files"].as_array().ok_or("files missing")?;
        let mut complete_clean = 0u64;
        let mut complete_any = 0u64;
        let mut recovered = 0u64;
        let mut partial = 0u64;
        let mut other = 0u64;
        let mut lossless = 0u64;
        let mut schema = 0u64;
        let mut opaque_files = 0u64;
        let mut failures = Vec::new();
        let mut clean_paths = Vec::new();
        for file in files {
            let rel = file["path"].as_str().ok_or("path missing")?;
            let path = base.join("valid").join(rel);
            let source = std::fs::read_to_string(&path)
                .map_err(|e| format!("read {}: {e}", path.display()))?;
            let mut result = parse(
                frontend,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .map_err(|e| format!("parse {}: {e:?}", path.display()))?;
            let mut mixed_unqualified = false;
            if matches!(language.as_str(), "vue" | "svelte") {
                let mixed = parse_mixed(
                    frontend,
                    &source,
                    ParsePlan::FullSyntax,
                    ParseLimits::default(),
                )
                .map_err(|e| format!("mixed {}: {e:?}", path.display()))?;
                for embedded in &mixed.regions {
                    if embedded.unsupported.is_some() {
                        mixed_unqualified = true;
                    }
                    if let Some(region) = &embedded.result
                        && (region.status != ParseStatus::Complete
                            || !region.diagnostics.is_empty())
                        && result.status == ParseStatus::Complete
                    {
                        result.status = ParseStatus::Recovered;
                    }
                }
            }
            let clean = result.status == ParseStatus::Complete
                && result.diagnostics.is_empty()
                && result.opaque_regions.is_empty()
                && !mixed_unqualified;
            if clean {
                complete_clean += 1;
                clean_paths.push(rel);
            }
            if result.status == ParseStatus::Complete {
                complete_any += 1;
            }
            match result.status {
                ParseStatus::Complete => {}
                ParseStatus::Recovered => recovered += 1,
                ParseStatus::Partial(_) => partial += 1,
                _ => other += 1,
            }
            if !result.opaque_regions.is_empty() || mixed_unqualified {
                opaque_files += 1;
            }
            let l = result.tree.validate_lossless(&source).is_ok();
            let s = result.tree.validate_schema(frontend.spec()).is_ok();
            if l {
                lossless += 1;
            }
            if s {
                schema += 1;
            }
            if !clean && failures.len() < 100 {
                let first_diag = result.diagnostics.first().map(|d| {
                    let start = d.span.start as usize;
                    let end = (d.span.end as usize).min(source.len());
                    json!({
                        "kind": format!("{:?}", d.kind),
                        "start": d.span.start,
                        "end": d.span.end,
                        "text_preview": text_preview(&source, start, end),
                    })
                });
                failures.push(json!({
                    "path": rel,
                    "status": status_name(result.status),
                    "diagnostics": result.diagnostics.len(),
                    "opaque": result.opaque_regions.len(),
                    "first_diag": first_diag,
                }));
            }
        }
        let total = files.len() as u64;
        languages.insert(
            language.clone(),
            json!({
                "total": total,
                "complete_clean": complete_clean,
                "complete_any": complete_any,
                "recovered": recovered,
                "partial": partial,
                "other": other,
                "opaque_files": opaque_files,
                "lossless": lossless,
                "schema": schema,
                "coverage_ratio": if total == 0 { 0.0 } else { complete_clean as f64 / total as f64 },
                "clean_paths": clean_paths,
                "failures": failures,
            }),
        );
    }
    let report = json!({"mode":"valid","manifest":manifest_path,"languages":languages});
    std::fs::write(out_path, serde_json::to_string_pretty(&report).unwrap())
        .map_err(|e| e.to_string())?;
    println!("{out_path}");
    Ok(())
}

fn probe_malformed(manifest_path: &str, out_path: &str) -> Result<(), String> {
    let manifest: Value =
        serde_json::from_str(&std::fs::read_to_string(manifest_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let base = std::path::Path::new(manifest_path)
        .parent()
        .ok_or("parent missing")?;
    let mut languages = BTreeMap::new();
    for (language, entries) in manifest["languages"]
        .as_object()
        .ok_or("languages missing")?
    {
        let id = frontend_id(language);
        let frontend = find(id).ok_or_else(|| format!("frontend {id} missing"))?;
        let entries = entries.as_array().ok_or("entries missing")?;
        let mut detected = 0u64;
        let mut complete_clean = 0u64;
        let mut lossless = 0u64;
        let mut schema = 0u64;
        let mut failures = Vec::new();
        let mut cases = Vec::new();
        for entry in entries {
            let rel = entry["path"].as_str().ok_or("path missing")?;
            let path = base.join(rel);
            let source = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
            let result = parse(
                frontend,
                &source,
                ParsePlan::FullSyntax,
                ParseLimits::default(),
            )
            .map_err(|e| format!("parse {}: {e:?}", path.display()))?;
            let mut embedded_detected = false;
            let mut embedded_diagnostics = Vec::new();
            let mut embedded_declarations = Vec::new();
            if matches!(language.as_str(), "vue" | "svelte") {
                let mixed = parse_mixed(
                    frontend,
                    &source,
                    ParsePlan::FullSyntax,
                    ParseLimits::default(),
                )
                .map_err(|e| format!("mixed {}: {e:?}", path.display()))?;
                embedded_declarations = embedded_declaration_inventory(&source, &mixed);
                for embedded in &mixed.regions {
                    if embedded.unsupported.is_some()
                        || embedded.result.as_ref().is_some_and(|region| {
                            region.status != ParseStatus::Complete || !region.diagnostics.is_empty()
                        })
                    {
                        embedded_detected = true;
                    }
                    if let Some(region) = &embedded.result {
                        for diagnostic in &region.diagnostics {
                            if let Some(mapped) =
                                map_selected_span(&region.source_map, diagnostic.span)
                            {
                                embedded_diagnostics.push((mapped, diagnostic.kind));
                            }
                        }
                    }
                }
            }
            let is_detected = result.status != ParseStatus::Complete
                || !result.diagnostics.is_empty()
                || embedded_detected;
            if is_detected {
                detected += 1;
            } else {
                complete_clean += 1;
                if failures.len() < 100 {
                    failures.push(json!({"path": rel, "group": entry["group"]}));
                }
            }
            let mut diagnostics: Vec<Value> = result
                .diagnostics
                .iter()
                .map(|diagnostic| {
                    json!({
                        "kind": format!("{:?}", diagnostic.kind),
                        "start": diagnostic.span.start,
                        "end": diagnostic.span.end,
                    })
                })
                .collect();
            diagnostics.extend(embedded_diagnostics.into_iter().map(|(span, kind)| {
                json!({
                    "kind": format!("{:?}", kind),
                    "start": span.start,
                    "end": span.end,
                })
            }));
            let declarations = if matches!(language.as_str(), "vue" | "svelte") {
                embedded_declarations
            } else {
                declaration_inventory(frontend, &source, &result.tree)
            };
            cases.push(json!({
                "path": rel,
                "group": entry["group"],
                "detected": is_detected,
                "status": status_name(result.status),
                "diagnostics": diagnostics,
                "declarations": declarations,
            }));
            if result.tree.validate_lossless(&source).is_ok() {
                lossless += 1;
            }
            if result.tree.validate_schema(frontend.spec()).is_ok() {
                schema += 1;
            }
        }
        let total = entries.len() as u64;
        languages.insert(
            language.clone(),
            json!({
                "total": total,
                "detected": detected,
                "missed_clean_complete": complete_clean,
                "detection_ratio": if total == 0 { 0.0 } else { detected as f64 / total as f64 },
                "lossless": lossless,
                "schema": schema,
                "misses": failures,
                "cases": cases,
            }),
        );
    }
    let report = json!({"mode":"malformed","manifest":manifest_path,"languages":languages});
    std::fs::write(out_path, serde_json::to_string_pretty(&report).unwrap())
        .map_err(|e| e.to_string())?;
    println!("{out_path}");
    Ok(())
}

fn probe_incremental(
    manifest_path: &str,
    valid_manifest_path: &str,
    out_path: &str,
) -> Result<(), String> {
    let manifest: Value =
        serde_json::from_str(&std::fs::read_to_string(manifest_path).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let base = std::path::Path::new(valid_manifest_path)
        .parent()
        .ok_or("parent missing")?;
    let mut languages = BTreeMap::new();
    for (language, sequences) in manifest["languages"]
        .as_object()
        .ok_or("languages missing")?
    {
        let id = frontend_id(language);
        let frontend = find(id).ok_or_else(|| format!("frontend {id} missing"))?;
        let sequences = sequences.as_array().ok_or("sequences missing")?;
        let mut edits = 0u64;
        let mut matched = 0u64;
        let mut failures = Vec::new();
        let mut fallbacks = 0u64;
        let mut lossless_ok = 0u64;
        let mut schema_ok = 0u64;
        let mut token_inventory_ok = 0u64;
        let mut changed_ranges_ok = 0u64;
        let query_syntax = SyntaxQuery::single(Pattern::any_node().with_capture("node"));
        for seq in sequences {
            let rel = seq["path"].as_str().ok_or("sequence path missing")?;
            let source_path = base.join("valid").join(rel);
            let source = std::fs::read_to_string(&source_path).map_err(|e| e.to_string())?;
            let mut session = IncrementalSession::open(
                frontend,
                ParsePlan::FullSyntax,
                source.clone(),
                ParseLimits::default(),
            )
            .map_err(|e| format!("open {}: {e:?}", source_path.display()))?;
            let mut current = source;
            for (step_index, step) in seq["steps"]
                .as_array()
                .ok_or("steps missing")?
                .iter()
                .enumerate()
            {
                let old_tree = session.tree().clone();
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
                let result = session
                    .apply_edit(edit)
                    .map_err(|e| format!("incremental apply: {e:?}"))?;
                let fresh = parse(
                    frontend,
                    &next,
                    ParsePlan::FullSyntax,
                    ParseLimits::default(),
                )
                .map_err(|e| format!("fresh parse: {e:?}"))?;
                let fresh_tokens = frontend.tokenize(&next).tokens;
                edits += 1;
                if result.work.incremental_fallbacks > 0 {
                    fallbacks += 1;
                }
                let status_eq = result.status == fresh.status;
                let diag_eq = result.diagnostics == fresh.diagnostics;
                let tree_eq = result.tree.structural_dump() == fresh.tree.structural_dump();
                let token_inventory_eq = session.lexed_tokens() == fresh_tokens.as_slice();
                let opaque_eq = result.opaque_regions == fresh.opaque_regions;
                let map_eq = result.source_map == fresh.source_map;
                let incremental_changed_ranges = old_tree.changed_ranges(&result.tree);
                let fresh_changed_ranges = old_tree.changed_ranges(&fresh.tree);
                let changed_ranges_eq = incremental_changed_ranges == fresh_changed_ranges;
                let query_eq = session.query(&query_syntax) == query(&fresh.tree, &query_syntax);
                let facts_eq = session.declaration_facts()
                    == declaration_facts_from_tree(frontend, &next, &fresh.tree);
                let equal = status_eq
                    && diag_eq
                    && tree_eq
                    && token_inventory_eq
                    && opaque_eq
                    && map_eq
                    && changed_ranges_eq
                    && query_eq
                    && facts_eq;
                if equal {
                    matched += 1;
                }
                if token_inventory_eq {
                    token_inventory_ok += 1;
                }
                if changed_ranges_eq {
                    changed_ranges_ok += 1;
                }
                if !equal && failures.len() < 100 {
                    failures.push(json!({
                        "sequence": seq["sequence"],
                        "step": step_index,
                        "category": step["category"],
                        "result_status": status_name(result.status),
                        "fresh_status": status_name(fresh.status),
                        "diag_eq": diag_eq,
                        "tree_eq": tree_eq,
                        "token_inventory_eq": token_inventory_eq,
                        "opaque_eq": opaque_eq,
                        "map_eq": map_eq,
                        "changed_ranges_eq": changed_ranges_eq,
                        "incremental_changed_ranges": incremental_changed_ranges.iter().map(|span| [span.start, span.end]).collect::<Vec<_>>(),
                        "fresh_changed_ranges": fresh_changed_ranges.iter().map(|span| [span.start, span.end]).collect::<Vec<_>>(),
                        "query_eq": query_eq,
                        "facts_eq": facts_eq,
                        "result_diags": result.diagnostics.len(),
                        "fresh_diags": fresh.diagnostics.len(),
                    }));
                }
                if result.tree.validate_lossless(&next).is_ok() {
                    lossless_ok += 1;
                }
                if result.tree.validate_schema(frontend.spec()).is_ok() {
                    schema_ok += 1;
                }
                current = next;
            }
        }
        languages.insert(
            language.clone(),
            json!({
                "sequences": sequences.len(),
                "edits": edits,
                "matched": matched,
                "fallbacks": fallbacks,
                "lossless_ok": lossless_ok,
                "schema_ok": schema_ok,
                "token_inventory_ok": token_inventory_ok,
                "changed_ranges_ok": changed_ranges_ok,
                "failure_count": failures.len(),
                "failures": failures,
            }),
        );
    }
    let report = json!({
        "mode": "incremental",
        "manifest": manifest_path,
        "valid_manifest": valid_manifest_path,
        "languages": languages,
    });
    std::fs::write(out_path, serde_json::to_string_pretty(&report).unwrap())
        .map_err(|e| e.to_string())?;
    println!("{out_path}");
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("valid") if args.len() == 3 => probe_valid(&args[1], &args[2]),
        Some("malformed") if args.len() == 3 => probe_malformed(&args[1], &args[2]),
        Some("incremental") if args.len() == 4 => {
            probe_incremental(&args[1], &args[2], &args[3])
        }
        _ => Err("usage: holdout_probe valid|malformed <manifest> <out> | incremental <manifest> <valid> <out>".to_owned()),
    };
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
