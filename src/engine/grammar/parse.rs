use super::*;
/// Parse declarative grammar text and validate its static structure.
///
/// Supported source syntax:
/// - `grammar NAME version N start nonterminal`
/// - `token UPPER_NAME`
/// - `precedence left|right|nonassoc TERM [TERM...]` (one line per level,
///   low to high)
/// - `contextual PRIMARY FALLBACK [FALLBACK...]` declares ordered parser-state
///   fallbacks when PRIMARY has no action in the current LR state
/// - `rule lhs [glr] : rhs | rhs ;` where `%empty` marks an empty alternative
///   and trailing `%prec TERM` overrides the production precedence.
pub fn parse_grammar(source: &str) -> Result<Grammar, Vec<GrammarDiagnostic>> {
    let mut diagnostics: Vec<GrammarDiagnostic> = Vec::new();
    let mut name: Option<String> = None;
    let mut version: Option<u32> = None;
    let mut start_name: Option<String> = None;
    let mut terminals: Vec<String> = Vec::new();
    let mut token_lines: Vec<usize> = Vec::new();
    let mut precedence_decl: Vec<(usize, Associativity, Vec<String>)> = Vec::new();
    let mut contextual_decl: Vec<(usize, Vec<String>)> = Vec::new();
    let mut raw_rules: Vec<(usize, String, bool, Vec<RawAlternative>)> = Vec::new();
    let mut pending_rule: Option<(usize, String, bool, String)> = None;

    for (line_index, raw_line) in source.lines().enumerate() {
        let line_no = line_index + 1;
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some((rule_line, lhs, glr, mut body)) = pending_rule.take() {
            body.push(' ');
            body.push_str(line);
            if let Some(end) = body.find(';') {
                let before = body[..end].trim().to_owned();
                let rest = body[end + 1..].trim();
                if !rest.is_empty() {
                    diagnostics.push(GrammarDiagnostic::new(
                        line_no,
                        format!("unexpected trailing text after rule ';': {rest}"),
                    ));
                }
                if let Some(alts) = parse_alternatives(&before, rule_line, &mut diagnostics) {
                    raw_rules.push((rule_line, lhs, glr, alts));
                }
            } else {
                pending_rule = Some((rule_line, lhs, glr, body));
            }
            continue;
        }
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("grammar") => {
                let Some(grammar_name) = parts.next() else {
                    diagnostics.push(GrammarDiagnostic::new(line_no, "missing grammar name"));
                    continue;
                };
                let Some(kw) = parts.next() else {
                    diagnostics.push(GrammarDiagnostic::new(line_no, "expected 'version'"));
                    continue;
                };
                if kw != "version" {
                    diagnostics.push(GrammarDiagnostic::new(line_no, "expected 'version N'"));
                    continue;
                }
                let Some(ver) = parts.next() else {
                    diagnostics.push(GrammarDiagnostic::new(line_no, "missing version number"));
                    continue;
                };
                let Ok(ver) = ver.parse::<u32>() else {
                    diagnostics.push(GrammarDiagnostic::new(line_no, "invalid version number"));
                    continue;
                };
                let Some(kw) = parts.next() else {
                    diagnostics.push(GrammarDiagnostic::new(line_no, "expected 'start'"));
                    continue;
                };
                if kw != "start" {
                    diagnostics.push(GrammarDiagnostic::new(line_no, "expected 'start NAME'"));
                    continue;
                }
                let Some(start) = parts.next() else {
                    diagnostics.push(GrammarDiagnostic::new(line_no, "missing start rule"));
                    continue;
                };
                if parts.next().is_some() {
                    diagnostics.push(GrammarDiagnostic::new(line_no, "unexpected trailing text"));
                    continue;
                }
                if name.is_some() {
                    diagnostics.push(GrammarDiagnostic::new(line_no, "duplicate grammar header"));
                    continue;
                }
                if !is_nonterminal(start) {
                    diagnostics.push(GrammarDiagnostic::new(
                        line_no,
                        format!("start symbol '{start}' must be lowercase"),
                    ));
                }
                name = Some(grammar_name.to_owned());
                version = Some(ver);
                start_name = Some(start.to_owned());
            }
            Some("token") => {
                let Some(token) = parts.next() else {
                    diagnostics.push(GrammarDiagnostic::new(line_no, "missing token name"));
                    continue;
                };
                if parts.next().is_some() {
                    diagnostics.push(GrammarDiagnostic::new(line_no, "unexpected trailing text"));
                    continue;
                }
                if !is_terminal(token) {
                    diagnostics.push(GrammarDiagnostic::new(
                        line_no,
                        format!("token '{token}' must be uppercase"),
                    ));
                    continue;
                }
                if terminals.iter().any(|existing| existing == token) {
                    diagnostics.push(GrammarDiagnostic::new(
                        line_no,
                        format!("duplicate token '{token}'"),
                    ));
                    continue;
                }
                terminals.push(token.to_owned());
                token_lines.push(line_no);
            }
            Some("precedence") => {
                let Some(assoc) = parts.next() else {
                    diagnostics.push(GrammarDiagnostic::new(line_no, "missing associativity"));
                    continue;
                };
                let associativity = match assoc {
                    "left" => Associativity::Left,
                    "right" => Associativity::Right,
                    "nonassoc" => Associativity::Nonassoc,
                    other => {
                        diagnostics.push(GrammarDiagnostic::new(
                            line_no,
                            format!("unknown associativity '{other}'"),
                        ));
                        continue;
                    }
                };
                let tokens: Vec<String> = parts.map(str::to_owned).collect();
                if tokens.is_empty() {
                    diagnostics.push(GrammarDiagnostic::new(
                        line_no,
                        "precedence declaration requires at least one terminal",
                    ));
                    continue;
                }
                precedence_decl.push((line_no, associativity, tokens));
            }
            Some("contextual") => {
                let names: Vec<String> = parts.map(str::to_owned).collect();
                if names.len() < 2 {
                    diagnostics.push(GrammarDiagnostic::new(
                        line_no,
                        "contextual declaration requires a primary and at least one fallback terminal",
                    ));
                    continue;
                }
                contextual_decl.push((line_no, names));
            }
            Some("rule") => {
                let Some(lhs) = parts.next() else {
                    diagnostics.push(GrammarDiagnostic::new(line_no, "missing rule lhs"));
                    continue;
                };
                if !is_nonterminal(lhs) {
                    diagnostics.push(GrammarDiagnostic::new(
                        line_no,
                        format!("nonterminal '{lhs}' must be lowercase"),
                    ));
                    continue;
                }
                let mut glr = false;
                let mut colon_seen = false;
                let mut body = String::new();
                for part in parts {
                    if part == ":" && !colon_seen {
                        colon_seen = true;
                        continue;
                    }
                    if colon_seen {
                        body.push(' ');
                        body.push_str(part);
                    } else if part == "glr" {
                        glr = true;
                    } else {
                        diagnostics.push(GrammarDiagnostic::new(
                            line_no,
                            format!("unexpected token '{part}' in rule header"),
                        ));
                    }
                }
                if !colon_seen {
                    diagnostics.push(GrammarDiagnostic::new(
                        line_no,
                        "expected ':' after rule lhs",
                    ));
                    continue;
                }
                if let Some(end) = body.find(';') {
                    let before = body[..end].trim().to_owned();
                    let rest = body[end + 1..].trim();
                    if !rest.is_empty() {
                        diagnostics.push(GrammarDiagnostic::new(
                            line_no,
                            format!("unexpected trailing text after rule ';': {rest}"),
                        ));
                    }
                    if let Some(alts) = parse_alternatives(&before, line_no, &mut diagnostics) {
                        raw_rules.push((line_no, lhs.to_owned(), glr, alts));
                    }
                } else {
                    pending_rule = Some((line_no, lhs.to_owned(), glr, body));
                }
            }
            Some(other) => diagnostics.push(GrammarDiagnostic::new(
                line_no,
                format!("unknown declaration '{other}'"),
            )),
            None => {}
        }
    }
    if let Some((rule_line, lhs, _, _)) = pending_rule {
        diagnostics.push(GrammarDiagnostic::new(
            rule_line,
            format!("unterminated rule for '{lhs}' (missing ';')"),
        ));
    }
    if name.is_none() {
        diagnostics.push(GrammarDiagnostic::new(
            0,
            "missing grammar header: expected 'grammar NAME version N start rule'",
        ));
    }
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }
    let name = name.unwrap_or_default();
    let version = version.unwrap_or(0);
    let start_name = start_name.unwrap_or_default();

    // Stable IDs: nonterminals sorted with start first, then remaining names
    // sorted lexicographically so unrelated rule additions do not renumber
    // other languages' generated artifacts.
    let mut nonterminal_names: BTreeSet<String> = BTreeSet::new();
    nonterminal_names.insert(start_name.clone());
    for (_, lhs, _, _) in &raw_rules {
        nonterminal_names.insert(lhs.clone());
    }
    let mut nonterminals: Vec<String> = vec![start_name.clone()];
    for name in &nonterminal_names {
        if name != &start_name {
            nonterminals.push(name.clone());
        }
    }
    let nonterminal_index: HashMap<String, NonterminalId> = nonterminals
        .iter()
        .enumerate()
        .map(|(id, name)| (name.clone(), id as NonterminalId))
        .collect();

    // Terminals are kept in source order (stable for the current grammar file).
    let terminal_index: HashMap<String, TerminalId> = terminals
        .iter()
        .enumerate()
        .map(|(id, name)| (name.clone(), id as TerminalId))
        .collect();

    let mut precedence: Vec<Option<Precedence>> = vec![None; terminals.len()];
    for (level_index, (line_no, associativity, tokens)) in precedence_decl.iter().enumerate() {
        let level = u16::try_from(level_index + 1).unwrap_or(u16::MAX);
        for token in tokens {
            let Some(&terminal) = terminal_index.get(token) else {
                diagnostics.push(GrammarDiagnostic::new(
                    *line_no,
                    format!("precedence references undeclared token '{token}'"),
                ));
                continue;
            };
            if let Some(existing) = precedence[terminal as usize] {
                diagnostics.push(GrammarDiagnostic::new(
                    *line_no,
                    format!(
                        "token '{token}' already has precedence level {}",
                        existing.level
                    ),
                ));
                continue;
            }
            precedence[terminal as usize] = Some(Precedence {
                level,
                associativity: *associativity,
            });
        }
    }

    let mut terminal_fallbacks: Vec<Vec<TerminalId>> = vec![Vec::new(); terminals.len()];
    for (line_no, names) in contextual_decl {
        let Some(&primary) = terminal_index.get(&names[0]) else {
            diagnostics.push(GrammarDiagnostic::new(
                line_no,
                format!("contextual primary terminal '{}' is undeclared", names[0]),
            ));
            continue;
        };
        for name in &names[1..] {
            let Some(&fallback) = terminal_index.get(name) else {
                diagnostics.push(GrammarDiagnostic::new(
                    line_no,
                    format!("contextual fallback terminal '{name}' is undeclared"),
                ));
                continue;
            };
            if fallback == primary || terminal_fallbacks[primary as usize].contains(&fallback) {
                diagnostics.push(GrammarDiagnostic::new(
                    line_no,
                    format!(
                        "contextual terminal '{name}' duplicates a terminal in the declaration"
                    ),
                ));
                continue;
            }
            terminal_fallbacks[primary as usize].push(fallback);
        }
    }

    let mut productions: Vec<Production> = Vec::new();
    for (line_no, lhs, glr, alternatives) in raw_rules {
        let Some(&lhs_id) = nonterminal_index.get(&lhs) else {
            diagnostics.push(GrammarDiagnostic::new(
                line_no,
                format!("unknown lhs '{lhs}'"),
            ));
            continue;
        };
        for alternative in alternatives {
            let mut rhs: Vec<SymbolId> = Vec::new();
            let mut precedence_override = None;
            for (index, symbol) in alternative.symbols.iter().enumerate() {
                if symbol == "%prec" {
                    if index + 2 != alternative.symbols.len() {
                        diagnostics.push(GrammarDiagnostic::new(
                            line_no,
                            "%prec must be followed by exactly one terminal at the end of an alternative",
                        ));
                        continue;
                    }
                    let prec_name = &alternative.symbols[index + 1];
                    match terminal_index.get(prec_name) {
                        Some(&terminal) => precedence_override = Some(terminal),
                        None => diagnostics.push(GrammarDiagnostic::new(
                            line_no,
                            format!("%prec references undeclared token '{prec_name}'"),
                        )),
                    }
                    break;
                }
                if symbol == "%empty" {
                    diagnostics.push(GrammarDiagnostic::new(
                        line_no,
                        "%empty must be the only symbol in an alternative",
                    ));
                    continue;
                }
                match symbol_to_id(symbol, &terminal_index, &nonterminal_index) {
                    Some(SymbolId::Terminal(id)) => rhs.push(SymbolId::Terminal(id)),
                    Some(SymbolId::Nonterminal(id)) => rhs.push(SymbolId::Nonterminal(id)),
                    None => diagnostics.push(GrammarDiagnostic::new(
                        line_no,
                        format!("undefined symbol '{symbol}'"),
                    )),
                }
            }
            let id = u32::try_from(productions.len()).expect("production count fits u32");
            productions.push(Production {
                id,
                lhs: lhs_id,
                rhs,
                precedence_override,
                glr,
                source_line: line_no,
            });
        }
    }

    if terminals.len() >= u16::MAX as usize {
        diagnostics.push(GrammarDiagnostic::new(
            0,
            "grammar has too many terminals for u16 ids",
        ));
    }
    if nonterminals.len() >= u16::MAX as usize {
        diagnostics.push(GrammarDiagnostic::new(
            0,
            "grammar has too many nonterminals for u16 ids",
        ));
    }
    if diagnostics.is_empty() {
        let dummy = Grammar {
            name: name.clone(),
            version,
            start: *nonterminal_index
                .get(&start_name)
                .expect("start nonterminal collected"),
            terminals: terminals.clone(),
            nonterminals: nonterminals.clone(),
            productions: productions.clone(),
            precedence: precedence.clone(),
            terminal_fallbacks: terminal_fallbacks.clone(),
            token_lines: token_lines.clone(),
            grammar_digest: 0,
        };
        validate_grammar_structure(&dummy, &mut diagnostics);
    }
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }

    let start = *nonterminal_index
        .get(&start_name)
        .expect("start nonterminal collected");
    let mut grammar = Grammar {
        name,
        version,
        start,
        terminals,
        nonterminals,
        productions,
        precedence,
        terminal_fallbacks,
        token_lines,
        grammar_digest: 0,
    };
    let digest = provenance_digest(grammar.canonical_text().as_bytes());
    grammar.grammar_digest = digest;
    Ok(grammar)
}

