//! Dense runtime table manifest generated offline by `grammar_codegen`.

use super::super::lr::{ParseTable, TableAlgorithm};
use super::super::{NonterminalId, StateId, TerminalId};
use std::fmt::Write;

/// Const dense runtime table manifest emitted offline by `grammar_codegen`.
/// Generated frontends construct `ParseTable` directly from these slices,
/// removing compact-to-dense reconstruction and conflict decoding from
/// process startup.
#[derive(Clone, Copy, Debug)]
pub struct GeneratedDenseTableData<'a> {
    pub algorithm: &'a str,
    pub grammar_name: &'a str,
    pub grammar_version: u32,
    pub grammar_digest: u64,
    pub table_digest: u64,
    pub terminal_count: u16,
    pub nonterminal_count: u16,
    pub state_count: StateId,
    pub production_count: u32,
    pub production_rhs_len: &'a [u32],
    pub production_lhs: &'a [NonterminalId],
    pub action_codes: &'a [i32],
    pub contextual_offsets: &'a [u32],
    pub contextual_terminals: &'a [TerminalId],
    pub contextual_primary_mask: &'a [u64],
    pub conflict_cells: &'a [u32],
    pub conflict_offsets: &'a [u32],
    pub conflict_action_codes: &'a [i32],
    pub gotos: &'a [StateId],
}

impl GeneratedDenseTableData<'_> {
    #[must_use]
    pub fn to_parse_table(&self) -> ParseTable {
        let algorithm = match self.algorithm {
            "canonical_lr1" => TableAlgorithm::CanonicalLr1,
            _ => TableAlgorithm::Lalr1,
        };
        let mut conflict_actions = Vec::with_capacity(self.conflict_action_codes.len());
        for &code in self.conflict_action_codes {
            conflict_actions.push(
                crate::engine::grammar::lr::Action::decode(code)
                    .expect("generated dense conflict action must decode"),
            );
        }
        ParseTable {
            grammar_name: self.grammar_name.to_owned(),
            grammar_version: self.grammar_version,
            grammar_digest: self.grammar_digest,
            algorithm,
            terminal_count: self.terminal_count,
            nonterminal_count: self.nonterminal_count,
            state_count: self.state_count,
            production_count: self.production_count,
            production_rhs_len: self.production_rhs_len.to_vec(),
            production_lhs: self.production_lhs.to_vec(),
            action_codes: self.action_codes.to_vec(),
            contextual_primary_mask: self.contextual_primary_mask.to_vec(),
            contextual_offsets: self.contextual_offsets.to_vec(),
            contextual_terminals: self.contextual_terminals.to_vec(),
            conflict_cells: self.conflict_cells.to_vec(),
            conflict_offsets: self.conflict_offsets.to_vec(),
            conflict_actions,
            gotos: self.gotos.to_vec(),
            conflicts: Vec::new(),
            table_digest: self.table_digest,
        }
    }
}

pub(super) fn push_dense_slice<T: std::fmt::Display>(
    out: &mut String,
    name: &str,
    ty: &str,
    values: &[T],
) {
    out.push_str("    #[rustfmt::skip]\n");
    let _ = writeln!(out, "    pub const {name}: &[{ty}] = &[");
    const LINE_WIDTH: usize = 99;
    const INDENT: &str = "        ";
    let mut line = String::from(INDENT);
    for value in values {
        let rendered = value.to_string();
        let separator = if line.len() == INDENT.len() { 0 } else { 2 };
        if line.len() + separator + rendered.len() + 1 > LINE_WIDTH && line.len() > INDENT.len() {
            line.push(',');
            line.push('\n');
            out.push_str(&line);
            line.clear();
            line.push_str(INDENT);
        } else if separator > 0 {
            line.push_str(", ");
        }
        line.push_str(&rendered);
    }
    if line.len() > INDENT.len() {
        line.push(',');
        line.push('\n');
        out.push_str(&line);
    }
    out.push_str("    ];\n");
}

pub(super) fn emit_dense_manifest(out: &mut String, table: &ParseTable) {
    let conflict_codes: Vec<i32> = table
        .conflict_actions
        .iter()
        .map(|action| action.encode())
        .collect();
    push_dense_slice(
        out,
        "DENSE_PRODUCTION_RHS_LEN",
        "u32",
        &table.production_rhs_len,
    );
    push_dense_slice(out, "DENSE_PRODUCTION_LHS", "u16", &table.production_lhs);
    push_dense_slice(out, "DENSE_ACTION_CODES", "i32", &table.action_codes);
    push_dense_slice(
        out,
        "DENSE_CONTEXTUAL_OFFSETS",
        "u32",
        &table.contextual_offsets,
    );
    push_dense_slice(
        out,
        "DENSE_CONTEXTUAL_TERMINALS",
        "u16",
        &table.contextual_terminals,
    );
    push_dense_slice(
        out,
        "DENSE_CONTEXTUAL_PRIMARY_MASK",
        "u64",
        &table.contextual_primary_mask,
    );
    push_dense_slice(out, "DENSE_CONFLICT_CELLS", "u32", &table.conflict_cells);
    push_dense_slice(
        out,
        "DENSE_CONFLICT_OFFSETS",
        "u32",
        &table.conflict_offsets,
    );
    push_dense_slice(out, "DENSE_CONFLICT_ACTION_CODES", "i32", &conflict_codes);
    push_dense_slice(out, "DENSE_GOTOS", "u32", &table.gotos);
    out.push_str(
        "    pub const DENSE: GeneratedDenseTableData<'static> = GeneratedDenseTableData {\n",
    );
    let _ = writeln!(out, "        algorithm: \"{}\",", table.algorithm.name());
    let _ = writeln!(out, "        grammar_name: \"{}\",", table.grammar_name);
    let _ = writeln!(out, "        grammar_version: {},", table.grammar_version);
    let _ = writeln!(out, "        grammar_digest: {},", table.grammar_digest);
    let _ = writeln!(out, "        table_digest: {},", table.table_digest);
    let _ = writeln!(out, "        terminal_count: {},", table.terminal_count);
    let _ = writeln!(
        out,
        "        nonterminal_count: {},",
        table.nonterminal_count
    );
    let _ = writeln!(out, "        state_count: {},", table.state_count);
    let _ = writeln!(out, "        production_count: {},", table.production_count);
    for (field, constant) in [
        ("production_rhs_len", "DENSE_PRODUCTION_RHS_LEN"),
        ("production_lhs", "DENSE_PRODUCTION_LHS"),
        ("action_codes", "DENSE_ACTION_CODES"),
        ("contextual_offsets", "DENSE_CONTEXTUAL_OFFSETS"),
        ("contextual_terminals", "DENSE_CONTEXTUAL_TERMINALS"),
        ("contextual_primary_mask", "DENSE_CONTEXTUAL_PRIMARY_MASK"),
        ("conflict_cells", "DENSE_CONFLICT_CELLS"),
        ("conflict_offsets", "DENSE_CONFLICT_OFFSETS"),
        ("conflict_action_codes", "DENSE_CONFLICT_ACTION_CODES"),
        ("gotos", "DENSE_GOTOS"),
    ] {
        let _ = writeln!(out, "        {field}: {constant},");
    }
    out.push_str("    };\n");
}
