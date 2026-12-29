//! Recovered-input, multi-file L3/L4 and memory-preflight probe.
//!
//! Complements `vertical_consistency_probe`: checks malformed/recovered
//! artifact parity across runtime open modes and API order, compares
//! RelationshipWorkspace vs RelationshipIndex/fresh-edit-history workflows for
//! procedural, generated and mixed frontends, records retained-memory stats
//! and process RSS/HWM, and reports Gate F registry preflight facts without
//! claiming unexecuted package-loader qualification.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use code_outline::application::{
    AppParseStatus, ApplicationRuntime, IndexLimits, RelationshipIndex, RelationshipLimits,
    RelationshipUpdateContext, RelationshipWorkspace, RuntimeLimits, SourceBackedWorkspaceIndex,
    VerifiedSource, WorkspaceSourceProvider, WorkspaceSourceStamp, relationship_delta,
    relationship_snapshot,
};
use code_outline::engine::registry::{FrontendRegistry, list_ids, validate_registry};
use code_outline::{Language, ParseResult, parse_outline};
use serde_json::{Value, json};

const RECOVERED: &[(Language, &str, &str)] = &[
    (
        Language::JavaScript,
        "javascript",
        "export function broken( {\n  return 1;\n",
    ),
    (
        Language::TypeScript,
        "typescript",
        "export function broken(x: number): Promise< {\n",
    ),
    (
        Language::Python,
        "python",
        "class Broken(:\n    def run(self):\n        return 1\n",
    ),
    (Language::C, "c-generated", "int broken( { return 1; }\n"),
    (
        Language::Cpp,
        "cpp-generated",
        "int broken( { return 1; }\n",
    ),
    (
        Language::Java,
        "java-generated",
        "public class Broken { public void run( { } }\n",
    ),
    (
        Language::CSharp,
        "csharp-generated",
        "public class Broken { public void Run( { } }\n",
    ),
    (Language::Go, "go-generated", "package p\nfunc broken( {\n"),
    (Language::Rust, "rust-generated", "pub fn broken( {\n"),
    (
        Language::Vue,
        "vue",
        "<template><div></template>\n<script>export function broken( {\n</script>\n",
    ),
    (
        Language::Svelte,
        "svelte",
        "<div><span></div>\n<script>export function broken( {\n</script>\n",
    ),
];

struct WorkflowCase {
    name: &'static str,
    producer_language: Language,
    producer_path: &'static str,
    before: &'static str,
    after: &'static str,
    consumer_language: Language,
    consumer_path: &'static str,
    consumer: &'static str,
}

const WORKFLOWS: &[WorkflowCase] = &[
    WorkflowCase {
        name: "javascript",
        producer_language: Language::JavaScript,
        producer_path: "src/producer.js",
        before: "export function helper(x) { return x + 1; }\n",
        after: "export function assist(x) { return x + 1; }\n",
        consumer_language: Language::JavaScript,
        consumer_path: "src/consumer.js",
        consumer: "import { helper } from './producer.js';\nexport function run() { return helper(1); }\n",
    },
    WorkflowCase {
        name: "rust-generated",
        producer_language: Language::Rust,
        producer_path: "src/producer.rs",
        before: "pub fn helper(x: i32) -> i32 { x + 1 }\n",
        after: "pub fn assist(x: i32) -> i32 { x + 1 }\n",
        consumer_language: Language::Rust,
        consumer_path: "src/consumer.rs",
        consumer: "use crate::producer::helper;\npub fn run() -> i32 { helper(1) }\n",
    },
    WorkflowCase {
        name: "svelte-mixed",
        producer_language: Language::Svelte,
        producer_path: "src/producer.svelte",
        before: "<script>\nexport function helper(x) { return x + 1; }\n</script>\n",
        after: "<script>\nexport function assist(x) { return x + 1; }\n</script>\n",
        consumer_language: Language::JavaScript,
        consumer_path: "src/consumer.js",
        consumer: "import { helper } from './producer.svelte';\nexport function run() { return helper(1); }\n",
    },
];

struct MemoryProvider {
    files: HashMap<String, String>,
}

impl WorkspaceSourceProvider for MemoryProvider {
    fn stamp(&self, relative_path: &str) -> Option<WorkspaceSourceStamp> {
        self.files
            .get(relative_path)
            .map(|source| WorkspaceSourceStamp {
                len: source.len() as u64,
                modified: None,
            })
    }

    fn read(&self, relative_path: &str) -> Option<String> {
        self.files.get(relative_path).cloned()
    }
}

