//! Wave 0 conformance baseline harness (development evidence tool).
//!
//! Reuses the existing frozen corpora, conformance fixtures and public APIs to
//! print a reproducible Markdown matrix for all 11 languages under the current
//! build configuration. It does not perform formal product qualification and
//! does not modify source or fixtures.
//!
//! Run:
//! `cargo run --features application,grammar-dev --example wave0_conformance_matrix`
//! `cargo run --example wave0_conformance_matrix`

#![cfg(feature = "outline")]

use std::path::{Path, PathBuf};

use code_outline::Language;
use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::facts::declaration_facts_from_tree;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::query::{Pattern, SyntaxQuery, query};
use code_outline::engine::registry::{
    find, frontend_for_language, legacy_language_support, list_ids,
};
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::engine::tree::lossless_yield;
use code_outline::parse_outline;

struct LanguageCase {
    language: Language,
    name: &'static str,
    corpus_dir: &'static str,
    fixture: &'static str,
    frontends: &'static [(&'static str, &'static str)],
}

const LANGUAGES: &[LanguageCase] = &[
    LanguageCase {
        language: Language::JavaScript,
        name: "JavaScript",
        corpus_dir: "tests/fixtures/m6/corpus/javascript",
        fixture: "tests/fixtures/real_world/javascript_supported.js",
        frontends: &[
            ("javascript", "default outline"),
            ("javascript-generated", "grammar-dev"),
        ],
    },
    LanguageCase {
        language: Language::TypeScript,
        name: "TypeScript",
        corpus_dir: "tests/fixtures/m7/corpus/typescript",
        fixture: "tests/fixtures/m7/conformance/typescript/representative.ts",
        frontends: &[("typescript", "default outline")],
    },
    LanguageCase {
        language: Language::Python,
        name: "Python",
        corpus_dir: "tests/fixtures/m6/corpus/python",
        fixture: "tests/fixtures/real_world/python_supported.py",
        frontends: &[
            ("python", "default outline"),
            ("python-generated", "grammar-dev"),
        ],
    },
    LanguageCase {
        language: Language::Go,
        name: "Go",
        corpus_dir: "tests/fixtures/m6/corpus/go",
        fixture: "tests/fixtures/real_world/go_supported.go",
        frontends: &[("go-generated", "grammar-dev")],
    },
    LanguageCase {
        language: Language::Rust,
        name: "Rust",
        corpus_dir: "tests/fixtures/m7/corpus/rust",
        fixture: "tests/fixtures/m7/conformance/rust/representative.rs",
        frontends: &[("rust-generated", "grammar-dev")],
    },
    LanguageCase {
        language: Language::C,
        name: "C",
        corpus_dir: "tests/fixtures/m9/corpus/c",
        fixture: "tests/fixtures/m9/conformance/c/representative.c",
        frontends: &[("c-generated", "grammar-dev")],
    },
    LanguageCase {
        language: Language::Cpp,
        name: "C++",
        corpus_dir: "tests/fixtures/m9/corpus/cpp",
        fixture: "tests/fixtures/m9/conformance/cpp/representative.cpp",
        frontends: &[("cpp-generated", "grammar-dev")],
    },
    LanguageCase {
        language: Language::Java,
        name: "Java",
        corpus_dir: "tests/fixtures/m9/corpus/java",
        fixture: "tests/fixtures/m9/conformance/java/Representative.java",
        frontends: &[("java-generated", "grammar-dev")],
    },
    LanguageCase {
        language: Language::CSharp,
        name: "C#",
        corpus_dir: "tests/fixtures/m7/corpus/csharp",
        fixture: "tests/fixtures/m7/conformance/csharp/representative.cs",
        frontends: &[("csharp-generated", "grammar-dev")],
    },
    LanguageCase {
        language: Language::Vue,
        name: "Vue",
        corpus_dir: "tests/fixtures/m11/corpus/vue",
        fixture: "tests/fixtures/m11/conformance/vue/Representative.vue",
        frontends: &[("vue", "grammar-dev")],
    },
    LanguageCase {
        language: Language::Svelte,
        name: "Svelte",
        corpus_dir: "tests/fixtures/m11/corpus/svelte",
        fixture: "tests/fixtures/m11/conformance/svelte/Representative.svelte",
        frontends: &[("svelte", "grammar-dev")],
    },
];

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("read dir {}: {error}", dir.display()))
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_files(&path, out);
        } else {
            out.push(path);
        }
    }
}

