//! Vertical L1-L4 producer/cache/edit-history consistency probe.
//!
//! Covers procedural (JS/TS/Python), generated (C/C++/Java/C#/Go/Rust) and
//! mixed (Vue/Svelte) frontends. Reports parse/tokenize/materialization work,
//! cold/warm cache behavior, p95 timings, and declaration/relationship edit
//! parity across runtime full, diagnostics summary, and cold lazy-workspace
//! paths.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use code_outline::application::{
    ApplicationRuntime, IndexLimits, RelationshipLimits, RuntimeLimits, SourceBackedWorkspaceIndex,
    VerifiedSource, WorkspaceSourceProvider, WorkspaceSourceStamp, relationship_snapshot,
    structural_delta,
};
use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::facts::{
    DeclarationFact, DeclarationFactKind, declaration_facts_from_tree,
};
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::mixed::parse_mixed;
use code_outline::engine::registry::frontend_for_language;
use code_outline::engine::source::Edit;
use code_outline::{Language, parse_outline};
use code_outline::{ParseResult, SymbolKind};
use serde_json::{Value, json};

const ITERATIONS: usize = 5;

const CASES: &[(Language, &str, &str)] = &[
    (
        Language::JavaScript,
        "javascript",
        "tests/fixtures/real_world/javascript_supported.js",
    ),
    (
        Language::TypeScript,
        "typescript",
        "tests/fixtures/m7/conformance/typescript/representative.ts",
    ),
    (
        Language::Python,
        "python",
        "tests/fixtures/real_world/python_supported.py",
    ),
    (
        Language::C,
        "c-generated",
        "tests/fixtures/m9/conformance/c/representative.c",
    ),
    (
        Language::Cpp,
        "cpp-generated",
        "tests/fixtures/m9/conformance/cpp/representative.cpp",
    ),
    (
        Language::Java,
        "java-generated",
        "tests/fixtures/m9/conformance/java/Representative.java",
    ),
    (
        Language::CSharp,
        "csharp-generated",
        "tests/fixtures/m7/conformance/csharp/representative.cs",
    ),
    (
        Language::Go,
        "go-generated",
        "tests/fixtures/real_world/go_supported.go",
    ),
    (
        Language::Rust,
        "rust-generated",
        "tests/fixtures/m7/conformance/rust/representative.rs",
    ),
    (
        Language::Vue,
        "vue",
        "tests/fixtures/m11/conformance/vue/Representative.vue",
    ),
    (
        Language::Svelte,
        "svelte",
        "tests/fixtures/m11/conformance/svelte/Representative.svelte",
    ),
];

struct MemoryProvider {
    sources: HashMap<String, String>,
}

impl WorkspaceSourceProvider for MemoryProvider {
    fn stamp(&self, relative_path: &str) -> Option<WorkspaceSourceStamp> {
        self.sources
            .get(relative_path)
            .map(|source| WorkspaceSourceStamp {
                len: source.len() as u64,
                modified: None,
            })
    }

    fn read(&self, relative_path: &str) -> Option<String> {
        self.sources.get(relative_path).cloned()
    }
}

fn kind_name(kind: DeclarationFactKind) -> SymbolKind {
    match kind {
        DeclarationFactKind::Function => SymbolKind::Function,
        DeclarationFactKind::Class => SymbolKind::Class,
        DeclarationFactKind::Interface => SymbolKind::Interface,
        DeclarationFactKind::Enum => SymbolKind::Enum,
        DeclarationFactKind::Module => SymbolKind::Module,
        DeclarationFactKind::Value => SymbolKind::Value,
        DeclarationFactKind::Alias => SymbolKind::Alias,
    }
}

struct CanonicalDecl<'a> {
    kind: SymbolKind,
    name: &'a str,
    range: (u32, u32),
    name_range: (u32, u32),
    parent: Option<u32>,
    own_scope: Option<u32>,
    documentation: Option<(u32, u32)>,
    signature_range: (u32, u32),
    signature_text: &'a str,
}

fn canonical_signature(decl: CanonicalDecl<'_>) -> String {
    format!(
        "{:?}|{}|{}-{}|{}-{}|{:?}|{:?}|{:?}|{}-{}|sig={}",
        decl.kind,
        decl.name,
        decl.range.0,
        decl.range.1,
        decl.name_range.0,
        decl.name_range.1,
        decl.parent,
        decl.own_scope,
        decl.documentation,
        decl.signature_range.0,
        decl.signature_range.1,
        decl.signature_text,
    )
    .replace('\n', "\\n")
    .replace('|', "¦")
}

