//! Dev-only profiling probe for E1 recognition runtime (feature `grammar-dev`).
//!
//! Prints deterministic work counters and wall-clock timing for repeated parses.
//! Pair with `tools/perf_exec.c` to collect process-level hardware counters
//! (instructions, cycles, branch misses, cache references/misses).

#[cfg(feature = "grammar-dev")]
#[allow(dead_code)]
#[path = "core_perf_probe/system.rs"]
mod system;

#[cfg(feature = "grammar-dev")]
mod imp {
    use super::system;
    use code_outline::engine::e1_tooling::map_tokens;
    use code_outline::engine::grammar::lr::{NO_GOTO, ParseTable, TableAlgorithm, build_table};
    use code_outline::engine::grammar::research::e1_models::{
        E1Language, model_grammar, valid_corpus,
    };
    use code_outline::engine::grammar::research::runtime::compact::{
        CompactTables, parse_lr_compact,
    };
    use code_outline::engine::grammar::research::runtime::compact_fused::{
        FusedTables, parse_lr_fused,
    };
    use code_outline::engine::grammar::research::runtime::{
        KernelConfig, KernelTables, LrLimits, LrOutcome, LrStatus, RuntimeToken, StackStrategy,
        parse_lr, parse_lr_kernel, parse_lr_with_stack_strategy,
    };
    use std::collections::BTreeSet;
    use std::hint::black_box;
    use std::process::ExitCode;
    use std::time::Instant;

    struct Args {
        language: E1Language,
        algorithm: TableAlgorithm,
        units: usize,
        iters: usize,
        stack: StackStrategy,
        engine: Engine,
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum Engine {
        Runtime,
        Minimal,
        Padded,
        Kernel,
        Compact,
        Fused,
    }

    const PAD_STATES: usize = 256;
    const PAD_TERMS: usize = 64;
    const PAD_NONTERMS: usize = 32;
    const PAD_PRODUCTIONS: usize = 128;
    const PAD_STACK: usize = 64;

    impl Args {
        fn parse(raw: &[String]) -> Result<Self, String> {
            let mut language = E1Language::JsSubset;
            let mut algorithm = TableAlgorithm::Lalr1;
            let mut units = 256usize;
            let mut iters = 100usize;
            let mut stack = StackStrategy::VecReserved32;
            let mut engine = Engine::Runtime;
            let mut index = 0;
            while index < raw.len() {
                let key = raw[index].as_str();
                let value = raw
                    .get(index + 1)
                    .ok_or_else(|| format!("missing value for {key}"))?;
                match key {
                    "--language" => {
                        language = match value.as_str() {
                            "js" | "js_subset" => E1Language::JsSubset,
                            "python" | "python_subset" => E1Language::PythonSubset,
                            other => return Err(format!("unknown language '{other}'")),
                        };
                    }
                    "--algo" => {
                        algorithm = match value.as_str() {
                            "lalr1" | "lalr" => TableAlgorithm::Lalr1,
                            "lr1" | "canonical" => TableAlgorithm::CanonicalLr1,
                            other => return Err(format!("unknown algorithm '{other}'")),
                        };
                    }
                    "--units" => {
                        units = value.parse().map_err(|_| "invalid units".to_owned())?;
                    }
                    "--iters" => {
                        iters = value.parse().map_err(|_| "invalid iters".to_owned())?;
                    }
                    "--stack" => {
                        stack = match value.as_str() {
                            "vec32" | "vec_reserved_32" => StackStrategy::VecReserved32,
                            "vec256" | "vec_reserved_256" => StackStrategy::VecReserved256,
                            "inline64" | "inline_64" => StackStrategy::Inline64,
                            other => return Err(format!("unknown stack strategy '{other}'")),
                        };
                    }
                    "--engine" => {
                        engine = match value.as_str() {
                            "runtime" => Engine::Runtime,
                            "minimal" => Engine::Minimal,
                            "padded" => Engine::Padded,
                            "kernel" | "kernel_h" | "H" => Engine::Kernel,
                            "compact" => Engine::Compact,
                            "fused" => Engine::Fused,
                            other => return Err(format!("unknown engine '{other}'")),
                        };
                    }
                    other => return Err(format!("unknown argument '{other}'")),
                }
                index += 2;
            }
            Ok(Self {
                language,
                algorithm,
                units,
                iters,
                stack,
                engine,
            })
        }
    }

