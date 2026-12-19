// Shared semantic-construction branch/frame state and tree building.
// Semantic node construction, field/trivia ownership and action application
// for the F3 qualification spike.

use super::*;
use crate::engine::grammar::lr::{Action, ParseTable};
use crate::engine::grammar::runtime::{LrDiagnostic, RuntimeToken};
use crate::engine::grammar::{ProductionId, StateId, provenance_digest};
use crate::span::Span;
use std::collections::BTreeSet;

#[derive(Clone)]
pub(super) struct Frame {
    pub(super) state: StateId,
    pub(super) value: Option<SemanticNodeId>,
}

#[derive(Clone)]
pub(super) struct Branch {
    pub(super) id: u32,
    pub(super) stack: Vec<Frame>,
    pub(super) index: usize,
    pub(super) cursor: u32,
    pub(super) nodes: Vec<SemanticNode>,
    pub(super) orphans: Vec<SemanticNodeId>,
    pub(super) used_productions: BTreeSet<ProductionId>,
    pub(super) recovered: bool,
    pub(super) diagnostics: Vec<LrDiagnostic>,
}

pub(super) enum ApplyResult {
    Continue,
    Accept(SemanticNodeId),
    Reject(&'static str),
}

fn span_digest<const PROFILE: bool>(
    source: &str,
    span: Span,
    profile: &mut SemanticProfile,
) -> u64 {
    let bytes = source.get(span.start as usize..span.end as usize);
    if PROFILE {
        profile.content_digest_calls += 1;
        profile.content_digest_bytes_hashed += bytes.map_or(0, |bytes| bytes.len() as u64);
    }
    bytes.map_or(0, |bytes| provenance_digest(bytes.as_bytes()))
}

pub(super) fn update_stack_peak(work: &mut SemanticWork, stack_len: usize) {
    let len = stack_len.min(u32::MAX as usize) as u32;
    work.semantic_frames_peak = work.semantic_frames_peak.max(len);
    work.peak_stack_entries = work.peak_stack_entries.max(len);
    work.stack_bytes_peak = work.stack_bytes_peak.max(stack_len.saturating_mul(4));
    work.semantic_stack_bytes_peak = work
        .semantic_stack_bytes_peak
        .max(stack_len.saturating_mul(std::mem::size_of::<Frame>()));
}

fn push_node(
    branch: &mut Branch,
    work: &mut SemanticWork,
    mut node: SemanticNode,
) -> SemanticNodeId {
    let id = branch.nodes.len() as SemanticNodeId;
    node.id = id;
    branch.nodes.push(node);
    work.nodes_created += 1;
    id
}

#[allow(clippy::too_many_arguments)]
fn make_terminal_node<const PROFILE: bool>(
    branch: &mut Branch,
    work: &mut SemanticWork,
    profile: &mut SemanticProfile,
    source: &str,
    token: RuntimeToken,
    token_index: usize,
    entry_state: StateId,
    exit_state: StateId,
) -> SemanticNodeId {
    let leading = if branch.cursor < token.span.start {
        vec![Span::new(branch.cursor, token.span.start)]
    } else {
        Vec::new()
    };
    let start = branch.cursor.min(token.span.start);
    let span = Span::new(start, token.span.end.max(token.span.start));
    branch.cursor = branch.cursor.max(token.span.end);
    push_node(
        branch,
        work,
        SemanticNode {
            id: 0,
            kind: SemanticNodeKind::Terminal(token.terminal),
            span,
            content_span: Some(token.span),
            content_digest: span_digest::<PROFILE>(source, span, profile),
            leading_trivia: leading,
            trailing_trivia: Vec::new(),
            children: Vec::new(),
            fields: Vec::new(),
            token_range: (
                u32::try_from(token_index).unwrap_or(u32::MAX),
                u32::try_from(token_index.saturating_add(1)).unwrap_or(u32::MAX),
            ),
            entry_state: Some(entry_state),
            exit_state: Some(exit_state),
            branch_id: branch.id,
        },
    )
}

pub(super) fn make_error_node<const PROFILE: bool>(
    branch: &mut Branch,
    work: &mut SemanticWork,
    profile: &mut SemanticProfile,
    source: &str,
    token: RuntimeToken,
    token_index: usize,
    state: StateId,
) -> SemanticNodeId {
    let leading = if branch.cursor < token.span.start {
        vec![Span::new(branch.cursor, token.span.start)]
    } else {
        Vec::new()
    };
    let start = branch.cursor.min(token.span.start);
    let span = Span::new(start, token.span.end.max(token.span.start));
    branch.cursor = branch.cursor.max(token.span.end);
    if PROFILE {
        profile.error_nodes_created += 1;
    }
    let id = push_node(
        branch,
        work,
        SemanticNode {
            id: 0,
            kind: SemanticNodeKind::Error,
            span,
            content_span: Some(token.span),
            content_digest: span_digest::<PROFILE>(source, span, profile),
            leading_trivia: leading,
            trailing_trivia: Vec::new(),
            children: Vec::new(),
            fields: Vec::new(),
            token_range: (
                u32::try_from(token_index).unwrap_or(u32::MAX),
                u32::try_from(token_index.saturating_add(1)).unwrap_or(u32::MAX),
            ),
            entry_state: Some(state),
            exit_state: None,
            branch_id: branch.id,
        },
    );
    branch.orphans.push(id);
    id
}

#[allow(clippy::too_many_arguments)]
fn make_production_node<const PROFILE: bool>(
    branch: &mut Branch,
    work: &mut SemanticWork,
    profile: &mut SemanticProfile,
    source: &str,
    spec: &SemanticSpec,
    production: ProductionId,
    children: Vec<SemanticNodeId>,
    entry_state: StateId,
    exit_state: StateId,
) -> SemanticNodeId {
    let mut fields = Vec::new();
    for (child_index, child_id) in children.iter().enumerate() {
        if PROFILE {
            profile.child_scan_visits += 1;
            profile.field_lookup_calls += 1;
        }
        if let Some(field) = spec.field_for(production, child_index) {
            fields.push(SemanticField {
                field,
                child_index: child_index as u32,
                node: *child_id,
            });
        }
    }
    let span = if children.is_empty() {
        Span::new(branch.cursor, branch.cursor)
    } else {
        if PROFILE {
            profile.child_scan_visits += children.len() as u64 * 2;
            profile.node_index_accesses += children.len() as u64 * 2;
        }
        let start = children
            .iter()
            .map(|child| branch.nodes[*child as usize].span.start)
            .min()
            .unwrap_or(branch.cursor);
        let end = children
            .iter()
            .map(|child| branch.nodes[*child as usize].span.end)
            .max()
            .unwrap_or(branch.cursor);
        Span::new(start, end)
    };
    let token_range = if children.is_empty() {
        let index = u32::try_from(branch.index).unwrap_or(u32::MAX);
        (index, index)
    } else {
        if PROFILE {
            profile.child_scan_visits += children.len() as u64 * 2;
            profile.node_index_accesses += children.len() as u64 * 2;
        }
        let start = children
            .iter()
            .map(|child| branch.nodes[*child as usize].token_range.0)
            .min()
            .unwrap_or(0);
        let end = children
            .iter()
            .map(|child| branch.nodes[*child as usize].token_range.1)
            .max()
            .unwrap_or(start);
        (start, end)
    };
    push_node(
        branch,
        work,
        SemanticNode {
            id: 0,
            kind: SemanticNodeKind::Production(production),
            span,
            content_span: None,
            content_digest: span_digest::<PROFILE>(source, span, profile),
            leading_trivia: Vec::new(),
            trailing_trivia: Vec::new(),
            children,
            fields,
            token_range,
            entry_state: Some(entry_state),
            exit_state: Some(exit_state),
            branch_id: branch.id,
        },
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn apply_action<const PROFILE: bool>(
    table: &ParseTable,
    tokens: &[RuntimeToken],
    source: &str,
    spec: &SemanticSpec,
    branch: &mut Branch,
    work: &mut SemanticWork,
    profile: &mut SemanticProfile,
    action: Action,
    max_stack_entries: usize,
    max_steps: u64,
) -> ApplyResult {
    match action {
        Action::Shift(target_state) => {
            if work.steps >= max_steps {
                return ApplyResult::Reject("max_steps");
            }
            let Some(token) = tokens.get(branch.index).copied() else {
                return ApplyResult::Reject("shift_missing_token");
            };
            let entry_state = branch.stack.last().map_or(0, |frame| frame.state);
            let node = make_terminal_node::<PROFILE>(
                branch,
                work,
                profile,
                source,
                token,
                branch.index,
                entry_state,
                target_state,
            );
            branch.stack.push(Frame {
                state: target_state,
                value: Some(node),
            });
            branch.index += 1;
            work.shifts += 1;
            let len = branch.stack.len();
            update_stack_peak(work, len);
            if len > max_stack_entries {
                return ApplyResult::Reject("max_stack_entries");
            }
            ApplyResult::Continue
        }
        Action::Reduce(production) => {
            let Some(&rhs_len) = table.production_rhs_len.get(production as usize) else {
                return ApplyResult::Reject("invalid_reduction");
            };
            let rhs_len = rhs_len as usize;
            if branch.stack.len() <= rhs_len {
                return ApplyResult::Reject("stack_underflow");
            }
            let mut children = Vec::with_capacity(rhs_len);
            for _ in 0..rhs_len {
                let frame = branch.stack.pop();
                let Some(frame) = frame else {
                    return ApplyResult::Reject("stack_underflow");
                };
                let Some(value) = frame.value else {
                    return ApplyResult::Reject("missing_semantic_value");
                };
                children.push(value);
            }
            children.reverse();
            let entry_state = branch.stack.last().map_or(0, |frame| frame.state);
            let Some(&lhs) = table.production_lhs.get(production as usize) else {
                return ApplyResult::Reject("invalid_production_lhs");
            };
            let Some(next_state) = table.goto(entry_state, lhs) else {
                return ApplyResult::Reject("missing_goto");
            };
            let node = make_production_node::<PROFILE>(
                branch,
                work,
                profile,
                source,
                spec,
                production,
                children,
                entry_state,
                next_state,
            );
            branch.stack.push(Frame {
                state: next_state,
                value: Some(node),
            });
            if PROFILE {
                profile.used_production_inserts += 1;
            }
            branch.used_productions.insert(production);
            work.reductions += 1;
            if rhs_len == 0 {
                let len = branch.stack.len();
                update_stack_peak(work, len);
                if len > max_stack_entries {
                    return ApplyResult::Reject("max_stack_entries");
                }
            }
            ApplyResult::Continue
        }
        Action::Accept => {
            let Some(node) = branch.stack.last().and_then(|frame| frame.value) else {
                return ApplyResult::Reject("accept_missing_value");
            };
            ApplyResult::Accept(node)
        }
    }
}

pub(super) fn finalize_tree<const PROFILE: bool>(
    branch: &Branch,
    accepted: SemanticNodeId,
    source: &str,
    source_len: u32,
    token_count: usize,
    profile: &mut SemanticProfile,
) -> SemanticTree {
    let nodes = branch.nodes.clone();
    let mut children = Vec::new();
    let mut fields = Vec::new();
    children.push(accepted);
    fields.push(SemanticField {
        field: 0,
        child_index: 0,
        node: accepted,
    });
    let mut orphans = branch.orphans.clone();
    orphans.sort_by_key(|id| nodes[*id as usize].span.start);
    for orphan in orphans {
        if !children.contains(&orphan) {
            children.push(orphan);
        }
    }
    let trailing = if branch.cursor < source_len {
        vec![Span::new(branch.cursor, source_len)]
    } else {
        Vec::new()
    };
    let root_id = nodes.len() as SemanticNodeId;
    let root = SemanticNode {
        id: root_id,
        kind: SemanticNodeKind::Root,
        span: Span::new(0, source_len),
        content_span: None,
        content_digest: {
            if PROFILE {
                profile.content_digest_calls += 1;
                profile.content_digest_bytes_hashed += source.len() as u64;
            }
            provenance_digest(source.as_bytes())
        },
        leading_trivia: Vec::new(),
        trailing_trivia: trailing,
        children,
        fields,
        token_range: (0, u32::try_from(token_count).unwrap_or(u32::MAX)),
        entry_state: Some(0),
        exit_state: None,
        branch_id: branch.id,
    };
    let tree = SemanticTree {
        branch_id: branch.id,
        nodes,
        root: root_id,
        accepted: Some(accepted),
        source_len,
    };
    let mut tree = tree;
    tree.nodes.push(root);
    tree
}

// Shared immutable artifact assembly for generated grammar frontends.
//
// One owner constructs the terminal map, dense runtime table, fused semantic
// tables, schema binding, and validates the binding once at process artifact
// initialization. Generated frontends consume these immutable artifacts rather
// than repeating compatible-table/schema validation per item or document.

use super::coretree_binding::{GrammarSchemaBinding, ValidatedEntry, validate_entry_binding};
use crate::engine::grammar::Grammar;
use crate::engine::grammar::TerminalId;
use crate::engine::grammar::codegen::GeneratedDenseTableData;
use crate::engine::grammar::runtime::compact_fused::FusedSemanticTables;
use crate::engine::schema::LanguageSpec;
use std::collections::HashMap;

pub(crate) struct GeneratedArtifacts {
    pub(crate) terminal_ids: HashMap<String, TerminalId>,
    pub(crate) table: ParseTable,
    pub(crate) fused: FusedSemanticTables,
    pub(crate) binding: GrammarSchemaBinding,
    pub(crate) spec: &'static LanguageSpec,
}

impl GeneratedArtifacts {
    pub(crate) fn validated_entry(&self) -> ValidatedEntry<'_> {
        ValidatedEntry::trusted(&self.table, &self.binding, self.spec)
    }
}

/// Build and validate immutable generated-language artifacts once.
///
/// `table_data` and `grammar` are both emitted by `grammar_codegen`; the
/// closure maps grammar productions/terminals onto the production schema.
pub(crate) fn build_generated_artifacts<F>(
    grammar: &Grammar,
    table_data: GeneratedDenseTableData<'static>,
    spec: &'static LanguageSpec,
    build_binding: F,
) -> GeneratedArtifacts
where
    F: FnOnce(
        &Grammar,
        &ParseTable,
        &'static LanguageSpec,
        &HashMap<String, TerminalId>,
    ) -> GrammarSchemaBinding,
{
    let terminal_ids = terminal_ids(grammar);
    let table = table_data.to_parse_table();
    let fused = FusedSemanticTables::build(&table);
    let binding = build_binding(grammar, &table, spec, &terminal_ids);
    validate_entry_binding(&table, &binding, spec)
        .expect("generated artifact binding must validate against its table/schema");
    GeneratedArtifacts {
        terminal_ids,
        table,
        fused,
        binding,
        spec,
    }
}

fn terminal_ids(grammar: &Grammar) -> HashMap<String, TerminalId> {
    grammar
        .terminals
        .iter()
        .enumerate()
        .filter_map(|(index, name)| {
            TerminalId::try_from(index)
                .ok()
                .map(|terminal| (name.clone(), terminal))
        })
        .collect()
}