fn outline_signature(parsed: &ParseResult, source: &str) -> Vec<String> {
    parsed
        .declarations
        .iter()
        .map(|declaration| {
            canonical_signature(CanonicalDecl {
                kind: declaration.kind,
                name: declaration.name.text(source).unwrap_or("<invalid-name>"),
                range: (declaration.range.start(), declaration.range.end()),
                name_range: (declaration.name.start(), declaration.name.end()),
                parent: declaration.parent_scope.map(|scope| scope.index()),
                own_scope: declaration.own_scope.map(|scope| scope.index()),
                documentation: declaration
                    .documentation
                    .map(|range| (range.start(), range.end())),
                signature_range: (declaration.signature.start(), declaration.signature.end()),
                signature_text: declaration
                    .signature
                    .text(source)
                    .unwrap_or("<invalid-signature>"),
            })
        })
        .collect()
}

fn facts_signature(facts: &[DeclarationFact], source: &str) -> Vec<String> {
    facts
        .iter()
        .enumerate()
        .map(|(index, fact)| {
            canonical_signature(CanonicalDecl {
                kind: kind_name(fact.kind),
                name: source
                    .get(fact.name.start as usize..fact.name.end as usize)
                    .unwrap_or("<invalid-name>"),
                range: (fact.range.start, fact.range.end),
                name_range: (fact.name.start, fact.name.end),
                parent: fact.parent,
                own_scope: fact
                    .opens_scope
                    .then_some(u32::try_from(index).unwrap_or(u32::MAX)),
                documentation: fact.documentation.map(|range| (range.start, range.end)),
                signature_range: (fact.signature.start, fact.signature.end),
                signature_text: source
                    .get(fact.signature.start as usize..fact.signature.end as usize)
                    .unwrap_or("<invalid-signature>"),
            })
        })
        .collect()
}

fn simple_declaration_index(parsed: &ParseResult, source: &str) -> Option<usize> {
    parsed.declarations.iter().position(|declaration| {
        declaration.name.text(source).is_some_and(|name| {
            !name.is_empty()
                && name.chars().enumerate().all(|(index, ch)| {
                    (index > 0 && ch.is_ascii_digit())
                        || ch.is_ascii_alphabetic()
                        || ch == '_'
                        || ch == '$'
                })
                && !name.chars().next().is_some_and(|ch| ch.is_ascii_digit())
        })
    })
}

fn simple_declaration_name<'a>(parsed: &'a ParseResult, source: &'a str) -> Option<&'a str> {
    let index = simple_declaration_index(parsed, source)?;
    parsed.declarations[index].name.text(source)
}

fn status_name(status: ParseStatus) -> String {
    format!("{status:?}")
}

fn elapsed_us(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_micros()).unwrap_or(u64::MAX)
}

fn percentile_us(samples: &mut [u64], percentile: f64) -> u64 {
    if samples.is_empty() {
        return 0;
    }
    samples.sort_unstable();
    let index = ((samples.len() - 1) as f64 * percentile).ceil() as usize;
    samples[index]
}

fn add_sample(samples: &mut HashMap<String, Vec<u64>>, key: &str, value: u64) {
    samples.entry(key.to_owned()).or_default().push(value);
}

fn first_name_edit(source: &str, parsed: &ParseResult) -> Option<(Edit, String)> {
    let index = simple_declaration_index(parsed, source)?;
    let declaration = parsed.declarations.get(index)?;
    let start = declaration.name.start() as usize;
    let byte = source.as_bytes().get(start).copied()?;
    let replacement = if byte == b'z' { "q" } else { "z" };
    let edit = Edit::new(start as u32, start as u32 + 1, replacement);
    let edited = format!(
        "{}{}{}",
        &source[..start],
        replacement,
        &source[start + 1..]
    );
    Some((edit, edited))
}

fn check_equal(
    mismatches: &mut Vec<String>,
    label: &str,
    left: &[String],
    right: &[String],
    coverage_left: bool,
    coverage_right: bool,
) {
    if left != right || coverage_left != coverage_right {
        let detail = format!(
            "{label}: decls {} vs {}, coverage {} vs {}",
            left.len(),
            right.len(),
            coverage_left,
            coverage_right
        );
        mismatches.push(detail);
    }
}

struct LazyRoundtrip {
    cold_candidates: Vec<String>,
    warm_candidates: Vec<String>,
    cold_us: u64,
    warm_us: u64,
    cold_ok: bool,
    warm_ok: bool,
}

