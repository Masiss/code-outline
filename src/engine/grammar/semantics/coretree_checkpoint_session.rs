//! Session-native generated parser state backed by exact prefix checkpoints.
//! Retention is explicitly bounded per session.

use super::coretree_binding::{GrammarSchemaBinding, ValidatedEntry};
use super::coretree_checkpoint::{
    EntryCheckpoint, parse_bound_entry_checkpointed_fused,
    parse_bound_entry_checkpointed_trusted_suffix,
    parse_bound_entry_checkpointed_trusted_suffix_fused, parse_bound_entry_checkpointed_validated,
};
use super::coretree_checkpoint_memory::NodeMemoryScratch;
use super::coretree_parser::{
    BoundAmbiguityResolver, BoundEntryOutcome, BoundInputToken, recover_unmapped_entry,
};
use crate::engine::budget::ParseBudget;
use crate::engine::frontend::{ItemParse, ParsePlan};
use crate::engine::grammar::lr::ParseTable;
use crate::engine::grammar::runtime::compact_fused::FusedSemanticTables;
use crate::engine::lex::LosslessToken;
use crate::engine::lex_incremental::ReusedTokenSegment;
use crate::engine::reuse::ReuseCandidates;
use crate::engine::schema::LanguageSpec;
use crate::engine::session_state::{SessionParseState, SessionParseStats};
use crate::engine::source::Edit;
use std::collections::HashMap;
use std::sync::Arc;

/// Record checkpoints only for entries with at least this many syntax tokens.
pub const MIN_CHECKPOINT_TERMINALS: usize = 32;
/// Aim for roughly one checkpoint per this many syntax tokens, capped below.
pub const CHECKPOINT_TOKEN_STRIDE: usize = 32;
/// Maximum checkpoints recorded for one fresh entry parse.
pub const MAX_CHECKPOINTS_PER_ENTRY: usize = 8;
/// Default bounded checkpoint retention budget per session.
pub const DEFAULT_SESSION_CHECKPOINT_BYTES: usize = 512 * 1024;

/// Frontend-provided adapter for one generated grammar/binding/schema.
pub trait GeneratedEntryAdapter: Send + Sync {
    fn table(&self) -> &ParseTable;
    fn fused_tables(&self) -> Option<&FusedSemanticTables> {
        None
    }
    fn binding(&self) -> &GrammarSchemaBinding;
    /// True only when `table`/`binding`/`spec` are immutable artifacts whose
    /// compatibility was validated when built. External adapters default to
    /// `false` so session boundaries still perform validation.
    fn artifacts_already_validated(&self) -> bool {
        false
    }
    fn spec(&self) -> &'static LanguageSpec;
    /// Raw token index ending the top-level item starting at non-trivia `start`.
    fn raw_item_end(&self, source: &str, tokens: &[LosslessToken], start: usize) -> usize;
    /// Map an item raw-token slice 1:1 to bound input tokens. The slice contains
    /// every raw token from the item start through its item end.
    #[allow(clippy::result_unit_err)]
    fn map_tokens(
        &self,
        source: &str,
        tokens: &[LosslessToken],
    ) -> Result<Vec<BoundInputToken>, ()>;

    /// Optional deterministic GLR ambiguity resolver used by both fresh and
    /// resumed item parses. Session behavior must match stateless frontend
    /// parsing policies (for example Go pointer-conversion preference).
    fn ambiguity_resolver(&self) -> Option<&'static dyn BoundAmbiguityResolver> {
        None
    }

    /// Optional item-finalization hook (for example generated wrapper
    /// flattening and projection-plan cuts). Runs on fresh, resumed, and
    /// recovered outcomes so session trees match stateless parses.
    fn finalize_item(
        &self,
        _plan: ParsePlan,
        outcome: BoundEntryOutcome,
    ) -> Result<BoundEntryOutcome, &'static str> {
        Ok(outcome)
    }

    /// Raw-token-aware finalization for recovery hooks that depend on the
    /// failed item's header text (for example Go function vs method kind).
    /// Shared by fresh and resumed session item parsing so session trees match
    /// stateless frontend parsing.
    fn finalize_item_with_raw(
        &self,
        plan: ParsePlan,
        _source: &str,
        _raw: &[LosslessToken],
        _budget: &mut ParseBudget,
        outcome: BoundEntryOutcome,
    ) -> Result<BoundEntryOutcome, &'static str> {
        self.finalize_item(plan, outcome)
    }

    /// Optional stateless plan-specific item parse (for example selective
    /// projection cuts). Returning Some bypasses checkpoint paths for that
    /// plan; FullSyntax keeps the session-native checkpoint path.
    fn parse_item_plan(
        &self,
        _plan: ParsePlan,
        _source: &str,
        _tokens: &[LosslessToken],
        _start: usize,
        _budget: &mut ParseBudget,
    ) -> Result<Option<ItemParse>, &'static str> {
        Ok(None)
    }
}

