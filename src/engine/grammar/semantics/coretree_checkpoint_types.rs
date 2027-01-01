//! Shared checkpoint evidence types and recorder for generated CoreTree entries.

use super::coretree_input::BoundInputToken;
use super::coretree_types::Branch;
use crate::engine::budget::{CheckpointWork, ParseBudget, WorkCounters};
use crate::engine::grammar::TerminalId;
use crate::engine::grammar::lr::ParseTable;
use crate::engine::lex::LosslessToken;
use crate::engine::schema::LanguageSpec;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct EvidenceBoundary {
    pub(super) prefix_len: u32,
    pub(super) raw_evidence_bytes: u32,
    pub(super) raw_token_count: u32,
}

pub(super) struct PrefixEvidence {
    pub(super) grammar_name: String,
    pub(super) grammar_version: u32,
    pub(super) grammar_digest: u64,
    pub(super) table_digest: u64,
    pub(super) language_id: std::borrow::Cow<'static, str>,
    pub(super) grammar_schema_version: u32,
    pub(super) node_schema_version: u32,
    pub(super) frontend_contract_version: u32,
    pub(super) raw_start: u32,
    pub(super) input_tokens_reserved: u64,
    pub(super) source_prefix: Box<str>,
    pub(super) raw_tokens: Box<[u8]>,
    pub(super) terminals: Box<[TerminalId]>,
}

impl PrefixEvidence {
    #[allow(clippy::too_many_arguments)]
    fn build(
        table: &ParseTable,
        spec: &LanguageSpec,
        source: &str,
        input: &[BoundInputToken],
        terminals: &[(TerminalId, LosslessToken)],
        targets: &[usize],
    ) -> Option<(Arc<Self>, Vec<EvidenceBoundary>)> {
        let max_target = *targets.last()?;
        if max_target > terminals.len() {
            return None;
        }
        let raw_start = input.first().map_or(0, |item| item.token.span.start);
        let max_prefix_end = if max_target == 0 {
            raw_start
        } else {
            terminals.get(max_target - 1)?.1.span.end
        };
        if max_prefix_end < raw_start {
            return None;
        }
        let source_prefix: Box<str> = source
            .get(raw_start as usize..max_prefix_end as usize)?
            .into();
        let mut raw_tokens = Vec::new();
        let mut boundaries = vec![EvidenceBoundary::default(); targets.len()];
        let mut target_cursor = 0usize;
        while target_cursor < targets.len() && targets[target_cursor] == 0 {
            target_cursor += 1;
        }
        if max_prefix_end > raw_start {
            let mut offset = raw_start;
            let mut syntax_count = 0usize;
            let mut raw_count = 0usize;
            let mut reached = false;
            for item in input {
                let token = item.token;
                if token.span.start >= max_prefix_end {
                    break;
                }
                if token.span.start != offset || token.span.end > max_prefix_end {
                    return None;
                }
                encode_varint(u32::from(token.kind), &mut raw_tokens);
                encode_varint(u32::from(token.flags.0), &mut raw_tokens);
                encode_varint(token.width(), &mut raw_tokens);
                offset = token.span.end;
                raw_count += 1;
                if item.terminal.is_some() {
                    syntax_count += 1;
                    while target_cursor < targets.len() && targets[target_cursor] == syntax_count {
                        let prefix_len = offset.checked_sub(raw_start)?;
                        boundaries[target_cursor] = EvidenceBoundary {
                            prefix_len,
                            raw_evidence_bytes: u32::try_from(raw_tokens.len()).ok()?,
                            raw_token_count: u32::try_from(raw_count).ok()?,
                        };
                        target_cursor += 1;
                    }
                }
                if offset == max_prefix_end {
                    reached = true;
                    break;
                }
            }
            if !reached || offset != max_prefix_end {
                return None;
            }
        }
        if target_cursor != targets.len() {
            return None;
        }
        let terminal_ids: Box<[TerminalId]> =
            terminals[..max_target].iter().map(|(id, _)| *id).collect();
        let evidence = Arc::new(Self {
            grammar_name: table.grammar_name.clone(),
            grammar_version: table.grammar_version,
            grammar_digest: table.grammar_digest,
            table_digest: table.table_digest,
            language_id: spec.id.clone(),
            grammar_schema_version: spec.grammar_schema_version,
            node_schema_version: spec.node_schema_version,
            frontend_contract_version: spec.frontend_contract_version,
            raw_start,
            input_tokens_reserved: input.len() as u64,
            source_prefix,
            raw_tokens: raw_tokens.into_boxed_slice(),
            terminals: terminal_ids,
        });
        Some((evidence, boundaries))
    }