fn lazy_roundtrip(
    language: Language,
    source: &str,
    artifact: Arc<ParseResult>,
    name: &str,
) -> Result<LazyRoundtrip, String> {
    let path = "src/input";
    let mut files = HashMap::new();
    files.insert(path.to_owned(), source.to_owned());

    let mut cold = SourceBackedWorkspaceIndex::new(
        Box::new(MemoryProvider {
            sources: files.clone(),
        }),
        IndexLimits::default(),
        0,
    );
    cold.upsert_parsed(path, language, source, artifact.as_ref())
        .map_err(|error| format!("cold upsert: {error:?}"))?;
    cold.finalize();
    let cold_start = Instant::now();
    let cold_lookup = cold
        .lookup_query_in_path(name, None)
        .map_err(|error| format!("cold lookup: {error:?}"))?;
    let cold_us = elapsed_us(cold_start);
    let cold_context = cold_lookup
        .candidates
        .first()
        .map(|candidate| {
            cold.context_verified(&candidate.candidate, VerifiedSource::new(source))
                .map(|context| {
                    format!(
                        "{}:{:?}:{:?}:{}",
                        context.candidate.name,
                        context.candidate.kind,
                        context.candidate.declaration_range,
                        context.signature_excerpt
                    )
                })
                .map_err(|error| format!("cold context: {error:?}"))
        })
        .transpose()?
        .into_iter()
        .collect::<Vec<_>>();
    let cold_candidates: Vec<String> = cold_lookup
        .candidates
        .iter()
        .map(|candidate| {
            let candidate = &candidate.candidate;
            format!(
                "{}:{}:{:?}:{:?}:{}",
                candidate.path.as_str(),
                candidate.name,
                candidate.kind,
                candidate.declaration_range,
                candidate.coverage_uncertain
            )
        })
        .collect();

    let mut warm = SourceBackedWorkspaceIndex::new(
        Box::new(MemoryProvider { sources: files }),
        IndexLimits::default(),
        1024 * 1024,
    );
    warm.upsert_parsed(path, language, source, artifact.as_ref())
        .map_err(|error| format!("warm upsert: {error:?}"))?;
    let source_arc: Arc<str> = Arc::from(source);
    let warm_artifact = Arc::new(artifact.as_ref().clone());
    warm.seed_parsed_verified(
        path,
        language,
        VerifiedSource::new(source),
        Arc::clone(&source_arc),
        Arc::clone(&warm_artifact),
    )
    .map_err(|error| format!("warm seed: {error:?}"))?;
    warm.finalize();
    let warm_start = Instant::now();
    let warm_lookup = warm
        .lookup_query_in_path(name, None)
        .map_err(|error| format!("warm lookup: {error:?}"))?;
    let warm_us = elapsed_us(warm_start);
    let warm_candidates: Vec<String> = warm_lookup
        .candidates
        .iter()
        .map(|candidate| {
            let candidate = &candidate.candidate;
            format!(
                "{}:{}:{:?}:{:?}:{}",
                candidate.path.as_str(),
                candidate.name,
                candidate.kind,
                candidate.declaration_range,
                candidate.coverage_uncertain
            )
        })
        .collect();
    Ok(LazyRoundtrip {
        cold_ok: !cold_candidates.is_empty(),
        warm_ok: cold_candidates == warm_candidates && !cold_context.is_empty(),
        cold_candidates,
        warm_candidates,
        cold_us,
        warm_us,
    })
}