struct StoredCheckpoint {
    cp: EntryCheckpoint,
    token_start: usize,
    token_end: usize,
    prefix_start_byte: u32,
    last_touch: u64,
}

/// Bounded collection of validated prefix checkpoints owned by a session.
pub struct GeneratedEntrySessionState {
    adapter: Arc<dyn GeneratedEntryAdapter>,
    checkpoints: Vec<StoredCheckpoint>,
    stats: SessionParseStats,
    max_retained_bytes: usize,
    next_touch: u64,
    node_scratch: NodeMemoryScratch,
}

impl GeneratedEntrySessionState {
    #[must_use]
    pub fn new(adapter: Arc<dyn GeneratedEntryAdapter>) -> Self {
        Self::with_retention_limit(adapter, DEFAULT_SESSION_CHECKPOINT_BYTES)
    }

    #[must_use]
    pub fn with_retention_limit(
        adapter: Arc<dyn GeneratedEntryAdapter>,
        max_retained_bytes: usize,
    ) -> Self {
        Self {
            adapter,
            checkpoints: Vec::new(),
            stats: SessionParseStats::default(),
            max_retained_bytes,
            next_touch: 1,
            node_scratch: NodeMemoryScratch::new(),
        }
    }

    #[must_use]
    pub fn max_retained_bytes(&self) -> usize {
        self.max_retained_bytes
    }

    fn retained_bytes(&mut self) -> usize {
        let mut total = 0usize;
        self.node_scratch.reset();
        for stored in &self.checkpoints {
            total = total
                .saturating_add(stored.cp.checkpoint_struct_bytes())
                .saturating_add(stored.cp.branch_state_heap_bytes());
            total = total.saturating_add(stored.cp.branch.accumulate_retained_node_bytes(
                &mut self.node_scratch.seen,
                &mut self.node_scratch.stack,
            ));
            let evidence_key = stored.cp.shared_evidence_key();
            if !self.node_scratch.evidence_seen.contains(&evidence_key) {
                self.node_scratch.evidence_seen.push(evidence_key);
                total = total.saturating_add(stored.cp.shared_evidence_storage_bytes());
            }
        }
        total
    }

    fn refresh_stats(&mut self) {
        let retained = self.retained_bytes();
        self.stats.checkpoint_count = self.checkpoints.len();
        self.stats.retained_bytes = retained;
        self.stats.peak_retained_bytes = self.stats.peak_retained_bytes.max(retained);
    }

    fn enforce_retention(&mut self) {
        loop {
            let current = self.retained_bytes();
            if current <= self.max_retained_bytes || self.checkpoints.is_empty() {
                break;
            }
            let mut group_touch: HashMap<usize, u64> = HashMap::new();
            for stored in &self.checkpoints {
                let key = stored.cp.shared_evidence_key();
                let touch = group_touch.entry(key).or_insert(stored.last_touch);
                *touch = (*touch).max(stored.last_touch);
            }
            let Some(oldest_key) = group_touch
                .into_iter()
                .min_by_key(|&(_, touch)| touch)
                .map(|(key, _)| key)
            else {
                break;
            };
            let before = self.checkpoints.len();
            self.checkpoints
                .retain(|stored| stored.cp.shared_evidence_key() != oldest_key);
            let dropped = before.saturating_sub(self.checkpoints.len());
            self.stats.checkpoint_invalidations = self
                .stats
                .checkpoint_invalidations
                .saturating_add(dropped as u64);
        }
        self.refresh_stats();
    }