struct RawAlternative {
    symbols: Vec<String>,
}

fn parse_alternatives(
    body: &str,
    line_no: usize,
    diagnostics: &mut Vec<GrammarDiagnostic>,
) -> Option<Vec<RawAlternative>> {
    let mut alternatives = Vec::new();
    for raw_alt in body.split('|') {
        let tokens: Vec<String> = raw_alt
            .split_whitespace()
            .map(|token| token.to_owned())
            .collect();
        if tokens.is_empty() {
            diagnostics.push(GrammarDiagnostic::new(
                line_no,
                "empty alternative: use %empty explicitly",
            ));
            return None;
        }
        if tokens.iter().any(|token| token == "%empty") && tokens.len() != 1 {
            diagnostics.push(GrammarDiagnostic::new(
                line_no,
                "%empty must be the only symbol in an alternative",
            ));
            return None;
        }
        let symbols = if tokens.len() == 1 && tokens[0] == "%empty" {
            Vec::new()
        } else {
            for token in &tokens {
                if token != "%prec" && token != "%empty" && !is_symbol(token) {
                    diagnostics.push(GrammarDiagnostic::new(
                        line_no,
                        format!("invalid grammar symbol '{token}'"),
                    ));
                    return None;
                }
            }
            tokens
        };
        alternatives.push(RawAlternative { symbols });
    }
    Some(alternatives)
}

fn symbol_to_id(
    symbol: &str,
    terminals: &HashMap<String, TerminalId>,
    nonterminals: &HashMap<String, NonterminalId>,
) -> Option<SymbolId> {
    if is_terminal(symbol) {
        terminals.get(symbol).copied().map(SymbolId::Terminal)
    } else if is_nonterminal(symbol) {
        nonterminals.get(symbol).copied().map(SymbolId::Nonterminal)
    } else {
        None
    }
}

fn is_symbol(text: &str) -> bool {
    is_terminal(text) || is_nonterminal(text)
}

fn is_terminal(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

fn is_nonterminal(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}