    /// Build shared prefix evidence from an already-validated full bound
    /// input slice (used by verified resume+record, where the prepared view
    /// owns only suffix terminals).
    pub(super) fn build_from_input(
        table: &ParseTable,
        spec: &LanguageSpec,
        source: &str,
        input: &[BoundInputToken],
        targets: &[usize],
    ) -> Option<(Arc<Self>, Vec<EvidenceBoundary>)> {
        let max_target = *targets.last()?;
        let raw_start = input.first()?.token.span.start;
        let mut raw_bytes = Vec::new();
        let mut boundaries = vec![EvidenceBoundary::default(); targets.len()];
        let mut target_cursor = 0usize;
        while target_cursor < targets.len() && targets[target_cursor] == 0 {
            target_cursor += 1;
        }
        let mut terminal_ids: Vec<TerminalId> = Vec::with_capacity(max_target);
        let mut offset = raw_start;
        let mut raw_count = 0usize;
        let mut reached = false;
        for item in input {
            let token = item.token;
            if token.span.start != offset {
                return None;
            }
            encode_varint(u32::from(token.kind), &mut raw_bytes);
            encode_varint(u32::from(token.flags.0), &mut raw_bytes);
            encode_varint(token.width(), &mut raw_bytes);
            offset = token.span.end;
            raw_count += 1;
            if let Some(terminal) = item.terminal {
                terminal_ids.push(terminal);
                let syntax_count = terminal_ids.len();
                while target_cursor < targets.len() && targets[target_cursor] == syntax_count {
                    boundaries[target_cursor] = EvidenceBoundary {
                        prefix_len: offset.checked_sub(raw_start)?,
                        raw_evidence_bytes: u32::try_from(raw_bytes.len()).ok()?,
                        raw_token_count: u32::try_from(raw_count).ok()?,
                    };
                    target_cursor += 1;
                }
                if syntax_count == max_target {
                    reached = true;
                    break;
                }
            }
        }
        if !reached || target_cursor != targets.len() {
            return None;
        }
        let source_prefix: Box<str> = source.get(raw_start as usize..offset as usize)?.into();
        let evidence = Arc::new(Self {
            grammar_name: table.grammar_name.clone(),
            grammar_version: table.grammar_version,
            grammar_digest: table.grammar_digest,
            table_digest: table.table_digest,
            language_id: spec.id.clone(),
            grammar_schema_version: spec.grammar_schema_version,
            node_schema_version: spec.node_schema_version,
            frontend_contract_version: spec.frontend_contract_version,
            raw_start,
            input_tokens_reserved: input.len() as u64,
            source_prefix,
            raw_tokens: raw_bytes.into_boxed_slice(),
            terminals: terminal_ids.into_boxed_slice(),
        });
        Some((evidence, boundaries))
    }

