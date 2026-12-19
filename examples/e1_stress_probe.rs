//! Cross-language stress grammar probe (feature `grammar-dev`).
//!
//! Builds Rust/C/C++/C#-shaped stress grammars and a synthetic large table,
//! verifies runtime and compiled-closure equivalence, and reports timing and
//! memory/table scale. Synthetic token streams exercise grammar structure,
//! not a production language lexer.

#[cfg(feature = "grammar-dev")]
#[path = "e1_stress_probe/corpora.rs"]
mod corpora;

#[cfg(feature = "grammar-dev")]
fn main() -> std::process::ExitCode {
    use code_outline::engine::grammar::lr::{
        ParseTable, TableAlgorithm, build_table, conflict_counts,
    };
    use code_outline::engine::grammar::research::closure::{build_closure, parse_with_closure};
    use code_outline::engine::grammar::research::runtime::{
        LrLimits, LrStatus, RuntimeToken, parse_lr,
    };
    use code_outline::engine::grammar::{Grammar, parse_grammar};
    use code_outline::engine::source::EngineSpan as Span;
    use std::collections::HashMap;
    use std::hint::black_box;
    use std::time::Instant;

    struct Case {
        name: String,
        grammar: Grammar,
        table: ParseTable,
        tokens: Vec<RuntimeToken>,
        malformed: Vec<RuntimeToken>,
        source_len: u32,
    }
    let map_tokens = |grammar: &Grammar, names: &[&str]| -> Vec<RuntimeToken> {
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
    let repeat = |unit: &[&'static str], units: usize| -> Vec<&'static str> {
        let mut out = Vec::with_capacity(unit.len() * units);
        for _ in 0..units {
            out.extend_from_slice(unit);
        }
        out
    };
    let mut cases: Vec<Case> = Vec::new();
    let units: usize = std::env::args()
        .collect::<Vec<_>>()
        .windows(2)
        .find(|pair| pair[0] == "--units")
        .and_then(|pair| pair[1].parse().ok())
        .unwrap_or(4);
    let iterations: usize = std::env::args()
        .collect::<Vec<_>>()
        .windows(2)
        .find(|pair| pair[0] == "--iters")
        .and_then(|pair| pair[1].parse().ok())
        .unwrap_or(100);

    let grammar_cases: Vec<(&str, &str, Vec<&'static str>, Vec<&'static str>)> = vec![
        (
            "rust_stress",
            include_str!("../grammars/stress/rust_stress.gr"),
            repeat(corpora::RUST_UNIT, units),
            corpora::RUST_MALFORMED.to_vec(),
        ),
        (
            "c_stress",
            include_str!("../grammars/stress/c_stress.gr"),
            repeat(corpora::C_UNIT, units),
            corpora::C_MALFORMED.to_vec(),
        ),
        (
            "cpp_stress",
            include_str!("../grammars/stress/cpp_stress.gr"),
            repeat(corpora::CPP_UNIT, units),
            corpora::CPP_MALFORMED.to_vec(),
        ),
        (
            "csharp_stress",
            include_str!("../grammars/stress/csharp_stress.gr"),
            repeat(corpora::CSHARP_UNIT, units),
            corpora::CSHARP_MALFORMED.to_vec(),
        ),
    ];
    for (name, source, token_names, malformed_names) in grammar_cases {
        let grammar = parse_grammar(source).unwrap_or_else(|errors| panic!("{name}: {errors:?}"));
        let table = build_table(&grammar, TableAlgorithm::Lalr1)
            .unwrap_or_else(|errors| panic!("{name} table: {errors:?}"));
        let tokens = map_tokens(&grammar, &token_names);
        let malformed = map_tokens(&grammar, &malformed_names);
        cases.push(Case {
            name: name.to_owned(),
            grammar,
            table,
            tokens,
            malformed,
            source_len: token_names.len() as u32,
        });
    }

    // Synthetic large table: K alternatives with unit chains and short RHS.
    let synthetic_k: usize = std::env::args()
        .collect::<Vec<_>>()
        .windows(2)
        .find(|pair| pair[0] == "--synthetic-k")
        .and_then(|pair| pair[1].parse().ok())
        .unwrap_or(120);
    let mut synth_source = String::from("grammar synthetic_stress version 1 start program\n");
    for i in 0..synthetic_k {
        synth_source.push_str(&format!("token T{i}\n"));
    }
    synth_source.push_str("token SEP\n");
    synth_source
        .push_str("rule program : items ;\nrule items : items item | %empty ;\nrule item : ");
    for i in 0..synthetic_k {
        if i > 0 {
            synth_source.push_str(" | ");
        }
        synth_source.push_str(&format!("alt{i} SEP"));
    }
    synth_source.push_str(" ;\n");
    for i in 0..synthetic_k {
        synth_source.push_str(&format!(
            "rule alt{i} : u{i} ;\nrule u{i} : v{i} ;\nrule v{i} : T{i} T{i} | T{i} ;\n"
        ));
    }
    let synth_grammar = parse_grammar(&synth_source).expect("synthetic grammar");
    let synth_table = build_table(&synth_grammar, TableAlgorithm::Lalr1).expect("synthetic table");
    let mut synth_names: Vec<String> = Vec::new();
    let synth_units = 2usize;
    for _ in 0..synth_units {
        for i in 0..synthetic_k {
            synth_names.push(format!("T{i}"));
            synth_names.push(format!("T{i}"));
            synth_names.push("SEP".to_owned());
            synth_names.push(format!("T{i}"));
            synth_names.push("SEP".to_owned());
        }
    }
    let synth_name_refs: Vec<&str> = synth_names.iter().map(String::as_str).collect();
    let synth_tokens = map_tokens(&synth_grammar, &synth_name_refs);
    let synth_malformed_names: Vec<String> = vec![
        "T0".to_owned(),
        "T0".to_owned(),
        "T0".to_owned(),
        "SEP".to_owned(),
    ];
    let synth_malformed_refs: Vec<&str> =
        synth_malformed_names.iter().map(String::as_str).collect();
    let synth_malformed = map_tokens(&synth_grammar, &synth_malformed_refs);
    cases.push(Case {
        name: format!("synthetic_large_k{synthetic_k}"),
        grammar: synth_grammar,
        table: synth_table,
        tokens: synth_tokens,
        malformed: synth_malformed,
        source_len: synth_names.len() as u32,
    });

    let raw_args: Vec<String> = std::env::args().collect();
    if let Some(position) = raw_args.iter().position(|arg| arg == "--dump-tokens") {
        let directory = raw_args
            .get(position + 1)
            .cloned()
            .unwrap_or_else(|| ".".to_owned());
        if let Err(error) = std::fs::create_dir_all(&directory) {
            eprintln!("create {directory} failed: {error}");
            return std::process::ExitCode::FAILURE;
        }
        for case in &cases {
            let write_tokens = |suffix: &str, tokens: &[RuntimeToken]| -> std::io::Result<()> {
                let mut text = String::new();
                for token in tokens {
                    text.push_str(&token.terminal.to_string());
                    text.push('\n');
                }
                std::fs::write(format!("{directory}/{}_{suffix}.txt", case.name), text)
            };
            if let Err(error) = write_tokens("valid", &case.tokens)
                .and_then(|_| write_tokens("malformed", &case.malformed))
            {
                eprintln!("write tokens failed: {error}");
                return std::process::ExitCode::FAILURE;
            }
        }
        return std::process::ExitCode::SUCCESS;
    }
    let limits = LrLimits::default();
    for case in cases {
        println!("=== {} ===", case.name);
        println!(
            "terminals={} nonterminals={} productions={} states={}",
            case.grammar.terminals.len(),
            case.grammar.nonterminals.len(),
            case.grammar.productions.len(),
            case.table.state_count
        );
        println!(
            "table_action_bytes={} table_goto_bytes={} table_dense_bytes={}",
            case.table.action_codes.len() * 4,
            case.table.gotos.len() * 4,
            case.table.dense_bytes()
        );
        println!("conflicts={:?}", conflict_counts(&case.table));
        println!("tokens={}", case.tokens.len());
        let closure_start = Instant::now();
        let closure = build_closure(&case.table);
        let closure_build_ns = closure_start.elapsed().as_nanos() as u64;
        let closure_bytes = closure.lookup.len() * 4
            + closure.entries.len()
                * std::mem::size_of::<code_outline::engine::grammar::research::closure::ClosureEntry>(
                )
            + closure.shift_pairs.len() * 2
            + closure.goto_pairs.len() * 2
            + closure.recipes.len() * 4;
        println!(
            "closure.enabled={} pairs={} valid_entries={} max_chain={} build_ns={} total_bytes={}",
            closure.is_enabled(),
            closure.pair_count,
            closure.valid_entries,
            closure.max_chain,
            closure_build_ns,
            closure_bytes
        );
        let runtime_valid = parse_lr(&case.table, &case.tokens, case.source_len, limits);
        let closure_valid =
            parse_with_closure(&case.table, &closure, &case.tokens, case.source_len, limits);
        if runtime_valid.status != LrStatus::Complete {
            for diagnostic in &runtime_valid.diagnostics {
                let index = diagnostic.span.start as usize;
                let token_name = case
                    .tokens
                    .get(index)
                    .and_then(|token| case.grammar.terminals.get(token.terminal as usize))
                    .map_or("EOF", String::as_str);
                eprintln!(
                    "{} diagnostic span={} token={} (index {})",
                    case.name, diagnostic.span, token_name, index
                );
                let start = index.saturating_sub(5);
                let end = (index + 5).min(case.tokens.len());
                let context: Vec<&str> = case.tokens[start..end]
                    .iter()
                    .map(|token| {
                        case.grammar
                            .terminals
                            .get(token.terminal as usize)
                            .map_or("?", String::as_str)
                    })
                    .collect();
                eprintln!("context[{}..{end}]: {context:?}", start);
            }
        }
        assert_eq!(
            runtime_valid.status,
            LrStatus::Complete,
            "{} valid runtime status={:?}",
            case.name,
            runtime_valid.status
        );
        assert_eq!(
            runtime_valid, closure_valid,
            "{} valid closure mismatch",
            case.name
        );
        let runtime_bad = parse_lr(
            &case.table,
            &case.malformed,
            case.malformed.len() as u32,
            limits,
        );
        let closure_bad = parse_with_closure(
            &case.table,
            &closure,
            &case.malformed,
            case.malformed.len() as u32,
            limits,
        );
        assert_eq!(
            runtime_bad, closure_bad,
            "{} malformed closure mismatch",
            case.name
        );
        assert_ne!(
            runtime_bad.status,
            LrStatus::Complete,
            "{} malformed parsed complete",
            case.name
        );
        let low_limit = LrLimits {
            max_steps: 12,
            ..limits
        };
        assert_eq!(
            parse_lr(&case.table, &case.tokens, case.source_len, low_limit),
            parse_with_closure(
                &case.table,
                &closure,
                &case.tokens,
                case.source_len,
                low_limit
            ),
            "{} limit mismatch",
            case.name
        );
        println!(
            "valid.steps={} reductions={} used={} malformed.status={:?}",
            runtime_valid.steps,
            runtime_valid.reductions,
            runtime_valid.used_productions.len(),
            runtime_bad.status
        );
        let mut checksum = 0u64;
        let start = Instant::now();
        for _ in 0..iterations {
            let outcome = parse_lr(
                black_box(&case.table),
                black_box(&case.tokens),
                case.source_len,
                black_box(limits),
            );
            checksum ^= black_box(outcome.steps ^ outcome.reductions);
        }
        let runtime_ns = start.elapsed().as_nanos() as u64;
        let start = Instant::now();
        for _ in 0..iterations {
            let outcome = parse_with_closure(
                black_box(&case.table),
                black_box(&closure),
                black_box(&case.tokens),
                case.source_len,
                black_box(limits),
            );
            checksum ^= black_box(outcome.steps ^ outcome.reductions);
        }
        let closure_ns = start.elapsed().as_nanos() as u64;
        println!(
            "runtime_per_iter_ns={} closure_per_iter_ns={} closure_speedup={:.3} checksum={checksum}",
            runtime_ns / iterations as u64,
            closure_ns / iterations as u64,
            runtime_ns as f64 / closure_ns.max(1) as f64
        );
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(not(feature = "grammar-dev"))]
fn main() -> std::process::ExitCode {
    eprintln!("e1_stress_probe requires --features grammar-dev");
    std::process::ExitCode::FAILURE
}
