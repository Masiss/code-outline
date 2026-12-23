use super::*;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
struct LrItem {
    production: ProductionId,
    dot: u32,
    lookahead: TerminalId,
}

pub(crate) fn production_symbol(
    grammar: &Grammar,
    production: ProductionId,
    index: u32,
) -> Option<SymbolId> {
    if production == grammar.augmented_production() {
        (index == 0).then_some(SymbolId::Nonterminal(grammar.start))
    } else {
        grammar
            .productions
            .get(production as usize)
            .and_then(|production| production.rhs.get(index as usize).copied())
    }
}

struct SuffixFirst {
    first: Vec<TerminalId>,
    nullable: bool,
}

struct GrammarFacts {
    productions_by_lhs: Vec<Vec<ProductionId>>,
    suffix_first: Vec<Vec<SuffixFirst>>,
}

impl GrammarFacts {
    fn new(grammar: &Grammar) -> Self {
        let nonterminals = grammar.nonterminals.len();
        let mut nullable = vec![false; nonterminals];
        let mut first: Vec<BTreeSet<TerminalId>> = vec![BTreeSet::new(); nonterminals];
        loop {
            let mut changed = false;
            for production in &grammar.productions {
                let lhs = production.lhs as usize;
                let mut all_nullable = true;
                for symbol in &production.rhs {
                    match symbol {
                        SymbolId::Terminal(terminal) => {
                            if first[lhs].insert(*terminal) {
                                changed = true;
                            }
                            all_nullable = false;
                            break;
                        }
                        SymbolId::Nonterminal(nonterminal) => {
                            let additions: Vec<TerminalId> =
                                first[*nonterminal as usize].iter().copied().collect();
                            for terminal in additions {
                                if first[lhs].insert(terminal) {
                                    changed = true;
                                }
                            }
                            if !nullable[*nonterminal as usize] {
                                all_nullable = false;
                                break;
                            }
                        }
                    }
                }
                if all_nullable && !nullable[lhs] {
                    nullable[lhs] = true;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        let mut productions_by_lhs: Vec<Vec<ProductionId>> = vec![Vec::new(); nonterminals];
        for production in &grammar.productions {
            productions_by_lhs[production.lhs as usize].push(production.id);
        }
        let mut suffix_first = Vec::with_capacity(grammar.productions.len() + 1);
        for production in grammar
            .productions
            .iter()
            .map(Some)
            .chain(std::iter::once(None))
        {
            let len = match production {
                Some(production) => production.rhs.len(),
                None => 1,
            };
            let mut suffixes = Vec::with_capacity(len + 1);
            for start in 0..=len {
                let mut terminals = BTreeSet::new();
                let mut all_nullable = true;
                for index in start..len {
                    let symbol = match production {
                        Some(production) => production.rhs[index],
                        None => SymbolId::Nonterminal(grammar.start),
                    };
                    match symbol {
                        SymbolId::Terminal(terminal) => {
                            terminals.insert(terminal);
                            all_nullable = false;
                            break;
                        }
                        SymbolId::Nonterminal(nonterminal) => {
                            terminals.extend(first[nonterminal as usize].iter().copied());
                            if !nullable[nonterminal as usize] {
                                all_nullable = false;
                                break;
                            }
                        }
                    }
                }
                suffixes.push(SuffixFirst {
                    first: terminals.into_iter().collect(),
                    nullable: all_nullable,
                });
            }
            suffix_first.push(suffixes);
        }
        Self {
            productions_by_lhs,
            suffix_first,
        }
    }

    fn closure(&self, grammar: &Grammar, seed: impl IntoIterator<Item = LrItem>) -> Vec<LrItem> {
        let mut set: BTreeSet<LrItem> = seed.into_iter().collect();
        let mut work: Vec<LrItem> = set.iter().copied().collect();
        while let Some(item) = work.pop() {
            let Some(SymbolId::Nonterminal(nonterminal)) =
                production_symbol(grammar, item.production, item.dot)
            else {
                continue;
            };
            let Some(productions) = self.productions_by_lhs.get(nonterminal as usize) else {
                continue;
            };
            let Some(suffix) = self
                .suffix_first
                .get(item.production as usize)
                .and_then(|suffixes| suffixes.get(item.dot as usize + 1))
            else {
                continue;
            };
            let mut lookaheads = suffix.first.clone();
            if suffix.nullable {
                match lookaheads.binary_search(&item.lookahead) {
                    Ok(_) => {}
                    Err(index) => lookaheads.insert(index, item.lookahead),
                }
            }
            for production in productions {
                for lookahead in &lookaheads {
                    let next = LrItem {
                        production: *production,
                        dot: 0,
                        lookahead: *lookahead,
                    };
                    if set.insert(next) {
                        work.push(next);
                    }
                }
            }
        }
        set.into_iter().collect()
    }

    fn goto(&self, grammar: &Grammar, items: &[LrItem], symbol: SymbolId) -> Vec<LrItem> {
        let mut shifted = Vec::new();
        for item in items {
            if production_symbol(grammar, item.production, item.dot) == Some(symbol) {
                shifted.push(LrItem {
                    production: item.production,
                    dot: item.dot + 1,
                    lookahead: item.lookahead,
                });
            }
        }
        if shifted.is_empty() {
            return Vec::new();
        }
        self.closure(grammar, shifted)
    }
}

fn core_key(items: &[LrItem]) -> Vec<(ProductionId, u32)> {
    let mut cores: Vec<(ProductionId, u32)> = items
        .iter()
        .map(|item| (item.production, item.dot))
        .collect();
    cores.sort_unstable();
    cores.dedup();
    cores
}

struct StateGraph {
    states: Vec<Vec<LrItem>>,
    transitions: Vec<BTreeMap<SymbolId, StateId>>,
}

fn build_canonical_graph(grammar: &Grammar, facts: &GrammarFacts) -> StateGraph {
    let eof = grammar.eof_terminal();
    let start_items = facts.closure(
        grammar,
        [LrItem {
            production: grammar.augmented_production(),
            dot: 0,
            lookahead: eof,
        }],
    );
    let mut states: Vec<Vec<LrItem>> = vec![start_items.clone()];
    let mut transitions: Vec<BTreeMap<SymbolId, StateId>> = vec![BTreeMap::new()];
    let mut index_by_items: std::collections::HashMap<Vec<LrItem>, StateId> =
        std::collections::HashMap::new();
    index_by_items.insert(start_items, 0);
    let mut index = 0usize;
    while index < states.len() {
        let items = states[index].clone();
        let mut symbols: BTreeSet<SymbolId> = BTreeSet::new();
        for item in &items {
            if let Some(symbol) = production_symbol(grammar, item.production, item.dot) {
                symbols.insert(symbol);
            }
        }
        for symbol in symbols {
            let target = facts.goto(grammar, &items, symbol);
            if target.is_empty() {
                continue;
            }
            let target_id = if let Some(existing) = index_by_items.get(&target) {
                *existing
            } else {
                let id = states.len() as StateId;
                index_by_items.insert(target.clone(), id);
                states.push(target);
                transitions.push(BTreeMap::new());
                id
            };
            transitions[index].insert(symbol, target_id);
        }
        index += 1;
    }
    StateGraph {
        states,
        transitions,
    }
}

fn build_lalr_graph(
    grammar: &Grammar,
    facts: &GrammarFacts,
    canonical: &StateGraph,
) -> Result<StateGraph, Vec<GrammarDiagnostic>> {
    let mut core_to_merged: BTreeMap<Vec<(ProductionId, u32)>, StateId> = BTreeMap::new();
    let mut merged_sets: Vec<BTreeSet<LrItem>> = Vec::new();
    for items in &canonical.states {
        let core = core_key(items);
        let id = if let Some(existing) = core_to_merged.get(&core) {
            *existing
        } else {
            let id = merged_sets.len() as StateId;
            core_to_merged.insert(core, id);
            merged_sets.push(BTreeSet::new());
            id
        };
        for item in items {
            merged_sets[id as usize].insert(*item);
        }
    }
    let states: Vec<Vec<LrItem>> = merged_sets
        .into_iter()
        .map(|set| set.into_iter().collect())
        .collect();
    let mut transitions: Vec<BTreeMap<SymbolId, StateId>> = vec![BTreeMap::new(); states.len()];
    for (state_index, items) in states.iter().enumerate() {
        let mut symbols: BTreeSet<SymbolId> = BTreeSet::new();
        for item in items {
            if let Some(symbol) = production_symbol(grammar, item.production, item.dot) {
                symbols.insert(symbol);
            }
        }
        for symbol in symbols {
            let target = facts.goto(grammar, items, symbol);
            if target.is_empty() {
                continue;
            }
            let core = core_key(&target);
            let Some(&target_id) = core_to_merged.get(&core) else {
                return Err(vec![GrammarDiagnostic {
                    line: 0,
                    message: "internal LALR goto core missing from merged state map".to_owned(),
                }]);
            };
            transitions[state_index].insert(symbol, target_id);
        }
    }
    Ok(StateGraph {
        states,
        transitions,
    })
}

fn production_precedence(grammar: &Grammar, production: ProductionId) -> Option<Precedence> {
    let production = grammar.production(production)?;
    if let Some(precedence_override) = production.precedence_override {
        return grammar
            .precedence
            .get(precedence_override as usize)
            .copied()
            .flatten();
    }
    for symbol in production.rhs.iter().rev() {
        if let SymbolId::Terminal(terminal) = symbol
            && let Some(precedence) = grammar
                .precedence
                .get(*terminal as usize)
                .copied()
                .flatten()
        {
            return Some(precedence);
        }
    }
    None
}

fn action_has_glr(
    grammar: &Grammar,
    action: Action,
    sources: &BTreeMap<Action, BTreeSet<ProductionId>>,
) -> bool {
    if matches!(action, Action::Accept) {
        return false;
    }
    sources.get(&action).is_some_and(|productions| {
        productions.iter().any(|production| {
            grammar
                .production(*production)
                .is_some_and(|production| production.glr)
        })
    })
}

fn production_description(grammar: &Grammar, id: ProductionId) -> String {
    let Some(production) = grammar.production(id) else {
        return format!("p{id} <augmented production>");
    };
    let lhs = grammar
        .nonterminals
        .get(production.lhs as usize)
        .map_or("<?>", String::as_str);
    let rhs = if production.rhs.is_empty() {
        "%empty".to_owned()
    } else {
        production
            .rhs
            .iter()
            .map(|symbol| match symbol {
                SymbolId::Terminal(terminal) => grammar
                    .terminals
                    .get(*terminal as usize)
                    .map_or("<?>", String::as_str),
                SymbolId::Nonterminal(nonterminal) => grammar
                    .nonterminals
                    .get(*nonterminal as usize)
                    .map_or("<?>", String::as_str),
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    format!("p{id} {lhs} -> {rhs} (line {})", production.source_line)
}

fn resolve_cell(
    grammar: &Grammar,
    state: StateId,
    terminal: TerminalId,
    sources: BTreeMap<Action, BTreeSet<ProductionId>>,
) -> Result<(ActionCell, Vec<ConflictReport>), Vec<GrammarDiagnostic>> {
    let mut raw_actions: Vec<Action> = sources.keys().copied().collect();
    raw_actions.sort_by_key(|action| action_sort_key(*action));
    if raw_actions.is_empty() {
        return Ok((ActionCell::Error, Vec::new()));
    }
    if raw_actions.len() == 1 {
        return Ok((ActionCell::Single(raw_actions[0]), Vec::new()));
    }

    let mut active: BTreeSet<Action> = sources.keys().copied().collect();
    let terminal_precedence = grammar.precedence.get(terminal as usize).copied().flatten();
    loop {
        let current: Vec<Action> = active.iter().copied().collect();
        let shift = current
            .iter()
            .copied()
            .find(|action| matches!(action, Action::Shift(_)));
        let mut resolved = false;
        if let Some(shift_action) = shift {
            for reduce_action in current
                .iter()
                .copied()
                .filter(|action| matches!(action, Action::Reduce(_)))
            {
                let Action::Reduce(production) = reduce_action else {
                    continue;
                };
                let (Some(shift_precedence), Some(reduce_precedence)) = (
                    terminal_precedence,
                    production_precedence(grammar, production),
                ) else {
                    continue;
                };
                if shift_precedence.level > reduce_precedence.level {
                    active.remove(&reduce_action);
                } else if shift_precedence.level < reduce_precedence.level {
                    active.remove(&shift_action);
                } else {
                    match shift_precedence.associativity {
                        crate::engine::grammar::Associativity::Left => {
                            active.remove(&shift_action);
                        }
                        crate::engine::grammar::Associativity::Right => {
                            active.remove(&reduce_action);
                        }
                        crate::engine::grammar::Associativity::Nonassoc => {
                            active.remove(&shift_action);
                            active.remove(&reduce_action);
                        }
                    }
                }
                resolved = true;
                break;
            }
        }
        if !resolved {
            break;
        }
    }

    let active_sorted: Vec<Action> = active.iter().copied().collect();
    let glr_allowed = active_sorted.len() > 1
        && active_sorted
            .iter()
            .all(|action| action_has_glr(grammar, *action, &sources));

    let mut reports: Vec<ConflictReport> = Vec::new();
    let mut unresolved_errors: Vec<GrammarDiagnostic> = Vec::new();
    for first_index in 0..raw_actions.len() {
        for second_index in (first_index + 1)..raw_actions.len() {
            let first = raw_actions[first_index];
            let second = raw_actions[second_index];
            let kind = match (first, second) {
                (Action::Shift(_), Action::Reduce(_)) | (Action::Reduce(_), Action::Shift(_)) => {
                    ConflictKind::ShiftReduce
                }
                (Action::Reduce(_), Action::Reduce(_)) => ConflictKind::ReduceReduce,
                _ => ConflictKind::Accept,
            };
            let both_active = active.contains(&first) && active.contains(&second);
            let resolution = if both_active {
                if glr_allowed {
                    ConflictResolution::Glr
                } else {
                    ConflictResolution::Unresolved
                }
            } else {
                ConflictResolution::Precedence
            };
            let mut productions: BTreeSet<ProductionId> = BTreeSet::new();
            if let Some(list) = sources.get(&first) {
                productions.extend(list.iter().copied());
            }
            if let Some(list) = sources.get(&second) {
                productions.extend(list.iter().copied());
            }
            if resolution == ConflictResolution::Unresolved {
                let descriptions = productions
                    .iter()
                    .map(|production| production_description(grammar, *production))
                    .collect::<Vec<_>>()
                    .join("; ");
                let line = productions
                    .iter()
                    .filter_map(|production| grammar.production(*production))
                    .map(|production| production.source_line)
                    .find(|line| *line > 0)
                    .unwrap_or(0);
                unresolved_errors.push(GrammarDiagnostic {
                    line,
                    message: format!(
                        "unresolved {} conflict in state {state} on terminal '{}' ({:?}); productions: {descriptions}",
                        kind.name(),
                        terminal_name(grammar, terminal),
                        vec![first, second]
                    ),
                });
            }
            reports.push(ConflictReport {
                state,
                terminal,
                kind,
                resolution,
                actions: vec![first, second],
                productions: productions.into_iter().collect(),
            });
        }
    }
    if !unresolved_errors.is_empty() {
        return Err(unresolved_errors);
    }
    let cell = match active_sorted.len() {
        0 => ActionCell::Error,
        1 => ActionCell::Single(active_sorted[0]),
        _ => ActionCell::Conflict(active_sorted),
    };
    Ok((cell, reports))
}

fn terminal_name(grammar: &Grammar, terminal: TerminalId) -> &str {
    grammar
        .terminals
        .get(terminal as usize)
        .map_or("EOF", String::as_str)
}

pub fn build_table(
    grammar: &Grammar,
    algorithm: TableAlgorithm,
) -> Result<ParseTable, Vec<GrammarDiagnostic>> {
    let dbg = std::env::var_os("DBG_BUILD").is_some();
    let t0 = std::time::Instant::now();
    let facts = GrammarFacts::new(grammar);
    let t1 = std::time::Instant::now();
    let canonical = build_canonical_graph(grammar, &facts);
    let t2 = std::time::Instant::now();
    let graph = match algorithm {
        TableAlgorithm::CanonicalLr1 => canonical,
        TableAlgorithm::Lalr1 => build_lalr_graph(grammar, &facts, &canonical)?,
    };
    let t3 = std::time::Instant::now();
    if dbg {
        eprintln!(
            "DBG facts={:?} canon={:?} merge={:?} states={}",
            t1 - t0,
            t2 - t1,
            t3 - t2,
            graph.states.len()
        );
    }
    let terminal_count = u16::try_from(grammar.terminal_count_with_eof()).map_err(|_| {
        vec![GrammarDiagnostic {
            line: 0,
            message: "grammar has too many terminals for u16 ids".to_owned(),
        }]
    })?;
    let nonterminal_count = u16::try_from(grammar.nonterminals.len()).map_err(|_| {
        vec![GrammarDiagnostic {
            line: 0,
            message: "grammar has too many nonterminals for u16 ids".to_owned(),
        }]
    })?;
    let state_count = u32::try_from(graph.states.len()).map_err(|_| {
        vec![GrammarDiagnostic {
            line: 0,
            message: "grammar has too many LR states for u32 ids".to_owned(),
        }]
    })?;
    let eof = grammar.eof_terminal();
    let cell_count = state_count as usize * terminal_count as usize;
    let mut action_codes = vec![0i32; cell_count];
    let mut conflict_cells: Vec<u32> = Vec::new();
    let mut conflict_offsets: Vec<u32> = vec![0];
    let mut conflict_actions: Vec<Action> = Vec::new();
    let mut gotos = vec![NO_GOTO; state_count as usize * nonterminal_count as usize];
    let mut conflicts = Vec::new();
    let mut errors: Vec<GrammarDiagnostic> = Vec::new();
    for (state_index, items) in graph.states.iter().enumerate() {
        let state = state_index as StateId;
        let mut cells: BTreeMap<TerminalId, BTreeMap<Action, BTreeSet<ProductionId>>> =
            BTreeMap::new();
        for item in items {
            if let Some(symbol) = production_symbol(grammar, item.production, item.dot) {
                match symbol {
                    SymbolId::Terminal(terminal) => {
                        if let Some(&target) = graph.transitions[state_index].get(&symbol) {
                            let sources = cells
                                .entry(terminal)
                                .or_default()
                                .entry(Action::Shift(target))
                                .or_default();
                            if item.production < grammar.augmented_production() {
                                sources.insert(item.production);
                            }
                        }
                    }
                    SymbolId::Nonterminal(_) => {}
                }
            } else if item.production == grammar.augmented_production() {
                if item.lookahead == eof {
                    cells
                        .entry(eof)
                        .or_default()
                        .entry(Action::Accept)
                        .or_default();
                }
            } else {
                cells
                    .entry(item.lookahead)
                    .or_default()
                    .entry(Action::Reduce(item.production))
                    .or_default()
                    .insert(item.production);
            }
        }
        for (terminal, sources) in cells {
            match resolve_cell(grammar, state, terminal, sources) {
                Ok((cell, mut reports)) => {
                    let cell_index = state_index * terminal_count as usize + terminal as usize;
                    match cell {
                        ActionCell::Error => {}
                        ActionCell::Single(action) => {
                            action_codes[cell_index] = action.encode();
                        }
                        ActionCell::Conflict(actions) => {
                            action_codes[cell_index] = CONFLICT_ACTION_CODE;
                            conflict_cells.push(cell_index as u32);
                            conflict_actions.extend(actions);
                            conflict_offsets.push(conflict_actions.len() as u32);
                        }
                    }
                    conflicts.append(&mut reports);
                }
                Err(mut diagnostics) => errors.append(&mut diagnostics),
            }
        }
        for (symbol, target) in &graph.transitions[state_index] {
            if let SymbolId::Nonterminal(nonterminal) = symbol
                && (*nonterminal as usize) < grammar.nonterminals.len()
            {
                gotos[state_index * nonterminal_count as usize + *nonterminal as usize] = *target;
            }
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }

    let declared_glr_lhs: BTreeSet<NonterminalId> = grammar
        .productions
        .iter()
        .filter(|production| production.glr)
        .map(|production| production.lhs)
        .collect();
    let mut used_glr_lhs = BTreeSet::new();
    for conflict in &conflicts {
        if conflict.resolution == ConflictResolution::Glr {
            for production_id in &conflict.productions {
                if let Some(production) = grammar.production(*production_id)
                    && production.glr
                {
                    used_glr_lhs.insert(production.lhs);
                }
            }
        }
    }
    for lhs in declared_glr_lhs {
        if !used_glr_lhs.contains(&lhs) {
            let line = grammar
                .productions
                .iter()
                .find(|production| production.lhs == lhs)
                .map_or(0, |production| production.source_line);
            errors.push(GrammarDiagnostic {
                line,
                message: format!(
                    "obsolete glr declaration: rule '{}' resolved no conflict",
                    grammar.nonterminal_name(lhs)
                ),
            });
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }

    let production_count = grammar.productions.len() as u32;
    let production_rhs_len: Vec<u32> = grammar
        .productions
        .iter()
        .map(|production| production.rhs.len() as u32)
        .collect();
    let production_lhs: Vec<NonterminalId> = grammar
        .productions
        .iter()
        .map(|production| production.lhs)
        .collect();
    let mut contextual_offsets = Vec::with_capacity(grammar.terminal_fallbacks.len() + 1);
    let mut contextual_terminals = Vec::new();
    contextual_offsets.push(0);
    for fallbacks in &grammar.terminal_fallbacks {
        contextual_terminals.extend(fallbacks.iter().copied());
        contextual_offsets.push(contextual_terminals.len() as u32);
    }
    if contextual_terminals.is_empty() {
        contextual_offsets.clear();
    }
    let mut table = ParseTable {
        grammar_name: grammar.name.clone(),
        grammar_version: grammar.version,
        grammar_digest: grammar.grammar_digest,
        algorithm,
        terminal_count,
        nonterminal_count,
        state_count,
        production_count,
        production_rhs_len,
        production_lhs,
        action_codes,
        contextual_primary_mask: ParseTable::contextual_primary_mask(
            terminal_count,
            &grammar.terminal_fallbacks,
        ),
        contextual_offsets,
        contextual_terminals,
        conflict_cells,
        conflict_offsets,
        conflict_actions,
        gotos,
        conflicts,
        table_digest: 0,
    };
    let t4 = std::time::Instant::now();
    table.refresh_digest();
    let t5 = std::time::Instant::now();
    if dbg {
        eprintln!(
            "DBG cells={:?} digest={:?} conflicts={}",
            t4 - t3,
            t5 - t4,
            table.conflicts.len()
        );
    }
    Ok(table)
}

/// Count conflict reports by resolution (useful for E1 qualification tables).
#[must_use]
pub fn conflict_counts(table: &ParseTable) -> (usize, usize, usize) {
    let mut precedence = 0usize;
    let mut glr = 0usize;
    let mut unresolved = 0usize;
    for conflict in &table.conflicts {
        match conflict.resolution {
            ConflictResolution::Precedence => precedence += 1,
            ConflictResolution::Glr => glr += 1,
            ConflictResolution::Unresolved => unresolved += 1,
        }
    }
    (precedence, glr, unresolved)
}
