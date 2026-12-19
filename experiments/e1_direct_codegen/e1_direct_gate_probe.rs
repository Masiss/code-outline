//! F2-methodology probe for the experimental direct-coded LALR fast path.
//!
//! Uses the same counting allocator, 256-unit matched corpus, sample format
//! and repeats as `examples/e1_gate2_probe.rs`, and checks the direct outcome
//! against the reference runtime before timing.

#[cfg(feature = "grammar-dev")]
#[allow(dead_code)]
#[path = "core_perf_probe/alloc.rs"]
mod alloc;
#[cfg(feature = "grammar-dev")]
#[allow(dead_code)]
#[path = "core_perf_probe/system.rs"]
mod system;

#[cfg(feature = "grammar-dev")]
#[allow(dead_code)]
#[path = "e1_direct_probe/generated_js.rs"]
mod direct_js;

#[cfg(feature = "grammar-dev")]
#[allow(dead_code)]
#[path = "e1_direct_probe/generated_python.rs"]
mod direct_python;

#[cfg(feature = "grammar-dev")]
fn main() -> std::process::ExitCode {
    use code_outline::engine::grammar::e1_models::{
        E1Language, malformed_corpus, map_tokens, model_grammar, valid_corpus,
    };
    use code_outline::engine::grammar::e1_procedural::parse_procedural;
    use code_outline::engine::grammar::lr::{TableAlgorithm, build_table};
    use code_outline::engine::grammar::runtime::{LrLimits, parse_lr};
    use system::Args;

    let args = match Args::parse(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("{error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let language = match args.required("language") {
        Ok("js" | "js_subset") => E1Language::JsSubset,
        Ok("python" | "python_subset" | "py") => E1Language::PythonSubset,
        Ok(other) => {
            eprintln!("unsupported language {other}");
            return std::process::ExitCode::FAILURE;
        }
        Err(error) => {
            eprintln!("{error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let units = args.usize_or("units", 256).unwrap_or(256);
    let repeats = args.usize_or("repeats", 5).unwrap_or(5);
    let grammar = model_grammar(language);
    let table = match build_table(&grammar, TableAlgorithm::Lalr1) {
        Ok(table) => table,
        Err(errors) => {
            eprintln!("table failed: {errors:?}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let source = valid_corpus(language, units);
    let tokens = map_tokens(language, &grammar, &source);
    let limits = LrLimits::default();
    let direct = |tokens: &[code_outline::engine::grammar::runtime::RuntimeToken]| match language {
        E1Language::JsSubset => {
            direct_js::parse_direct(&table, tokens, source.len() as u32, limits)
        }
        E1Language::PythonSubset => {
            direct_python::parse_direct(&table, tokens, source.len() as u32, limits)
        }
    };
    let reference = parse_lr(&table, &tokens, source.len() as u32, limits);
    let generated = direct(&tokens);
    if generated != reference {
        eprintln!("direct outcome mismatch on valid corpus");
        return std::process::ExitCode::FAILURE;
    }
    for (name, malformed) in malformed_corpus(language) {
        let mal_tokens = map_tokens(language, &grammar, &malformed);
        let reference = parse_lr(&table, &mal_tokens, malformed.len() as u32, limits);
        let generated = match language {
            E1Language::JsSubset => {
                direct_js::parse_direct(&table, &mal_tokens, malformed.len() as u32, limits)
            }
            E1Language::PythonSubset => {
                direct_python::parse_direct(&table, &mal_tokens, malformed.len() as u32, limits)
            }
        };
        if generated != reference {
            eprintln!("direct outcome mismatch on malformed {name}");
            return std::process::ExitCode::FAILURE;
        }
    }
    println!("probe=e1-direct-gate");
    println!("language={}", language.name());
    println!("algorithm=lalr1");
    println!("units={units}");
    println!("repeats={repeats}");
    println!("source_bytes={}", source.len());
    println!("tokens={}", tokens.len());
    println!("table.states={}", table.state_count);
    println!("valid.status=complete");
    println!(
        "valid.used_productions={}",
        generated.used_productions.len()
    );
    system::print_process_state("host_before");

    // Direct samples (matching run_parse_samples shape).
    let warm = direct(&tokens);
    std::hint::black_box(warm.steps);
    alloc::reset_peak();
    let before = alloc::snapshot();
    let mut direct_samples = Vec::with_capacity(repeats);
    for _ in 0..repeats {
        let start = std::time::Instant::now();
        let outcome = direct(&tokens);
        direct_samples.push(start.elapsed().as_nanos() as u64);
        std::hint::black_box(outcome.steps);
    }
    let after = alloc::snapshot();
    println!("direct.steps={}", generated.steps);
    println!("direct.reductions={}", generated.reductions);
    println!(
        "direct.used_productions={}",
        generated.used_productions.len()
    );
    println!(
        "direct.allocated_delta_bytes={}",
        after
            .total_allocated_bytes
            .saturating_sub(before.total_allocated_bytes)
    );
    system::print_u64_samples("direct", &direct_samples);

    // Procedural samples.
    let warm = parse_procedural(language, &grammar, &tokens, limits);
    std::hint::black_box(warm.steps);
    alloc::reset_peak();
    let before = alloc::snapshot();
    let mut procedural_samples = Vec::with_capacity(repeats);
    for _ in 0..repeats {
        let start = std::time::Instant::now();
        let outcome = parse_procedural(language, &grammar, &tokens, limits);
        procedural_samples.push(start.elapsed().as_nanos() as u64);
        std::hint::black_box(outcome.steps);
    }
    let after = alloc::snapshot();
    println!(
        "procedural.allocated_delta_bytes={}",
        after
            .total_allocated_bytes
            .saturating_sub(before.total_allocated_bytes)
    );
    system::print_u64_samples("procedural", &procedural_samples);

    let percentile = |samples: &[u64], p: usize| -> u64 {
        let mut sorted = samples.to_vec();
        sorted.sort_unstable();
        let index = (sorted.len().saturating_sub(1) * p) / 100;
        sorted.get(index).copied().unwrap_or(0)
    };
    let direct_p50 = percentile(&direct_samples, 50);
    let procedural_p50 = percentile(&procedural_samples, 50);
    let ratio = if direct_p50 > 0 {
        procedural_p50 as f64 / direct_p50 as f64
    } else {
        0.0
    };
    println!("direct.p50_ns={direct_p50}");
    println!("procedural.p50_ns={procedural_p50}");
    println!("ratio.procedural_over_direct={ratio:.6}");
    system::print_process_state("host_after");
    std::process::ExitCode::SUCCESS
}

#[cfg(not(feature = "grammar-dev"))]
fn main() -> std::process::ExitCode {
    eprintln!("e1_direct_gate_probe requires --features grammar-dev");
    std::process::ExitCode::FAILURE
}