    #[derive(Default)]
    struct TraceStats {
        steps: u64,
        shifts: u64,
        reductions: u64,
        action_lookups: u64,
        goto_lookups: u64,
        stack_pushes: u64,
        stack_pops: u64,
        stack_state_writes_bytes: u64,
        stack_state_reads_bytes: u64,
        peak_depth: u32,
        single_reductions: u64,
        single_chain_groups: u64,
        max_single_chain: u64,
    }

    fn trace_stats(table: &ParseTable, tokens: &[RuntimeToken]) -> TraceStats {
        let mut stack = Vec::with_capacity(64);
        stack.push(0u32);
        let mut index = 0usize;
        let mut stats = TraceStats {
            peak_depth: 1,
            ..TraceStats::default()
        };
        let terminal_count = table.terminal_count;
        let eof = terminal_count - 1;
        let max_steps = 1_000_000u64;
        let mut current_single_chain = 0u64;
        while stats.steps < max_steps {
            let terminal = tokens.get(index).map_or(eof, |token| token.terminal);
            let Some(&state) = stack.last() else {
                break;
            };
            let code = table.action_code(state, terminal);
            stats.action_lookups += 1;
            if code == 0 || code == i32::MAX {
                break;
            }
            stats.steps += 1;
            if code == i32::MIN {
                break;
            }
            if code > 0 {
                if current_single_chain > 0 {
                    stats.single_chain_groups += 1;
                    stats.max_single_chain = stats.max_single_chain.max(current_single_chain);
                    current_single_chain = 0;
                }
                stack.push((code - 1) as u32);
                index += 1;
                stats.shifts += 1;
                stats.stack_pushes += 1;
                stats.stack_state_writes_bytes += 4;
                stats.peak_depth = stats.peak_depth.max(stack.len() as u32);
            } else {
                let production = (-code - 1) as usize;
                let Some(&rhs_len) = table.production_rhs_len.get(production) else {
                    break;
                };
                let rhs_len = rhs_len as usize;
                if stack.len() <= rhs_len {
                    break;
                }
                if rhs_len == 1 {
                    stats.single_reductions += 1;
                    current_single_chain += 1;
                } else if current_single_chain > 0 {
                    stats.single_chain_groups += 1;
                    stats.max_single_chain = stats.max_single_chain.max(current_single_chain);
                    current_single_chain = 0;
                }
                stack.truncate(stack.len() - rhs_len);
                stats.stack_pops += rhs_len as u64;
                let Some(&lhs) = table.production_lhs.get(production) else {
                    break;
                };
                let Some(&top) = stack.last() else {
                    break;
                };
                stats.goto_lookups += 1;
                let next =
                    table.gotos[top as usize * table.nonterminal_count as usize + lhs as usize];
                if next == NO_GOTO {
                    break;
                }
                stack.push(next);
                stats.stack_pushes += 1;
                stats.stack_state_writes_bytes += 4;
                stats.peak_depth = stats.peak_depth.max(stack.len() as u32);
                stats.reductions += 1;
                stats.stack_state_reads_bytes += 4;
            }
        }
        stats
    }

    struct PaddedTable {
        actions: Box<[[i32; PAD_TERMS]; PAD_STATES]>,
        gotos: Box<[[u32; PAD_NONTERMS]; PAD_STATES]>,
        rhs_len: [u16; PAD_PRODUCTIONS],
        lhs: [u16; PAD_PRODUCTIONS],
        terminal_count: u16,
    }

