//! Opt-in attribution counters for generated CoreTree construction.
//!
//! These counters describe work performed by the grammar-dev generated parser;
//! they do not replace allocator snapshots or timing measurements.

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CoreTreeConstructionProfile {
    /// Productions reduced by this entry, collected only for opt-in profiles.
    pub used_productions: std::collections::BTreeSet<u32>,
    /// Successful logical LR operations dispatched by the CoreTree parser.
    pub logical_actions: u64,
    /// Physical action-cell dispatches (reference or compact fused).
    pub physical_dispatches: u64,
    /// Multi-operation compact cells executed as one physical dispatch.
    pub fused_batches: u64,
    /// Logical operations contained in those fused batches.
    pub fused_actions: u64,
    pub reductions: u64,
    pub transparent_reductions: u64,
    pub materialized_nodes: u64,
    /// Materialized nodes with zero or one child stored inline in the node.
    pub inline_child_nodes: u64,
    /// Materialized nodes with two or more children backed by a boxed slice.
    pub boxed_child_nodes: u64,
    /// Total child edges materialized across nodes.
    pub child_entries: u64,
    pub routed_node_children: u64,
    pub routed_token_children: u64,
    pub routed_field_entries: u64,
    pub routed_leading_trivia: u64,
    pub routed_trailing_trivia: u64,
    pub branch_forks: u64,
    pub branch_state_slots_cloned: u64,
    pub branch_value_slots_cloned: u64,
    pub branch_leading_trivia_cloned: u64,
    pub state_stack_entries_peak: u64,
    pub value_stack_entries_peak: u64,
}

impl CoreTreeConstructionProfile {
    pub fn merge(&mut self, other: &Self) {
        self.used_productions
            .extend(other.used_productions.iter().copied());
        self.logical_actions = self.logical_actions.saturating_add(other.logical_actions);
        self.physical_dispatches = self
            .physical_dispatches
            .saturating_add(other.physical_dispatches);
        self.fused_batches = self.fused_batches.saturating_add(other.fused_batches);
        self.fused_actions = self.fused_actions.saturating_add(other.fused_actions);
        self.reductions = self.reductions.saturating_add(other.reductions);
        self.transparent_reductions = self
            .transparent_reductions
            .saturating_add(other.transparent_reductions);
        self.materialized_nodes = self
            .materialized_nodes
            .saturating_add(other.materialized_nodes);
        self.inline_child_nodes = self
            .inline_child_nodes
            .saturating_add(other.inline_child_nodes);
        self.boxed_child_nodes = self
            .boxed_child_nodes
            .saturating_add(other.boxed_child_nodes);
        self.child_entries = self.child_entries.saturating_add(other.child_entries);
        self.routed_node_children = self
            .routed_node_children
            .saturating_add(other.routed_node_children);
        self.routed_token_children = self
            .routed_token_children
            .saturating_add(other.routed_token_children);
        self.routed_field_entries = self
            .routed_field_entries
            .saturating_add(other.routed_field_entries);
        self.routed_leading_trivia = self
            .routed_leading_trivia
            .saturating_add(other.routed_leading_trivia);
        self.routed_trailing_trivia = self
            .routed_trailing_trivia
            .saturating_add(other.routed_trailing_trivia);
        self.branch_forks = self.branch_forks.saturating_add(other.branch_forks);
        self.branch_state_slots_cloned = self
            .branch_state_slots_cloned
            .saturating_add(other.branch_state_slots_cloned);
        self.branch_value_slots_cloned = self
            .branch_value_slots_cloned
            .saturating_add(other.branch_value_slots_cloned);
        self.branch_leading_trivia_cloned = self
            .branch_leading_trivia_cloned
            .saturating_add(other.branch_leading_trivia_cloned);
        self.state_stack_entries_peak = self
            .state_stack_entries_peak
            .max(other.state_stack_entries_peak);
        self.value_stack_entries_peak = self
            .value_stack_entries_peak
            .max(other.value_stack_entries_peak);
    }

    pub(crate) fn observe_stack(&mut self, states: usize, values: usize) {
        self.state_stack_entries_peak = self.state_stack_entries_peak.max(states as u64);
        self.value_stack_entries_peak = self.value_stack_entries_peak.max(values as u64);
    }
}
