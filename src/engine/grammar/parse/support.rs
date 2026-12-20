use super::*;

pub(super) fn find_rule_end(body: &str) -> Option<usize> {
    let mut depth = 0i32;
    for (index, byte) in body.bytes().enumerate() {
        match byte {
            b'(' => depth += 1,
            b')' => depth -= 1,
            b';' if depth == 0 => return Some(index),
            _ => {}
        }
    }
    None
}

pub(super) struct RawAlternative {
    pub(super) symbols: Vec<String>,
    pub(super) annotation: Option<ProductionAnnotation>,
}

/// Production semantic-binding annotation carried by a grammar alternative.
/// It is metadata for code generation and never changes table construction.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ProductionAnnotation {
    Transparent,
    TransparentOr(String),
    Node {
        kind: String,
        /// `None` marks an unlabelled child (`0`/`_`).
        fields: Option<Vec<Option<String>>>,
    },
}

impl ProductionAnnotation {
    fn parse(token: &str, line_no: usize) -> Result<Self, String> {
        if token == "%transparent" {
            return Ok(Self::Transparent);
        }
        if let Some(inner) = token
            .strip_prefix("%transparent_or(")
            .and_then(|rest| rest.strip_suffix(')'))
        {
            if inner.is_empty() || !is_schema_name(inner) {
                return Err(format!(
                    "line {line_no}: invalid transparent_or annotation '{token}'"
                ));
            }
            return Ok(Self::TransparentOr(inner.to_owned()));
        }
        if let Some(inner) = token
            .strip_prefix("%node(")
            .and_then(|rest| rest.strip_suffix(')'))
        {
            let (kind, fields) = match inner.split_once(';') {
                Some((kind, fields)) => (kind, Some(fields)),
                None => (inner, None),
            };
            if kind.is_empty() || !is_schema_name(kind) {
                return Err(format!("line {line_no}: invalid node kind in '{token}'"));
            }
            let fields = match fields {
                None => None,
                Some(list) => {
                    if list.is_empty() {
                        Some(Vec::new())
                    } else {
                        let mut parsed = Vec::new();
                        for field in list.split(',') {
                            if field.is_empty() {
                                return Err(format!(
                                    "line {line_no}: empty field in annotation '{token}'"
                                ));
                            }
                            if field == "0" || field == "_" {
                                parsed.push(None);
                            } else if is_schema_name(field) {
                                parsed.push(Some(field.to_owned()));
                            } else {
                                return Err(format!(
                                    "line {line_no}: invalid field '{field}' in annotation '{token}'"
                                ));
                            }
                        }
                        Some(parsed)
                    }
                }
            };
            return Ok(Self::Node {
                kind: kind.to_owned(),
                fields,
            });
        }
        Err(format!(
            "line {line_no}: unknown production annotation '{token}'"
        ))
    }
}

fn is_annotation_token(token: &str) -> bool {
    token.starts_with("%node(")
        || token.starts_with("%transparent_or(")
        || token == "%transparent"
        || token.starts_with("%node")
        || token.starts_with("%transparent")
}

fn is_schema_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

pub(super) fn parse_alternatives(
    body: &str,
    line_no: usize,
    diagnostics: &mut Vec<GrammarDiagnostic>,
) -> Option<Vec<RawAlternative>> {
    let mut alternatives = Vec::new();
    for raw_alt in body.split('|') {
        let mut tokens: Vec<String> = raw_alt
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
        let mut annotation = None;
        tokens.retain(|token| {
            if annotation.is_none() && is_annotation_token(token) {
                match ProductionAnnotation::parse(token, line_no) {
                    Ok(parsed) => annotation = Some(parsed),
                    Err(message) => {
                        diagnostics.push(GrammarDiagnostic::new(line_no, message));
                    }
                }
                false
            } else {
                true
            }
        });
        if !diagnostics.is_empty() && annotation.is_none() && tokens.is_empty() {
            return None;
        }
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
        alternatives.push(RawAlternative {
            symbols,
            annotation,
        });
    }
    Some(alternatives)
}

pub(super) fn symbol_to_id(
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

pub(super) fn is_terminal(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_uppercase())
        && chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

pub(super) fn is_nonterminal(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}
