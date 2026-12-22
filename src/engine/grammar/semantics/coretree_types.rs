//! Shared CoreTree parser branch, value, and entry outcome types.

use super::CoreTreeConstructionProfile;
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind, ParseStatus};
use crate::engine::grammar::TerminalId;
use crate::engine::grammar::lr::Action;
use crate::engine::grammar::runtime::compact_fused::FusedSemanticTables;
use crate::engine::parser_support::GreenTrivia;
use crate::engine::schema::{NodeFlags, NodeKindId};
use crate::engine::tree::{AmbiguityForest, GreenChild, GreenNode};
use crate::span::Span;
use std::sync::Arc;

/// Explicit inspectable ambiguity selection; `None` leaves the forest unresolved.
pub trait BoundAmbiguityResolver {
    fn select(&self, forest: &AmbiguityForest) -> Option<usize>;
}

pub(super) struct CoreTreeParseOptions<'a> {
    pub(super) resolver: Option<&'a dyn BoundAmbiguityResolver>,
    pub(super) profile: Option<&'a mut CoreTreeConstructionProfile>,
    pub(super) fused: Option<&'a FusedSemanticTables>,
}

/// One generated-parser entry result. Ambiguity and recovery are explicit;
/// callers must not treat either as a clean parse.
/// Clean top-level prefix recovered from a failed whole-document speculative
/// parse. `children` cover exactly `width` source bytes from offset zero.
#[derive(Debug)]
pub(super) struct SalvagedPrefix {
    pub(super) children: Vec<GreenChild>,
    pub(super) width: u32,
    pub(super) diagnostics: Vec<CoreDiagnostic>,
}

#[derive(Clone, Debug)]
pub struct BoundEntryOutcome {
    pub node: Arc<GreenNode>,
    pub ambiguity: Option<AmbiguityForest>,
    pub status: ParseStatus,
    pub diagnostics: Vec<CoreDiagnostic>,
}

pub(super) struct AcceptedBranch {
    pub(super) node: Arc<GreenNode>,
    pub(super) missing_positions: Vec<u32>,
    pub(super) recovery_diagnostics: Vec<CoreDiagnostic>,
}

impl Clone for AcceptedBranch {
    fn clone(&self) -> Self {
        Self {
            node: Arc::clone(&self.node),
            missing_positions: self.missing_positions.clone(),
            recovery_diagnostics: self.recovery_diagnostics.clone(),
        }
    }
}

impl AcceptedBranch {
    pub(super) fn into_outcome(self, ambiguity: Option<AmbiguityForest>) -> BoundEntryOutcome {
        let mut diagnostics = missing_token_diagnostics(&self.missing_positions);
        diagnostics.extend_from_slice(&self.recovery_diagnostics);
        diagnostics.sort_unstable();
        diagnostics.dedup();
        let status = if diagnostics.is_empty() {
            ParseStatus::Complete
        } else {
            ParseStatus::Recovered
        };
        BoundEntryOutcome {
            node: self.node,
            ambiguity,
            status,
            diagnostics,
        }
    }
}

pub(super) fn missing_token_diagnostics(positions: &[u32]) -> Vec<CoreDiagnostic> {
    positions
        .iter()
        .copied()
        .map(|position| {
            CoreDiagnostic::new(DiagnosticKind::MissingToken, Span::new(position, position))
        })
        .collect()
}

/// One flattened sequence wrapper held on the semantic stack until its parent
/// reduction splices the children directly into a materialized node.
#[derive(Clone, Debug)]
pub(super) struct SequenceChildren {
    pub(super) kind: NodeKindId,
    pub(super) flags: NodeFlags,
    pub(super) width: u32,
    pub(super) token_count: u32,
    pub(super) children: Vec<GreenChild>,
}

impl SequenceChildren {
    pub(super) fn into_tree(self) -> GreenChild {
        let children = if self.children.is_empty() {
            crate::engine::tree::GreenChildren::Empty
        } else if self.children.len() == 1 {
            crate::engine::tree::GreenChildren::One(self.children[0].clone())
        } else {
            crate::engine::tree::GreenChildren::Many(self.children.into_boxed_slice())
        };
        GreenChild::Node {
            field: 0,
            node: std::sync::Arc::new(GreenNode {
                kind: self.kind,
                width: self.width,
                token_count: self.token_count,
                flags: self.flags,
                children,
            }),
        }
    }
}

#[derive(Clone, Debug)]
pub(super) enum BoundChild {
    Tree(GreenChild),
    SequenceEmpty,
    SequenceOne(GreenChild),
    Sequence(Box<SequenceChildren>),
}