    /// Build shared prefix evidence for a trusted-suffix resume that records
    /// new checkpoints. The prefix terminal IDs come from the validated base
    /// checkpoint evidence; raw token metadata for the full item comes from
    /// the session's raw token slice and the already-mapped suffix input, so
    /// no full-item token remapping or allocation is required.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn build_trusted_suffix(
        table: &ParseTable,
        spec: &LanguageSpec,
        source: &str,
        raw_tokens: &[LosslessToken],
        suffix_input: &[BoundInputToken],
        prefix_token_index: usize,
        prefix_terminals: &[TerminalId],
        split: usize,
        targets: &[usize],
    ) -> Option<(Arc<Self>, Vec<EvidenceBoundary>)> {
        if prefix_terminals.len() != prefix_token_index {
            return None;
        }
        let max_target = *targets.last()?;
        if max_target <= prefix_token_index
            || split == 0
            || split > raw_tokens.len()
            || suffix_input.len() != raw_tokens.len() - split
        {
            return None;
        }
        let raw_start = raw_tokens.first()?.span.start;
        let mut raw_bytes = Vec::new();
        let mut boundaries = vec![EvidenceBoundary::default(); targets.len()];
        let mut target_cursor = 0usize;
        while target_cursor < targets.len() && targets[target_cursor] == 0 {
            target_cursor += 1;
        }
        let mut terminal_ids: Vec<TerminalId> = Vec::with_capacity(max_target);
        let mut offset = raw_start;
        let mut raw_count = 0usize;
        let mut syntax_count = 0usize;
        let mut reached = false;
        for (index, token) in raw_tokens.iter().enumerate() {
            if index == split && syntax_count != prefix_token_index {
                return None;
            }
            if token.span.start != offset {
                return None;
            }
            let terminal = if index < split {
                if token.is_trivia() {
                    None
                } else {
                    let id = *prefix_terminals.get(syntax_count)?;
                    Some(id)
                }
            } else {
                let bound = suffix_input.get(index - split)?;
                if bound.token != *token {
                    return None;
                }
                if token.is_trivia() {
                    if bound.terminal.is_some() {
                        return None;
                    }
                    None
                } else {
                    Some(bound.terminal?)
                }
            };
            encode_varint(u32::from(token.kind), &mut raw_bytes);
            encode_varint(u32::from(token.flags.0), &mut raw_bytes);
            encode_varint(token.width(), &mut raw_bytes);
            offset = token.span.end;
            raw_count += 1;
            if let Some(id) = terminal {
                terminal_ids.push(id);
                syntax_count += 1;
                while target_cursor < targets.len() && targets[target_cursor] == syntax_count {
                    boundaries[target_cursor] = EvidenceBoundary {
                        prefix_len: offset.checked_sub(raw_start)?,
                        raw_evidence_bytes: u32::try_from(raw_bytes.len()).ok()?,
                        raw_token_count: u32::try_from(raw_count).ok()?,
                    };
                    target_cursor += 1;
                }
                if syntax_count == max_target {
                    reached = true;
                    break;
                }
            }
        }
        if !reached || target_cursor != targets.len() {
            return None;
        }
        let source_prefix: Box<str> = source.get(raw_start as usize..offset as usize)?.into();
        let evidence = Arc::new(Self {
            grammar_name: table.grammar_name.clone(),
            grammar_version: table.grammar_version,
            grammar_digest: table.grammar_digest,
            table_digest: table.table_digest,
            language_id: spec.id.clone(),
            grammar_schema_version: spec.grammar_schema_version,
            node_schema_version: spec.node_schema_version,
            frontend_contract_version: spec.frontend_contract_version,
            raw_start,
            input_tokens_reserved: raw_tokens.len() as u64,
            source_prefix,
            raw_tokens: raw_bytes.into_boxed_slice(),
            terminals: terminal_ids.into_boxed_slice(),
        });
        Some((evidence, boundaries))
    }

    fn storage_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.grammar_name.capacity()
            + self.source_prefix.len()
            + self.raw_tokens.len()
            + self.terminals.len() * std::mem::size_of::<TerminalId>()
    }
}

#[derive(Clone)]
pub struct EntryCheckpoint {
    pub(super) evidence: Arc<PrefixEvidence>,
    pub(super) token_index: usize,
    pub(super) prefix_len: u32,
    pub(super) raw_evidence_bytes: u32,
    pub(super) raw_token_count: u32,
    pub(super) branch: Branch,
    pub(super) work: CheckpointWork,
}

impl EntryCheckpoint {
    /// Number of syntax tokens in the validated prefix.
    #[must_use]
    pub fn token_index(&self) -> usize {
        self.token_index
    }

