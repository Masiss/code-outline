use super::*;
/// Check undefined references, unreachable rules, nullable cycles and
/// precedence declarations. `default`/`left`-style consistency are checked
/// when building the table.
pub fn validate_grammar_structure(grammar: &Grammar, diagnostics: &mut Vec<GrammarDiagnostic>) {
    let nonterminal_defined: Vec<bool> = grammar.nonterminals.iter().map(|_| false).collect();
    let mut defined = nonterminal_defined;
    for production in &grammar.productions {
        defined[production.lhs as usize] = true;
    }
    if !defined[grammar.start as usize] {
        diagnostics.push(GrammarDiagnostic::new(
            0,
            format!(
                "start symbol '{}' has no productions",
                grammar.nonterminal_name(grammar.start)
            ),
        ));
    }
    for (id, production) in grammar.productions.iter().enumerate() {
        if production.id != id as u32 {
            diagnostics.push(GrammarDiagnostic::new(
                production.source_line,
                "internal production id mismatch",
            ));
        }
        if let Some(prec) = production.precedence_override
            && grammar
                .precedence
                .get(prec as usize)
                .is_none_or(Option::is_none)
        {
            diagnostics.push(GrammarDiagnostic::new(
                production.source_line,
                format!(
                    "%prec references token '{}' without precedence",
                    grammar.terminals[prec as usize]
                ),
            ));
        }
        for symbol in &production.rhs {
            if let SymbolId::Nonterminal(id) = symbol
                && !defined[*id as usize]
            {
                diagnostics.push(GrammarDiagnostic::new(
                    production.source_line,
                    format!(
                        "rule references nonterminal '{}' with no productions",
                        grammar.nonterminal_name(*id)
                    ),
                ));
            }
        }
    }

    // Reachability from start.
    let mut reachable = vec![false; grammar.nonterminals.len()];
    let mut queue = vec![grammar.start];
    reachable[grammar.start as usize] = true;
    while let Some(current) = queue.pop() {
        for production in &grammar.productions {
            if production.lhs != current {
                continue;
            }
            for symbol in &production.rhs {
                if let SymbolId::Nonterminal(id) = symbol {
                    let index = *id as usize;
                    if !reachable[index] {
                        reachable[index] = true;
                        queue.push(*id);
                    }
                }
            }
        }
    }
    for (id, is_reachable) in reachable.iter().enumerate() {
        if !is_reachable {
            let line = grammar
                .productions
                .iter()
                .find(|production| production.lhs as usize == id)
                .map_or(0, |production| production.source_line);
            diagnostics.push(GrammarDiagnostic::new(
                line,
                format!(
                    "unreachable nonterminal '{}'",
                    grammar.nonterminal_name(id as u16)
                ),
            ));
        }
    }

    // Nullable fixed point.
    let n = grammar.nonterminals.len();
    let mut nullable = vec![false; n];
    loop {
        let mut changed = false;
        for production in &grammar.productions {
            let all_nullable = production.rhs.iter().all(|symbol| match symbol {
                SymbolId::Terminal(_) => false,
                SymbolId::Nonterminal(id) => nullable[*id as usize],
            });
            if all_nullable && !nullable[production.lhs as usize] {
                nullable[production.lhs as usize] = true;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    // Nullable cycles: a nonterminal can derive itself through a production
    // whose entire right side is nullable.
    let mut edges: Vec<Vec<NonterminalId>> = vec![Vec::new(); n];
    for production in &grammar.productions {
        let all_nullable = production.rhs.iter().all(|symbol| match symbol {
            SymbolId::Terminal(_) => false,
            SymbolId::Nonterminal(id) => nullable[*id as usize],
        });
        if !all_nullable {
            continue;
        }
        for symbol in &production.rhs {
            if let SymbolId::Nonterminal(id) = symbol {
                edges[production.lhs as usize].push(*id);
            }
        }
    }
    for start in 0..n {
        let mut seen = vec![false; n];
        let mut stack: Vec<usize> = edges[start].iter().map(|id| *id as usize).collect();
        while let Some(node) = stack.pop() {
            if node == start {
                let line = grammar
                    .productions
                    .iter()
                    .find(|production| production.lhs as usize == start)
                    .map_or(0, |production| production.source_line);
                diagnostics.push(GrammarDiagnostic::new(
                    line,
                    format!(
                        "nullable cycle involving nonterminal '{}'",
                        grammar.nonterminal_name(start as u16)
                    ),
                ));
                return;
            }
            if !seen[node] {
                seen[node] = true;
                stack.extend(edges[node].iter().map(|id| *id as usize));
            }
        }
    }
}

/// Validate that every reachable production was exercised by qualification
/// fixtures and that every declared token appeared in fixture terminal streams.
pub fn validate_coverage(grammar: &Grammar, coverage: &GrammarCoverage) -> Vec<GrammarDiagnostic> {
    let mut diagnostics = Vec::new();
    let mut reachable = vec![false; grammar.nonterminals.len()];
    let mut queue = vec![grammar.start];
    reachable[grammar.start as usize] = true;
    while let Some(current) = queue.pop() {
        for production in &grammar.productions {
            if production.lhs != current {
                continue;
            }
            for symbol in &production.rhs {
                if let SymbolId::Nonterminal(id) = symbol {
                    let index = *id as usize;
                    if !reachable[index] {
                        reachable[index] = true;
                        queue.push(*id);
                    }
                }
            }
        }
    }
    for production in &grammar.productions {
        if reachable[production.lhs as usize]
            && !coverage.exercised_productions.contains(&production.id)
        {
            diagnostics.push(GrammarDiagnostic::new(
                production.source_line,
                format!(
                    "rule '{}' production {} was never exercised by qualification fixtures",
                    grammar.nonterminal_name(production.lhs),
                    production.id
                ),
            ));
        }
    }
    let mut terminals_in_rules: BTreeSet<TerminalId> = BTreeSet::new();
    for production in &grammar.productions {
        for symbol in &production.rhs {
            if let SymbolId::Terminal(terminal) = symbol {
                terminals_in_rules.insert(*terminal);
            }
        }
    }
    for (id, name) in grammar.terminals.iter().enumerate() {
        let terminal_id = id as TerminalId;
        let contextual_covered =
            grammar
                .terminal_fallbacks
                .iter()
                .enumerate()
                .any(|(primary, fallbacks)| {
                    coverage.seen_terminals.contains(&(primary as TerminalId))
                        && fallbacks.contains(&terminal_id)
                });
        if terminals_in_rules.contains(&terminal_id)
            && !coverage.seen_terminals.contains(&terminal_id)
            && !contextual_covered
        {
            diagnostics.push(GrammarDiagnostic::new(
                grammar.token_lines.get(id).copied().unwrap_or(0),
                format!("token '{name}' never appeared in qualification fixtures"),
            ));
        }
    }
    diagnostics
}

/// Validate a table against coverage and declared GLR conflicts.
pub fn validate_generated_table(
    grammar: &Grammar,
    table: &lr::ParseTable,
    coverage: &GrammarCoverage,
) -> Vec<GrammarDiagnostic> {
    let mut diagnostics = validate_coverage(grammar, coverage);
    let declared_glr_productions: BTreeSet<ProductionId> = grammar
        .productions
        .iter()
        .filter(|production| production.glr)
        .map(|production| production.id)
        .collect();
    let mut used_glr_productions: BTreeSet<ProductionId> = BTreeSet::new();
    for conflict in &table.conflicts {
        if conflict.resolution == lr::ConflictResolution::Glr {
            for production in &conflict.productions {
                if declared_glr_productions.contains(production) {
                    used_glr_productions.insert(*production);
                }
            }
        }
    }
    for production in declared_glr_productions {
        if !used_glr_productions.contains(&production) {
            let line = grammar
                .production(production)
                .map_or(0, |value| value.source_line);
            diagnostics.push(GrammarDiagnostic::new(
                line,
                format!("obsolete glr declaration: production {production} resolved no conflict"),
            ));
        }
    }
    diagnostics
}

/// Merge coverage from runtime outcomes.
pub fn collect_coverage(
    grammar: &Grammar,
    observed: impl IntoIterator<Item = ProductionId>,
) -> GrammarCoverage {
    let mut exercised: BTreeSet<ProductionId> = BTreeSet::new();
    for production in observed {
        if production < grammar.augmented_production() {
            exercised.insert(production);
        }
    }
    GrammarCoverage {
        exercised_productions: exercised,
        seen_terminals: BTreeSet::new(),
    }
}

/// Map terminal names to ids for fixture corpora (sorted deterministic).
#[must_use]
pub fn terminal_map(grammar: &Grammar) -> BTreeMap<String, TerminalId> {
    grammar
        .terminals
        .iter()
        .enumerate()
        .map(|(index, name)| (name.clone(), index as TerminalId))
        .collect()
}
