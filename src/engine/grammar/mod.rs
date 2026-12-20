//! Dev-only declarative grammar infrastructure and E1 recognition backend
//! prototype (feature `grammar-dev`).
//!
//! This module is not compiled into the default outline or analysis builds.
//! It implements canonical grammar source parsing/validation, canonical LR(1)
//! and LALR(1) table construction, deterministic Rust table generation with
//! provenance digests, and a bounded LR/GLR runtime used to evaluate the E1
//! recognition-backend decision.

pub(crate) mod closure;
pub mod codegen;
pub(crate) mod e1_models;
pub(crate) mod e1_procedural;
pub mod generated_tables;
pub mod lr;
pub use runtime::package;
/// Archived research and qualification APIs kept for differential validation
/// and reproducible evidence. Not part of the canonical CoreTree path.
#[doc(hidden)]
pub mod research;
pub mod runtime;
pub(crate) mod runtime_token;
pub mod semantics;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

pub type TerminalId = u16;
pub type NonterminalId = u16;
pub type ProductionId = u32;
pub type StateId = u32;

/// Non-cryptographic, deterministic content digest used for provenance and
/// drift checking (FNV-1a 64-bit).
#[must_use]
pub fn provenance_digest(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Associativity {
    Left,
    Right,
    Nonassoc,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct Precedence {
    pub level: u16,
    pub associativity: Associativity,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum SymbolId {
    Terminal(TerminalId),
    Nonterminal(NonterminalId),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Production {
    pub id: ProductionId,
    pub lhs: NonterminalId,
    pub rhs: Vec<SymbolId>,
    pub precedence_override: Option<TerminalId>,
    pub glr: bool,
    pub source_line: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Grammar {
    pub name: String,
    pub version: u32,
    pub start: NonterminalId,
    pub terminals: Vec<String>,
    pub nonterminals: Vec<String>,
    pub productions: Vec<Production>,
    pub precedence: Vec<Option<Precedence>>,
    /// Ordered state-aware fallback terminals for a primary terminal emitted by
    /// a language lexer. Empty entries mean the terminal is fully contextual.
    pub terminal_fallbacks: Vec<Vec<TerminalId>>,
    pub token_lines: Vec<usize>,
    pub grammar_digest: u64,
}

/// Allocation-free provenance and terminal-order metadata emitted alongside
/// generated tables. Runtime artifact initialization only needs these facts,
/// not the full heap-allocated grammar IR used for code generation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GrammarMetadata<'a> {
    pub name: &'a str,
    pub version: u32,
    pub start: NonterminalId,
    pub production_count: usize,
    pub grammar_digest: u64,
    pub terminals: &'a [&'a str],
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GrammarDiagnostic {
    pub line: usize,
    pub message: String,
}

impl GrammarDiagnostic {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for GrammarDiagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line == 0 {
            write!(f, "{}", self.message)
        } else {
            write!(f, "line {}: {}", self.line, self.message)
        }
    }
}

impl Grammar {
    /// Environment terminal id used by the parser runtime for end-of-input.
    #[must_use]
    pub fn eof_terminal(&self) -> TerminalId {
        u16::try_from(self.terminals.len()).expect("terminal count fits in u16")
    }

    #[must_use]
    pub fn terminal_count_with_eof(&self) -> usize {
        self.terminals.len() + 1
    }

    #[must_use]
    pub fn nonterminal_count_with_augmented(&self) -> usize {
        self.nonterminals.len() + 1
    }

    /// Id of the synthetic `S' -> start` production.
    #[must_use]
    pub fn augmented_production(&self) -> ProductionId {
        u32::try_from(self.productions.len()).expect("production count fits in u32")
    }

    #[must_use]
    pub fn augmented_lhs(&self) -> NonterminalId {
        u16::try_from(self.nonterminals.len()).expect("nonterminal count fits in u16")
    }

    #[must_use]
    pub fn production_rhs_len(&self, production: ProductionId) -> u32 {
        if production == self.augmented_production() {
            1
        } else {
            u32::try_from(self.productions[production as usize].rhs.len())
                .expect("rhs length fits in u32")
        }
    }

    #[must_use]
    pub fn production_lhs(&self, production: ProductionId) -> NonterminalId {
        if production == self.augmented_production() {
            self.augmented_lhs()
        } else {
            self.productions[production as usize].lhs
        }
    }

    #[must_use]
    pub fn production(&self, production: ProductionId) -> Option<&Production> {
        self.productions.get(production as usize)
    }

    #[must_use]
    pub fn terminal_id(&self, name: &str) -> Option<TerminalId> {
        self.terminals
            .iter()
            .position(|candidate| candidate == name)
            .and_then(|id| TerminalId::try_from(id).ok())
    }

    #[must_use]
    pub fn nonterminal_id(&self, name: &str) -> Option<NonterminalId> {
        self.nonterminals
            .iter()
            .position(|candidate| candidate == name)
            .and_then(|id| NonterminalId::try_from(id).ok())
    }

    #[must_use]
    pub fn nonterminal_name(&self, id: NonterminalId) -> &str {
        self.nonterminals
            .get(id as usize)
            .map_or("<augmented>", String::as_str)
    }

    /// Canonical textual form used for provenance digests and drift checks.
    #[must_use]
    pub fn canonical_text(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "grammar {} version {} start {}\n",
            self.name,
            self.version,
            self.nonterminal_name(self.start)
        ));
        for (id, name) in self.terminals.iter().enumerate() {
            out.push_str(&format!("token {name}\n"));
            let _ = id;
        }
        for (id, prec) in self.precedence.iter().enumerate() {
            if let Some(prec) = prec {
                let assoc = match prec.associativity {
                    Associativity::Left => "left",
                    Associativity::Right => "right",
                    Associativity::Nonassoc => "nonassoc",
                };
                out.push_str(&format!(
                    "precedence {assoc} {} {}\n",
                    prec.level, self.terminals[id]
                ));
            }
        }
        for (primary, fallbacks) in self.terminal_fallbacks.iter().enumerate() {
            if fallbacks.is_empty() {
                continue;
            }
            out.push_str(&format!("contextual {}", self.terminals[primary]));
            for fallback in fallbacks {
                out.push_str(&format!(" {}", self.terminals[*fallback as usize]));
            }
            out.push('\n');
        }
        for production in &self.productions {
            out.push_str(&format!(
                "rule {} [{}] :",
                self.nonterminal_name(production.lhs),
                if production.glr { "glr" } else { "plain" }
            ));
            if production.rhs.is_empty() {
                out.push_str(" %empty");
            }
            for symbol in &production.rhs {
                match symbol {
                    SymbolId::Terminal(terminal) => {
                        out.push(' ');
                        out.push_str(&self.terminals[*terminal as usize]);
                    }
                    SymbolId::Nonterminal(nonterminal) => {
                        out.push(' ');
                        out.push_str(&self.nonterminals[*nonterminal as usize]);
                    }
                }
            }
            if let Some(prec) = production.precedence_override {
                out.push_str(&format!(" %prec {}", self.terminals[prec as usize]));
            }
            out.push_str(&format!(" ; # line {}\n", production.source_line));
        }
        out
    }
}

#[derive(Clone, Debug, Default)]
pub struct GrammarCoverage {
    pub exercised_productions: BTreeSet<ProductionId>,
    pub seen_terminals: BTreeSet<TerminalId>,
}

mod parse;
mod validate;
pub use parse::{ProductionAnnotation, parse_grammar, parse_grammar_annotated};
pub use validate::{
    collect_coverage, terminal_map, validate_coverage, validate_generated_table,
    validate_grammar_structure,
};

#[cfg(test)]
mod tests;
