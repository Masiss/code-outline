//! Stage 6 production comparison and scaling harness (feature `grammar-dev`).
//!
//! Reports deterministic structural/work counts plus median wall time for the
//! production procedural JS frontend, generated production-schema frontend
//! (full and projected plans), incremental session edits, and optionally the
//! Tree-sitter CLI (`--treesitter-lib`). This is a comparison receipt driver,
//! not a qualification gate.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::frontends::javascript::{self as js, generated};
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use std::env;
use std::fs;
use std::process::Command;
use std::time::Instant;

fn matched_corpus(units: usize) -> String {
    let mut source = String::new();
    source.push_str("let start = 1 + 2 * 3;\n");
    for index in 0..units {
        source.push_str(&format!(
            "let v{index} = {index} + 1 * 2;\n\
function f{index}(a, b) {{ let c = a + b * {index}; return c + a; }}\n\
class C{index} extends Base {{ m(x) {{ return x + {index}; }} field; }}\n\
if (v{index}) {{ v{index} = v{index} + 1; }} else {{ v{index} = 0; }}\n\
while (v{index}) {{ v{index} = v{index} - 1; }}\n"
        ));
    }
    source.push_str("let tail = start;\n");
    source
}

fn incremental_corpus() -> String {
    let mut source = String::from("function incremental() {\n");
    for index in 0..40 {
        source.push_str(&format!("  let s{index} = {index} + 1;\n"));
    }
    source.push_str("  let tail = 0;\n  return tail;\n}\nlet after = 1;\n");
    source
}

fn median_ns(mut samples: Vec<u64>) -> u64 {
    samples.sort_unstable();
    samples[samples.len() / 2]
}

fn measure_parse(
    frontend: &dyn Frontend,
    source: &str,
    plan: ParsePlan,
    iterations: usize,
    repeats: usize,
) -> (u64, u64, u64, u64) {
    let value = parse(frontend, source, plan, ParseLimits::default()).expect("warmup parse");
    assert_eq!(value.status, ParseStatus::Complete);
    value.tree.validate_lossless(source).expect("lossless");
    value.tree.validate_schema(frontend.spec()).expect("schema");
    let nodes = value.work.nodes;
    let steps = value.work.steps;
    let retained = value.tree.stats().retained_bytes as u64;
    let mut samples = Vec::with_capacity(repeats);
    for _ in 0..repeats {
        let start = Instant::now();
        for _ in 0..iterations {
            let parsed = parse(frontend, source, plan, ParseLimits::default()).expect("parse");
            std::hint::black_box(parsed.tree.root.width);
        }
        let elapsed = start.elapsed().as_nanos() as u64;
        samples.push(elapsed / iterations as u64);
    }
    (median_ns(samples), retained, nodes, steps)
}

fn measure_incremental(frontend: &'static dyn Frontend, edits: usize) -> (u64, String) {
    let source = incremental_corpus();
    let mut last_reused = 0u64;
    for attempt in 0..3 {
        let mut session = IncrementalSession::open(
            frontend,
            ParsePlan::FullSyntax,
            source.clone(),
            ParseLimits::default(),
        )
        .expect("open session");
        let start = Instant::now();
        for index in 0..edits {
            let current = session.source();
            let from = if index % 2 == 0 {
                "let tail = 0;"
            } else {
                "let tail = 1;"
            };
            let to = if index % 2 == 0 {
                "let tail = 1;"
            } else {
                "let tail = 0;"
            };
            let at = current.find(from).expect("incremental target") as u32;
            let parsed = session
                .apply_edit(Edit::new(at, at + from.len() as u32, to))
                .expect("incremental edit");
            assert_eq!(parsed.status, ParseStatus::Complete);
            parsed
                .tree
                .validate_lossless(session.source().as_ref())
                .expect("lossless");
            last_reused = parsed.work.reused_nodes;
        }
        let elapsed = start.elapsed().as_nanos() as u64;
        if attempt == 2 {
            let stats = session.incremental_state_stats();
            let detail = format!(
                "checkpoint_resumes={} resumed_actions={} fresh_actions={} reused_nodes_last={}",
                stats.checkpoint_resumes, stats.resumed_actions, stats.fresh_actions, last_reused
            );
            return (elapsed / edits as u64, detail);
        }
    }
    unreachable!()
}

