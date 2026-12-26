//! Explicit parse-session resource accounting and limits.

use crate::engine::cancel::CancelToken;
use crate::engine::diagnostics::ParseStatus;
use crate::engine::tree::leaf_cache::LeafCache;

/// Hard ceiling for logical parser depth and LR state-stack depth.
/// Recursive descent uses the lower native-stack-safe ceiling below.
pub const NATIVE_DEPTH_CEILING: u32 = 512;

/// Conservative ceiling for parser recursion on ordinary Rust thread stacks.
/// Recursive descent frames are substantially larger than one logical LR step.
pub const NATIVE_RECURSION_DEPTH_CEILING: u32 = 128;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParseLimits {
    pub max_source_bytes: u64,
    pub max_steps: u64,
    pub max_tokens: u64,
    pub max_nodes: u64,
    pub max_diagnostics: u32,
    /// Maximum recursive parser-call or explicit LR state-stack depth.
    /// Recursive-descent paths may enforce the lower native-stack-safe ceiling.
    /// This is not green-tree height; node count and work budgets bound output.
    pub max_depth: u32,
    pub max_inspected_bytes: u64,
    pub max_recovery_attempts: u32,
    pub max_glr_branches: u32,
}

impl Default for ParseLimits {
    fn default() -> Self {
        Self {
            max_source_bytes: u32::MAX as u64,
            max_steps: 50_000_000,
            max_tokens: 20_000_000,
            max_nodes: 10_000_000,
            max_diagnostics: 256,
            max_depth: 512,
            max_inspected_bytes: u64::MAX,
            max_recovery_attempts: 100_000,
            max_glr_branches: 64,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct WorkCounters {
    pub input_bytes: u64,
    pub inspected_bytes: u64,
    pub tokens: u64,
    pub steps: u64,
    pub nodes: u64,
    pub diagnostics_stored: u64,
    pub diagnostics_suppressed: u64,
    pub speculative_steps: u64,
    pub recovery_attempts: u64,
    pub reused_nodes: u64,
    pub reused_bytes: u64,
    pub reused_tokens: u64,
    pub reparsed_tokens: u64,
    pub bytes_lexed: u64,
    pub bytes_reparsed: u64,
    pub incremental_fallbacks: u64,
    /// Peak recursive parser-call depth or logical LR state-stack depth.
    pub max_depth: u32,
    /// Logical leaf nodes satisfied by parse-scoped structural interning.
    pub reused_leaves: u64,
}

impl WorkCounters {
    /// Merge counters from a sequential/independent parse fragment.
    pub fn merge(&mut self, other: &Self) {
        self.input_bytes = self.input_bytes.saturating_add(other.input_bytes);
        self.inspected_bytes = self.inspected_bytes.saturating_add(other.inspected_bytes);
        self.tokens = self.tokens.saturating_add(other.tokens);
        self.steps = self.steps.saturating_add(other.steps);
        self.nodes = self.nodes.saturating_add(other.nodes);
        self.diagnostics_stored = self
            .diagnostics_stored
            .saturating_add(other.diagnostics_stored);
        self.diagnostics_suppressed = self
            .diagnostics_suppressed
            .saturating_add(other.diagnostics_suppressed);
        self.speculative_steps = self
            .speculative_steps
            .saturating_add(other.speculative_steps);
        self.recovery_attempts = self
            .recovery_attempts
            .saturating_add(other.recovery_attempts);
        self.reused_nodes = self.reused_nodes.saturating_add(other.reused_nodes);
        self.reused_bytes = self.reused_bytes.saturating_add(other.reused_bytes);
        self.reused_tokens = self.reused_tokens.saturating_add(other.reused_tokens);
        self.reparsed_tokens = self.reparsed_tokens.saturating_add(other.reparsed_tokens);
        self.bytes_lexed = self.bytes_lexed.saturating_add(other.bytes_lexed);
        self.bytes_reparsed = self.bytes_reparsed.saturating_add(other.bytes_reparsed);
        self.incremental_fallbacks = self
            .incremental_fallbacks
            .saturating_add(other.incremental_fallbacks);
        self.max_depth = self.max_depth.max(other.max_depth);
    }
}

/// Entry-local work delta captured in a parser checkpoint. It is expressed
/// relative to the caller budget at entry start so session-native resume can
/// charge the prefix on top of the current revision's prior-item counters.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
#[cfg(feature = "grammar-dev")]
pub(crate) struct CheckpointWork {
    pub tokens: u64,
    pub steps: u64,
    pub nodes: u64,
    pub inspected_bytes: u64,
    pub speculative_steps: u64,
    pub recovery_attempts: u64,
    pub diagnostics_stored: u64,
    pub diagnostics_suppressed: u64,
    pub max_depth: u32,
}

/// Private per-session budget used by parsers/lexers. Every loop must either
/// advance input or consume a step; zero-width repairs are guarded by callers.
#[derive(Debug)]
pub struct ParseBudget {
    limits: ParseLimits,
    work_counters: WorkCounters,
    depth: u32,
    halted: bool,
    halt_reason: Option<&'static str>,
    status: ParseStatus,
    cancel: Option<CancelToken>,
    leaf_cache: LeafCache,
}

impl Clone for ParseBudget {
    fn clone(&self) -> Self {
        let counters = self.work_counters.clone();
        Self {
            limits: self.limits,
            work_counters: counters,
            depth: self.depth,
            halted: self.halted,
            halt_reason: self.halt_reason,
            status: self.status,
            cancel: self.cancel.clone(),
            // Speculative parse branches start with an empty cache; interned
            // green leaves are immutable, so dropped branches cannot leak
            // observable state into the committed tree.
            leaf_cache: LeafCache::default(),
        }
    }
}

impl ParseBudget {
    #[must_use]
    pub fn new(limits: ParseLimits, input_bytes: usize) -> Self {
        Self::new_with_cancel(limits, input_bytes, None)
    }

    #[must_use]
    pub fn new_with_cancel(
        limits: ParseLimits,
        input_bytes: usize,
        cancel: Option<CancelToken>,
    ) -> Self {
        let counters = WorkCounters {
            input_bytes: input_bytes as u64,
            ..WorkCounters::default()
        };
        let status = if input_bytes as u64 > limits.max_source_bytes {
            ParseStatus::ResourceExceeded("max_source_bytes")
        } else {
            ParseStatus::Complete
        };
        Self {
            limits,
            work_counters: counters,
            depth: 0,
            halted: input_bytes as u64 > limits.max_source_bytes,
            halt_reason: (input_bytes as u64 > limits.max_source_bytes)
                .then_some("max_source_bytes"),
            status,
            cancel,
            leaf_cache: LeafCache::default(),
        }
    }

    #[inline]
    fn cancel_requested(&self) -> bool {
        self.cancel.as_ref().is_some_and(CancelToken::is_cancelled)
    }

    #[inline]
    fn exhaust_cancelled(&mut self) -> bool {
        self.halted = true;
        self.halt_reason = Some("cancelled");
        self.status = self.status.combine(ParseStatus::Cancelled);
        false
    }

    #[inline]
    fn poll_cancel(&mut self, progress: u64) -> bool {
        if progress & 63 == 0 && self.cancel_requested() {
            return self.exhaust_cancelled();
        }
        true
    }

    #[must_use]
    #[inline]
    pub fn limits(&self) -> &ParseLimits {
        &self.limits
    }

    #[must_use]
    #[inline]
    pub(crate) fn leaf_cache_mut(&mut self) -> &mut LeafCache {
        &mut self.leaf_cache
    }

    pub(crate) fn record_reused_leaf(&mut self) {
        self.work_counters.reused_leaves = self.work_counters.reused_leaves.saturating_add(1);
    }

    pub fn counters(&self) -> WorkCounters {
        self.work_counters.clone()
    }

    #[must_use]
    pub fn reused_bytes(&self) -> u64 {
        self.work_counters.reused_bytes
    }

    #[must_use]
    pub fn reused_tokens(&self) -> u64 {
        self.work_counters.reused_tokens
    }

    #[must_use]
    #[inline]
    pub fn steps(&self) -> u64 {
        self.work_counters.steps
    }

    #[must_use]
    #[inline]
    pub fn status(&self) -> ParseStatus {
        self.status
    }

    #[must_use]
    #[inline]
    pub fn is_halted(&self) -> bool {
        self.halted
    }

    #[must_use]
    #[inline]
    pub fn halt_reason(&self) -> Option<&'static str> {
        self.halt_reason
    }

    #[inline]
    pub fn mark_recovered(&mut self) {
        if matches!(self.status, ParseStatus::Complete) {
            self.status = ParseStatus::Recovered;
        }
    }

    pub fn mark_status(&mut self, status: ParseStatus) {
        self.status = self.status.combine(status);
    }

    fn exhaust(&mut self, reason: &'static str) -> bool {
        self.halted = true;
        self.halt_reason = Some(reason);
        self.status = self.status.combine(ParseStatus::ResourceExceeded(reason));
        false
    }

    /// Consume one parser step. Returns false if already halted/limit hit.
    #[inline]
    pub fn step(&mut self) -> bool {
        if self.halted {
            return false;
        }
        let next_step = self.work_counters.steps.saturating_add(1);
        if !self.poll_cancel(next_step) {
            return false;
        }
        self.work_counters.steps = next_step;
        if self.work_counters.steps > self.limits.max_steps {
            return self.exhaust("max_steps");
        }
        true
    }

    /// Consume `count` parser steps in one call with the same boundary
    /// semantics as repeated `step()` calls. On exhaustion exactly the
    /// remaining allowed increments plus the failing increment are charged.
    /// Number of additional ordinary steps that can succeed before the next
    /// call would exhaust `max_steps`.
    #[cfg(feature = "grammar-dev")]
    #[inline]
    pub(crate) fn available_steps(&self) -> u64 {
        if self.halted {
            0
        } else {
            self.limits
                .max_steps
                .saturating_sub(self.work_counters.steps)
        }
    }

    #[cfg(feature = "grammar-dev")]
    #[inline]
    pub(crate) fn steps_batch(&mut self, count: u64) -> bool {
        if count == 0 {
            return !self.halted;
        }
        if self.halted {
            return false;
        }
        let allowed = self
            .limits
            .max_steps
            .saturating_sub(self.work_counters.steps)
            .saturating_add(1);
        if count >= allowed {
            self.work_counters.steps = self.work_counters.steps.saturating_add(allowed);
            return self.exhaust("max_steps");
        }
        self.work_counters.steps = self.work_counters.steps.saturating_add(count);
        true
    }

    #[inline]
    pub fn speculative_step(&mut self) -> bool {
        if !self.step() {
            return false;
        }
        self.work_counters.speculative_steps =
            self.work_counters.speculative_steps.saturating_add(1);
        true
    }

    #[inline]
    pub fn token(&mut self, inspector: u64) -> bool {
        if self.halted {
            return false;
        }
        let next_token = self.work_counters.tokens.saturating_add(1);
        if !self.poll_cancel(next_token) {
            return false;
        }
        self.work_counters.tokens = next_token;
        self.work_counters.inspected_bytes =
            self.work_counters.inspected_bytes.saturating_add(inspector);
        if self.work_counters.tokens > self.limits.max_tokens {
            return self.exhaust("max_tokens");
        }
        if self.work_counters.inspected_bytes > self.limits.max_inspected_bytes {
            return self.exhaust("max_inspected_bytes");
        }
        true
    }

    /// Atomically reserve `count` token slots (syntax + pending trivia).
    /// Examined source bytes are accounted separately through `inspect` or
    /// `token(inspected_bytes)`; reserving token slots never fabricates input
    /// extent from token count.
    #[inline]
    pub fn tokens(&mut self, count: u64) -> bool {
        if self.halted {
            return false;
        }
        let next_tokens = self.work_counters.tokens.saturating_add(count);
        if self.cancel_requested() {
            return self.exhaust_cancelled();
        }
        if next_tokens > self.limits.max_tokens {
            return self.exhaust("max_tokens");
        }
        self.work_counters.tokens = next_tokens;
        true
    }

    /// Release an upfront token-slot reservation for a discarded speculative
    /// suffix that will be charged again by the canonical fallback.
    #[cfg(feature = "grammar-dev")]
    pub(crate) fn release_token_slots(&mut self, count: u64) {
        self.work_counters.tokens = self.work_counters.tokens.saturating_sub(count);
    }

    pub fn inspect(&mut self, bytes: u64) -> bool {
        if self.halted {
            return false;
        }
        if self.cancel_requested() {
            return self.exhaust_cancelled();
        }
        self.work_counters.inspected_bytes =
            self.work_counters.inspected_bytes.saturating_add(bytes);
        if self.work_counters.inspected_bytes > self.limits.max_inspected_bytes {
            return self.exhaust("max_inspected_bytes");
        }
        true
    }

    /// Charge materialized-node work without conflating tree shape with parser
    /// execution depth. Recursive parser calls and LR state stacks are guarded
    /// by `enter_depth` and `check_logical_depth`, respectively.
    #[inline]
    pub fn node(&mut self) -> bool {
        if self.halted {
            return false;
        }
        let next_node = self.work_counters.nodes.saturating_add(1);
        if !self.poll_cancel(next_node) {
            return false;
        }
        self.work_counters.nodes = next_node;
        if self.work_counters.nodes > self.limits.max_nodes {
            return self.exhaust("max_nodes");
        }
        true
    }

    pub fn enter_depth(&mut self) -> bool {
        if self.halted {
            return false;
        }
        if self.depth >= self.limits.max_depth.min(NATIVE_RECURSION_DEPTH_CEILING) {
            return self.exhaust("max_depth");
        }
        self.depth = self.depth.saturating_add(1);
        self.work_counters.max_depth = self.work_counters.max_depth.max(self.depth);
        true
    }

    pub fn leave_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
    }

    /// Account a logical parser stack depth without charging O(stack depth)
    /// enter/leave operations per action. The ceiling check and `max_depth`
    /// counter match repeated `enter_depth` calls at the same logical stack.
    #[cfg(feature = "grammar-dev")]
    #[inline]
    pub(crate) fn check_logical_depth(&mut self, depth: u32) -> bool {
        if self.halted {
            return false;
        }
        if depth > self.limits.max_depth.min(NATIVE_DEPTH_CEILING) {
            return self.exhaust("max_depth");
        }
        self.work_counters.max_depth = self.work_counters.max_depth.max(depth);
        true
    }

    pub fn recovery_attempt(&mut self) -> bool {
        if self.halted {
            return false;
        }
        self.work_counters.recovery_attempts =
            self.work_counters.recovery_attempts.saturating_add(1);
        if self.work_counters.recovery_attempts > u64::from(self.limits.max_recovery_attempts) {
            return self.exhaust("max_recovery_attempts");
        }
        true
    }

    pub fn diagnostic_slot(&mut self) -> bool {
        if self.work_counters.diagnostics_stored < u64::from(self.limits.max_diagnostics) {
            self.work_counters.diagnostics_stored =
                self.work_counters.diagnostics_stored.saturating_add(1);
            true
        } else {
            self.work_counters.diagnostics_suppressed =
                self.work_counters.diagnostics_suppressed.saturating_add(1);
            false
        }
    }

    pub fn record_reuse(&mut self, nodes: u64, bytes: u64, tokens: u64) {
        self.work_counters.reused_nodes = self.work_counters.reused_nodes.saturating_add(nodes);
        self.work_counters.reused_bytes = self.work_counters.reused_bytes.saturating_add(bytes);
        self.work_counters.reused_tokens = self.work_counters.reused_tokens.saturating_add(tokens);
    }

    #[inline]
    pub fn record_reparsed_tokens(&mut self, tokens: u64) {
        self.work_counters.reparsed_tokens =
            self.work_counters.reparsed_tokens.saturating_add(tokens);
    }

    pub fn record_lex_bytes(&mut self, bytes: u64) {
        self.work_counters.bytes_lexed = self.work_counters.bytes_lexed.saturating_add(bytes);
    }

    #[inline]
    pub fn record_reparsed_bytes(&mut self, bytes: u64) {
        self.work_counters.bytes_reparsed = self.work_counters.bytes_reparsed.saturating_add(bytes);
    }

    /// Capture the additive work performed since `baseline` (the budget state
    /// immediately before an entry's upfront token reservation). `peak_depth`
    /// is the entry-local maximum parser execution depth observed so far.
    #[cfg(feature = "grammar-dev")]
    pub(crate) fn checkpoint_work_since(
        &self,
        baseline: &WorkCounters,
        peak_depth: u32,
    ) -> CheckpointWork {
        let c = &self.work_counters;
        CheckpointWork {
            tokens: c.tokens.saturating_sub(baseline.tokens),
            steps: c.steps.saturating_sub(baseline.steps),
            nodes: c.nodes.saturating_sub(baseline.nodes),
            inspected_bytes: c.inspected_bytes.saturating_sub(baseline.inspected_bytes),
            speculative_steps: c
                .speculative_steps
                .saturating_sub(baseline.speculative_steps),
            recovery_attempts: c
                .recovery_attempts
                .saturating_sub(baseline.recovery_attempts),
            diagnostics_stored: c
                .diagnostics_stored
                .saturating_sub(baseline.diagnostics_stored),
            diagnostics_suppressed: c
                .diagnostics_suppressed
                .saturating_sub(baseline.diagnostics_suppressed),
            max_depth: peak_depth,
        }
    }

    /// Charge an entry-local checkpoint work delta on top of the caller's
    /// current budget, replacing the old full-entry token reservation with the
    /// new entry reservation. Returns false (and records the first exhausted
    /// limit) when the cumulative counters exceed the configured limits.
    #[cfg(feature = "grammar-dev")]
    pub(crate) fn apply_checkpoint_work(
        &mut self,
        work: &CheckpointWork,
        old_tokens_reserved: u64,
        new_tokens_reserved: u64,
        new_input_bytes: u64,
    ) -> bool {
        if self.halted || self.depth != 0 {
            return false;
        }
        if new_input_bytes > self.limits.max_source_bytes {
            return self.exhaust("max_source_bytes");
        }
        let prefix_tokens = work.tokens.saturating_sub(old_tokens_reserved);
        let added_tokens = prefix_tokens.saturating_add(new_tokens_reserved);
        let next_tokens = self.work_counters.tokens.saturating_add(added_tokens);
        if next_tokens > self.limits.max_tokens {
            return self.exhaust("max_tokens");
        }
        let next_steps = self.work_counters.steps.saturating_add(work.steps);
        if next_steps > self.limits.max_steps {
            return self.exhaust("max_steps");
        }
        let next_nodes = self.work_counters.nodes.saturating_add(work.nodes);
        if next_nodes > self.limits.max_nodes {
            return self.exhaust("max_nodes");
        }
        let next_inspected = self
            .work_counters
            .inspected_bytes
            .saturating_add(work.inspected_bytes);
        if next_inspected > self.limits.max_inspected_bytes {
            return self.exhaust("max_inspected_bytes");
        }
        let next_recovery = self
            .work_counters
            .recovery_attempts
            .saturating_add(work.recovery_attempts);
        if next_recovery > u64::from(self.limits.max_recovery_attempts) {
            return self.exhaust("max_recovery_attempts");
        }
        if work.max_depth > self.limits.max_depth.min(NATIVE_DEPTH_CEILING) {
            return self.exhaust("max_depth");
        }
        self.work_counters.input_bytes = new_input_bytes;
        self.work_counters.tokens = next_tokens;
        self.work_counters.steps = next_steps;
        self.work_counters.nodes = next_nodes;
        self.work_counters.inspected_bytes = next_inspected;
        self.work_counters.speculative_steps = self
            .work_counters
            .speculative_steps
            .saturating_add(work.speculative_steps);
        self.work_counters.recovery_attempts = next_recovery;
        self.work_counters.diagnostics_stored = self
            .work_counters
            .diagnostics_stored
            .saturating_add(work.diagnostics_stored);
        self.work_counters.diagnostics_suppressed = self
            .work_counters
            .diagnostics_suppressed
            .saturating_add(work.diagnostics_suppressed);
        self.work_counters.max_depth = self.work_counters.max_depth.max(work.max_depth);
        true
    }

    pub fn record_incremental_fallback(&mut self) {
        self.work_counters.incremental_fallbacks =
            self.work_counters.incremental_fallbacks.saturating_add(1);
    }
}

#[cfg(test)]
mod tests;
