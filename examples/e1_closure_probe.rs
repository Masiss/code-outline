//! Experimental compiled transition-closure probe (feature `grammar-dev`).
//!
//! Verifies observable equivalence with the reference runtime and compares
//! closure-executed LR, table runtime and procedural recognition on matched
//! token streams.

#[cfg(feature = "grammar-dev")]
fn main() -> std::process::ExitCode {
    use code_outline::engine::e1_tooling::map_tokens;
    use code_outline::engine::grammar::lr::{ParseTable, TableAlgorithm, build_table};
    use code_outline::engine::grammar::research::closure::{
        build_closure, parse_with_closure, parse_with_closure_tracked,
    };
    use code_outline::engine::grammar::research::e1_models::{
        E1Language, malformed_corpus, model_grammar, valid_corpus,
    };
    use code_outline::engine::grammar::research::e1_procedural::parse_procedural;
    use code_outline::engine::grammar::research::runtime::{LrLimits, parse_lr};
    use std::hint::black_box;
    use std::time::Instant;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Engine {
        Closure,
        Tracked,
        Runtime,
        Procedural,
    }

    let raw: Vec<String> = std::env::args().skip(1).collect();
    let mut language = E1Language::JsSubset;
    let mut algorithm = TableAlgorithm::Lalr1;
    let mut units = 256usize;
    let mut iters = 100usize;
    let mut engine = Engine::Closure;
    let mut verify = false;
    let mut index = 0;
    while index < raw.len() {
        let key = raw[index].as_str();
        let value = raw.get(index + 1).cloned().unwrap_or_default();
        match key {
            "--language" => {
                language = match value.as_str() {
                    "js" | "js_subset" => E1Language::JsSubset,
                    "python" | "python_subset" | "py" => E1Language::PythonSubset,
                    other => {
                        eprintln!("unknown language {other}");
                        return std::process::ExitCode::FAILURE;
                    }
                };
            }
            "--algo" => {
                algorithm = match value.as_str() {
                    "lalr1" | "lalr" => TableAlgorithm::Lalr1,
                    "canonical_lr1" | "lr1" => TableAlgorithm::CanonicalLr1,
                    other => {
                        eprintln!("unknown algo {other}");
                        return std::process::ExitCode::FAILURE;
                    }
                };
            }
            "--units" => units = value.parse().unwrap_or(256),
            "--iters" => iters = value.parse().unwrap_or(100),
            "--engine" => {
                engine = match value.as_str() {
                    "closure" => Engine::Closure,
                    "tracked" => Engine::Tracked,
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
    let table: ParseTable = match build_table(&grammar, algorithm) {
        Ok(table) => table,
        Err(errors) => {
            eprintln!("table error: {errors:?}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let closure = build_closure(&table);
    let source = valid_corpus(language, units);
    let tokens = map_tokens(language, &grammar, &source);
    let limits = LrLimits::default();
    let entry_bytes = closure.entries.len()
        * std::mem::size_of::<code_outline::engine::grammar::research::closure::ClosureEntry>();
    let lookup_bytes = closure.lookup.len() * 4;
    let total_bytes = lookup_bytes
        + entry_bytes
        + closure.shift_pairs.len() * 2
        + closure.goto_pairs.len() * 2
        + closure.recipes.len() * 4;
    println!("language={}", language.name());
    println!("algorithm={}", algorithm.name());
    println!("engine={engine:?}");
    println!("units={units}");
    println!("iters={iters}");
    println!("source_bytes={}", source.len());
    println!("tokens={}", tokens.len());
    println!("states={}", table.state_count);
    println!("closure.enabled={}", closure.is_enabled());
    println!("closure.pairs={}", closure.pair_count);
    println!("closure.entries={}", closure.entries.len());
    println!("closure.valid_entries={}", closure.valid_entries);
    println!("closure.max_chain={}", closure.max_chain);
    println!("closure.recipe_len={}", closure.recipes.len());
    println!(
        "closure.shift_pairs_bytes={}",
        closure.shift_pairs.len() * 2
    );
    println!("closure.goto_pairs_bytes={}", closure.goto_pairs.len() * 2);
    println!("closure.lookup_bytes={lookup_bytes}");
    println!("closure.entries_bytes={entry_bytes}");
    println!("closure.total_bytes={total_bytes}");
    println!("table.dense_bytes={}", table.dense_bytes());
    if verify {
        let reference = parse_lr(&table, &tokens, source.len() as u32, limits);
        let closed = parse_with_closure(&table, &closure, &tokens, source.len() as u32, limits);
        assert_eq!(closed, reference, "valid corpus closure outcome mismatch");
        let tracked =
            parse_with_closure_tracked(&table, &closure, &tokens, source.len() as u32, limits);
        assert_eq!(
            tracked.outcome, reference,
            "tracked closure outcome mismatch"
        );
        println!("closure.stats={:?}", tracked.stats);
        for (name, malformed) in malformed_corpus(language) {
            let mal_tokens = map_tokens(language, &grammar, &malformed);
            let reference = parse_lr(&table, &mal_tokens, malformed.len() as u32, limits);
            let closed = parse_with_closure(
                &table,
                &closure,
                &mal_tokens,
                malformed.len() as u32,
                limits,
            );
            assert_eq!(closed, reference, "malformed {name} closure mismatch");
        }
        for limit in [
            LrLimits {
                max_steps: 1,
                ..LrLimits::default()
            },
            LrLimits {
                max_steps: 145_923 - 10,
                ..LrLimits::default()
            },
            LrLimits {
                max_stack_entries: 2,
                ..LrLimits::default()
            },
        ] {
            let reference = parse_lr(&table, &tokens, source.len() as u32, limit);
            let closed = parse_with_closure(&table, &closure, &tokens, source.len() as u32, limit);
            assert_eq!(closed, reference, "limit mismatch");
        }
        println!("verify=ok");
    }
    let baseline = match engine {
        Engine::Closure => {
            parse_with_closure(&table, &closure, &tokens, source.len() as u32, limits)
        }
        Engine::Tracked => {
            parse_with_closure_tracked(&table, &closure, &tokens, source.len() as u32, limits)
                .outcome
        }
        Engine::Runtime => parse_lr(&table, &tokens, source.len() as u32, limits),
        Engine::Procedural => {
            let outcome = parse_procedural(language, &grammar, &tokens, limits);
            println!("status={:?}", outcome.status);
            println!("steps={}", outcome.steps);
            println!("nodes={}", outcome.nodes);
            if std::env::var_os("E1_PROFILE_WAIT_STOP").is_some() {
                let pid = std::process::id();
                let _ = std::process::Command::new("kill")
                    .args(["-STOP", &pid.to_string()])
                    .status();
            }
            let mut checksum = 0u64;
            let start = Instant::now();
            for _ in 0..iters {
                let outcome = parse_procedural(
                    language,
                    black_box(&grammar),
                    black_box(&tokens),
                    black_box(limits),
                );
                checksum ^= black_box(outcome.steps ^ outcome.nodes);
            }
            let elapsed_ns = start.elapsed().as_nanos() as u64;
            println!("checksum={checksum}");
            println!("elapsed_ns={elapsed_ns}");
            println!("per_iter_ns={}", elapsed_ns / iters as u64);
            return std::process::ExitCode::SUCCESS;
        }
    };
    println!("status={:?}", baseline.status);
    println!("steps={}", baseline.steps);
    println!("shifts={}", baseline.shifts);
    println!("reductions={}", baseline.reductions);
    println!("used_productions={}", baseline.used_productions.len());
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
            Engine::Closure => {
                let outcome = parse_with_closure(
                    black_box(&table),
                    black_box(&closure),
                    black_box(&tokens),
                    source.len() as u32,
                    black_box(limits),
                );
                checksum ^= black_box(outcome.steps ^ outcome.reductions ^ outcome.shifts);
            }
            Engine::Tracked => {
                let result = parse_with_closure_tracked(
                    black_box(&table),
                    black_box(&closure),
                    black_box(&tokens),
                    source.len() as u32,
                    black_box(limits),
                );
                let outcome: &code_outline::engine::grammar::research::runtime::LrOutcome =
                    &result.outcome;
                checksum ^= black_box(
                    outcome.steps
                        ^ outcome.reductions
                        ^ outcome.shifts
                        ^ result.stats.closed_reductions,
                );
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
            Engine::Procedural => unreachable!(),
        }
    }
    let elapsed_ns = start.elapsed().as_nanos() as u64;
    println!("checksum={checksum}");
    println!("elapsed_ns={elapsed_ns}");
    println!("per_iter_ns={}", elapsed_ns / iters as u64);
    println!(
        "per_token_ns={}",
        elapsed_ns / iters as u64 / tokens.len() as u64
    );
    std::process::ExitCode::SUCCESS
}

#[cfg(not(feature = "grammar-dev"))]
fn main() -> std::process::ExitCode {
    eprintln!("e1_closure_probe requires --features grammar-dev");
    std::process::ExitCode::FAILURE
}