    fn best_checkpoint_index(
        &self,
        start: usize,
        raw: &[LosslessToken],
        source: &str,
    ) -> Option<usize> {
        let first_span_start = raw.first()?.span.start;
        let mut best: Option<(usize, usize, usize)> = None;
        for (index, stored) in self.checkpoints.iter().enumerate() {
            let cp = &stored.cp;
            if stored.token_start != start || stored.prefix_start_byte != first_span_start {
                continue;
            }
            let Some(relative_end) = stored.token_end.checked_sub(start) else {
                continue;
            };
            if relative_end == 0 || relative_end > raw.len() || relative_end != cp.raw_token_count()
            {
                continue;
            }
            let prefix_len = cp.prefix_length();
            let Some(expected_end) = stored.prefix_start_byte.checked_add(prefix_len) else {
                continue;
            };
            if prefix_len == 0
                || raw[relative_end - 1].span.end != expected_end
                || source
                    .get(stored.prefix_start_byte as usize..expected_end as usize)
                    .is_none()
            {
                continue;
            }
            let index_key = cp.token_index();
            let prefix_key = cp.prefix_length() as usize;
            if best.is_none_or(|(best_index, _, best_len)| {
                index_key > best_index || (index_key == best_index && prefix_key > best_len)
            }) {
                best = Some((index_key, index, prefix_key));
            }
        }
        best.map(|(_, index, _)| index)
    }

    fn checkpoint_targets(terminal_count: usize) -> Vec<usize> {
        if terminal_count < MIN_CHECKPOINT_TERMINALS {
            return Vec::new();
        }
        let count = (terminal_count / CHECKPOINT_TOKEN_STRIDE).clamp(1, MAX_CHECKPOINTS_PER_ENTRY);
        let mut targets = Vec::with_capacity(count);
        for index in 1..=count {
            let target = terminal_count.saturating_mul(index) / (count + 1);
            if target > 0 && target < terminal_count && targets.last().copied() != Some(target) {
                targets.push(target);
            }
        }
        targets
    }

    fn store_checkpoints(
        &mut self,
        checkpoints: Vec<EntryCheckpoint>,
        start: usize,
        first_span_start: u32,
    ) {
        if !checkpoints.is_empty() {
            let touch = self.next_touch;
            self.next_touch = self.next_touch.saturating_add(1);
            let recorded = checkpoints.len() as u64;
            for cp in checkpoints {
                let token_end = start.saturating_add(cp.raw_token_count());
                let prefix_len = cp.prefix_length();
                let Some(prefix_start_byte) = cp.prefix_byte_end().checked_sub(prefix_len) else {
                    continue;
                };
                if prefix_start_byte != first_span_start || token_end == start {
                    continue;
                }
                self.checkpoints.push(StoredCheckpoint {
                    cp,
                    token_start: start,
                    token_end,
                    prefix_start_byte,
                    last_touch: touch,
                });
            }
            self.stats.checkpoints_recorded =
                self.stats.checkpoints_recorded.saturating_add(recorded);
        }
        self.enforce_retention();
    }

    fn discard_item_checkpoints(&mut self, start: usize) {
        let before = self.checkpoints.len();
        self.checkpoints
            .retain(|stored| stored.token_start != start);
        let dropped = before.saturating_sub(self.checkpoints.len());
        self.stats.checkpoint_invalidations = self
            .stats
            .checkpoint_invalidations
            .saturating_add(dropped as u64);
    }