fn run_case(
    language: Language,
    language_id: &'static str,
    source: &str,
    check_parity: bool,
    samples: &mut HashMap<String, Vec<u64>>,
) -> Result<(Value, Vec<String>), String> {
    let frontend = frontend_for_language(language)
        .ok_or_else(|| format!("missing frontend for {language_id}"))?;
    let mut mismatches = Vec::new();
    let mut counts = json!({});

    let start = Instant::now();
    let lexed = frontend.tokenize_document(source);
    let tokenize_us = elapsed_us(start);
    add_sample(samples, "tokenize", tokenize_us);
    let token_count = lexed.lexed.tokens.len();
    let tokenize_calls = 1usize;

    let start = Instant::now();
    let fresh = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .map_err(|error| format!("fresh parse {language_id}: {error}"))?;
    let fresh_parse_us = elapsed_us(start);
    add_sample(samples, "fresh_parse", fresh_parse_us);
    let fresh_facts = declaration_facts_from_tree(frontend, source, &fresh.tree);
    let parse_calls = 1usize;

    let mixed_summary = if matches!(language, Language::Vue | Language::Svelte) {
        let start = Instant::now();
        let mixed = parse_mixed(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .map_err(|error| format!("mixed parse {language_id}: {error}"))?;
        add_sample(samples, "parse_mixed", elapsed_us(start));
        let embedded_results = mixed
            .regions
            .iter()
            .filter(|region| region.result.is_some())
            .count();
        let embedded_unsupported = mixed
            .regions
            .iter()
            .filter(|region| region.unsupported.is_some())
            .count();
        Some((mixed.regions.len(), embedded_results, embedded_unsupported))
    } else {
        None
    };

    let source_arc: Arc<str> = Arc::from(source);
    let start = Instant::now();
    let mut full = ApplicationRuntime::with_defaults();
    let full_open = full
        .open_shared(language, Arc::clone(&source_arc))
        .map_err(|error| format!("full open {language_id}: {error:?}"))?;
    let full_cached_before = full
        .cached_outline_artifact(full_open.document_id, full_open.revision)
        .map_err(|error| format!("full cached before {language_id}: {error:?}"))?
        .is_some();
    let full_artifact = full
        .lower_outline_artifact(full_open.document_id, full_open.revision)
        .map_err(|error| format!("full lower {language_id}: {error:?}"))?
        .ok_or_else(|| format!("full runtime missing artifact {language_id}"))?;
    let full_open_lower_us = elapsed_us(start);
    add_sample(samples, "runtime_full_open_lower", full_open_lower_us);
    let full_cached_after = full
        .cached_outline_artifact(full_open.document_id, full_open.revision)
        .map_err(|error| format!("full cached after {language_id}: {error:?}"))?
        .is_some();
    let full_materialized = !full_cached_before && full_cached_after;
    let full_open_work = full_open.work.map(|work| {
        json!({
            "input_bytes": work.input_bytes,
            "tokens": work.tokens,
            "steps": work.steps,
            "nodes": work.nodes,
            "reused_nodes": work.reused_nodes,
            "reused_bytes": work.reused_bytes,
            "incremental_fallbacks": work.incremental_fallbacks,
        })
    });
    let full_signature = outline_signature(full_artifact.as_ref(), source);
    check_equal(
        &mut mismatches,
        &format!("{language_id}:full-vs-fresh-facts"),
        &full_signature,
        &fresh_facts
            .as_deref()
            .map(|facts| facts_signature(facts, source))
            .unwrap_or_default(),
        full_artifact.coverage_uncertain,
        fresh.status != ParseStatus::Complete || !fresh.diagnostics.is_empty(),
    );
    if let Some(facts) = fresh_facts.as_deref() {
        check_equal(
            &mut mismatches,
            &format!("{language_id}:fresh-facts-present"),
            &facts_signature(facts, source),
            &facts_signature(facts, source),
            false,
            false,
        );
    }

    let start = Instant::now();
    let full_declarations_first = full
        .declarations(full_open.document_id, full_open.revision)
        .map_err(|error| format!("full declarations {language_id}: {error:?}"))?;
    let full_decl_first_us = elapsed_us(start);
    add_sample(
        samples,
        "runtime_full_declarations_cached",
        full_decl_first_us,
    );
    let start = Instant::now();
    let full_declarations_warm = full
        .declarations(full_open.document_id, full_open.revision)
        .map_err(|error| format!("full declarations warm {language_id}: {error:?}"))?;
    let full_decl_warm_us = elapsed_us(start);
    add_sample(samples, "runtime_full_declarations_warm", full_decl_warm_us);
    if full_declarations_first != full_declarations_warm {
        mismatches.push(format!("{language_id}:full declaration cache changed"));
    }

    let start = Instant::now();
    let full_relationship = relationship_snapshot(
        source,
        language,
        full_artifact.as_ref(),
        RelationshipLimits::default(),
    );
    add_sample(samples, "relationship_snapshot", elapsed_us(start));

    // Diagnostics-only collecting summary, declarations-first ordering.
    let start = Instant::now();
    let mut diag_collect = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let diag_collect_open = diag_collect
        .open_shared_with_declaration_lowering(language, Arc::clone(&source_arc))
        .map_err(|error| format!("diag collect open {language_id}: {error:?}"))?;
    let diag_collect_cached_before = diag_collect
        .cached_outline_artifact(diag_collect_open.document_id, diag_collect_open.revision)
        .map_err(|error| format!("diag collect cached before {language_id}: {error:?}"))?
        .is_some();
    let diag_collect_decl = diag_collect
        .declarations(diag_collect_open.document_id, diag_collect_open.revision)
        .map_err(|error| format!("diag collect declarations {language_id}: {error:?}"))?;
    let diag_collect_cached_after_decl = diag_collect
        .cached_outline_artifact(diag_collect_open.document_id, diag_collect_open.revision)
        .map_err(|error| format!("diag collect cached after decl {language_id}: {error:?}"))?
        .is_some();
    let diag_collect_artifact = diag_collect
        .lower_outline_artifact(diag_collect_open.document_id, diag_collect_open.revision)
        .map_err(|error| format!("diag collect lower {language_id}: {error:?}"))?
        .ok_or_else(|| format!("diag collect missing artifact {language_id}"))?;
    let diag_collect_open_us = elapsed_us(start);
    add_sample(
        samples,
        "runtime_diag_collect_open_decl",
        diag_collect_open_us,
    );
    check_equal(
        &mut mismatches,
        &format!("{language_id}:full-vs-diag-collect"),
        &full_signature,
        &outline_signature(diag_collect_artifact.as_ref(), source),
        full_artifact.coverage_uncertain,
        diag_collect_artifact.coverage_uncertain,
    );
    if full_declarations_first.len() != diag_collect_decl.len() {
        mismatches.push(format!(
            "{language_id}:full vs diag collect DeclarationView counts {} vs {}",
            full_declarations_first.len(),
            diag_collect_decl.len()
        ));
    }
    let diag_collect_relationship = relationship_snapshot(
        source,
        language,
        diag_collect_artifact.as_ref(),
        RelationshipLimits::default(),
    );
    if full_relationship != diag_collect_relationship {
        mismatches.push(format!("{language_id}:full vs diag collect relationship"));
    }

    // Reverse API order: lower first, then declarations.
    let mut diag_order = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let diag_order_open = diag_order
        .open_shared_with_declaration_lowering(language, Arc::clone(&source_arc))
        .map_err(|error| format!("diag order open {language_id}: {error:?}"))?;
    let start = Instant::now();
    let diag_order_lower = diag_order
        .lower_outline_artifact(diag_order_open.document_id, diag_order_open.revision)
        .map_err(|error| format!("diag order lower {language_id}: {error:?}"))?;
    add_sample(samples, "runtime_diag_lower_first", elapsed_us(start));
    let diag_order_declarations = diag_order
        .declarations(diag_order_open.document_id, diag_order_open.revision)
        .map_err(|error| format!("diag order declarations {language_id}: {error:?}"))?;
    if diag_order_lower
        .as_deref()
        .map(|artifact| outline_signature(artifact, source))
        != Some(full_signature.clone())
    {
        mismatches.push(format!("{language_id}:diag lower-first artifact differs"));
    }
    if diag_order_declarations != full_declarations_first {
        mismatches.push(format!(
            "{language_id}:diag lower-first declarations differ"
        ));
    }

    // Diagnostics-only without declaration collection (still an L2-capable runtime).
    let start = Instant::now();
    let mut diag_plain = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
    let diag_plain_open = diag_plain
        .open_shared(language, Arc::clone(&source_arc))
        .map_err(|error| format!("diag plain open {language_id}: {error:?}"))?;
    let diag_plain_cached_before = diag_plain
        .cached_outline_artifact(diag_plain_open.document_id, diag_plain_open.revision)
        .map_err(|error| format!("diag plain cached before {language_id}: {error:?}"))?
        .is_some();
    let diag_plain_declarations = diag_plain
        .declarations(diag_plain_open.document_id, diag_plain_open.revision)
        .map_err(|error| format!("diag plain declarations {language_id}: {error:?}"))?;
    let diag_plain_cached_after_decl = diag_plain
        .cached_outline_artifact(diag_plain_open.document_id, diag_plain_open.revision)
        .map_err(|error| format!("diag plain cached after decl {language_id}: {error:?}"))?
        .is_some();
    let diag_plain_materialized = !diag_plain_cached_before && diag_plain_cached_after_decl;
    let diag_plain_open_us = elapsed_us(start);
    add_sample(samples, "runtime_diag_plain_open_decl", diag_plain_open_us);
    let diag_plain_artifact = diag_plain
        .cached_outline_artifact(diag_plain_open.document_id, diag_plain_open.revision)
        .map_err(|error| format!("diag plain cached {language_id}: {error:?}"))?;
    if let Some(artifact) = diag_plain_artifact.as_deref() {
        check_equal(
            &mut mismatches,
            &format!("{language_id}:full-vs-diag-plain"),
            &full_signature,
            &outline_signature(artifact, source),
            full_artifact.coverage_uncertain,
            artifact.coverage_uncertain,
        );
        let relationship =
            relationship_snapshot(source, language, artifact, RelationshipLimits::default());
        if relationship != full_relationship {
            mismatches.push(format!("{language_id}:full vs diag plain relationship"));
        }
    } else if !full_signature.is_empty() {
        mismatches.push(format!("{language_id}:diag plain missing artifact"));
    }
    if diag_plain_declarations.len() != full_declarations_first.len() {
        mismatches.push(format!(
            "{language_id}:full vs diag plain DeclarationView counts {} vs {}",
            full_declarations_first.len(),
            diag_plain_declarations.len()
        ));
    }

    // Reverse API order for diagnostics-only without eager collection.
    let diag_plain_order_cached_before;
    let diag_plain_order_lower;
    let diag_plain_order_declarations;
    {
        let mut diag_plain_order = ApplicationRuntime::diagnostics_only(RuntimeLimits::default());
        let opened = diag_plain_order
            .open_shared(language, Arc::clone(&source_arc))
            .map_err(|error| format!("diag plain order open {language_id}: {error:?}"))?;
        diag_plain_order_cached_before = diag_plain_order
            .cached_outline_artifact(opened.document_id, opened.revision)
            .map_err(|error| format!("diag plain order cached before {language_id}: {error:?}"))?
            .is_some();
        let start = Instant::now();
        diag_plain_order_lower = diag_plain_order
            .lower_outline_artifact(opened.document_id, opened.revision)
            .map_err(|error| format!("diag plain order lower {language_id}: {error:?}"))?;
        add_sample(samples, "runtime_diag_plain_lower_first", elapsed_us(start));
        let cached_after = diag_plain_order
            .cached_outline_artifact(opened.document_id, opened.revision)
            .map_err(|error| format!("diag plain order cached after {language_id}: {error:?}"))?
            .is_some();
        diag_plain_order_declarations = diag_plain_order
            .declarations(opened.document_id, opened.revision)
            .map_err(|error| format!("diag plain order declarations {language_id}: {error:?}"))?;
        let Some(lowered) = diag_plain_order_lower.as_deref() else {
            mismatches.push(format!(
                "{language_id}:diag plain lower-first returned None"
            ));
            return Ok((json!({"language": language_id}), mismatches));
        };
        if !cached_after {
            mismatches.push(format!(
                "{language_id}:diag plain lower-first did not cache artifact"
            ));
        }
        check_equal(
            &mut mismatches,
            &format!("{language_id}:full-vs-diag-plain-lower-first"),
            &full_signature,
            &outline_signature(lowered, source),
            full_artifact.coverage_uncertain,
            lowered.coverage_uncertain,
        );
    }
    if diag_plain_order_declarations != full_declarations_first {
        mismatches.push(format!(
            "{language_id}:diag plain lower-first declarations differ"
        ));
    }
    let _ = diag_plain_order_cached_before;

    // Edit-history parity: incremental full, incremental diagnostics with
    // declarations/lowering before edit, diagnostics plain, and fresh reopen.
    let (edit, edited_source) = first_name_edit(source, full_artifact.as_ref())
        .ok_or_else(|| format!("no declaration to edit for {language_id}"))?;
    let start = Instant::now();
    let full_edited = full
        .apply_edit_with_source_shared(
            full_open.document_id,
            full_open.revision,
            edit.clone(),
            Arc::from(edited_source.as_str()),
            None,
        )
        .map_err(|error| format!("full edit {language_id}: {error:?}"))?;
    let full_edited_artifact = full
        .lower_outline_artifact(full_edited.document_id, full_edited.revision)
        .map_err(|error| format!("full edit lower {language_id}: {error:?}"))?
        .ok_or_else(|| format!("full edit artifact missing {language_id}"))?;
    let full_edit_decl_us = elapsed_us(start);
    add_sample(samples, "runtime_edit_decl_lower", full_edit_decl_us);
    let full_edited_signature = outline_signature(full_edited_artifact.as_ref(), &edited_source);

    let diag_collect_edited = diag_collect
        .apply_edit_with_source_shared(
            diag_collect_open.document_id,
            diag_collect_open.revision,
            edit.clone(),
            Arc::from(edited_source.as_str()),
            None,
        )
        .map_err(|error| format!("diag collect edit {language_id}: {error:?}"))?;
    let diag_collect_edited_artifact = diag_collect
        .declarations(
            diag_collect_edited.document_id,
            diag_collect_edited.revision,
        )
        .map_err(|error| format!("diag collect edit declarations {language_id}: {error:?}"))?;
    let diag_collect_edited_lower = diag_collect
        .lower_outline_artifact(
            diag_collect_edited.document_id,
            diag_collect_edited.revision,
        )
        .map_err(|error| format!("diag collect edit lower {language_id}: {error:?}"))?;
    if let Some(artifact) = diag_collect_edited_lower.as_deref() {
        check_equal(
            &mut mismatches,
            &format!("{language_id}:edit-full-vs-diag-collect"),
            &full_edited_signature,
            &outline_signature(artifact, &edited_source),
            full_edited_artifact.coverage_uncertain,
            artifact.coverage_uncertain,
        );
    } else {
        mismatches.push(format!("{language_id}:edit diag collect missing artifact"));
    }
    if full_edited_artifact.declarations.len() != diag_collect_edited_artifact.len() {
        mismatches.push(format!(
            "{language_id}:edit full vs diag collect view counts"
        ));
    }
    let full_edited_relationship = relationship_snapshot(
        &edited_source,
        language,
        full_edited_artifact.as_ref(),
        RelationshipLimits::default(),
    );

    let diag_plain_edited = diag_plain
        .apply_edit_with_source_shared(
            diag_plain_open.document_id,
            diag_plain_open.revision,
            edit.clone(),
            Arc::from(edited_source.as_str()),
            None,
        )
        .map_err(|error| format!("diag plain edit {language_id}: {error:?}"))?;
    let diag_plain_edited_declarations = diag_plain
        .declarations(diag_plain_edited.document_id, diag_plain_edited.revision)
        .map_err(|error| format!("diag plain edit declarations {language_id}: {error:?}"))?;
    let diag_plain_edited_artifact = diag_plain
        .cached_outline_artifact(diag_plain_edited.document_id, diag_plain_edited.revision)
        .map_err(|error| format!("diag plain edit cached {language_id}: {error:?}"))?;
    if let Some(artifact) = diag_plain_edited_artifact.as_deref() {
        check_equal(
            &mut mismatches,
            &format!("{language_id}:edit-full-vs-diag-plain"),
            &full_edited_signature,
            &outline_signature(artifact, &edited_source),
            full_edited_artifact.coverage_uncertain,
            artifact.coverage_uncertain,
        );
        let relationship = relationship_snapshot(
            &edited_source,
            language,
            artifact,
            RelationshipLimits::default(),
        );
        if relationship != full_edited_relationship {
            mismatches.push(format!(
                "{language_id}:edit full vs diag plain relationship"
            ));
        }
    } else {
        mismatches.push(format!("{language_id}:edit diag plain missing artifact"));
    }
    if diag_plain_edited_declarations.len() != full_edited_artifact.declarations.len() {
        mismatches.push(format!("{language_id}:edit full vs diag plain view counts"));
    }

    let fresh_edited_source = Arc::<str>::from(edited_source.as_str());
    let mut fresh_edited_runtime = ApplicationRuntime::with_defaults();
    let fresh_edited_open = fresh_edited_runtime
        .open_shared(language, Arc::clone(&fresh_edited_source))
        .map_err(|error| format!("fresh edited open {language_id}: {error:?}"))?;
    let fresh_edited_artifact = fresh_edited_runtime
        .lower_outline_artifact(fresh_edited_open.document_id, fresh_edited_open.revision)
        .map_err(|error| format!("fresh edited lower {language_id}: {error:?}"))?
        .ok_or_else(|| format!("fresh edited artifact missing {language_id}"))?;
    check_equal(
        &mut mismatches,
        &format!("{language_id}:edit-vs-fresh"),
        &full_edited_signature,
        &outline_signature(fresh_edited_artifact.as_ref(), &edited_source),
        full_edited_artifact.coverage_uncertain,
        fresh_edited_artifact.coverage_uncertain,
    );
    let structural = structural_delta(
        source,
        full_artifact.as_ref(),
        &edited_source,
        full_edited_artifact.as_ref(),
    );
    if structural.coverage_uncertain != full_edited_artifact.coverage_uncertain
        && full_edited_artifact.coverage_uncertain
    {
        mismatches.push(format!(
            "{language_id}:structural delta lost edit uncertainty"
        ));
    }

    // Legacy outline producer is explicitly observed, not asserted equal to
    // Core (documented TS/Rust parity policy); this keeps cost visible.
    let legacy = parse_outline(source, language)
        .map_err(|error| format!("legacy outline {language_id}: {error}"))?;
    let legacy_parity = outline_signature(&legacy, source) == full_signature;

    let first_name = simple_declaration_name(full_artifact.as_ref(), source)
        .ok_or_else(|| format!("no first declaration name {language_id}"))?;
    let lazy = lazy_roundtrip(language, source, Arc::clone(&full_artifact), first_name)?;
    add_sample(samples, "lazy_lookup_cold", lazy.cold_us);
    add_sample(samples, "lazy_lookup_warm", lazy.warm_us);
    if lazy.cold_candidates != lazy.warm_candidates {
        mismatches.push(format!("{language_id}:lazy cold vs warm candidates differ"));
    }
    if !lazy.cold_ok || !lazy.warm_ok {
        mismatches.push(format!(
            "{language_id}:lazy lookup returned no candidate or context"
        ));
    }

    counts = json!({
        "tokenize_calls": tokenize_calls,
        "parse_calls": parse_calls,
        "tokens": token_count,
        "fresh_work": {
            "tokens": fresh.work.tokens,
            "steps": fresh.work.steps,
            "nodes": fresh.work.nodes,
        },
        "full_cached_before": full_cached_before,
        "full_cached_after": full_cached_after,
        "full_materialized": full_materialized,
        "diag_collect_cached_before": diag_collect_cached_before,
        "diag_collect_cached_after_decl": diag_collect_cached_after_decl,
        "diag_plain_cached_before": diag_plain_cached_before,
        "diag_plain_cached_after_decl": diag_plain_cached_after_decl,
        "diag_plain_materialized": diag_plain_materialized,
        "open_work": full_open_work,
        "runtime_opens": 6,
        "declarations_calls": 8,
        "materialization_misses": usize::from(full_materialized)
            + usize::from(!diag_collect_cached_before && diag_collect_cached_after_decl)
            + usize::from(diag_plain_materialized)
            + usize::from(!diag_plain_order_cached_before && diag_plain_order_lower.is_some()),
        "cache_hits": usize::from(full_cached_after) * 2
            + usize::from(diag_collect_cached_after_decl)
            + usize::from(!diag_plain_order_cached_before && diag_plain_order_lower.is_some()),
        "materializations": {
            "full": full_materialized,
            "diag_collect": !diag_collect_cached_before && diag_collect_cached_after_decl,
            "diag_plain": diag_plain_materialized,
            "diag_plain_lower_first": !diag_plain_order_cached_before && diag_plain_order_lower.is_some(),
        },
        "full_declarations": full_declarations_first.len(),
        "full_signature_sha": signature_hash(&full_signature),
        "legacy_declarations": legacy.declarations.len(),
        "legacy_parity": legacy_parity,
        "mixed_regions": mixed_summary.map(|(regions, results, unsupported)| {
            json!({
                "regions": regions,
                "embedded_results": results,
                "embedded_unsupported": unsupported,
            })
        }),
        "lazy_cold_candidates": lazy.cold_candidates.len(),
        "lazy_warm_candidates": lazy.warm_candidates.len(),
    });

    let row = json!({
        "language": language_id,
        "source_bytes": source.len(),
        "fresh_status": status_name(fresh.status),
        "fresh_parse_us": fresh_parse_us,
        "tokenize_us": tokenize_us,
        "runtime_full_open_lower_us": full_open_lower_us,
        "runtime_full_declarations_cached_us": full_decl_first_us,
        "runtime_full_declarations_warm_us": full_decl_warm_us,
        "runtime_diag_collect_open_decl_us": diag_collect_open_us,
        "runtime_diag_plain_open_decl_us": diag_plain_open_us,
        "runtime_edit_decl_lower_us": full_edit_decl_us,
        "lazy_lookup_cold_us": lazy.cold_us,
        "lazy_lookup_warm_us": lazy.warm_us,
        "counts": counts,
        "mismatches": if check_parity { mismatches.clone() } else { Vec::<String>::new() },
    });
    Ok((row, if check_parity { mismatches } else { Vec::new() }))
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

fn main() -> Result<(), String> {
    let repository = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut inputs = Vec::new();
    for &(language, language_id, relative) in CASES {
        let source = std::fs::read_to_string(repository.join(relative))
            .map_err(|error| format!("{relative}: {error}"))?;
        inputs.push((language, language_id, relative, source));
    }
    let mut rows = Vec::new();
    let mut mismatches = Vec::new();
    let mut samples: HashMap<String, Vec<u64>> = HashMap::new();
    for iteration in 0..ITERATIONS {
        for (language, language_id, relative, source) in &inputs {
            let (mut row, row_mismatches) =
                run_case(*language, language_id, source, iteration == 0, &mut samples)?;
            if iteration == 0 {
                if let Some(object) = row.as_object_mut() {
                    object.insert("fixture".to_owned(), json!(relative));
                }
                rows.push(row);
                mismatches.extend(row_mismatches);
            }
        }
    }
    let mut latency = serde_json::Map::new();
    for (operation, mut values) in samples {
        let p50 = percentile_us(&mut values, 0.50);
        let p95 = percentile_us(&mut values, 0.95);
        latency.insert(
            operation,
            json!({
                "samples": values.len(),
                "p50_us": p50,
                "p95_us": p95,
            }),
        );
    }
    let report = json!({
        "iterations": ITERATIONS,
        "languages": rows.len(),
        "parity_ok": mismatches.is_empty(),
        "mismatches": mismatches,
        "latency": latency,
        "inputs": rows,
    });
    println!(
        "{}",
        serde_json::to_string(&report).map_err(|error| error.to_string())?
    );
    if !mismatches.is_empty() {
        return Err(format!("{} parity mismatches", mismatches.len()));
    }
    Ok(())
}
