//! Manual observable-contract probe for real-world fixture files.
//! Usage: cargo run --release --features grammar-dev --example real_world_observable_probe -- FILES...

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::registry::find;
use code_outline::engine::tree::lossless_yield;
use std::path::Path;

fn main() {
    for argument in std::env::args().skip(1) {
        let path = Path::new(&argument);
        let Some(extension) = path.extension().and_then(|value| value.to_str()) else {
            eprintln!("skip\t{argument}\tunknown_extension");
            continue;
        };
        let language = match extension {
            "js" => "javascript",
            "py" => "python",
            "go" => "go",
            _ => {
                eprintln!("skip\t{argument}\tunsupported_extension");
                continue;
            }
        };
        let frontend_id = std::env::var("CODE_OUTLINE_PROBE_FRONTEND")
            .unwrap_or_else(|_| format!("{language}-generated"));
        let Some(frontend) = find(&frontend_id) else {
            eprintln!("skip\t{argument}\tmissing_frontend");
            continue;
        };
        let Ok(source) = std::fs::read_to_string(path) else {
            eprintln!("skip\t{argument}\tread_error");
            continue;
        };
        for plan in [ParsePlan::FullSyntax, ParsePlan::Outline] {
            let outcome = parse(frontend, &source, plan, ParseLimits::default());
            match outcome {
                Ok(result) => {
                    let lossless = result.tree.validate_lossless(&source).is_ok();
                    let yield_exact =
                        lossless_yield(&result.tree, &source).as_deref() == Some(source.as_str());
                    let schema = result.tree.validate_schema(frontend.spec()).is_ok();
                    let opaque = result
                        .opaque_regions
                        .iter()
                        .filter(|region| {
                            region.kind
                                == code_outline::engine::frontend::OpaqueRegionKind::ProjectionCut
                        })
                        .count();
                    if std::env::var("CODE_OUTLINE_PROBE_DIAGNOSTICS").is_ok() {
                        for diagnostic in &result.diagnostics {
                            eprintln!(
                                "diag\t{argument}\t{plan:?}\t{:?}\t{}..{}",
                                diagnostic.kind, diagnostic.span.start, diagnostic.span.end
                            );
                        }
                    }
                    eprintln!(
                        "obs\t{argument}\t{language}\t{plan:?}\t{:?}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
                        result.status,
                        result.diagnostics.len(),
                        result.tree.stats().nodes,
                        result.tree.root.token_count,
                        result.work.steps,
                        opaque,
                        lossless,
                        schema,
                        yield_exact,
                    );
                }
                Err(error) => {
                    eprintln!("obs\t{argument}\t{language}\t{plan:?}\terror\t{error}");
                }
            }
        }
    }
}
