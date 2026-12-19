//! Preliminary A/H matrix probe for the shared grammar-dev kernel.
//! Variants:
//! A = production reference runtime
//! B = predecode, C = constant-goto, D = cached-top,
//! E = predecode+constant-goto, F = predecode+cached-top,
//! G = constant-goto+cached-top, H = all three.
//!
//! This is a tuning/qualification probe, not a publication benchmark; host
//! state must be recorded around runs and comparisons pinned on one CPU.

#[cfg(feature = "grammar-dev")]
#[path = "e1_stress_probe/corpora.rs"]
mod corpora;

#[cfg(feature = "grammar-dev")]
fn main() -> std::process::ExitCode {
    use code_outline::engine::e1_tooling::map_tokens;
    use code_outline::engine::grammar::lr::{ParseTable, TableAlgorithm, build_table};
    use code_outline::engine::grammar::research::e1_models::{
        E1Language, malformed_corpus, model_grammar, valid_corpus,
    };
    use code_outline::engine::grammar::research::runtime::{
        KernelConfig, KernelTables, LrLimits, RuntimeToken, parse_lr, parse_lr_kernel,
    };
    use code_outline::engine::grammar::{Grammar, parse_grammar};
    use code_outline::engine::source::EngineSpan as Span;
    use std::collections::HashMap;
    use std::time::Instant;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum CaseKind {
        Js,
        Python,
        Rust,
        C,
        Cpp,
        CSharp,
        Synthetic,
    }

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut case_kind = CaseKind::Js;
    let mut units_override: Option<usize> = None;
    let mut iters = 21usize;
    let mut synthetic_k = 120usize;
    let mut index = 0;
    while index < args.len() {
        let key = args[index].as_str();
        let value = args.get(index + 1).cloned().unwrap_or_default();
        match key {
            "--language" => {
                case_kind = match value.as_str() {
                    "js" => CaseKind::Js,
                    "python" | "py" => CaseKind::Python,
                    other => {
                        eprintln!("unknown language {other}");
                        return std::process::ExitCode::FAILURE;
                    }
                }
            }
            "--case" => {
                case_kind = match value.as_str() {
                    "js" => CaseKind::Js,
                    "python" | "py" => CaseKind::Python,
                    "rust" | "rust_stress" => CaseKind::Rust,
                    "c" | "c_stress" => CaseKind::C,
                    "cpp" | "cpp_stress" => CaseKind::Cpp,
                    "csharp" | "csharp_stress" => CaseKind::CSharp,
                    "synthetic" | "synthetic_large" => CaseKind::Synthetic,
                    other => {
                        eprintln!("unknown case {other}");
                        return std::process::ExitCode::FAILURE;
                    }
                }
            }
            "--units" => {
                units_override = Some(value.parse().unwrap_or_else(|_| {
                    eprintln!("invalid units {value}");
                    std::process::exit(1);
                }));
            }
            "--iters" => iters = value.parse().unwrap_or(21).max(1),
            "--synthetic-k" => synthetic_k = value.parse().unwrap_or(120).max(2),
            _ => {
                eprintln!("unknown arg {key}");
                return std::process::ExitCode::FAILURE;
            }
        }
        index += 2;
    }

    let map_names = |grammar: &Grammar, names: &[&str]| -> Vec<RuntimeToken> {
        let mut lookup: HashMap<&str, u16> = HashMap::new();
        for (index, name) in grammar.terminals.iter().enumerate() {
            lookup.insert(name.as_str(), index as u16);
        }
        names
            .iter()
            .enumerate()
            .map(|(index, name)| {
                let terminal = *lookup
                    .get(name)
                    .unwrap_or_else(|| panic!("unknown terminal {name} in {}", grammar.name));
                RuntimeToken {
                    terminal,
                    span: Span::new(index as u32, index as u32 + 1),
                }
            })
            .collect()
    };
    let repeat = |unit: &[&'static str], count: usize| -> Vec<&'static str> {
        let mut out = Vec::with_capacity(unit.len() * count);
        for _ in 0..count {
            out.extend_from_slice(unit);
        }
        out
    };

    let mut malformed_tokens: Vec<Vec<RuntimeToken>> = Vec::new();
    let mut malformed_eofs: Vec<u32> = Vec::new();
    let (grammar, table, tokens, eof_pos, source_bytes, case_name): (
        Grammar,
        ParseTable,
        Vec<RuntimeToken>,
        u32,
        usize,
        String,
    ) = match case_kind {
        CaseKind::Js | CaseKind::Python => {
            let language = if case_kind == CaseKind::Js {
                E1Language::JsSubset
            } else {
                E1Language::PythonSubset
            };
            let grammar = model_grammar(language);
            let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("model table");
            let units = units_override.unwrap_or(256);
            let source = valid_corpus(language, units);
            let tokens = map_tokens(language, &grammar, &source);
            for (_, malformed) in malformed_corpus(language) {
                let bad_tokens = map_tokens(language, &grammar, &malformed);
                malformed_eofs.push(malformed.len() as u32);
                malformed_tokens.push(bad_tokens);
            }
            (
                grammar,
                table,
                tokens,
                source.len() as u32,
                source.len(),
                format!("{}_u{}", language.name(), units),
            )
        }
        CaseKind::Rust | CaseKind::C | CaseKind::Cpp | CaseKind::CSharp => {
            let (name, grammar_source, unit, bad_names): (&str, &str, &[&str], &[&str]) =
                match case_kind {
                    CaseKind::Rust => (
                        "rust_stress",
                        include_str!("../grammars/stress/rust_stress.gr"),
                        corpora::RUST_UNIT,
                        corpora::RUST_MALFORMED,
                    ),
                    CaseKind::C => (
                        "c_stress",
                        include_str!("../grammars/stress/c_stress.gr"),
                        corpora::C_UNIT,
                        corpora::C_MALFORMED,
                    ),
                    CaseKind::Cpp => (
                        "cpp_stress",
                        include_str!("../grammars/stress/cpp_stress.gr"),
                        corpora::CPP_UNIT,
                        corpora::CPP_MALFORMED,
                    ),
                    CaseKind::CSharp => (
                        "csharp_stress",
                        include_str!("../grammars/stress/csharp_stress.gr"),
                        corpora::CSHARP_UNIT,
                        corpora::CSHARP_MALFORMED,
                    ),
                    _ => unreachable!(),
                };
            let grammar = parse_grammar(grammar_source).expect("stress grammar");
            let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("stress table");
            let units = units_override.unwrap_or(4);
            let names = repeat(unit, units);
            let tokens = map_names(&grammar, &names);
            let eof_pos = names.len() as u32;
            let bad_tokens = map_names(&grammar, bad_names);
            malformed_eofs.push(bad_names.len() as u32);
            malformed_tokens.push(bad_tokens);
            (
                grammar,
                table,
                tokens,
                eof_pos,
                names.len(),
                format!("{name}_u{units}"),
            )
        }
        CaseKind::Synthetic => {
            let mut source = String::from("grammar synthetic_stress version 1 start program\n");
            for i in 0..synthetic_k {
                source.push_str(&format!("token T{i}\n"));
            }
            source.push_str("token SEP\n");
            source.push_str(
                "rule program : items ;\nrule items : items item | %empty ;\nrule item : ",
            );
            for i in 0..synthetic_k {
                if i > 0 {
                    source.push_str(" | ");
                }
                source.push_str(&format!("alt{i} SEP"));
            }
            source.push_str(" ;\n");
            for i in 0..synthetic_k {
                source.push_str(&format!(
                    "rule alt{i} : u{i} ;\nrule u{i} : v{i} ;\nrule v{i} : T{i} T{i} | T{i} ;\n"
                ));
            }
            let grammar = parse_grammar(&source).expect("synthetic grammar");
            let table = build_table(&grammar, TableAlgorithm::Lalr1).expect("synthetic table");
            let units = units_override.unwrap_or(2);
            let mut names: Vec<String> = Vec::new();
            for _ in 0..units {
                for i in 0..synthetic_k {
                    names.push(format!("T{i}"));
                    names.push(format!("T{i}"));
                    names.push("SEP".to_owned());
                    names.push(format!("T{i}"));
                    names.push("SEP".to_owned());
                }
            }
            let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
            let tokens = map_names(&grammar, &name_refs);
            let eof_pos = name_refs.len() as u32;
            let bad_names = ["T0", "T0", "T0", "SEP"];
            let bad_tokens = map_names(&grammar, &bad_names);
            malformed_eofs.push(bad_names.len() as u32);
            malformed_tokens.push(bad_tokens);
            (
                grammar,
                table,
                tokens,
                eof_pos,
                name_refs.len(),
                format!("synthetic_k{synthetic_k}_u{units}"),
            )
        }
    };
    let limits = LrLimits::default();
    let kernel_build_start = Instant::now();
    let kernel = KernelTables::build(&table);
    let kernel_build_ns = kernel_build_start.elapsed().as_nanos();

    let variants: [(&str, KernelConfig); 7] = [
        (
            "B_predecode",
            KernelConfig {
                predecode: true,
                constant_goto: false,
                cached_top: false,
            },
        ),
        (
            "C_constant_goto",
            KernelConfig {
                predecode: false,
                constant_goto: true,
                cached_top: false,
            },
        ),
        (
            "D_cached_top",
            KernelConfig {
                predecode: false,
                constant_goto: false,
                cached_top: true,
            },
        ),
        (
            "E_predecode_constant_goto",
            KernelConfig {
                predecode: true,
                constant_goto: true,
                cached_top: false,
            },
        ),
        (
            "F_predecode_cached_top",
            KernelConfig {
                predecode: true,
                constant_goto: false,
                cached_top: true,
            },
        ),
        (
            "G_constant_goto_cached_top",
            KernelConfig {
                predecode: false,
                constant_goto: true,
                cached_top: true,
            },
        ),
        (
            "H_all",
            KernelConfig {
                predecode: true,
                constant_goto: true,
                cached_top: true,
            },
        ),
    ];

    let reference = parse_lr(&table, &tokens, eof_pos, limits);
    for (name, config) in variants {
        let outcome = parse_lr_kernel(&table, &kernel, &tokens, eof_pos, limits, config);
        if outcome != reference {
            eprintln!("exactness mismatch case={case_name} variant={name}");
            return std::process::ExitCode::FAILURE;
        }
    }
    let kernel_baseline = parse_lr_kernel(
        &table,
        &kernel,
        &tokens,
        eof_pos,
        limits,
        KernelConfig::default(),
    );
    if kernel_baseline != reference {
        eprintln!("exactness mismatch kernel baseline case={case_name}");
        return std::process::ExitCode::FAILURE;
    }
    for (bad_tokens, bad_eof) in malformed_tokens.iter().zip(malformed_eofs) {
        let bad_ref = parse_lr(&table, bad_tokens, bad_eof, limits);
        for (variant, config) in variants {
            let bad_outcome = parse_lr_kernel(&table, &kernel, bad_tokens, bad_eof, limits, config);
            if bad_outcome != bad_ref {
                eprintln!("malformed mismatch case={case_name} variant={variant}");
                return std::process::ExitCode::FAILURE;
            }
        }
    }

    println!(
        "case={case_name} grammar={} states={} terminals={} productions={} tokens={} source_bytes={} units={} iters={}",
        grammar.name,
        table.state_count,
        table.terminal_count,
        table.production_rhs_len.len(),
        tokens.len(),
        source_bytes,
        units_override.unwrap_or(0),
        iters
    );
    println!(
        "kernel_tables: structure_valid={} predecode_supported={} action_bytes={} predecoded_bytes={} constant_goto_entries={} build_ns={}",
        kernel.structure_valid(),
        kernel.predecode_supported(),
        table.action_codes.len() * std::mem::size_of::<i32>(),
        kernel.predecoded_bytes(),
        kernel.constant_goto_entries(),
        kernel_build_ns
    );

    for _ in 0..2 {
        let _ = parse_lr(&table, &tokens, eof_pos, limits);
        for (_, config) in variants {
            let _ = parse_lr_kernel(&table, &kernel, &tokens, eof_pos, limits, config);
        }
    }

    let mut samples: Vec<(&str, Vec<u128>)> = vec![
        ("A_reference", Vec::with_capacity(iters)),
        ("B_predecode", Vec::with_capacity(iters)),
        ("C_constant_goto", Vec::with_capacity(iters)),
        ("D_cached_top", Vec::with_capacity(iters)),
        ("E_predecode_constant_goto", Vec::with_capacity(iters)),
        ("F_predecode_cached_top", Vec::with_capacity(iters)),
        ("G_constant_goto_cached_top", Vec::with_capacity(iters)),
        ("H_all", Vec::with_capacity(iters)),
    ];
    let mut checksum = 0u64;
    for _ in 0..iters {
        let start = Instant::now();
        let outcome = parse_lr(&table, &tokens, eof_pos, limits);
        samples[0].1.push(start.elapsed().as_nanos());
        checksum = checksum.wrapping_add(outcome.steps);
        for (offset, (_, config)) in variants.iter().enumerate() {
            let start = Instant::now();
            let outcome = parse_lr_kernel(&table, &kernel, &tokens, eof_pos, limits, *config);
            samples[offset + 1].1.push(start.elapsed().as_nanos());
            checksum = checksum.wrapping_add(outcome.steps);
        }
    }
    for (name, mut values) in samples {
        values.sort_unstable();
        let median = values[values.len() / 2];
        let min = values[0];
        let mean = values.iter().sum::<u128>() / values.len() as u128;
        println!(
            "{name}: median_ns={median} min_ns={min} mean_ns={mean} median_ms={:.4}",
            median as f64 / 1_000_000.0
        );
    }
    println!("checksum={checksum}");
    std::process::ExitCode::SUCCESS
}

#[cfg(not(feature = "grammar-dev"))]
fn main() -> std::process::ExitCode {
    eprintln!("e1_ab_matrix requires --features grammar-dev");
    std::process::ExitCode::FAILURE
}