    /// Number of raw input tokens covered by the checkpoint prefix, relative
    /// to the entry's first token.
    #[must_use]
    pub fn raw_token_count(&self) -> usize {
        self.raw_token_count as usize
    }

    /// Identity of the shared evidence allocation referenced by this
    /// checkpoint, used by session retention accounting to avoid double
    /// counting shared storage.
    #[must_use]
    pub fn shared_evidence_key(&self) -> usize {
        Arc::as_ptr(&self.evidence) as usize
    }

    /// Exclusive old-source byte offset covered by the consumed prefix.
    #[must_use]
    pub fn prefix_byte_end(&self) -> u32 {
        self.evidence.raw_start.saturating_add(self.prefix_len)
    }

    /// Length in bytes of the consumed prefix relative to the entry's first
    /// token. This is translation invariant across edits before the entry.
    #[must_use]
    pub fn prefix_length(&self) -> u32 {
        self.prefix_len
    }

    /// Exact source-prefix bytes retained logically for this checkpoint.
    #[must_use]
    pub fn prefix_source_bytes(&self) -> usize {
        self.prefix_len as usize
    }

    /// Packed raw-token evidence bytes consumed by this checkpoint prefix.
    #[must_use]
    pub fn prefix_raw_token_evidence_bytes(&self) -> usize {
        self.raw_evidence_bytes as usize
    }

    /// Mapped syntax-terminal evidence bytes for this checkpoint prefix.
    #[must_use]
    pub fn prefix_terminal_evidence_bytes(&self) -> usize {
        self.token_index * std::mem::size_of::<TerminalId>()
    }

    /// Logical exact prefix evidence bytes (source + packed raw tokens + mapped
    /// terminal IDs) for this checkpoint. Shared storage may be larger when a
    /// later checkpoint captured in the same parse also references it.
    #[must_use]
    pub fn prefix_evidence_bytes(&self) -> usize {
        self.prefix_source_bytes()
            + self.prefix_raw_token_evidence_bytes()
            + self.prefix_terminal_evidence_bytes()
    }

    /// Retained bytes of the shared immutable evidence allocation referenced by
    /// this checkpoint (one copy per entry parse, not per checkpoint).
    #[must_use]
    pub fn shared_evidence_storage_bytes(&self) -> usize {
        self.evidence.storage_bytes()
    }

    /// Fixed-size checkpoint struct footprint (excluding heap allocations).
    #[must_use]
    pub fn checkpoint_struct_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
    }

    /// Heap bytes held by the cloned branch state/value stack vectors. Fixed
    /// branch/budget fields are included in [`Self::checkpoint_struct_bytes`].
    #[must_use]
    pub fn branch_state_heap_bytes(&self) -> usize {
        self.branch.checkpoint_state_bytes()
    }

    /// Approximate uniquely retained bytes of shared `Arc<GreenNode>` semantic
    /// values referenced by this checkpoint's branch stack.
    #[must_use]
    pub fn branch_retained_node_bytes(&self) -> usize {
        self.branch.checkpoint_retained_node_bytes()
    }
}

pub(super) enum TrustedEvidenceSource<'a> {
    FullInput(&'a [BoundInputToken]),
    Suffix {
        raw_tokens: &'a [LosslessToken],
        suffix_input: &'a [BoundInputToken],
        prefix_token_index: usize,
        prefix_terminals: &'a [TerminalId],
        split: usize,
    },
}

pub(super) struct CheckpointRecorder<'a, 'b> {
    pub(super) baseline: WorkCounters,
    pub(super) targets: Vec<usize>,
    pub(super) next: usize,
    pub(super) disabled: bool,
    pub(super) evidence: Option<Arc<PrefixEvidence>>,
    pub(super) boundaries: Vec<EvidenceBoundary>,
    pub(super) trusted: Option<TrustedEvidenceSource<'b>>,
    pub(super) out: &'a mut Vec<EntryCheckpoint>,
}

