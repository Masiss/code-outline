//! Prefix parser-state checkpoints for generated CoreTree entries.
//!
//! A checkpoint captures the LR branch, semantic value stack, resource budget
//! and exact prefix evidence at a lookahead-free token boundary (the initial
//! state or immediately after a shift). Exact evidence is stored once per
//! entry parse as a shared immutable [`PrefixEvidence`] and referenced by every
//! checkpoint captured in that parse: source bytes are stored only for the
//! covered prefix, raw token metadata is packed (kind/flags/width varints;
//! spans derive from contiguous widths), and mapped syntax terminals are stored
//! as `u16` IDs. Resuming validates the exact prefix source, raw tokens, mapped
//! terminals and boundary, then prepares only the suffix tokens and continues
//! the LR parse with restored budget accounting. Source-prefix bytes and token
//! widths are translation invariant, so an entry shifted by an edit before its
//! start can resume when its own prefix is byte-identical.
//!
//! Checkpoints are only recorded for clean, single-branch deterministic
//! prefixes; ambiguous or recovering prefixes never produce one. Hash equality
//! is never used as proof.

#[path = "coretree_checkpoint_resume.rs"]
mod resume;

pub use resume::{CheckpointedEntryOutcome, parse_bound_entry_checkpointed};
pub(crate) use resume::{
    parse_bound_entry_checkpointed_fused, parse_bound_entry_checkpointed_trusted_suffix,
    parse_bound_entry_checkpointed_trusted_suffix_fused, parse_bound_entry_checkpointed_validated,
};

pub use super::coretree_checkpoint_types::EntryCheckpoint;
pub(super) use super::coretree_checkpoint_types::{
    CheckpointRecorder, TrustedEvidenceSource, decode_varint,
};