fn status_label(status: AppParseStatus) -> &'static str {
    match status {
        AppParseStatus::Complete => "complete",
        AppParseStatus::Recovered => "recovered",
        AppParseStatus::Partial(_) => "partial",
        AppParseStatus::Cancelled => "cancelled",
        AppParseStatus::Unsupported(_) => "unsupported",
        AppParseStatus::OutlineOnly => "outline_only",
        AppParseStatus::ResourceExceeded(_) => "resource_exceeded",
    }
}

fn signature(parsed: &ParseResult, source: &str) -> Vec<String> {
    parsed
        .declarations
        .iter()
        .map(|declaration| {
            format!(
                "{:?}|{}|{}-{}|{}-{}|{:?}|{:?}|{}|{}",
                declaration.kind,
                declaration.name.text(source).unwrap_or("<invalid>"),
                declaration.range.start(),
                declaration.range.end(),
                declaration.name.start(),
                declaration.name.end(),
                declaration.parent_scope.map(|scope| scope.index()),
                declaration.own_scope.map(|scope| scope.index()),
                declaration.signature.text(source).unwrap_or("<invalid>"),
                declaration
                    .documentation
                    .map(|range| (range.start(), range.end()))
                    .map_or_else(
                        || "none".to_owned(),
                        |range| format!("{}-{}", range.0, range.1)
                    ),
            )
        })
        .collect()
}

