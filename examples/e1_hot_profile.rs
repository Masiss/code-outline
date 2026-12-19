//! Hot-state profile helper for adaptive hybrid execution experiments
//! (feature `grammar-dev`). Simulates deterministic LR over a token stream to
//! count top-state visits/action shares; used only to select optimization
//! hot states on the optimization corpus, never as a qualification oracle.

#[cfg(feature = "grammar-dev")]
fn main() -> std::process::ExitCode {
    use code_outline::engine::e1_tooling::map_tokens;
    use code_outline::engine::grammar::lr::{Action, TableAlgorithm, build_table};
    use code_outline::engine::grammar::parse_grammar;
    use code_outline::engine::grammar::research::e1_models::{
        E1Language, model_grammar, valid_corpus,
    };
    use code_outline::engine::grammar::research::runtime::RuntimeToken;
    use code_outline::engine::source::EngineSpan as Span;
    use std::collections::BTreeSet;

    let raw: Vec<String> = std::env::args().skip(1).collect();
    let mut language = E1Language::JsSubset;
    let mut units = 64usize;
    let mut tokens_path = String::new();
    let mut grammar_path = String::new();
    let mut hot_count = 16usize;
    let mut out_path = String::new();
    let mut index = 0;
    while index < raw.len() {
        let key = raw[index].as_str();
        let value = raw.get(index + 1).cloned().unwrap_or_default();
        match key {
            "--language" => {
                language = match value.as_str() {
                    "js" => E1Language::JsSubset,
                    "python" | "py" => E1Language::PythonSubset,
                    other => {
                        eprintln!("unknown language {other}");
                        return std::process::ExitCode::FAILURE;
                    }
                }
            }
            "--units" => units = value.parse().unwrap_or(64),
            "--tokens" => tokens_path = value,
            "--grammar" => grammar_path = value,
            "--hot" => hot_count = value.parse().unwrap_or(16),
            "--out" => out_path = value,
            _ => {
                eprintln!("unknown arg {key}");
                return std::process::ExitCode::FAILURE;
            }
        }
        index += 2;
    }
    let (grammar, tokens) = if grammar_path.is_empty() {
        let grammar = model_grammar(language);
        let source = valid_corpus(language, units);
        let tokens = map_tokens(language, &grammar, &source);
        (grammar, tokens)
    } else {
        let source = std::fs::read_to_string(&grammar_path).unwrap_or_else(|e| {
            eprintln!("read grammar: {e}");
            std::process::exit(1);
        });
        let grammar = parse_grammar(&source).unwrap_or_else(|errors| {
            eprintln!("grammar: {errors:?}");
            std::process::exit(1);
        });
        let text = std::fs::read_to_string(&tokens_path).unwrap_or_else(|e| {
            eprintln!("read tokens: {e}");
            std::process::exit(1);
        });
        let tokens = text
            .lines()
            .enumerate()
            .map(|(i, line)| RuntimeToken {
                terminal: line.trim().parse().expect("terminal id"),
                span: Span::new(i as u32, i as u32 + 1),
            })
            .collect();
        (grammar, tokens)
    };
    let table = build_table(&grammar, TableAlgorithm::Lalr1).unwrap_or_else(|errors| {
        eprintln!("table: {errors:?}");
        std::process::exit(1);
    });
    let mut counts = vec![0u64; table.state_count as usize];
    let mut shift_counts = vec![0u64; table.state_count as usize];
    let mut reduce_counts = vec![0u64; table.state_count as usize];
    let mut reductions_by_lhs = vec![0u64; table.nonterminal_count as usize];
    let mut stack: Vec<u32> = vec![0];
    let mut index = 0usize;
    let mut actions = 0u64;
    let mut shifts_total = 0u64;
    let mut reductions_total = 0u64;
    let mut single_reductions = 0u64;
    let mut multi_reductions = 0u64;
    let mut distinct_action_cells: BTreeSet<u64> = BTreeSet::new();
    let mut distinct_goto_entries: BTreeSet<(u32, u16)> = BTreeSet::new();
    let mut goto_lookups = 0u64;
    let mut shift_then_single = 0u64;
    let mut single_runs = 0u64;
    let mut single_run_reductions = 0u64;
    let mut current_single_run = 0u64;
    let mut in_single_run = false;
    let mut last_was_shift = false;
    let mut action_kinds: Vec<u8> = Vec::new();
    let mut stack_writes = 0u64;
    let mut truncate_ops = 0u64;
    let mut length_changes = 0u64;
    let eof_terminal = table.terminal_count - 1;
    loop {
        let terminal = if index < tokens.len() {
            tokens[index].terminal
        } else {
            eof_terminal
        };
        let state = *stack.last().expect("stack");
        counts[state as usize] += 1;
        actions += 1;
        let code = table.action_code(state, terminal);
        if code == 0 {
            eprintln!("profile hit error state={state} terminal={terminal} index={index}");
            return std::process::ExitCode::FAILURE;
        }
        distinct_action_cells
            .insert((state as u64) * table.terminal_count as u64 + terminal as u64);
        match Action::decode(code) {
            Some(Action::Shift(target)) => {
                shift_counts[state as usize] += 1;
                stack.push(target);
                index += 1;
                shifts_total += 1;
                stack_writes += 1;
                length_changes += 1;
                last_was_shift = true;
                current_single_run = 0;
                in_single_run = false;
                action_kinds.push(0);
            }
            Some(Action::Reduce(production)) => {
                reduce_counts[state as usize] += 1;
                reductions_total += 1;
                let rhs_len = table.production_rhs_len[production as usize] as usize;
                let lhs = table.production_lhs[production as usize];
                reductions_by_lhs[lhs as usize] += 1;
                action_kinds.push(match rhs_len {
                    0 => 3,
                    1 => 1,
                    _ => 2,
                });
                if rhs_len == 1 {
                    single_reductions += 1;
                    if last_was_shift {
                        shift_then_single += 1;
                    }
                    if !in_single_run {
                        in_single_run = true;
                        single_runs += 1;
                        current_single_run = 0;
                    }
                    current_single_run += 1;
                    single_run_reductions += 1;
                } else {
                    multi_reductions += 1;
                    if in_single_run {
                        let _ = (current_single_run, single_runs);
                        in_single_run = false;
                    }
                    current_single_run = 0;
                }
                if stack.len() <= rhs_len {
                    eprintln!("stack underflow");
                    return std::process::ExitCode::FAILURE;
                }
                if rhs_len == 0 {
                    // epsilon insertion writes a new top frame
                    stack_writes += 1;
                    length_changes += 1;
                } else if rhs_len == 1 {
                    stack_writes += 1;
                } else {
                    truncate_ops += 1;
                    stack_writes += 1;
                    length_changes += 1;
                }
                goto_lookups += 1;
                let parent = stack[stack.len() - rhs_len - 1];
                distinct_goto_entries.insert((parent, lhs));
                let Some(next) = table.goto(parent, lhs) else {
                    eprintln!("missing goto");
                    return std::process::ExitCode::FAILURE;
                };
                if rhs_len > 0 {
                    stack.truncate(stack.len() - rhs_len);
                }
                stack.push(next);
                last_was_shift = false;
            }
            Some(Action::Accept) => break,
            None => {
                eprintln!("conflict/invalid profile action state={state} terminal={terminal}");
                return std::process::ExitCode::FAILURE;
            }
        }
    }
    // Goto columns whose target is constant across all states (statically
    // known from reduction action alone), and unique goto table entries.
    let mut constant_goto_lhs = 0usize;
    let mut constant_goto_occurrences = 0u64;
    for lhs in 0..table.nonterminal_count {
        let mut targets: BTreeSet<u32> = BTreeSet::new();
        for state in 0..table.state_count {
            if let Some(target) = table.goto(state, lhs) {
                targets.insert(target);
            }
        }
        if targets.len() == 1 {
            constant_goto_lhs += 1;
            constant_goto_occurrences += reductions_by_lhs[lhs as usize];
        }
    }
    println!(
        "stats actions={actions} shifts={shifts_total} reductions={reductions_total} single_reductions={single_reductions} multi_reductions={multi_reductions} distinct_action_cells={} distinct_goto_entries={} goto_lookups={goto_lookups} single_runs={single_runs} single_run_reductions={single_run_reductions} shift_then_single={shift_then_single} stack_writes={stack_writes} truncate_ops={truncate_ops} length_changes={length_changes} constant_goto_lhs={constant_goto_lhs} constant_goto_occurrences={constant_goto_occurrences}",
        distinct_action_cells.len(),
        distinct_goto_entries.len()
    );
    // Transition-pattern histogram over the action sequence (shift/reduction
    // classes; the final accept is excluded). Reduction classes:
    // R1 = single-symbol, RM = multi-symbol, R0 = epsilon.
    fn kind_label(kind: u8) -> &'static str {
        match kind {
            0 => "S",
            1 => "R1",
            2 => "RM",
            3 => "R0",
            _ => "?",
        }
    }
    let mut pair_counts: std::collections::BTreeMap<(u8, u8), u64> =
        std::collections::BTreeMap::new();
    for pair in action_kinds.windows(2) {
        *pair_counts.entry((pair[0], pair[1])).or_insert(0) += 1;
    }
    let shift_reduce = pair_counts.get(&(0, 1)).copied().unwrap_or(0)
        + pair_counts.get(&(0, 2)).copied().unwrap_or(0)
        + pair_counts.get(&(0, 3)).copied().unwrap_or(0);
    let shift_reduce_single = pair_counts.get(&(0, 1)).copied().unwrap_or(0);
    let shift_reduce_multi = pair_counts.get(&(0, 2)).copied().unwrap_or(0);
    let shift_reduce_empty = pair_counts.get(&(0, 3)).copied().unwrap_or(0);
    let pair_counts_for_summary = pair_counts.clone();
    let mut pairs: Vec<((u8, u8), u64)> = pair_counts.into_iter().collect();
    pairs.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    println!(
        "transition_pairs (windows={}):",
        action_kinds.len().saturating_sub(1)
    );
    for ((from, to), count) in &pairs {
        let share = *count as f64 / action_kinds.len().saturating_sub(1).max(1) as f64;
        println!(
            "pair {from}->{to} count={count} share={share:.4}",
            from = kind_label(*from),
            to = kind_label(*to)
        );
    }
    let mut shift_runs: std::collections::BTreeMap<u64, u64> = std::collections::BTreeMap::new();
    let mut reduce_runs: std::collections::BTreeMap<u64, u64> = std::collections::BTreeMap::new();
    let mut current_run_kind: Option<u8> = None;
    let mut current_run_len = 0u64;
    let flush_run = |kind: Option<u8>,
                     len: u64,
                     shift_runs: &mut std::collections::BTreeMap<u64, u64>,
                     reduce_runs: &mut std::collections::BTreeMap<u64, u64>| {
        if let Some(kind) = kind {
            if len == 0 {
                return;
            }
            if kind == 0 {
                *shift_runs.entry(len).or_insert(0) += 1;
            } else {
                *reduce_runs.entry(len).or_insert(0) += 1;
            }
        }
    };
    for &kind in &action_kinds {
        // Group all reduction kinds (R1/RM/R0) into one reduction run; only
        // shift vs reduction boundaries matter for physical stack fusion.
        let run_class = u8::from(kind != 0);
        if Some(run_class) == current_run_kind {
            current_run_len += 1;
        } else {
            flush_run(
                current_run_kind,
                current_run_len,
                &mut shift_runs,
                &mut reduce_runs,
            );
            current_run_kind = Some(run_class);
            current_run_len = 1;
        }
    }
    flush_run(
        current_run_kind,
        current_run_len,
        &mut shift_runs,
        &mut reduce_runs,
    );
    let shift_run_count: u64 = shift_runs.values().sum();
    let reduce_run_count: u64 = reduce_runs.values().sum();
    let shift_run_actions: u64 = shift_runs.iter().map(|(len, count)| len * count).sum();
    let reduce_run_actions: u64 = reduce_runs.iter().map(|(len, count)| len * count).sum();
    println!(
        "runs shifts: runs={shift_run_count} actions={shift_run_actions} max={} | reductions: runs={reduce_run_count} actions={reduce_run_actions} max={}",
        shift_runs.keys().next_back().copied().unwrap_or(0),
        reduce_runs.keys().next_back().copied().unwrap_or(0)
    );
    println!(
        "runs reduction_len histogram: {:?}",
        reduce_runs.iter().take(20).collect::<Vec<_>>()
    );
    let max_ngram = 8usize;
    for n in 2..=max_ngram {
        if action_kinds.len() < n {
            break;
        }
        let mut counts: std::collections::BTreeMap<Vec<u8>, u64> =
            std::collections::BTreeMap::new();
        for window in action_kinds.windows(n) {
            *counts.entry(window.to_vec()).or_insert(0) += 1;
        }
        let mut ranked_ngrams: Vec<(Vec<u8>, u64)> = counts.into_iter().collect();
        ranked_ngrams.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let total_windows = action_kinds.len() - n + 1;
        let mut top_coverage = 0u64;
        let top_limit = 10.min(ranked_ngrams.len());
        let mut rendered = Vec::new();
        for (pattern, count) in ranked_ngrams.iter().take(top_limit) {
            top_coverage += count;
            let label = pattern
                .iter()
                .map(|kind| kind_label(*kind))
                .collect::<Vec<_>>()
                .join(">");
            rendered.push(format!("{label}={count}"));
        }
        println!(
            "ngram n={n} windows={total_windows} top{top_limit}_coverage={:.4} {}",
            top_coverage as f64 / total_windows.max(1) as f64,
            rendered.join(" | ")
        );
    }
    let reduce_to_reduce = (1u8..=3)
        .flat_map(|from| (1u8..=3).map(move |to| (from, to)))
        .map(|pair| pair_counts_for_summary.get(&pair).copied().unwrap_or(0))
        .sum::<u64>();
    println!(
        "transition_summary: S->S={} S->R={shift_reduce} (R1={shift_reduce_single}, RM={shift_reduce_multi}, R0={shift_reduce_empty}) R->S={} R->R={reduce_to_reduce}",
        pair_counts_for_summary.get(&(0, 0)).copied().unwrap_or(0),
        (1u8..=3)
            .map(|from| pair_counts_for_summary
                .get(&(from, 0))
                .copied()
                .unwrap_or(0))
            .sum::<u64>(),
    );
    println!(
        "fusion_potential: S->R_consuming_shifted_state={} (R1={shift_reduce_single}+RM={shift_reduce_multi}) S->R0_no_state_elim={shift_reduce_empty} reduction_chain_runs={reduce_run_count} potential_reduce_chain_saved_writes={} potential_shift_reduce_saved_writes={}",
        shift_reduce_single + shift_reduce_multi,
        reduce_run_actions.saturating_sub(reduce_run_count),
        shift_reduce_single + shift_reduce_multi
    );
    let mut ranked: Vec<(u32, u64, u64, u64)> = counts
        .iter()
        .enumerate()
        .map(|(state, &count)| {
            (
                state as u32,
                count,
                shift_counts[state],
                reduce_counts[state],
            )
        })
        .filter(|(_, count, _, _)| *count > 0)
        .collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut cumulative = 0u64;
    let mut selected = Vec::new();
    println!(
        "grammar={} tokens={} actions={} states={}",
        grammar.name,
        tokens.len(),
        actions,
        table.state_count
    );
    for (rank, &(state, count, shifts, reductions)) in ranked.iter().enumerate() {
        cumulative += count;
        let share = count as f64 / actions.max(1) as f64;
        let cumulative_share = cumulative as f64 / actions.max(1) as f64;
        println!(
            "rank={} state={state} count={count} share={share:.4} cumulative={cumulative_share:.4} shifts={shifts} reductions={reductions}",
            rank + 1
        );
        if rank < hot_count {
            selected.push((state, count));
        }
    }
    if !out_path.is_empty() {
        let text: String = selected
            .iter()
            .map(|(state, count)| format!("{state} {count}\n"))
            .collect();
        if let Err(error) = std::fs::write(&out_path, text) {
            eprintln!("write {out_path}: {error}");
            return std::process::ExitCode::FAILURE;
        }
        println!("selected_hot_states={} out={out_path}", selected.len());
    }
    std::process::ExitCode::SUCCESS
}

#[cfg(not(feature = "grammar-dev"))]
fn main() -> std::process::ExitCode {
    eprintln!("e1_hot_profile requires --features grammar-dev");
    std::process::ExitCode::FAILURE
}
