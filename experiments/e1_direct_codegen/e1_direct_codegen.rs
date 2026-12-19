//! Experimental direct-coded LR Rust code generator (feature `grammar-dev`).
//!
//! Emits a specialized deterministic fast path from a canonical parse table:
//! state/terminal matches, shift targets, production metadata and per-LHS goto
//! matches are embedded as Rust code instead of table lookups. Any error,
//! conflict, invalid input/table state, resource limit or unsupported stack
//! shape falls back to the reference `parse_lr` implementation so observable
//! behavior stays identical. This is a qualification prototype, not a frozen
//! representation.

#[cfg(feature = "grammar-dev")]
fn main() -> std::process::ExitCode {
    use code_outline::engine::grammar::e1_models::{E1Language, model_grammar};
    use code_outline::engine::grammar::lr::{ParseTable, TableAlgorithm, build_table};
    use code_outline::engine::grammar::parse_grammar;
    use std::collections::BTreeMap;
    use std::fmt::Write;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut language = E1Language::JsSubset;
    let mut algorithm = TableAlgorithm::Lalr1;
    let mut out_path = String::new();
    let mut grammar_file = String::new();
    let mut goto_mode = String::from("match");
    let mut index = 0;
    while index < args.len() {
        let key = args[index].as_str();
        let value = args.get(index + 1).cloned().unwrap_or_default();
        match key {
            "--language" => {
                language = match value.as_str() {
                    "js" => E1Language::JsSubset,
                    "python" => E1Language::PythonSubset,
                    other => {
                        eprintln!("unknown language {other}");
                        return std::process::ExitCode::FAILURE;
                    }
                }
            }
            "--algo" => {
                algorithm = match value.as_str() {
                    "lalr1" | "lalr" => TableAlgorithm::Lalr1,
                    "lr1" | "canonical" => TableAlgorithm::CanonicalLr1,
                    other => {
                        eprintln!("unknown algo {other}");
                        return std::process::ExitCode::FAILURE;
                    }
                }
            }
            "--out" => out_path = value,
            "--grammar-file" => grammar_file = value,
            "--goto" => goto_mode = value,
            _ => {
                eprintln!("unknown arg {key}");
                return std::process::ExitCode::FAILURE;
            }
        }
        index += 2;
    }
    if out_path.is_empty() {
        eprintln!("usage: e1_direct_codegen --language js|python --algo lalr1|lr1 --out FILE");
        return std::process::ExitCode::FAILURE;
    }
    let grammar = if grammar_file.is_empty() {
        model_grammar(language)
    } else {
        let source = match std::fs::read_to_string(&grammar_file) {
            Ok(source) => source,
            Err(error) => {
                eprintln!("read {grammar_file} failed: {error}");
                return std::process::ExitCode::FAILURE;
            }
        };
        match parse_grammar(&source) {
            Ok(grammar) => grammar,
            Err(errors) => {
                eprintln!("grammar failed: {errors:?}");
                return std::process::ExitCode::FAILURE;
            }
        }
    };
    let table = match build_table(&grammar, algorithm) {
        Ok(table) => table,
        Err(errors) => {
            eprintln!("table build failed: {errors:?}");
            return std::process::ExitCode::FAILURE;
        }
    };
    let source = emit_direct_module(&table, &grammar.name, &goto_mode);
    if let Err(error) = std::fs::write(&out_path, source) {
        eprintln!("write {out_path} failed: {error}");
        return std::process::ExitCode::FAILURE;
    }
    eprintln!(
        "generated {out_path}: states={} terminals={} nonterminals={} productions={} bytes={}",
        table.state_count,
        table.terminal_count,
        table.nonterminal_count,
        table.production_rhs_len.len(),
        std::fs::metadata(&out_path).map_or(0, |meta| meta.len())
    );
    fn emit_direct_module(table: &ParseTable, name: &str, goto_mode: &str) -> String {
        let words = table.production_rhs_len.len().div_ceil(64);
        let mut code = String::new();
        writeln!(
            code,
            "// @generated experimental direct-coded LR probe for {name}."
        )
        .unwrap();
        writeln!(code, "#![allow(clippy::all, dead_code, unused_imports)]").unwrap();
        writeln!(code, "use code_outline::engine::grammar::lr::ParseTable;").unwrap();
        writeln!(
            code,
            "use code_outline::engine::grammar::runtime::{{LrLimits, LrOutcome, LrStatus, RuntimeToken, parse_lr}};"
        )
        .unwrap();
        writeln!(code, "use std::collections::BTreeSet;").unwrap();
        writeln!(
            code,
            "const TERMINAL_COUNT: u16 = {};",
            table.terminal_count
        )
        .unwrap();
        writeln!(
            code,
            "const EOF_TERMINAL: u16 = {};",
            table.terminal_count - 1
        )
        .unwrap();
        writeln!(code, "const STACK_CAP: usize = 256;").unwrap();
        writeln!(code, "const USED_WORDS: usize = {words};").unwrap();
        writeln!(code, "#[inline(never)]").unwrap();
        writeln!(code, "#[cold]").unwrap();
        writeln!(
            code,
            "fn fallback(table: &ParseTable, tokens: &[RuntimeToken], eof_pos: u32, limits: LrLimits) -> LrOutcome {{ parse_lr(table, tokens, eof_pos, limits) }}"
        )
        .unwrap();
        writeln!(code, "#[inline(never)]").unwrap();
        writeln!(code, "fn make_outcome(steps: u64, shifts: u64, reductions: u64, peak: u32, used: [u64; USED_WORDS]) -> LrOutcome {{").unwrap();
        writeln!(code, "    let mut used_set = BTreeSet::new();").unwrap();
        writeln!(
            code,
            "    for (word_index, mut word) in used.into_iter().enumerate() {{"
        )
        .unwrap();
        writeln!(code, "        while word != 0 {{").unwrap();
        writeln!(
            code,
            "            let bit = word.trailing_zeros() as usize;"
        )
        .unwrap();
        writeln!(
            code,
            "            used_set.insert((word_index * 64 + bit) as u32);"
        )
        .unwrap();
        writeln!(code, "            word &= word - 1;").unwrap();
        writeln!(code, "        }}").unwrap();
        writeln!(code, "    }}").unwrap();
        writeln!(code, "    LrOutcome {{ status: LrStatus::Complete, diagnostics: Vec::new(), steps, shifts, reductions, branches_created: 0, max_live_branches: 1, peak_stack_entries: peak, stack_bytes_peak: (peak as usize).saturating_mul(4), accepted_branches: 1, used_productions: used_set, skipped_tokens: 0, skipped_bytes: 0, recovery_attempts: 0 }}").unwrap();
        writeln!(code, "}}").unwrap();

        // Per-nonterminal goto dispatch: match tree or padded static array.
        let state_count = table.state_count as usize;
        let use_u16 = state_count < u16::MAX as usize;
        let goto_pad = state_count.next_power_of_two();
        if goto_mode == "array" {
            writeln!(code, "const GOTO_PAD: usize = {goto_pad};").unwrap();
            for nt in 0..table.nonterminal_count {
                let sentinel = if use_u16 { "u16::MAX" } else { "u32::MAX" };
                let element_type = if use_u16 { "u16" } else { "u32" };
                let mut values = Vec::with_capacity(goto_pad);
                for state in 0..goto_pad {
                    let target = if state < state_count {
                        table.goto(state as u32, nt).unwrap_or(table.state_count)
                    } else {
                        table.state_count
                    };
                    if target >= table.state_count {
                        values.push(sentinel.to_string());
                    } else {
                        values.push(target.to_string());
                    }
                }
                writeln!(
                    code,
                    "static GOTO_{nt}: [{element_type}; GOTO_PAD] = [{}];",
                    values.join(", ")
                )
                .unwrap();
                writeln!(code, "#[inline(always)]").unwrap();
                writeln!(code, "fn goto_{nt}(state: u32) -> u32 {{").unwrap();
                writeln!(
                    code,
                    "    let value = GOTO_{nt}[(state as usize) & (GOTO_PAD - 1)];"
                )
                .unwrap();
                if use_u16 {
                    writeln!(
                        code,
                        "    if value == u16::MAX {{ u32::MAX }} else {{ value as u32 }}"
                    )
                    .unwrap();
                } else {
                    writeln!(code, "    value").unwrap();
                }
                writeln!(code, "}}").unwrap();
            }
        } else {
            for nt in 0..table.nonterminal_count {
                writeln!(code, "#[inline]").unwrap();
                writeln!(code, "fn goto_{nt}(state: u32) -> u32 {{").unwrap();
                writeln!(code, "    match state {{").unwrap();
                for state in 0..table.state_count {
                    if let Some(target) = table.goto(state, nt) {
                        writeln!(code, "        {state} => {target},").unwrap();
                    }
                }
                writeln!(code, "        _ => u32::MAX,").unwrap();
                writeln!(code, "    }}").unwrap();
                writeln!(code, "}}").unwrap();
            }
        }

        writeln!(code, "pub fn parse_direct(table: &ParseTable, tokens: &[RuntimeToken], eof_pos: u32, limits: LrLimits) -> LrOutcome {{").unwrap();
        writeln!(code, "    let mut stack = [0u32; STACK_CAP];").unwrap();
        writeln!(code, "    let mut len = 1usize;").unwrap();
        writeln!(code, "    let mut state: u32 = 0;").unwrap();
        writeln!(code, "    let mut index = 0usize;").unwrap();
        writeln!(code, "    let mut steps = 0u64;").unwrap();
        writeln!(code, "    let mut shifts = 0u64;").unwrap();
        writeln!(code, "    let mut reductions = 0u64;").unwrap();
        writeln!(code, "    let mut peak = 1u32;").unwrap();
        writeln!(code, "    let mut used = [0u64; USED_WORDS];").unwrap();
        writeln!(
            code,
            "    let max_stack = limits.max_stack_entries as usize;"
        )
        .unwrap();
        writeln!(code, "    let mut terminal: u16;").unwrap();
        writeln!(code, "    macro_rules! fallback {{ () => {{ return fallback(table, tokens, eof_pos, limits) }}; }}").unwrap();
        writeln!(code, "    macro_rules! do_shift {{ ($target:expr) => {{{{").unwrap();
        writeln!(code, "        steps += 1;").unwrap();
        writeln!(code, "        if index >= tokens.len() {{ fallback!(); }}").unwrap();
        writeln!(code, "        if len >= STACK_CAP {{ fallback!(); }}").unwrap();
        writeln!(code, "        stack[len] = $target;").unwrap();
        writeln!(code, "        len += 1;").unwrap();
        writeln!(code, "        index += 1;").unwrap();
        writeln!(code, "        shifts += 1;").unwrap();
        writeln!(code, "        if len > max_stack {{ fallback!(); }}").unwrap();
        writeln!(
            code,
            "        if len as u32 > peak {{ peak = len as u32; }}"
        )
        .unwrap();
        writeln!(code, "        terminal = if index < tokens.len() {{ let value = tokens[index].terminal; if value >= TERMINAL_COUNT {{ fallback!(); }} value }} else {{ EOF_TERMINAL }};").unwrap();
        writeln!(code, "        state = $target;").unwrap();
        writeln!(code, "        continue;").unwrap();
        writeln!(code, "    }}}}; }}").unwrap();
        writeln!(
            code,
            "    macro_rules! do_reduce {{ ($prod:expr, $rhs:expr, $lhs_fn:path) => {{{{"
        )
        .unwrap();
        writeln!(code, "        steps += 1;").unwrap();
        writeln!(code, "        let rhs_len: usize = $rhs;").unwrap();
        writeln!(code, "        if len <= rhs_len {{ fallback!(); }}").unwrap();
        writeln!(code, "        let next_state;").unwrap();
        writeln!(code, "        if rhs_len == 1 {{").unwrap();
        writeln!(code, "            let parent = stack[len - 2];").unwrap();
        writeln!(code, "            next_state = $lhs_fn(parent);").unwrap();
        writeln!(
            code,
            "            if next_state == u32::MAX {{ fallback!(); }}"
        )
        .unwrap();
        writeln!(code, "            stack[len - 1] = next_state;").unwrap();
        writeln!(code, "        }} else {{").unwrap();
        writeln!(code, "            let parent = stack[len - rhs_len - 1];").unwrap();
        writeln!(code, "            next_state = $lhs_fn(parent);").unwrap();
        writeln!(
            code,
            "            if next_state == u32::MAX {{ fallback!(); }}"
        )
        .unwrap();
        writeln!(code, "            let new_len = len - rhs_len + 1;").unwrap();
        writeln!(
            code,
            "            if new_len > STACK_CAP {{ fallback!(); }}"
        )
        .unwrap();
        writeln!(code, "            stack[new_len - 1] = next_state;").unwrap();
        writeln!(code, "            len = new_len;").unwrap();
        writeln!(code, "        }}").unwrap();
        writeln!(code, "        let prod: usize = $prod;").unwrap();
        writeln!(code, "        used[prod / 64] |= 1u64 << (prod % 64);").unwrap();
        writeln!(code, "        reductions += 1;").unwrap();
        writeln!(code, "        if rhs_len == 0 {{").unwrap();
        writeln!(code, "            if len > max_stack {{ fallback!(); }}").unwrap();
        writeln!(
            code,
            "            if len as u32 > peak {{ peak = len as u32; }}"
        )
        .unwrap();
        writeln!(code, "        }}").unwrap();
        writeln!(code, "        state = next_state;").unwrap();
        writeln!(code, "        continue;").unwrap();
        writeln!(code, "    }}}}; }}").unwrap();
        writeln!(code, "    terminal = if index < tokens.len() {{ let value = tokens[index].terminal; if value >= TERMINAL_COUNT {{ fallback!(); }} value }} else {{ EOF_TERMINAL }};").unwrap();
        writeln!(code, "    loop {{").unwrap();
        writeln!(
            code,
            "        if steps >= limits.max_steps {{ fallback!(); }}"
        )
        .unwrap();
        writeln!(code, "        match state {{").unwrap();
        for state in 0..table.state_count {
            let mut actions: BTreeMap<i32, Vec<u16>> = BTreeMap::new();
            for terminal in 0..table.terminal_count {
                let code = table.action_code(state, terminal);
                if code == 0 || code == i32::MAX {
                    continue;
                }
                if code == i32::MIN || code > 0 || code < 0 {
                    actions.entry(code).or_default().push(terminal);
                }
            }
            writeln!(code, "        {state} => {{").unwrap();
            writeln!(code, "            match terminal {{").unwrap();
            for (action_code, terminals) in actions {
                let pattern = terminals
                    .iter()
                    .map(u16::to_string)
                    .collect::<Vec<_>>()
                    .join(" | ");
                if action_code == i32::MIN {
                    writeln!(code, "                {pattern} => {{ steps += 1; if index != tokens.len() {{ fallback!(); }} return make_outcome(steps, shifts, reductions, peak, used); }}").unwrap();
                } else if action_code > 0 {
                    writeln!(
                        code,
                        "                {pattern} => do_shift!({}),",
                        action_code - 1
                    )
                    .unwrap();
                } else {
                    let production = (-action_code - 1) as u32;
                    let rhs_len = table.production_rhs_len[production as usize];
                    let lhs = table.production_lhs[production as usize];
                    writeln!(
                        code,
                        "                {pattern} => do_reduce!({production}, {rhs_len}, goto_{lhs}),"
                    )
                    .unwrap();
                }
            }
            writeln!(code, "                _ => fallback!(),").unwrap();
            writeln!(code, "            }}").unwrap();
            writeln!(code, "        }}").unwrap();
        }
        writeln!(code, "            _ => fallback!(),").unwrap();
        writeln!(code, "        }}").unwrap();
        writeln!(code, "    }}").unwrap();
        writeln!(code, "}}").unwrap();
        code
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(not(feature = "grammar-dev"))]
fn main() -> std::process::ExitCode {
    eprintln!("e1_direct_codegen requires --features grammar-dev");
    std::process::ExitCode::FAILURE
}