impl<'a, 'b> CheckpointRecorder<'a, 'b> {
    pub(super) fn new(
        record_at: &[usize],
        max_terminals: usize,
        baseline: WorkCounters,
        out: &'a mut Vec<EntryCheckpoint>,
    ) -> Self {
        let mut targets: Vec<usize> = record_at
            .iter()
            .copied()
            .filter(|&index| index <= max_terminals)
            .collect();
        targets.sort_unstable();
        targets.dedup();
        Self {
            baseline,
            targets,
            next: 0,
            disabled: false,
            evidence: None,
            boundaries: Vec::new(),
            trusted: None,
            out,
        }
    }

    pub(super) fn with_trusted(mut self, trusted: TrustedEvidenceSource<'b>) -> Self {
        self.trusted = Some(trusted);
        self
    }

    pub(super) fn is_empty(&self) -> bool {
        self.targets.is_empty()
    }

    pub(super) fn wants(&self, token_index: usize) -> bool {
        !self.disabled && self.targets.get(self.next) == Some(&token_index)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn record(
        &mut self,
        table: &ParseTable,
        spec: &LanguageSpec,
        source: &str,
        input: Option<&[BoundInputToken]>,
        terminals: &[(TerminalId, LosslessToken)],
        budget: &ParseBudget,
        branch: &Branch,
        peak_depth: u32,
    ) {
        let Some(&target) = self.targets.get(self.next) else {
            return;
        };
        if self.evidence.is_none() {
            let built = if let Some(trusted) = self.trusted.as_ref() {
                match trusted {
                    TrustedEvidenceSource::FullInput(input) => {
                        PrefixEvidence::build_from_input(table, spec, source, input, &self.targets)
                    }
                    TrustedEvidenceSource::Suffix {
                        raw_tokens,
                        suffix_input,
                        prefix_token_index,
                        prefix_terminals,
                        split,
                    } => PrefixEvidence::build_trusted_suffix(
                        table,
                        spec,
                        source,
                        raw_tokens,
                        suffix_input,
                        *prefix_token_index,
                        prefix_terminals,
                        *split,
                        &self.targets,
                    ),
                }
            } else {
                let Some(input) = input else {
                    self.disabled = true;
                    return;
                };
                PrefixEvidence::build(table, spec, source, input, terminals, &self.targets)
            };
            let Some((evidence, boundaries)) = built else {
                // Checkpoint recording is optional; non-contiguous or
                // non-covering inputs fail closed by recording nothing.
                self.disabled = true;
                return;
            };
            self.evidence = Some(evidence);
            self.boundaries = boundaries;
        }
        let Some(evidence) = self.evidence.as_ref() else {
            return;
        };
        let Some(boundary) = self.boundaries.get(self.next).copied() else {
            self.disabled = true;
            return;
        };
        let mut saved_branch = branch.clone();
        saved_branch.shift_boundary = true;
        self.out.push(EntryCheckpoint {
            evidence: Arc::clone(evidence),
            token_index: target,
            prefix_len: boundary.prefix_len,
            raw_evidence_bytes: boundary.raw_evidence_bytes,
            raw_token_count: boundary.raw_token_count,
            branch: saved_branch,
            work: budget.checkpoint_work_since(&self.baseline, peak_depth),
        });
        self.next += 1;
    }
}
pub(super) fn encode_varint(mut value: u32, out: &mut Vec<u8>) {
    loop {
        let mut byte = (value & 0x7f) as u8;
        value >>= 7;
        if value != 0 {
            byte |= 0x80;
        }
        out.push(byte);
        if value == 0 {
            break;
        }
    }
}

pub(super) fn decode_varint(bytes: &[u8], cursor: &mut usize) -> Option<u32> {
    let mut value = 0u32;
    let mut shift = 0u32;
    loop {
        let byte = *bytes.get(*cursor)?;
        *cursor += 1;
        if shift >= 32 {
            return None;
        }
        let low = u32::from(byte & 0x7f);
        if low > (u32::MAX >> shift) {
            return None;
        }
        value |= low << shift;
        if byte & 0x80 == 0 {
            return Some(value);
        }
        shift += 7;
    }
}