    impl PaddedTable {
        fn new(table: &ParseTable) -> Option<Self> {
            if table.state_count as usize > PAD_STATES
                || table.terminal_count as usize > PAD_TERMS
                || table.nonterminal_count as usize > PAD_NONTERMS
                || table.production_rhs_len.len() > PAD_PRODUCTIONS
                || !table.conflict_cells.is_empty()
            {
                return None;
            }
            if table.production_lhs.len() != table.production_rhs_len.len() {
                return None;
            }
            let mut rhs_len = [0u16; PAD_PRODUCTIONS];
            for (index, &value) in table.production_rhs_len.iter().enumerate() {
                if value as usize > PAD_STACK {
                    return None;
                }
                rhs_len[index] = value as u16;
            }
            let mut lhs = [0u16; PAD_PRODUCTIONS];
            for (index, &value) in table.production_lhs.iter().enumerate() {
                if value >= table.nonterminal_count {
                    return None;
                }
                lhs[index] = value;
            }
            let mut actions = Box::new([[0i32; PAD_TERMS]; PAD_STATES]);
            for state in 0..table.state_count as usize {
                for terminal in 0..table.terminal_count as usize {
                    let code = table.action_codes[state * table.terminal_count as usize + terminal];
                    if code == i32::MAX {
                        return None;
                    }
                    if code > 0 && (code - 1) as u32 >= table.state_count {
                        return None;
                    }
                    if code < 0
                        && code != i32::MIN
                        && ((-code - 1) as usize) >= table.production_rhs_len.len()
                    {
                        return None;
                    }
                    actions[state][terminal] = code;
                }
            }
            let mut gotos = Box::new([[NO_GOTO; PAD_NONTERMS]; PAD_STATES]);
            for state in 0..table.state_count as usize {
                for nonterminal in 0..table.nonterminal_count as usize {
                    let goto = table.gotos[state * table.nonterminal_count as usize + nonterminal];
                    if goto != NO_GOTO && goto >= table.state_count {
                        return None;
                    }
                    gotos[state][nonterminal] = goto;
                }
            }
            Some(Self {
                actions,
                gotos,
                rhs_len,
                lhs,
                terminal_count: table.terminal_count,
            })
        }
    }

    #[inline(never)]
    #[cold]
    fn padded_fallback(
        table: &ParseTable,
        tokens: &[RuntimeToken],
        eof_pos: u32,
        limits: LrLimits,
    ) -> LrOutcome {
        parse_lr(table, tokens, eof_pos, limits)
    }

    #[inline(never)]
    fn padded_outcome(
        steps: u64,
        shifts: u64,
        reductions: u64,
        peak: u32,
        used: [u64; 2],
    ) -> LrOutcome {
        let mut used_set = BTreeSet::new();
        for (word_index, mut word) in used.into_iter().enumerate() {
            while word != 0 {
                let bit = word.trailing_zeros() as usize;
                used_set.insert((word_index * 64 + bit) as u32);
                word &= word - 1;
            }
        }
        LrOutcome {
            status: LrStatus::Complete,
            diagnostics: Vec::new(),
            steps,
            shifts,
            reductions,
            branches_created: 0,
            max_live_branches: 1,
            peak_stack_entries: peak,
            stack_bytes_peak: (peak as usize).saturating_mul(4),
            accepted_branches: 1,
            used_productions: used_set,
            skipped_tokens: 0,
            skipped_bytes: 0,
            recovery_attempts: 0,
        }
    }