fn corpus_files(dir: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_files(Path::new(dir), &mut files);
    files.sort();
    files
}

fn status_label(status: ParseStatus) -> &'static str {
    match status {
        ParseStatus::Complete => "Complete",
        ParseStatus::Recovered => "Recovered",
        ParseStatus::Partial(_) => "Partial",
        ParseStatus::Cancelled => "Cancelled",
        ParseStatus::Unsupported(_) => "Unsupported",
        ParseStatus::ResourceExceeded(_) => "ResourceExceeded",
    }
}

struct CorpusStats {
    files: usize,
    complete: usize,
    recovered: usize,
    partial: usize,
    resource: usize,
    other: usize,
    parse_errors: usize,
    lossless_ok: usize,
    schema_ok: usize,
    yield_ok: usize,
    opaque_files: usize,
    diagnostics: usize,
}

fn parse_corpus(frontend: &dyn Frontend, dir: &str) -> CorpusStats {
    let mut stats = CorpusStats {
        files: 0,
        complete: 0,
        recovered: 0,
        partial: 0,
        resource: 0,
        other: 0,
        parse_errors: 0,
        lossless_ok: 0,
        schema_ok: 0,
        yield_ok: 0,
        opaque_files: 0,
        diagnostics: 0,
    };
    for path in corpus_files(dir) {
        let source = std::fs::read_to_string(&path).unwrap();
        stats.files += 1;
        let result = match parse(
            frontend,
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        ) {
            Ok(result) => result,
            Err(_) => {
                stats.parse_errors += 1;
                continue;
            }
        };
        match result.status {
            ParseStatus::Complete => stats.complete += 1,
            ParseStatus::Recovered => stats.recovered += 1,
            ParseStatus::Partial(_) => stats.partial += 1,
            ParseStatus::ResourceExceeded(_) => stats.resource += 1,
            ParseStatus::Cancelled | ParseStatus::Unsupported(_) => stats.other += 1,
        }
        if result.tree.validate_lossless(&source).is_ok() {
            stats.lossless_ok += 1;
        }
        if result.tree.validate_schema(frontend.spec()).is_ok() {
            stats.schema_ok += 1;
        }
        if lossless_yield(&result.tree, &source).as_deref() == Some(source.as_str()) {
            stats.yield_ok += 1;
        }
        if !result.opaque_regions.is_empty() {
            stats.opaque_files += 1;
        }
        stats.diagnostics += result.diagnostics.len();
    }
    stats
}

struct FixtureEvidence {
    status: &'static str,
    diagnostics: usize,
    query_nodes: Option<usize>,
    lowering: &'static str,
    facts: Option<usize>,
    incremental: &'static str,
    regions: usize,
}