#[derive(Clone, Debug)]
pub(super) struct BoundValue {
    pub(super) child: BoundChild,
    pub(super) leading: GreenTrivia,
}

#[derive(Clone)]
pub(super) struct Branch {
    pub(super) states: Vec<u32>,
    pub(super) values: Vec<BoundValue>,
    pub(super) token_index: usize,
    pub(super) queued_action: Option<Action>,
    pub(super) disable_fused: bool,
    pub(super) missing_attempts: Vec<(u32, usize)>,
    pub(super) missing_positions: Vec<u32>,
    pub(super) recovery_diagnostics: Vec<CoreDiagnostic>,
    pub(super) pending_automatic_semicolon: bool,
    pub(super) automatic_semicolon_attempted: bool,
    pub(super) last_terminal: Option<TerminalId>,
    /// True only at a lookahead-free token boundary (initial state or directly
    /// after a shift, before any reduction uses the next lookahead token).
    pub(super) shift_boundary: bool,
}

impl Branch {
    fn enqueue_retained_roots(
        &self,
        seen: &mut std::collections::HashSet<usize>,
        stack: &mut Vec<Arc<GreenNode>>,
    ) {
        for value in &self.values {
            match &value.child {
                BoundChild::Tree(GreenChild::Node { node, .. }) => {
                    if seen.insert(Arc::as_ptr(node) as usize) {
                        stack.push(Arc::clone(node));
                    }
                }
                BoundChild::Tree(GreenChild::Token(_)) | BoundChild::SequenceEmpty => {}
                BoundChild::SequenceOne(GreenChild::Node { node, .. }) => {
                    if seen.insert(Arc::as_ptr(node) as usize) {
                        stack.push(Arc::clone(node));
                    }
                }
                BoundChild::SequenceOne(GreenChild::Token(_)) => {}
                BoundChild::Sequence(sequence) => {
                    for child in &sequence.children {
                        if let GreenChild::Node { node, .. } = child
                            && seen.insert(Arc::as_ptr(node) as usize)
                        {
                            stack.push(Arc::clone(node));
                        }
                    }
                }
            }
        }
    }

    /// Approximate uniquely retained bytes of shared `Arc<GreenNode>` values
    /// reachable from this branch's semantic stack. The shared `seen`/`stack`
    /// scratch allows callers to count nodes shared across checkpoints once.
    pub(super) fn accumulate_retained_node_bytes(
        &self,
        seen: &mut std::collections::HashSet<usize>,
        stack: &mut Vec<Arc<GreenNode>>,
    ) -> usize {
        self.enqueue_retained_roots(seen, stack);
        let mut total = 0usize;
        while let Some(node) = stack.pop() {
            total = total
                .saturating_add(std::mem::size_of::<GreenNode>())
                .saturating_add(node.children.heap_children_bytes());
            for child in node.children.iter() {
                if let GreenChild::Node { node, .. } = child
                    && seen.insert(Arc::as_ptr(node) as usize)
                {
                    stack.push(Arc::clone(node));
                }
            }
        }
        total
    }

    /// Approximate uniquely retained bytes of `Arc<GreenNode>` values held on
    /// this branch's semantic stack (including descendants).
    pub(super) fn checkpoint_retained_node_bytes(&self) -> usize {
        let mut seen: std::collections::HashSet<usize> = std::collections::HashSet::new();
        let mut stack: Vec<Arc<GreenNode>> = Vec::new();
        self.accumulate_retained_node_bytes(&mut seen, &mut stack)
    }

    pub(super) fn checkpoint_state_bytes(&self) -> usize {
        self.states.capacity() * std::mem::size_of::<u32>()
            + self.values.capacity() * std::mem::size_of::<BoundValue>()
            + self
                .values
                .iter()
                .map(|value| {
                    let child = match &value.child {
                        BoundChild::Sequence(sequence) => {
                            sequence.children.capacity() * std::mem::size_of::<GreenChild>()
                        }
                        BoundChild::Tree(_)
                        | BoundChild::SequenceEmpty
                        | BoundChild::SequenceOne(_) => 0,
                    };
                    let leading = match &value.leading {
                        GreenTrivia::Many(items) => {
                            items.capacity() * std::mem::size_of::<GreenChild>()
                        }
                        GreenTrivia::Empty | GreenTrivia::One(_) => 0,
                    };
                    child.saturating_add(leading)
                })
                .sum::<usize>()
            + self.missing_attempts.capacity() * std::mem::size_of::<(u32, usize)>()
            + self.missing_positions.capacity() * std::mem::size_of::<u32>()
            + self.recovery_diagnostics.capacity() * std::mem::size_of::<CoreDiagnostic>()
    }
}