    fn padded_parse(
        padded: &PaddedTable,
        table: &ParseTable,
        tokens: &[RuntimeToken],
        eof_pos: u32,
        limits: LrLimits,
    ) -> LrOutcome {
        let fallback = |tokens: &[RuntimeToken]| padded_fallback(table, tokens, eof_pos, limits);
        let mut stack = [0u32; PAD_STACK];
        let mut len = 1usize;
        stack[0] = 0;
        let mut index = 0usize;
        let mut steps = 0u64;
        let mut shifts = 0u64;
        let mut reductions = 0u64;
        let mut peak = 1u32;
        let mut used = [0u64; 2];
        let terminal_count = padded.terminal_count;
        let eof = terminal_count - 1;
        let max_stack = limits.max_stack_entries as usize;
        'next_token: loop {
            if steps >= limits.max_steps {
                return fallback(tokens);
            }
            let terminal = if index < tokens.len() {
                let terminal = tokens[index].terminal;
                if terminal >= terminal_count {
                    return fallback(tokens);
                }
                terminal
            } else {
                eof
            };
            loop {
                if steps >= limits.max_steps {
                    return fallback(tokens);
                }
                let state = stack[(len - 1) % PAD_STACK];
                let code =
                    padded.actions[(state as usize) % PAD_STATES][(terminal as usize) % PAD_TERMS];
                if code == 0 {
                    return fallback(tokens);
                }
                if code == i32::MIN {
                    if index != tokens.len() {
                        return fallback(tokens);
                    }
                    steps += 1;
                    return padded_outcome(steps, shifts, reductions, peak, used);
                }
                if code > 0 {
                    steps += 1;
                    if len >= PAD_STACK {
                        return fallback(tokens);
                    }
                    stack[len % PAD_STACK] = (code - 1) as u32;
                    len += 1;
                    index += 1;
                    shifts += 1;
                    if len > max_stack {
                        return fallback(tokens);
                    }
                    if len as u32 > peak {
                        peak = len as u32;
                    }
                    continue 'next_token;
                }
                steps += 1;
                let production = (-code - 1) as usize;
                let rhs_len = padded.rhs_len[production % PAD_PRODUCTIONS] as usize;
                if len <= rhs_len {
                    return fallback(tokens);
                }
                let parent = stack[(len - rhs_len - 1) % PAD_STACK];
                let lhs = padded.lhs[production % PAD_PRODUCTIONS] as usize;
                let next_state = padded.gotos[(parent as usize) % PAD_STATES][lhs % PAD_NONTERMS];
                if next_state == NO_GOTO {
                    return fallback(tokens);
                }
                let new_len = len - rhs_len + 1;
                if new_len > PAD_STACK {
                    return fallback(tokens);
                }
                stack[(new_len - 1) % PAD_STACK] = next_state;
                len = new_len;
                used[(production / 64) % 2] |= 1u64 << (production % 64);
                reductions += 1;
                if rhs_len == 0 {
                    if len > max_stack {
                        return fallback(tokens);
                    }
                    if len as u32 > peak {
                        peak = len as u32;
                    }
                }
            }
        }
    }

    fn minimal_parse(table: &ParseTable, tokens: &[RuntimeToken]) -> u64 {
        let mut stack = Vec::with_capacity(64);
        stack.push(0u32);
        let mut index = 0usize;
        let mut steps = 0u64;
        let terminal_count = table.terminal_count;
        let eof = terminal_count - 1;
        loop {
            let terminal = tokens.get(index).map_or(eof, |token| token.terminal);
            let state = stack[stack.len() - 1];
            let code =
                table.action_codes[state as usize * terminal_count as usize + terminal as usize];
            if code == i32::MIN {
                break;
            }
            steps += 1;
            if code > 0 {
                stack.push((code - 1) as u32);
                index += 1;
            } else {
                let production = (-code - 1) as usize;
                let rhs_len = table.production_rhs_len[production] as usize;
                stack.truncate(stack.len() - rhs_len);
                let lhs = table.production_lhs[production];
                let top = stack[stack.len() - 1];
                let next =
                    table.gotos[top as usize * table.nonterminal_count as usize + lhs as usize];
                stack.push(next);
            }
            if steps > 5_000_000 {
                break;
            }
        }
        steps
    }