fn fixture_evidence(frontend: &'static dyn Frontend, fixture: &str) -> FixtureEvidence {
    let source = std::fs::read_to_string(fixture).unwrap();
    let result = parse(
        frontend,
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap_or_else(|error| panic!("fixture {fixture}: {error:?}"));
    let query_nodes = frontend.spec().capabilities.queries.then(|| {
        query(
            &result.tree,
            &SyntaxQuery::single(Pattern::any_node().with_capture("n")),
        )
        .len()
    });
    let lowering_some = frontend.declaration_lowering().is_some();
    let facts = frontend
        .declaration_lowering()
        .and_then(|_| declaration_facts_from_tree(frontend, &source, &result.tree))
        .map(|facts| facts.len());
    let incremental = if !frontend.spec().capabilities.incremental {
        "declared-no"
    } else {
        let mut session = match IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            source.clone(),
            ParseLimits::default(),
        ) {
            Ok(session) => session,
            Err(_) => {
                return FixtureEvidence {
                    status: status_label(result.status),
                    diagnostics: result.diagnostics.len(),
                    query_nodes,
                    lowering: if lowering_some { "yes" } else { "no" },
                    facts,
                    incremental: "open-error",
                    regions: frontend.document_regions(&source).len(),
                };
            }
        };
        let len = source.len() as u32;
        let edit = Edit::new(len, len, "\n");
        let updated = session.apply_edit(edit);
        match updated {
            Ok(updated) => {
                let new_source = session.source().to_string();
                match parse(
                    frontend,
                    &new_source,
                    ParsePlan::FullSyntax,
                    ParseLimits::default(),
                ) {
                    Ok(fresh) if updated.tree.structural_dump() == fresh.tree.structural_dump() => {
                        "match"
                    }
                    Ok(_) => "mismatch",
                    Err(_) => "fresh-error",
                }
            }
            Err(_) => "edit-error",
        }
    };
    FixtureEvidence {
        status: status_label(result.status),
        diagnostics: result.diagnostics.len(),
        query_nodes,
        lowering: if lowering_some { "yes" } else { "no" },
        facts,
        incremental,
        regions: frontend.document_regions(&source).len(),
    }
}

fn legacy_evidence(case: &LanguageCase, legacy_support: bool) -> String {
    let files = corpus_files(case.corpus_dir);
    let mut ok = 0usize;
    let mut declarations = 0usize;
    let mut diagnostics = 0usize;
    for path in &files {
        let source = std::fs::read_to_string(path).unwrap();
        if let Ok(parsed) = parse_outline(&source, case.language) {
            ok += 1;
            declarations += parsed.declarations.len();
            diagnostics += parsed.diagnostics.len();
        }
    }
    let advertised = if legacy_support {
        "full-syntax-advertised"
    } else {
        "outline-only"
    };
    format!(
        "{advertised}; corpus {ok}/{} files, {declarations} decls, {diagnostics} diags",
        files.len()
    )
}

#[cfg(feature = "application")]
fn runtime_evidence(language: Language, fixture: &str) -> String {
    use code_outline::application::ApplicationRuntime;
    let source = std::fs::read_to_string(fixture).unwrap();
    let mut runtime = ApplicationRuntime::with_defaults();
    let opened = match runtime.open(language, source) {
        Ok(opened) => opened,
        Err(error) => return format!("open-error({error})"),
    };
    let declarations = runtime
        .declarations(opened.document_id, opened.revision)
        .map_or_else(
            |error| format!("err({error})"),
            |items| items.len().to_string(),
        );
    let query_result = runtime.query(
        opened.document_id,
        opened.revision,
        &SyntaxQuery::single(Pattern::any_node().with_capture("n")),
    );
    let query_summary = match query_result {
        Ok(items) => format!("ok({})", items.len()),
        Err(error) => format!("err({error})"),
    };
    let _ = runtime.close(opened.document_id, opened.revision);
    format!(
        "{} / {:?} / decls={declarations} / query={query_summary} / diags={}",
        match opened.backend {
            code_outline::application::SessionBackend::IncrementalCore => "IncrementalCore",
            code_outline::application::SessionBackend::LegacyOutline => "LegacyOutline",
        },
        opened.status,
        opened.diagnostics.len()
    )
}

