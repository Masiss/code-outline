//! Experimental direct-coded LR probe (feature `grammar-dev`).
//!
//! Compares generated direct-coded Rust execution with the generic table
//! runtime and procedural recognizer on matched token streams. Generated
//! modules live in `examples/e1_direct_probe/` and are produced by
//! `examples/e1_direct_codegen.rs`.

#[cfg(feature = "grammar-dev")]
#[allow(dead_code)]
#[path = "core_perf_probe/system.rs"]
mod system;

#[cfg(feature = "grammar-dev")]
#[path = "e1_direct_probe/generated_js.rs"]
mod direct_js;

#[cfg(feature = "grammar-dev")]
#[path = "e1_direct_probe/generated_python.rs"]
mod direct_python;

#[cfg(feature = "grammar-dev")]
fn main() -> std::process::ExitCode {
    use code_outline::engine::grammar::e1_models::{
        E1Language, malformed_corpus, map_tokens, model_grammar, valid_corpus,
    };
    use code_outline::engine::grammar::e1_procedural::parse_procedural;
    use code_outline::engine::grammar::lr::{ParseTable, TableAlgorithm, build_table};
    use code_outline::engine::grammar::runtime::{LrLimits, LrOutcome, RuntimeToken, parse_lr};
    use std::hint::black_box;
    use std::time::Instant;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Engine {
        Direct,
        Runtime,
        Procedural,
    }

    let raw: Vec<String> = std::env::args().skip(1).collect();
    let mut language = E1Language::JsSubset;
    let mut units = 256usize;
    let mut iters = 100usize;
    let mut engine = Engine::Direct;
    let mut verify = false;
    let mut index = 0;
    while index < raw.len() {
        let key = raw[index].as_str();
        let value = raw.get(index + 1).cloned().unwrap_or_default();
        match key {
            "--language" => {
                language = match value.as_str() {
                    "js" => E1Language::JsSubset,
                    "python" => E1Language::PythonSubset,
                    other => {
                        eprintln!("unknown language {other}");
                        return std::process::ExitCode::FAILURE;
                    }
                };
            }
            "--units" => units = value.parse().unwrap_or(256),
            "--iters" => iters = value.parse().unwrap_or(100),
            "--engine" => {
                engine = match value.as_str() {
                    "direct" => Engine::Direct,
                    "runtime" => Engine::Runtime,
                    "procedural" => Engine::Procedural,
                    other => {
                        eprintln!("unknown engine {other}");
                        return std::process::ExitCode::FAILURE;
                    }
                };
            }
            "--verify" => {
                verify = true;
                index -= 1;
            }
            other => {
                eprintln!("unknown arg {other}");
                return std::process::ExitCode::FAILURE;
            }
        }
        index += 2;
    }
    let grammar = model_grammar(language);
    let table: ParseTable = match build_table(&grammar, TableAlgorithm::Lalr1) {
        Ok(table) => table,
        Err(errors) => {
            eprintln!("table error: {errors:?}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let source = valid_corpus(language, units);
    let tokens = map_tokens(language, &grammar, &source);
    let limits = LrLimits::default();
    system::print_process_state("host");
    println!("language={}", language.name());
    println!("engine={engine:?}");
    println!("units={units}");
    println!("iters={iters}");
    println!("source_bytes={}", source.len());
    println!("tokens={}", tokens.len());
    println!("state_count={}", table.state_count);
    let direct = |table: &ParseTable, tokens: &[RuntimeToken], eof_pos: u32| -> LrOutcome {
        match language {
            E1Language::JsSubset => direct_js::parse_direct(table, tokens, eof_pos, limits),
            E1Language::PythonSubset => direct_python::parse_direct(table, tokens, eof_pos, limits),
        }
    };
    if verify {
        let reference = parse_lr(&table, &tokens, source.len() as u32, limits);
        let generated = direct(&table, &tokens, source.len() as u32);
        assert_eq!(generated, reference, "valid corpus direct outcome mismatch");
        for (name, malformed) in malformed_corpus(language) {
            let mal_tokens = map_tokens(language, &grammar, &malformed);
            let reference = parse_lr(&table, &mal_tokens, malformed.len() as u32, limits);
            let generated = direct(&table, &mal_tokens, malformed.len() as u32);
            assert_eq!(generated, reference, "malformed {name} direct mismatch");
        }
        for limit in [
            LrLimits {
                max_steps: 1,
                ..LrLimits::default()
            },
            LrLimits {
                max_stack_entries: 2,
                ..LrLimits::default()
            },
        ] {
            let reference = parse_lr(&table, &tokens, source.len() as u32, limit);
            let generated = match language {
                E1Language::JsSubset => {
                    direct_js::parse_direct(&table, &tokens, source.len() as u32, limit)
                }
                E1Language::PythonSubset => {
                    direct_python::parse_direct(&table, &tokens, source.len() as u32, limit)
                }
            };
            assert_eq!(generated, reference, "limit mismatch");
        }
        println!("verify=ok");
    }
    match engine {
        Engine::Direct => {
            let baseline = direct(&table, &tokens, source.len() as u32);
            println!("status={}", baseline.status.name());
            println!("steps={}", baseline.steps);
            println!("reductions={}", baseline.reductions);
            println!("used_productions={}", baseline.used_productions.len());
        }
        Engine::Runtime => {
            let baseline = parse_lr(&table, &tokens, source.len() as u32, limits);
            println!("status={}", baseline.status.name());
            println!("steps={}", baseline.steps);
            println!("reductions={}", baseline.reductions);
            println!("used_productions={}", baseline.used_productions.len());
        }
        Engine::Procedural => {
            let baseline = parse_procedural(language, &grammar, &tokens, limits);
            println!("status={}", baseline.status.name());
            println!("steps={}", baseline.steps);
            println!("nodes={}", baseline.nodes);
        }
    }
    if std::env::var_os("E1_PROFILE_WAIT_STOP").is_some() {
        let pid = std::process::id();
        let _ = std::process::Command::new("kill")
            .args(["-STOP", &pid.to_string()])
            .status();
    }
    let mut checksum = 0u64;
    let start = Instant::now();
    for _ in 0..iters {
        match engine {
            Engine::Direct => {
                let outcome = direct(black_box(&table), black_box(&tokens), source.len() as u32);
                checksum ^= black_box(outcome.steps ^ outcome.reductions ^ outcome.shifts);
            }
            Engine::Runtime => {
                let outcome = parse_lr(
                    black_box(&table),
                    black_box(&tokens),
                    source.len() as u32,
                    black_box(limits),
                );
                checksum ^= black_box(outcome.steps ^ outcome.reductions ^ outcome.shifts);
            }
            Engine::Procedural => {
                let outcome = parse_procedural(
                    language,
                    black_box(&grammar),
                    black_box(&tokens),
                    black_box(limits),
                );
                checksum ^= black_box(outcome.steps ^ outcome.nodes);
            }
        }
    }
    let elapsed_ns = start.elapsed().as_nanos() as u64;
    println!("checksum={checksum}");
    println!("elapsed_ns={elapsed_ns}");
    if iters > 0 {
        println!("per_iter_ns={}", elapsed_ns / iters as u64);
        println!(
            "per_token_ns={}",
            elapsed_ns / iters as u64 / u64::try_from(tokens.len()).unwrap_or(1).max(1)
        );
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(not(feature = "grammar-dev"))]
fn main() -> std::process::ExitCode {
    eprintln!("e1_direct_probe requires --features grammar-dev");
    std::process::ExitCode::FAILURE
}