fn signature_hash(signatures: &[String]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for signature in signatures {
        for byte in signature.bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        hash ^= 0xff;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn artifact_for(language: Language, source: &str) -> Result<Arc<ParseResult>, String> {
    let source = Arc::<str>::from(source);
    let mut runtime = ApplicationRuntime::with_defaults();
    let opened = runtime
        .open_shared(language, source)
        .map_err(|error| format!("artifact open {language:?}: {error:?}"))?;
    runtime
        .lower_outline_artifact(opened.document_id, opened.revision)
        .map_err(|error| format!("artifact lower {language:?}: {error:?}"))?
        .ok_or_else(|| format!("artifact missing for {language:?}"))
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct RecoveredObservation {
    status: &'static str,
    diagnostics: usize,
    opaque: usize,
    lower_before_present: bool,
    lower_after_present: bool,
    declarations: usize,
    signature_hash: u64,
    coverage_uncertain: bool,
    estimated_retained: usize,
}

fn observe_recovered(
    mode: &str,
    language: Language,
    source: &str,
    lower_first: bool,
) -> Result<RecoveredObservation, String> {
    let source_arc = Arc::<str>::from(source);
    let mut runtime = if mode == "full" {
        ApplicationRuntime::with_defaults()
    } else {
        ApplicationRuntime::diagnostics_only(RuntimeLimits::default())
    };
    let opened = match mode {
        "full" | "diag_plain" => runtime.open_shared(language, Arc::clone(&source_arc)),
        "diag_collect" => {
            runtime.open_shared_with_declaration_lowering(language, Arc::clone(&source_arc))
        }
        _ => return Err(format!("unknown runtime mode {mode}")),
    }
    .map_err(|error| format!("{mode} open {language:?}: {error:?}"))?;

    let lower_before = if lower_first {
        runtime
            .lower_outline_artifact(opened.document_id, opened.revision)
            .map_err(|error| format!("{mode} lower {language:?}: {error:?}"))?
    } else {
        None
    };
    let declarations = runtime
        .declarations(opened.document_id, opened.revision)
        .map_err(|error| format!("{mode} declarations {language:?}: {error:?}"))?;
    let lower_after = runtime
        .lower_outline_artifact(opened.document_id, opened.revision)
        .map_err(|error| format!("{mode} lower-after {language:?}: {error:?}"))?;
    let cached = runtime
        .cached_outline_artifact(opened.document_id, opened.revision)
        .map_err(|error| format!("{mode} cached {language:?}: {error:?}"))?;
    let artifact = cached.as_deref().or(lower_after.as_deref());
    let artifact_signature = artifact
        .map(|artifact| signature(artifact, source))
        .unwrap_or_default();
    let coverage = artifact.is_some_and(ParseResult::is_coverage_uncertain);
    let stats = runtime.stats();
    Ok(RecoveredObservation {
        status: status_label(opened.status),
        diagnostics: opened.diagnostics.len(),
        opaque: opened.opaque_regions.len(),
        lower_before_present: lower_before.is_some(),
        lower_after_present: lower_after.is_some(),
        declarations: declarations.len(),
        signature_hash: signature_hash(&artifact_signature),
        coverage_uncertain: coverage,
        estimated_retained: stats.estimated_retained_bytes,
    })
}

fn parse_status_field(status: &str, wanted: &str) -> Option<u64> {
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix(wanted) {
            let kb = rest.split_whitespace().next()?.parse::<u64>().ok()?;
            return kb.checked_mul(1024);
        }
    }
    None
}

fn memory_snapshot() -> Value {
    let status = std::fs::read_to_string("/proc/self/status").ok();
    let rss = status
        .as_deref()
        .and_then(|status| parse_status_field(status, "VmRSS:"));
    let hwm = status
        .as_deref()
        .and_then(|status| parse_status_field(status, "VmHWM:"));
    json!({
        "rss_bytes": rss,
        "hwm_bytes": hwm,
    })
}

fn use_artifact_workflow(case: &WorkflowCase) -> Result<(Value, Vec<String>), String> {
    let mut mismatches = Vec::new();
    let before_artifact = artifact_for(case.producer_language, case.before)?;
    let after_artifact = artifact_for(case.producer_language, case.after)?;
    let consumer_artifact = artifact_for(case.consumer_language, case.consumer)?;

    let fresh_delta = relationship_delta(
        case.before,
        before_artifact.as_ref(),
        case.after,
        after_artifact.as_ref(),
        case.producer_language,
        RelationshipLimits::default(),
    );
    let start = Instant::now();
    let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    workspace
        .upsert_parsed_verified(
            case.producer_path,
            case.producer_language,
            1,
            VerifiedSource::new(case.before),
            before_artifact.as_ref(),
        )
        .map_err(|error| format!("workspace producer before {}: {error:?}", case.name))?;
    workspace
        .upsert_parsed_verified(
            case.consumer_path,
            case.consumer_language,
            1,
            VerifiedSource::new(case.consumer),
            consumer_artifact.as_ref(),
        )
        .map_err(|error| format!("workspace consumer {}: {error:?}", case.name))?;
    let workspace_update = workspace
        .upsert_parsed_verified(
            case.producer_path,
            case.producer_language,
            2,
            VerifiedSource::new(case.after),
            after_artifact.as_ref(),
        )
        .map_err(|error| format!("workspace producer after {}: {error:?}", case.name))?;
    let workspace_us = u64::try_from(start.elapsed().as_micros()).unwrap_or(u64::MAX);

    let mut fresh_workspace = RelationshipWorkspace::new(RelationshipLimits::default());
    fresh_workspace
        .upsert_parsed_verified(
            case.producer_path,
            case.producer_language,
            2,
            VerifiedSource::new(case.after),
            after_artifact.as_ref(),
        )
        .map_err(|error| format!("fresh workspace producer {}: {error:?}", case.name))?;
    fresh_workspace
        .upsert_parsed_verified(
            case.consumer_path,
            case.consumer_language,
            1,
            VerifiedSource::new(case.consumer),
            consumer_artifact.as_ref(),
        )
        .map_err(|error| format!("fresh workspace consumer {}: {error:?}", case.name))?;
    if workspace.snapshot(case.producer_path) != fresh_workspace.snapshot(case.producer_path) {
        mismatches.push(format!(
            "{}: workspace producer edit-history mismatch",
            case.name
        ));
    }
    if workspace.snapshot(case.consumer_path) != fresh_workspace.snapshot(case.consumer_path) {
        mismatches.push(format!(
            "{}: workspace consumer edit-history mismatch",
            case.name
        ));
    }
    if workspace_update.delta != fresh_delta {
        mismatches.push(format!(
            "{}: workspace delta differs from fresh delta",
            case.name
        ));
    }

    let mut initial_sources = HashMap::new();
    initial_sources.insert(case.producer_path.to_owned(), case.before.to_owned());
    initial_sources.insert(case.consumer_path.to_owned(), case.consumer.to_owned());
    let mut updated_sources = HashMap::new();
    updated_sources.insert(case.producer_path.to_owned(), case.after.to_owned());
    updated_sources.insert(case.consumer_path.to_owned(), case.consumer.to_owned());

    let start = Instant::now();
    let mut index = RelationshipIndex::new(RelationshipLimits::default());
    index
        .upsert_active_parsed(
            case.producer_path,
            case.producer_language,
            1,
            case.before,
            before_artifact.as_ref(),
            RelationshipUpdateContext {
                before: None,
                source_provider: &|path| initial_sources.get(path).cloned(),
            },
        )
        .map_err(|error| format!("index producer before {}: {error:?}", case.name))?;
    index
        .upsert_active_parsed(
            case.consumer_path,
            case.consumer_language,
            1,
            case.consumer,
            consumer_artifact.as_ref(),
            RelationshipUpdateContext {
                before: None,
                source_provider: &|path| initial_sources.get(path).cloned(),
            },
        )
        .map_err(|error| format!("index consumer {}: {error:?}", case.name))?;
    let index_update = index
        .upsert_active_parsed(
            case.producer_path,
            case.producer_language,
            2,
            case.after,
            after_artifact.as_ref(),
            RelationshipUpdateContext {
                before: Some((case.before, before_artifact.as_ref())),
                source_provider: &|path| updated_sources.get(path).cloned(),
            },
        )
        .map_err(|error| format!("index producer after {}: {error:?}", case.name))?;
    let index_us = u64::try_from(start.elapsed().as_micros()).unwrap_or(u64::MAX);
    if index_update.delta != fresh_delta {
        mismatches.push(format!(
            "{}: index delta differs from fresh delta",
            case.name
        ));
    }
    if index_update.cross_file_affected != workspace_update.cross_file_affected {
        mismatches.push(format!(
            "{}: index cross-file affected differs from workspace",
            case.name
        ));
    }

    let start = Instant::now();
    let mut lazy = SourceBackedWorkspaceIndex::new(
        Box::new(MemoryProvider {
            files: updated_sources.clone(),
        }),
        IndexLimits::default(),
        1024 * 1024,
    );
    lazy.upsert_parsed(
        case.producer_path,
        case.producer_language,
        case.after,
        after_artifact.as_ref(),
    )
    .map_err(|error| format!("lazy producer {}: {error:?}", case.name))?;
    lazy.upsert_parsed(
        case.consumer_path,
        case.consumer_language,
        case.consumer,
        consumer_artifact.as_ref(),
    )
    .map_err(|error| format!("lazy consumer {}: {error:?}", case.name))?;
    lazy.finalize();
    let lazy_lookup = lazy
        .lookup_query_in_path("assist", None)
        .map_err(|error| format!("lazy lookup {}: {error:?}", case.name))?;
    let lazy_us = u64::try_from(start.elapsed().as_micros()).unwrap_or(u64::MAX);
    if !lazy_lookup
        .candidates
        .iter()
        .any(|candidate| candidate.candidate.name == "assist")
    {
        mismatches.push(format!("{}: lazy edited producer lookup missed", case.name));
    }

    let relationship_snapshot_consumer = relationship_snapshot(
        case.consumer,
        case.consumer_language,
        consumer_artifact.as_ref(),
        RelationshipLimits::default(),
    );
    if relationship_snapshot_consumer.imports.is_empty() {
        mismatches.push(format!(
            "{}: consumer import missing in snapshot",
            case.name
        ));
    }

    let row = json!({
        "case": case.name,
        "producer_language": format!("{:?}", case.producer_language),
        "consumer_language": format!("{:?}", case.consumer_language),
        "workspace_update_us": workspace_us,
        "index_update_us": index_us,
        "lazy_index_us": lazy_us,
        "fresh_delta_changes": fresh_delta.changes.len(),
        "workspace_cross_file": workspace_update.cross_file_affected.len(),
        "index_cross_file": index_update.cross_file_affected.len(),
        "consumer_snapshot_usages": relationship_snapshot_consumer.usages.len(),
        "workspace_retained_bytes": workspace.retained_bytes(),
        "index_retained_bytes": index.retained_bytes(),
        "lazy_retained_bytes": lazy.retained_bytes(),
        "lazy_cold_candidates": lazy_lookup.candidates.len(),
        "mismatches": mismatches.clone(),
    });
    Ok((row, mismatches))
}

fn recovered_summary(
    language: Language,
    language_id: &str,
    source: &str,
) -> Result<(Value, Vec<String>), String> {
    let full = observe_recovered("full", language, source, true)?;
    let diag_collect = observe_recovered("diag_collect", language, source, true)?;
    let diag_plain = observe_recovered("diag_plain", language, source, true)?;
    let full_decl_first = observe_recovered("full", language, source, false)?;
    let diag_collect_decl_first = observe_recovered("diag_collect", language, source, false)?;
    let diag_plain_decl_first = observe_recovered("diag_plain", language, source, false)?;
    let mut mismatches = Vec::new();
    for (label, observation) in [
        ("diag_collect", &diag_collect),
        ("diag_plain", &diag_plain),
        ("full_decl_first", &full_decl_first),
        ("diag_collect_decl_first", &diag_collect_decl_first),
        ("diag_plain_decl_first", &diag_plain_decl_first),
    ] {
        if observation.status != full.status
            || observation.diagnostics != full.diagnostics
            || observation.opaque != full.opaque
            || observation.lower_before_present != full.lower_before_present
            || observation.lower_after_present != full.lower_after_present
            || observation.declarations != full.declarations
            || observation.signature_hash != full.signature_hash
            || observation.coverage_uncertain != full.coverage_uncertain
        {
            mismatches.push(format!(
                "{language_id}: recovered {label} differs from full: {full:?} vs {observation:?}"
            ));
        }
    }
    if full.lower_before_present != full_decl_first.lower_before_present
        || full.lower_after_present != full_decl_first.lower_after_present
    {
        mismatches.push(format!(
            "{language_id}: recovered API order lower visibility differs"
        ));
    }
    let estimated_retained_max = [
        full.estimated_retained,
        diag_collect.estimated_retained,
        diag_plain.estimated_retained,
    ]
    .into_iter()
    .max();
    let row = json!({
        "language": language_id,
        "status": full.status,
        "diagnostics": full.diagnostics,
        "opaque": full.opaque,
        "lower_before_present": full.lower_before_present,
        "lower_after_present": full.lower_after_present,
        "declarations": full.declarations,
        "signature_hash": full.signature_hash,
        "coverage_uncertain": full.coverage_uncertain,
        "estimated_retained_max": estimated_retained_max,
        "mismatches": mismatches.clone(),
    });
    Ok((row, mismatches))
}

fn gate_f_preflight() -> Value {
    let ids = list_ids();
    let validation = validate_registry();
    let invalid = validation
        .iter()
        .filter(|(_, result)| !result.is_ok())
        .map(|(id, _)| id.clone())
        .collect::<Vec<_>>();
    let builtins = FrontendRegistry::builtins();
    let duplicate_rejected = builtins.find("javascript").is_some_and(|frontend| {
        let mut registry = FrontendRegistry::builtins();
        registry.register(frontend).is_err()
    });
    json!({
        "registry_ids": ids.len(),
        "invalid_specs": invalid,
        "duplicate_rejected": duplicate_rejected,
        "out_of_tree_loader": "bounded_data_package_loader",
        "loader_format_version": code_outline::engine::package_loader::PACKAGE_FORMAT_VERSION,
        "note": "bounded versioned data-package loader available; qualification run remains open",
    })
}

fn main() -> Result<(), String> {
    let ring_before = memory_snapshot();
    let mut mismatches = Vec::new();
    let mut recovered_rows = Vec::new();
    for (language, language_id, source) in RECOVERED {
        let (row, row_mismatches) = recovered_summary(*language, language_id, source)?;
        recovered_rows.push(row);
        mismatches.extend(row_mismatches);
    }

    let mut workflow_rows = Vec::new();
    for case in WORKFLOWS {
        let (row, row_mismatches) = use_artifact_workflow(case)?;
        workflow_rows.push(row);
        mismatches.extend(row_mismatches);
    }

    // Keep the legacy/Core difference explicit for the workflow producer pairs.
    let legacy_notes: Vec<Value> = [Language::JavaScript, Language::Rust, Language::Svelte]
        .into_iter()
        .map(|language| {
            let source = match language {
                Language::JavaScript => WORKFLOWS[0].before,
                Language::Rust => WORKFLOWS[1].before,
                Language::Svelte => WORKFLOWS[2].before,
                _ => unreachable!(),
            };
            let core = artifact_for(language, source)
                .ok()
                .map(|artifact| signature(&artifact, source));
            let legacy = parse_outline(source, language)
                .ok()
                .map(|artifact| signature(&artifact, source));
            json!({
                "language": format!("{language:?}"),
                "core_matches_legacy": core == legacy,
                "core_declarations": core.as_ref().map(Vec::len),
                "legacy_declarations": legacy.as_ref().map(Vec::len),
            })
        })
        .collect();

    let ring_after = memory_snapshot();
    let report = json!({
        "parity_ok": mismatches.is_empty(),
        "mismatches": mismatches,
        "recovered": recovered_rows,
        "workflows": workflow_rows,
        "legacy_notes": legacy_notes,
        "memory": {
            "before": ring_before,
            "after": ring_after,
        },
        "gate_f_preflight": gate_f_preflight(),
    });
    println!(
        "{}",
        serde_json::to_string(&report).map_err(|error| error.to_string())?
    );
    if !mismatches.is_empty() {
        return Err(format!(
            "{} workflow/recovered mismatches",
            mismatches.len()
        ));
    }
    Ok(())
}