fn main() {
    println!("# Wave 0 Conformance Matrix (generated)");
    println!();
    println!("Build configuration:");
    println!();
    println!(
        "- features: outline={}, analysis={}, application={}, grammar-dev={}, application-serde={}",
        cfg!(feature = "outline"),
        cfg!(feature = "analysis"),
        cfg!(feature = "application"),
        cfg!(feature = "grammar-dev"),
        cfg!(feature = "application-serde")
    );
    println!("- registered frontends: {}", list_ids().join(", "));
    println!("- corpus/fixture parsing: FullSyntax, ParseLimits::default()");
    println!("- formal PRODUCT qualification: not evaluated by this harness");
    println!();

    println!("## Language, backend and corpus evidence");
    println!();
    println!(
        "| Language | Legacy outline evidence | Engine frontend | Build gate | Chosen frontend_for_language | Spec capabilities | Lowering | Frozen corpus (C/R/P/Res/Err) | Lossless/Schema/Yield | Opaque files | Diags | Fixture status | Inc parity | Query nodes | Regions |"
    );
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    let legacy = legacy_language_support();
    for case in LANGUAGES {
        let legacy_support = legacy
            .iter()
            .find(|(language, _)| *language == case.language)
            .is_some_and(|(_, advertised)| *advertised);
        let legacy_text = legacy_evidence(case, legacy_support);
        let chosen = frontend_for_language(case.language)
            .map_or("none".to_owned(), |fe| fe.spec().id.as_ref().to_owned());
        for (index, (id, gate)) in case.frontends.iter().enumerate() {
            let Some(frontend) = find(id) else {
                println!(
                    "| {} | {} | {} (not built) | {} | {} | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a | n/a |",
                    case.name,
                    if index == 0 { legacy_text.as_str() } else { "" },
                    id,
                    gate,
                    if index == 0 { chosen.as_str() } else { "" }
                );
                continue;
            };
            let spec = frontend.spec();
            let caps = format!(
                "full={} surf={} inc={} qry={} rec={} outline={} facts={}",
                spec.capabilities.full_syntax,
                spec.capabilities.surface_syntax,
                spec.capabilities.incremental,
                spec.capabilities.queries,
                spec.capabilities.recovery,
                spec.capabilities.outline_projection,
                spec.capabilities.facts_projection
            );
            let stats = parse_corpus(frontend, case.corpus_dir);
            let evidence = fixture_evidence(frontend, case.fixture);
            let corpus = format!(
                "{}/{}/{}/{}/{}",
                stats.complete, stats.recovered, stats.partial, stats.resource, stats.parse_errors
            );
            let lossless = format!(
                "{}/{}/{}",
                stats.lossless_ok, stats.schema_ok, stats.yield_ok
            );
            let query_nodes = evidence
                .query_nodes
                .map_or_else(|| "n/a".to_owned(), |count| count.to_string());
            let facts = evidence
                .facts
                .map_or_else(|| "-".to_owned(), |count| count.to_string());
            println!(
                "| {} | {} | {} | {} | {} | {} | {} ({facts}) | {} | {} | {} | {} | {}/{} | {} | {} | {} |",
                case.name,
                if index == 0 { legacy_text.as_str() } else { "" },
                id,
                gate,
                if index == 0 { chosen.as_str() } else { "" },
                caps,
                evidence.lowering,
                corpus,
                lossless,
                stats.opaque_files,
                stats.diagnostics,
                evidence.status,
                evidence.diagnostics,
                evidence.incremental,
                query_nodes,
                evidence.regions
            );
        }
    }

    println!();
    println!("## Runtime integration evidence");
    println!();
    #[cfg(feature = "application")]
    {
        println!("| Language | ApplicationRuntime.with_defaults |");
        println!("|---|---|");
        for case in LANGUAGES {
            println!(
                "| {} | {} |",
                case.name,
                runtime_evidence(case.language, case.fixture)
            );
        }
    }
    #[cfg(not(feature = "application"))]
    {
        println!("`application` feature not built; runtime integration not measured.");
    }
    println!();
    println!(
        "Notes: C/R/P/Res/Err = Complete/Recovered/Partial/ResourceExceeded/parse-error counts; Lossless/Schema/Yield are counts over the same frozen corpus; fixture status and incremental parity use the listed conformance/real-world fixture; query nodes use `any_node` capture on that fixture."
    );
}