    fn item_parse(outcome: BoundEntryOutcome, next_token: usize) -> ItemParse {
        ItemParse {
            node: outcome.node,
            next_token,
            diagnostics: outcome.diagnostics,
            ambiguity_forests: outcome.ambiguity.into_iter().collect(),
            status: outcome.status,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn recover_item(
        &self,
        plan: ParsePlan,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        end: usize,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        let input: Vec<BoundInputToken> = tokens[start..end]
            .iter()
            .copied()
            .map(|token| BoundInputToken {
                terminal: None,
                token,
            })
            .collect();
        let outcome =
            recover_unmapped_entry(self.adapter.binding(), self.adapter.spec(), &input, budget)?;
        let outcome = self.adapter.finalize_item_with_raw(
            plan,
            source,
            &tokens[start..end],
            budget,
            outcome,
        )?;
        Ok(Self::item_parse(outcome, end))
    }
}

impl SessionParseState for GeneratedEntrySessionState {
    fn parse_top_item(
        &mut self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
        _reuse: &mut ReuseCandidates,
    ) -> Result<ItemParse, &'static str> {
        self.stats.items_parsed = self.stats.items_parsed.saturating_add(1);
        if plan != ParsePlan::FullSyntax
            && let Some(item) = self
                .adapter
                .parse_item_plan(plan, source, tokens, start, budget)?
        {
            return Ok(item);
        }
        let adapter = Arc::clone(&self.adapter);
        let resolver = adapter.ambiguity_resolver();
        let validated = if adapter.artifacts_already_validated() {
            ValidatedEntry::trusted(adapter.table(), adapter.binding(), adapter.spec())
        } else {
            ValidatedEntry::validate(adapter.table(), adapter.binding(), adapter.spec())?
        };
        let raw_end = self
            .adapter
            .raw_item_end(source, tokens, start)
            .clamp(start.saturating_add(1), tokens.len());
        let raw = &tokens[start..raw_end];
        if let Some(index) = self.best_checkpoint_index(start, raw, source) {
            let stored = self.checkpoints.swap_remove(index);
            let split = stored.token_end - start;
            if let Ok(suffix) = adapter.map_tokens(source, &raw[split..])
                && suffix.len() == raw.len() - split
            {
                let suffix_terminals = suffix.iter().filter(|item| item.terminal.is_some()).count();
                let total_terminals = stored.cp.token_index().saturating_add(suffix_terminals);
                let targets: Vec<usize> = Self::checkpoint_targets(total_terminals)
                    .into_iter()
                    .filter(|&target| target > stored.cp.token_index())
                    .collect();
                let resumed = if let Some(fused) = adapter.fused_tables() {
                    parse_bound_entry_checkpointed_trusted_suffix_fused(
                        validated, source, raw, &suffix, budget, &stored.cp, &targets, fused,
                        resolver,
                    )
                } else {
                    parse_bound_entry_checkpointed_trusted_suffix(
                        validated, source, raw, &suffix, budget, &stored.cp, &targets, resolver,
                    )
                };
                match resumed {
                    Ok(result) => {
                        let touch = self.next_touch;
                        self.next_touch = self.next_touch.saturating_add(1);
                        let mut kept = stored;
                        kept.last_touch = touch;
                        self.stats.raw_tokens_reused =
                            self.stats.raw_tokens_reused.saturating_add(split as u64);
                        self.stats.source_bytes_reused = self
                            .stats
                            .source_bytes_reused
                            .saturating_add(kept.cp.prefix_length() as u64);
                        self.checkpoints.push(kept);
                        self.stats.checkpoint_resumes =
                            self.stats.checkpoint_resumes.saturating_add(1);
                        self.stats.prefix_tokens_reused = self
                            .stats
                            .prefix_tokens_reused
                            .saturating_add(result.prefix_tokens_reused as u64);
                        self.stats.resumed_actions = self
                            .stats
                            .resumed_actions
                            .saturating_add(result.actions_executed);
                        let new_checkpoints = result.checkpoints;
                        let outcome = adapter.finalize_item_with_raw(
                            plan,
                            source,
                            raw,
                            budget,
                            result.outcome,
                        )?;
                        let item = Self::item_parse(outcome, raw_end);
                        let first_span_start = raw
                            .first()
                            .map_or(raw[split].span.start, |token| token.span.start);
                        self.store_checkpoints(new_checkpoints, start, first_span_start);
                        return Ok(item);
                    }
                    Err(_) => {
                        self.stats.checkpoint_invalidations =
                            self.stats.checkpoint_invalidations.saturating_add(1);
                    }
                }
            } else {
                self.stats.checkpoint_invalidations =
                    self.stats.checkpoint_invalidations.saturating_add(1);
            }
        }
        let input = match adapter.map_tokens(source, raw) {
            Ok(input) if input.len() == raw.len() => input,
            Ok(_) => return Err("generated_adapter_token_alignment"),
            Err(()) => {
                self.discard_item_checkpoints(start);
                let item = self.recover_item(plan, source, tokens, start, raw_end, budget)?;
                self.refresh_stats();
                return Ok(item);
            }
        };
        let terminal_count = input.iter().filter(|item| item.terminal.is_some()).count();
        self.discard_item_checkpoints(start);
        let targets = Self::checkpoint_targets(terminal_count);
        let result = if let Some(fused) = adapter.fused_tables() {
            parse_bound_entry_checkpointed_fused(
                validated, source, &input, budget, None, &targets, fused, resolver,
            )?
        } else {
            parse_bound_entry_checkpointed_validated(
                validated, source, &input, budget, None, &targets, resolver,
            )?
        };
        self.stats.fresh_actions = self
            .stats
            .fresh_actions
            .saturating_add(result.actions_executed);
        let outcome = adapter.finalize_item_with_raw(plan, source, raw, budget, result.outcome)?;
        let item = Self::item_parse(outcome, raw_end);
        let first_span_start = raw.first().map_or(0, |token| token.span.start);
        self.store_checkpoints(result.checkpoints, start, first_span_start);
        Ok(item)
    }

    fn note_edit(
        &mut self,
        edit: &Edit,
        _old_source: &str,
        new_source: &str,
        old_tokens: &[LosslessToken],
        new_tokens: &[LosslessToken],
        segments: &[ReusedTokenSegment],
        _converged: bool,
    ) {
        let delta = edit.delta();
        let mut kept = Vec::with_capacity(self.checkpoints.len());
        let mut invalidated = 0usize;
        for mut stored in self.checkpoints.drain(..) {
            let cp_len = stored.cp.prefix_length();
            let old_prefix_start = stored.prefix_start_byte;
            let Some(old_prefix_end) = old_prefix_start.checked_add(cp_len) else {
                invalidated += 1;
                continue;
            };
            let new_prefix_start = if edit.end <= old_prefix_start {
                let Some(mapped) = shifted_offset(old_prefix_start, delta) else {
                    invalidated += 1;
                    continue;
                };
                mapped
            } else if edit.start >= old_prefix_end {
                old_prefix_start
            } else {
                invalidated += 1;
                continue;
            };
            let Some((new_token_start, new_token_end)) =
                remap_token_range(stored.token_start, stored.token_end, segments)
            else {
                invalidated += 1;
                continue;
            };
            if stored.token_end > old_tokens.len()
                || new_token_end <= new_token_start
                || new_token_end > new_tokens.len()
                || new_token_end - new_token_start != stored.cp.raw_token_count()
            {
                invalidated += 1;
                continue;
            }
            let Some(new_prefix_end) = new_prefix_start.checked_add(cp_len) else {
                invalidated += 1;
                continue;
            };
            if new_tokens[new_token_start].span.start != new_prefix_start
                || new_tokens[new_token_end - 1].span.end != new_prefix_end
                || new_prefix_end as usize > new_source.len()
            {
                invalidated += 1;
                continue;
            }
            stored.token_start = new_token_start;
            stored.token_end = new_token_end;
            stored.prefix_start_byte = new_prefix_start;
            kept.push(stored);
        }
        self.checkpoints = kept;
        self.stats.checkpoint_invalidations = self
            .stats
            .checkpoint_invalidations
            .saturating_add(invalidated as u64);
        self.refresh_stats();
    }

    fn reset(&mut self) {
        self.checkpoints.clear();
        self.stats = SessionParseStats::default();
        self.next_touch = 1;
        self.node_scratch = NodeMemoryScratch::new();
    }

    fn stats(&self) -> SessionParseStats {
        self.stats
    }
}

fn remap_token_range(
    old_start: usize,
    old_end: usize,
    segments: &[ReusedTokenSegment],
) -> Option<(usize, usize)> {
    if old_end <= old_start {
        return None;
    }
    for segment in segments {
        if old_start < segment.old_start || old_end > segment.old_end {
            continue;
        }
        let new_start = segment
            .new_start
            .checked_add(old_start.saturating_sub(segment.old_start))?;
        let count = old_end - old_start;
        let new_end = new_start.checked_add(count)?;
        if new_end <= segment.new_end {
            return Some((new_start, new_end));
        }
    }
    None
}

fn shifted_offset(offset: u32, delta: i64) -> Option<u32> {
    let mapped = i64::from(offset) + delta;
    if mapped < 0 || mapped > i64::from(u32::MAX) {
        None
    } else {
        Some(mapped as u32)
    }
}
