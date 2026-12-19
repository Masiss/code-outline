//! Compact 32-bit predecoded LR kernel candidate.
//!
//! This is a distinct execution representation from the 64-bit kernel v0:
//! action cells are packed into `u32` (dense size equals the canonical action
//! matrix), constant-goto reductions encode their target inline, the state
//! stack is represented as committed ancestors in a fixed inline array plus
//! the current top state, and the lookahead terminal and current action cell
//! stay in registers across reductions. It is a grammar-dev qualification
//! candidate, not a frozen layout. Every logical action is still accounted and
//! mid-parse handoff uses the shared `LogicalParseState` contract.

use super::machine::{LogicalParseResult, parse_stateful_reference};
use super::{LrLimits, LrOutcome, RuntimeToken};
use crate::engine::grammar::lr::ParseTable;

pub(super) const KIND_ERROR: u32 = 0;
pub(super) const KIND_SHIFT: u32 = 1;
pub(super) const KIND_ACCEPT: u32 = 2;
pub(super) const KIND_CONFLICT: u32 = 3;
pub(super) const KIND_R0_CONST: u32 = 4;
pub(super) const KIND_R0_DYN: u32 = 5;
pub(super) const KIND_R1_CONST: u32 = 6;
pub(super) const KIND_R1_DYN: u32 = 7;
pub(super) const KIND_RN_CONST: u32 = 8;
pub(super) const KIND_RN_DYN: u32 = 9;

pub(super) const KIND_MASK: u32 = 0xF;
pub(super) const RHS_SHIFT: u32 = 4;
pub(super) const RHS_MASK: u32 = 0xF;
pub(super) const ARG_SHIFT: u32 = 8;
pub(super) const ARG_MASK: u32 = 0xFFF;
pub(super) const PROD_SHIFT: u32 = 20;
pub(super) const MAX_IDS: u32 = 1 << 12;
pub(super) const GOTO_NONE: u16 = u16::MAX;
const MAX_PRODUCTIONS: usize = MAX_IDS as usize;

const INLINE_STACK: usize = 512;

/// Compact derived execution tables for one `ParseTable`.
mod compact_tables;
#[path = "compact/fast.rs"]
mod fast;
#[path = "compact/recovery.rs"]
mod recovery;

pub use compact_tables::CompactTables;

/// Execute with the compact candidate. Unsupported/malformed tables fall back
/// to the shared reference executor (no optimized prefix is executed).
#[must_use]
pub fn parse_lr_compact(
    table: &ParseTable,
    compact: &CompactTables,
    tokens: &[RuntimeToken],
    eof_pos: u32,
    limits: LrLimits,
) -> LrOutcome {
    if !table.has_contextual_terminals()
        && let Some(outcome) = fast::parse_clean_fast(table, compact, tokens, eof_pos, limits)
    {
        return outcome;
    }
    match parse_stateful_reference(table, tokens, eof_pos, limits, None) {
        LogicalParseResult::Finished(outcome) => outcome,
        LogicalParseResult::Paused(_) => unreachable!("no pause requested"),
    }
}

#[path = "compact/handoff.rs"]
mod handoff;
pub use handoff::parse_lr_compact_with_reference_handoff_after;