fn measure_treesitter(lib: &str, corpus: &str, repeats: usize) -> Option<(f64, usize)> {
    let path = env::temp_dir().join("code_outline_stage6_corpus.js");
    fs::write(&path, corpus).ok()?;
    let mut samples = Vec::with_capacity(repeats);
    for _ in 0..repeats {
        let output = Command::new("tree-sitter")
            .args(["parse", "-l", lib, "--lang-name", "javascript", "-t", "-q"])
            .arg(&path)
            .output()
            .ok()?;
        if !output.status.success() {
            eprintln!(
                "tree-sitter failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            return None;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let line = stdout.lines().find(|line| line.contains("Parse:"))?;
        let after = line.split("Parse:").nth(1)?.trim();
        let value = after.split_whitespace().next()?;
        samples.push(value.parse::<f64>().ok()?);
    }
    samples.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Some((samples[samples.len() / 2], corpus.len()))
}

fn main() {
    let mut iterations = 40usize;
    let mut repeats = 5usize;
    let mut units = 24usize;
    let mut treesitter_lib: Option<String> = None;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--iterations" => {
                iterations = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(iterations)
            }
            "--repeats" => repeats = args.next().and_then(|v| v.parse().ok()).unwrap_or(repeats),
            "--units" => units = args.next().and_then(|v| v.parse().ok()).unwrap_or(units),
            "--treesitter-lib" => treesitter_lib = args.next(),
            other => panic!("unknown argument {other}"),
        }
    }
    let corpus = matched_corpus(units);
    let procedural = js::frontend();
    let generated_frontend = generated::frontend();
    println!(
        "case\tbackend\tplan\tunits\tbytes\titerations\tmedian_ns_parse\tretained_bytes\tsteps\tnodes"
    );
    println!(
        "meta\tcorpus_bytes\t{}\tcorpus_units\t{}\titerations\t{iterations}\trepeats\t{repeats}",
        corpus.len(),
        units
    );
    for (label, frontend, plan) in [
        ("procedural_full", procedural, ParsePlan::FullSyntax),
        ("generated_full", generated_frontend, ParsePlan::FullSyntax),
        ("generated_outline", generated_frontend, ParsePlan::Outline),
    ] {
        let (ns, retained, nodes, steps) =
            measure_parse(frontend, &corpus, plan, iterations, repeats);
        let plan_label = match plan {
            ParsePlan::FullSyntax => "full",
            ParsePlan::Surface => "surface",
            ParsePlan::Outline => "outline",
        };
        println!(
            "matched\t{label}\t{plan_label}\t{units}\t{}\t{iterations}\t{ns}\t{retained}\t{steps}\t{nodes}",
            corpus.len()
        );
    }

    println!("case\tbackend\tplan\tbytes\titerations\tmedian_ns_edit\tdetail");
    for (label, frontend) in [
        ("procedural_full", procedural),
        ("generated_full", generated_frontend),
    ] {
        let (ns, detail) = measure_incremental(frontend, 24);
        println!(
            "incremental\t{label}\tfull\t{}\t24\t{ns}\t{detail}",
            incremental_corpus().len()
        );
    }

    println!(
        "case\tbackend\tplan\tunits\tbytes\titerations\tmedian_ns_parse\tretained_bytes\tsteps\tnodes"
    );
    for count in [8usize, 32, 128] {
        let source = matched_corpus(count);
        let parsed = parse(
            generated_frontend,
            &source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        parsed.tree.validate_lossless(&source).unwrap();
        println!(
            "scaling\tgenerated_full\tfull\t{count}\t{}\t1\t0\t{}\t{}\t{}",
            source.len(),
            parsed.tree.stats().retained_bytes,
            parsed.work.steps,
            parsed.work.nodes
        );
    }

    if let Some(lib) = treesitter_lib {
        match measure_treesitter(&lib, &corpus, repeats) {
            Some((ms, bytes)) => println!(
                "matched\ttreesitter_cli\tfull\t{units}\t{bytes}\t{iterations}\t{}\t0\t0\t0",
                (ms * 1_000_000.0).round() as u64
            ),
            None => eprintln!("tree-sitter comparison skipped (lib/CLI failure)"),
        }
    }
}