    pub fn run() -> ExitCode {
        let raw: Vec<String> = std::env::args().skip(1).collect();
        let args = match Args::parse(&raw) {
            Ok(args) => args,
            Err(error) => {
                eprintln!("e1_profile_probe error: {error}");
                return ExitCode::FAILURE;
            }
        };
        let grammar = model_grammar(args.language);
        let table = match build_table(&grammar, args.algorithm) {
            Ok(table) => table,
            Err(errors) => {
                eprintln!("table error: {errors:?}");
                return ExitCode::FAILURE;
            }
        };
        let source = valid_corpus(args.language, args.units);
        let tokens = map_tokens(args.language, &grammar, &source);
        let trace = trace_stats(&table, &tokens);
        let limits = LrLimits::default();
        system::print_process_state("host");
        println!("language={}", args.language.name());
        println!("algorithm={}", args.algorithm.name());
        println!("units={}", args.units);
        println!("iters={}", args.iters);
        println!("stack_strategy={}", args.stack.name());
        println!(
            "engine={}",
            match args.engine {
                Engine::Runtime => "runtime",
                Engine::Minimal => "minimal",
                Engine::Padded => "padded",
                Engine::Kernel => "kernel_h",
                Engine::Compact => "compact",
                Engine::Fused => "fused",
            }
        );
        println!("source_bytes={}", source.len());
        println!("tokens={}", tokens.len());
        println!("conflict_cells={}", table.conflict_cells.len());
        println!("conflict_actions_total={}", table.conflict_actions.len());
        println!("table_state_count={}", table.state_count);
        println!("table_terminal_count={}", table.terminal_count);
        println!("table_nonterminal_count={}", table.nonterminal_count);
        println!("action_codes_bytes={}", table.action_codes.len() * 4);
        println!(
            "conflict_side_bytes={}",
            table.conflict_cells.len() * 4
                + table.conflict_offsets.len() * 4
                + table.conflict_actions.len() * 8
        );
        println!("goto_bytes={}", table.gotos.len() * 4);
        println!(
            "production_bytes={}",
            table.production_rhs_len.len() * 4 + table.production_lhs.len() * 2
        );
        println!("trace.steps={}", trace.steps);
        println!("trace.shifts={}", trace.shifts);
        println!("trace.reductions={}", trace.reductions);
        println!("trace.action_lookups={}", trace.action_lookups);
        println!("trace.goto_lookups={}", trace.goto_lookups);
        println!("trace.stack_pushes={}", trace.stack_pushes);
        println!("trace.stack_pops={}", trace.stack_pops);
        println!(
            "trace.stack_state_writes_bytes={}",
            trace.stack_state_writes_bytes
        );
        println!(
            "trace.stack_state_reads_bytes={}",
            trace.stack_state_reads_bytes
        );
        println!("trace.peak_depth={}", trace.peak_depth);
        println!("trace.single_reductions={}", trace.single_reductions);
        println!("trace.single_chain_groups={}", trace.single_chain_groups);
        println!("trace.max_single_chain={}", trace.max_single_chain);

        let padded = (args.engine == Engine::Padded)
            .then(|| PaddedTable::new(&table))
            .flatten();
        let kernel = (args.engine == Engine::Kernel).then(|| KernelTables::build(&table));
        let compact = (args.engine == Engine::Compact).then(|| CompactTables::build(&table));
        let fused = (args.engine == Engine::Fused).then(|| FusedTables::build(&table));
        let kernel_h = KernelConfig {
            predecode: true,
            constant_goto: true,
            cached_top: true,
        };

        // Warmup and verification parse.
        let baseline =
            parse_lr_with_stack_strategy(&table, &tokens, source.len() as u32, limits, args.stack);
        if let Some(kernel) = kernel.as_ref() {
            let kernel_warm = parse_lr_kernel(
                &table,
                kernel,
                &tokens,
                source.len() as u32,
                limits,
                kernel_h,
            );
            let runtime_warm = parse_lr_with_stack_strategy(
                &table,
                &tokens,
                source.len() as u32,
                limits,
                args.stack,
            );
            if kernel_warm != runtime_warm {
                eprintln!("kernel_h exactness mismatch");
                return ExitCode::FAILURE;
            }
        }
        println!("parse.status={}", black_box(baseline.status).name());
        println!("parse.steps={}", baseline.steps);
        println!("parse.shifts={}", baseline.shifts);
        println!("parse.reductions={}", baseline.reductions);
        println!("parse.used_productions={}", baseline.used_productions.len());
        println!("parse.peak_stack_entries={}", baseline.peak_stack_entries);

        // Optional second-stage profiling pause after setup + warmup so
        // external hardware counters measure only the timed parse window.
        if std::env::var_os("E1_PROFILE_WAIT_STOP").is_some() {
            let pid = std::process::id();
            let _ = std::process::Command::new("kill")
                .args(["-STOP", &pid.to_string()])
                .status();
        }

        let mut checksum = 0u64;
        let start = Instant::now();
        for _ in 0..args.iters {
            match args.engine {
                Engine::Minimal => {
                    checksum ^= black_box(minimal_parse(black_box(&table), black_box(&tokens)));
                }
                Engine::Runtime => {
                    let outcome = black_box(parse_lr_with_stack_strategy(
                        black_box(&table),
                        black_box(&tokens),
                        source.len() as u32,
                        black_box(limits),
                        black_box(args.stack),
                    ));
                    checksum ^= black_box(outcome.steps ^ outcome.reductions ^ outcome.shifts);
                }
                Engine::Padded => {
                    let outcome = black_box(padded_parse(
                        black_box(padded.as_ref().expect("padded table")),
                        black_box(&table),
                        black_box(&tokens),
                        source.len() as u32,
                        black_box(limits),
                    ));
                    checksum ^= black_box(outcome.steps ^ outcome.reductions ^ outcome.shifts);
                }
                Engine::Kernel => {
                    let outcome = black_box(parse_lr_kernel(
                        black_box(&table),
                        black_box(kernel.as_ref().expect("kernel tables")),
                        black_box(&tokens),
                        source.len() as u32,
                        black_box(limits),
                        black_box(kernel_h),
                    ));
                    checksum ^= black_box(outcome.steps ^ outcome.reductions ^ outcome.shifts);
                }
                Engine::Compact => {
                    let outcome = black_box(parse_lr_compact(
                        black_box(&table),
                        black_box(compact.as_ref().expect("compact tables")),
                        black_box(&tokens),
                        source.len() as u32,
                        black_box(limits),
                    ));
                    checksum ^= black_box(outcome.steps ^ outcome.reductions ^ outcome.shifts);
                }
                Engine::Fused => {
                    let outcome = black_box(parse_lr_fused(
                        black_box(&table),
                        black_box(fused.as_ref().expect("fused tables")),
                        black_box(&tokens),
                        source.len() as u32,
                        black_box(limits),
                    ));
                    checksum ^= black_box(outcome.steps ^ outcome.reductions ^ outcome.shifts);
                }
            }
        }
        let elapsed = start.elapsed();
        let elapsed_ns = elapsed.as_nanos() as u64;
        println!("checksum={checksum}");
        println!("elapsed_ns={elapsed_ns}");
        if args.iters > 0 {
            let per_iter = elapsed_ns / args.iters as u64;
            let per_token = per_iter / u64::try_from(tokens.len()).unwrap_or(1).max(1);
            let per_reduction = per_iter / trace.reductions.max(1);
            println!("per_iter_ns={per_iter}");
            println!("per_token_ns={per_token}");
            println!("per_reduction_ns={per_reduction}");
        }
        ExitCode::SUCCESS
    }
}

fn main() -> std::process::ExitCode {
    #[cfg(feature = "grammar-dev")]
    {
        imp::run()
    }
    #[cfg(not(feature = "grammar-dev"))]
    {
        eprintln!("e1_profile_probe requires --features grammar-dev");
        std::process::ExitCode::FAILURE
    }
}
