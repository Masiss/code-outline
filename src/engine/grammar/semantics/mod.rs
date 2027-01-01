//! F3 semantic-construction spike for the grammar-dev LR/GLR runtime.
//!
//! This module is intentionally an experimental qualification surface, not a
//! production frontend or a frozen tree representation. It runs the same
//! canonical parse tables as `runtime::parse_lr`, but builds a branch-local
//! semantic arena on the LR stack to exercise:
//!
//! - bottom-up production construction with field assignments,
//! - exact byte ownership for tokens, leading/trailing trivia and recovered
//!   input,
//! - distinct semantic arenas for bounded-GLR branches,
//! - panic-mode recovery and resource accounting,
//! - node metadata sufficient to interface with incremental reuse descriptors.

use super::lr::ParseTable;
use super::runtime::{LrDiagnostic, LrStatus};
use super::{ProductionId, StateId, TerminalId};
use crate::span::Span;
use std::collections::BTreeSet;

pub type SemanticNodeId = u32;
pub type SemanticFieldId = u16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SemanticNodeKind {
    Root,
    Terminal(TerminalId),
    Production(ProductionId),
    Error,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SemanticField {
    pub field: SemanticFieldId,
    pub child_index: u32,
    pub node: SemanticNodeId,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SemanticRuleSpec {
    /// Optional field id for each RHS position. `None` means the child is
    /// still a child but has no named field.
    pub fields: Vec<Option<SemanticFieldId>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SemanticSpec {
    pub rules: Vec<SemanticRuleSpec>,
}

impl SemanticSpec {
    /// Default qualification mapping: each RHS child gets its positional field
    /// id. A frontend can replace these with language-owned field ids.
    #[must_use]
    pub fn positional(table: &ParseTable) -> Self {
        let rules = table
            .production_rhs_len
            .iter()
            .map(|&rhs_len| SemanticRuleSpec {
                fields: (0..rhs_len)
                    .map(|index| SemanticFieldId::try_from(index).ok())
                    .collect(),
            })
            .collect();
        Self { rules }
    }

    #[must_use]
    pub fn field_for(
        &self,
        production: ProductionId,
        child_index: usize,
    ) -> Option<SemanticFieldId> {
        self.rules
            .get(production as usize)
            .and_then(|rule| rule.fields.get(child_index))
            .copied()
            .flatten()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SemanticNode {
    pub id: SemanticNodeId,
    pub kind: SemanticNodeKind,
    /// Full node span including leading trivia owned by its leftmost leaf.
    pub span: Span,
    /// Token/skipped input span without leading trivia, if this node directly
    /// owns one token; production and root nodes own children instead.
    pub content_span: Option<Span>,
    /// Structural content-identity digest: leaves hash their owned source
    /// bytes (terminal/error/trivia span), productions combine child digests
    /// and production identity, and the root hashes the full source once.
    /// This is O(owned bytes) + O(child edges), not O(sum of node spans).
    /// Equality is only an identity hint; reuse still requires exact lexical,
    /// parser-state, continuation and boundary evidence.
    pub content_digest: u64,
    pub leading_trivia: Vec<Span>,
    pub trailing_trivia: Vec<Span>,
    pub children: Vec<SemanticNodeId>,
    pub fields: Vec<SemanticField>,
    pub token_range: (u32, u32),
    pub entry_state: Option<StateId>,
    pub exit_state: Option<StateId>,
    pub branch_id: u32,
}

impl SemanticNode {
    fn is_direct_owner(&self) -> bool {
        matches!(
            self.kind,
            SemanticNodeKind::Terminal(_) | SemanticNodeKind::Error
        ) || (matches!(self.kind, SemanticNodeKind::Root) && !self.trailing_trivia.is_empty())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SemanticReuseDescriptor {
    pub kind: SemanticNodeKind,
    pub span: Span,
    pub content_digest: u64,
    pub token_range: (u32, u32),
    pub entry_state: Option<StateId>,
    pub exit_state: Option<StateId>,
    pub leading_trivia: Vec<Span>,
    pub trailing_trivia: Vec<Span>,
    pub child_count: u32,
    pub field_count: u32,
    pub branch_id: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SemanticTree {
    pub branch_id: u32,
    pub nodes: Vec<SemanticNode>,
    pub root: SemanticNodeId,
    pub accepted: Option<SemanticNodeId>,
    pub source_len: u32,
}

impl SemanticTree {
    #[must_use]
    pub fn node(&self, id: SemanticNodeId) -> Option<&SemanticNode> {
        self.nodes.get(id as usize)
    }

    #[must_use]
    pub fn reuse_descriptor(&self, id: SemanticNodeId) -> Option<SemanticReuseDescriptor> {
        let node = self.node(id)?;
        Some(SemanticReuseDescriptor {
            kind: node.kind,
            span: node.span,
            content_digest: node.content_digest,
            token_range: node.token_range,
            entry_state: node.entry_state,
            exit_state: node.exit_state,
            leading_trivia: node.leading_trivia.clone(),
            trailing_trivia: node.trailing_trivia.clone(),
            child_count: u32::try_from(node.children.len()).ok()?,
            field_count: u32::try_from(node.fields.len()).ok()?,
            branch_id: node.branch_id,
        })
    }

    /// Verify lossless byte ownership, span containment, child/field references
    /// and branch-local arena ownership for the F3 spike.
    pub fn validate_ownership(&self) -> Result<(), String> {
        let mut profile = SemanticProfile::default();
        self.validate_ownership_inner::<false>(&mut profile)
    }

    /// Profiled ownership validation used by the direct instrumentation probe.
    pub fn validate_ownership_profiled(&self) -> (Result<(), String>, SemanticProfile) {
        let mut profile = SemanticProfile::default();
        let result = self.validate_ownership_inner::<true>(&mut profile);
        (result, profile)
    }

    fn validate_ownership_inner<const PROFILE: bool>(
        &self,
        profile: &mut SemanticProfile,
    ) -> Result<(), String> {
        let mut owners: Vec<(Span, SemanticNodeId)> = Vec::new();
        for node in &self.nodes {
            if PROFILE {
                profile.ownership_validation_owner_entries += 1;
            }
            if node.id as usize >= self.nodes.len() || self.nodes[node.id as usize].id != node.id {
                return Err(format!("node {} has a non-local id", node.id));
            }
            if node.branch_id != self.branch_id {
                return Err(format!(
                    "node {} belongs to branch {} instead of {}",
                    node.id, node.branch_id, self.branch_id
                ));
            }
            if !node.span.is_valid(self.source_len as usize) {
                return Err(format!(
                    "node {} span {} is out of range",
                    node.id, node.span
                ));
            }
            if let Some(content) = node.content_span
                && !content.is_valid(self.source_len as usize)
            {
                return Err(format!("node {} content span is out of range", node.id));
            }
            for trivia in &node.leading_trivia {
                if !trivia.is_valid(self.source_len as usize) {
                    return Err(format!("node {} leading trivia is out of range", node.id));
                }
                owners.push((*trivia, node.id));
            }
            if let Some(content) = node.content_span {
                owners.push((content, node.id));
            }
            for trivia in &node.trailing_trivia {
                if !trivia.is_valid(self.source_len as usize) {
                    return Err(format!("node {} trailing trivia is out of range", node.id));
                }
                owners.push((*trivia, node.id));
            }
            let mut seen_fields = BTreeSet::new();
            for field in &node.fields {
                if PROFILE {
                    profile.ownership_validation_field_checks += 1;
                }
                if field.node as usize >= self.nodes.len() {
                    return Err(format!("node {} field references missing node", node.id));
                }
                if !seen_fields.insert((field.field, field.child_index)) {
                    return Err(format!("node {} has a duplicate field", node.id));
                }
                let child = node
                    .children
                    .get(field.child_index as usize)
                    .copied()
                    .ok_or_else(|| format!("node {} field has invalid child index", node.id))?;
                if child != field.node {
                    return Err(format!("node {} field node does not match child", node.id));
                }
            }
            if matches!(
                node.kind,
                SemanticNodeKind::Terminal(_) | SemanticNodeKind::Error
            ) {
                if !node.children.is_empty() {
                    return Err(format!("leaf node {} has children", node.id));
                }
                if PROFILE {
                    profile.ownership_validation_trivia_clones += 1;
                }
                let mut direct = node.leading_trivia.clone();
                direct.extend(node.content_span);
                if PROFILE {
                    profile.ownership_validation_leaf_fold_entries += direct.len() as u64;
                }
                let expected = direct
                    .iter()
                    .fold(None::<Span>, |span, range| {
                        Some(match span {
                            Some(current) => Span::new(
                                current.start.min(range.start),
                                current.end.max(range.end),
                            ),
                            None => *range,
                        })
                    })
                    .unwrap_or(node.span);
                if expected != node.span {
                    return Err(format!(
                        "leaf node {} span does not match owned bytes",
                        node.id
                    ));
                }
            }
            if matches!(node.kind, SemanticNodeKind::Root)
                && node.span != Span::new(0, self.source_len)
            {
                return Err(format!("root node {} does not cover the source", node.id));
            }
            if matches!(node.kind, SemanticNodeKind::Production(_)) {
                if PROFILE {
                    profile.ownership_validation_child_visits += node.children.len() as u64 * 2;
                }
                let expected = if node.children.is_empty() {
                    node.span
                } else {
                    let start = node
                        .children
                        .iter()
                        .map(|child| self.nodes[*child as usize].span.start)
                        .min()
                        .unwrap_or(node.span.start);
                    let end = node
                        .children
                        .iter()
                        .map(|child| self.nodes[*child as usize].span.end)
                        .max()
                        .unwrap_or(node.span.end);
                    Span::new(start, end)
                };
                if expected != node.span {
                    return Err(format!("node {} span does not match children", node.id));
                }
            }
            if matches!(
                node.kind,
                SemanticNodeKind::Terminal(_) | SemanticNodeKind::Error
            ) && node.children.is_empty()
                && node.content_span.is_none()
            {
                return Err(format!("leaf node {} owns no token span", node.id));
            }
            if node.is_direct_owner()
                && node.content_span.is_none()
                && node.leading_trivia.is_empty()
                && node.trailing_trivia.is_empty()
            {
                return Err(format!("direct owner node {} owns no bytes", node.id));
            }
        }
        owners.sort_by_key(|(span, _)| (span.start, span.end));
        let mut cursor = 0u32;
        for (span, owner) in owners {
            if span.is_empty() {
                continue;
            }
            if span.start != cursor {
                return Err(format!(
                    "byte ownership discontinuity at {} (owner node {} spans {})",
                    cursor, owner, span
                ));
            }
            cursor = span.end;
        }
        if cursor != self.source_len {
            return Err(format!(
                "byte ownership ends at {} instead of source length {}",
                cursor, self.source_len
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SemanticProfile {
    pub content_digest_calls: u64,
    pub content_digest_bytes_hashed: u64,
    pub child_scan_visits: u64,
    pub field_lookup_calls: u64,
    pub node_index_accesses: u64,
    pub used_production_inserts: u64,
    pub error_nodes_created: u64,
    pub branch_clone_count: u64,
    pub branch_clone_nodes: u64,
    pub branch_clone_child_entries: u64,
    pub branch_clone_field_entries: u64,
    pub branch_clone_trivia_entries: u64,
    pub branch_clone_used_productions: u64,
    pub branch_id_rewrite_nodes: u64,
    pub ownership_validation_owner_entries: u64,
    pub ownership_validation_child_visits: u64,
    pub ownership_validation_field_checks: u64,
    pub ownership_validation_trivia_clones: u64,
    pub ownership_validation_leaf_fold_entries: u64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SemanticWork {
    pub steps: u64,
    pub shifts: u64,
    pub reductions: u64,
    pub branches_created: u64,
    pub max_live_branches: u32,
    pub peak_stack_entries: u32,
    pub stack_bytes_peak: usize,
    pub semantic_frames_peak: u32,
    pub semantic_stack_bytes_peak: usize,
    pub nodes_created: u64,
    pub accepted_branches: u32,
    pub used_productions: BTreeSet<ProductionId>,
    pub skipped_tokens: u64,
    pub skipped_bytes: u64,
    pub recovery_attempts: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SemanticParseResult {
    pub status: LrStatus,
    pub trees: Vec<SemanticTree>,
    pub diagnostics: Vec<LrDiagnostic>,
    pub work: SemanticWork,
}

impl SemanticParseResult {
    pub fn validate_ownership(&self) -> Result<(), String> {
        for tree in &self.trees {
            tree.validate_ownership()?;
        }
        Ok(())
    }
}

mod build;
pub mod checkpoint;
mod coretree_asi;
mod package_view;
pub use checkpoint as coretree_checkpoint;
pub mod coretree_binding;
mod coretree_checkpoint_memory;
pub mod coretree_checkpoint_session;
mod coretree_checkpoint_types;
mod coretree_dispatch;
mod coretree_input;
pub mod coretree_parser;
pub mod coretree_profile;
pub mod coretree_recovery;
mod coretree_reduce;
mod coretree_types;
pub(crate) use build::{GeneratedArtifacts, build_package_artifacts};
pub(crate) use package_view::build_package_spec;
mod parse;
pub use parse::{parse_semantic, parse_semantic_profiled};

pub use coretree_profile::CoreTreeConstructionProfile;

/// Backend-neutral generated whole-document program entry.
pub use crate::engine::document::parse_generated_document;

use crate::engine::budget::ParseBudget;
use crate::engine::grammar::runtime::compact_fused::FusedSemanticTables;
use crate::engine::lex::LosslessToken;
use crate::engine::schema::TokenKindId;
use coretree_binding::ValidatedEntry;
use coretree_input::{prepare_mapped_borrowed_input, prepare_mapped_borrowed_input_with_cuts};
use coretree_parser::{
    BoundEntryOutcome, BoundInputToken, parse_bound_entry_internal, parse_prepared_entry,
};
use coretree_types::CoreTreeParseOptions;

/// Fast clean whole-document entry: streams lossless tokens into the prepared
/// input directly, skipping the intermediate mapped-token vector. Any mapping
/// or parsing failure returns `Err` so the caller can fall back to the
/// canonical item path without committing work.
#[allow(clippy::too_many_arguments)]
pub(crate) fn parse_bound_entry_fused_clean<F>(
    entry: ValidatedEntry<'_>,
    source: &str,
    tokens: &[LosslessToken],
    budget: &mut ParseBudget,
    fused: &FusedSemanticTables,
    terminal_for: F,
) -> Result<CleanEntryOutcome, &'static str>
where
    F: FnMut(LosslessToken) -> Option<TerminalId>,
{
    let table = entry.table;
    let binding = entry.binding;
    let spec = entry.spec;
    if !budget.tokens(tokens.len() as u64) {
        return Err("resource_limit");
    }
    let prepared = prepare_mapped_borrowed_input(binding, spec, source, tokens, terminal_for)?;
    let mut salvaged = None;
    let parsed = parse_prepared_entry(
        table,
        binding,
        spec,
        source,
        None,
        prepared,
        budget,
        None,
        None,
        Some(fused),
        None,
        None,
        Some(&mut salvaged),
    );
    if let Some(prefix) = salvaged {
        return Ok(CleanEntryOutcome::Prefix {
            children: prefix.children,
            width: prefix.width,
            diagnostics: prefix.diagnostics,
        });
    }
    Ok(CleanEntryOutcome::Complete(parsed?))
}

/// Clean whole-document CoreTree entry over a collapsed projection token
/// stream: the original lossless token slice plus language-owned cut ranges
/// are borrowed directly, with no intermediate mapped-token or collapsed
/// token vector. Any failure returns Err so the canonical item driver owns
/// recovery and fallback certainty.
#[allow(clippy::too_many_arguments)]
pub(crate) fn parse_bound_entry_projected_clean<F>(
    entry: ValidatedEntry<'_>,
    source: &str,
    tokens: &[LosslessToken],
    budget: &mut ParseBudget,
    fused: &FusedSemanticTables,
    terminal_for: F,
    cuts: &[(usize, usize)],
    synthetic_kind: TokenKindId,
) -> Result<BoundEntryOutcome, &'static str>
where
    F: FnMut(LosslessToken) -> Option<TerminalId>,
{
    let table = entry.table;
    let binding = entry.binding;
    let spec = entry.spec;
    let (prepared, collapsed_len) = prepare_mapped_borrowed_input_with_cuts(
        binding,
        spec,
        source,
        tokens,
        terminal_for,
        cuts,
        synthetic_kind,
    )?;
    if !budget.tokens(collapsed_len as u64) {
        return Err("resource_limit");
    }
    parse_prepared_entry(
        table,
        binding,
        spec,
        source,
        None,
        prepared,
        budget,
        None,
        None,
        Some(fused),
        None,
        None,
        None,
    )
}

pub(crate) enum CleanEntryOutcome {
    Complete(BoundEntryOutcome),
    Prefix {
        children: Vec<crate::engine::tree::GreenChild>,
        width: u32,
        diagnostics: Vec<crate::engine::diagnostics::CoreDiagnostic>,
    },
}

/// Profile a generated CoreTree entry through the compact fused semantic executor.
#[allow(clippy::too_many_arguments)]
pub(crate) fn parse_bound_entry_fused_profiled_validated(
    entry: ValidatedEntry<'_>,
    source: &str,
    input: &[BoundInputToken],
    budget: &mut ParseBudget,
    profile: &mut CoreTreeConstructionProfile,
    fused: &FusedSemanticTables,
) -> Result<BoundEntryOutcome, &'static str> {
    *profile = CoreTreeConstructionProfile::default();
    parse_bound_entry_internal(
        entry,
        source,
        input,
        budget,
        CoreTreeParseOptions {
            resolver: None,
            profile: Some(profile),
            fused: Some(fused),
        },
    )
}
