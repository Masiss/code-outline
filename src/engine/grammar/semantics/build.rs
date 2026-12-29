// Shared semantic-construction branch/frame state and tree building.
// Semantic node construction, field/trivia ownership and action application
// for the F3 qualification spike.

use super::coretree_binding::{GrammarSchemaBinding, ValidatedEntry, validate_entry_binding};
use super::*;
use crate::engine::grammar::GrammarMetadata;
use crate::engine::grammar::TerminalId;
use crate::engine::grammar::codegen::GeneratedDenseTableData;
use crate::engine::grammar::lr::Action;
use crate::engine::grammar::lr::ParseTable;
use crate::engine::grammar::package::{PackageData, TerminalMap};
use crate::engine::grammar::runtime::compact_fused::FusedSemanticTables;
use crate::engine::grammar::runtime::{LrDiagnostic, RuntimeToken};
use crate::engine::grammar::semantics::coretree_binding::{
    GeneratedRecoveryPolicy, ProductionBehavior, ProductionBinding, RecoveryBinding,
    TerminalBinding,
};
use crate::engine::grammar::{ProductionId, StateId, provenance_digest};
use crate::engine::schema::{LanguageSpec, NodeFlags};
use crate::span::Span;
use std::collections::BTreeSet;
use std::collections::HashMap;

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

pub(crate) struct GeneratedArtifacts {
    pub(crate) terminal_ids: HashMap<&'static str, TerminalId>,
    pub(crate) terminal_map: TerminalMap,
    pub(crate) table: ParseTable,
    pub(crate) fused: FusedSemanticTables,
    pub(crate) binding: GrammarSchemaBinding,
    pub(crate) spec: &'static LanguageSpec,
}

impl GeneratedArtifacts {
    pub(crate) fn validated_entry(&self) -> ValidatedEntry<'_> {
        ValidatedEntry::trusted(&self.table, &self.binding, self.spec)
    }

    pub(crate) fn node_kind(&self, name: &str) -> crate::engine::schema::NodeKindId {
        self.spec
            .node_kinds
            .iter()
            .find(|spec| spec.name == name)
            .map(|spec| spec.id)
            .expect("generated package node kind must exist")
    }
}

/// Build and validate immutable generated-language artifacts once from a
/// resolved language package emitted by `grammar_codegen`.
pub(crate) fn build_package_artifacts(
    base_spec: &'static LanguageSpec,
    grammar: &'static GrammarMetadata<'static>,
    table_data: GeneratedDenseTableData<'static>,
    package: &'static PackageData,
    automatic_semicolon: Option<crate::engine::grammar::package::AutomaticSemicolonSpec>,
) -> GeneratedArtifacts {
    let spec = build_package_spec(base_spec, package);
    crate::engine::schema::validate_spec(spec)
        .into_result()
        .expect("generated package schema must validate");
    let terminal_ids = terminal_ids(grammar);
    let table = table_data.to_parse_table();
    let fused = FusedSemanticTables::build(&table);
    let terminal_map =
        TerminalMap::build_names(grammar.terminals, package.terminal_specs, package.fallbacks)
            .expect("generated package terminal map must validate");
    let terminals = package
        .terminal_specs
        .iter()
        .map(|spec| {
            Some(TerminalBinding {
                token_kind: spec.token_kind,
                flags: spec.flags,
            })
        })
        .collect::<Vec<_>>();
    assert_eq!(
        package.production_kinds.len(),
        grammar.production_count,
        "generated package production behavior count must match grammar"
    );
    assert_eq!(
        package.production_field_offsets.len(),
        grammar.production_count + 1,
        "generated package production field offsets must match grammar"
    );
    let productions = (0..grammar.production_count)
        .map(|index| {
            let kind = package.production_kinds[index];
            let behavior = if kind < 0 {
                ProductionBehavior::Transparent
            } else {
                let start = package.production_field_offsets[index] as usize;
                let end = package.production_field_offsets[index + 1] as usize;
                ProductionBehavior::Node {
                    kind: u16::try_from(kind).expect("node kind fits u16"),
                    fields: package.production_fields[start..end].to_vec(),
                }
            };
            ProductionBinding { behavior }
        })
        .collect::<Vec<_>>();
    let production_flags = vec![NodeFlags::NONE; grammar.production_count];
    let mut binding = GrammarSchemaBinding::bind_entry_with_metadata(
        grammar,
        &table,
        spec,
        package.entry_kind,
        terminals,
        productions,
        production_flags,
        RecoveryBinding {
            error_node_kind: package.recovery.error_node_kind,
            error_node_flags: package.recovery.error_node_flags,
            error_token_kind: package.recovery.error_token_kind,
            error_token_flags: package.recovery.error_token_flags,
            missing_token_kind: package.recovery.missing_token_kind,
            missing_token_flags: package.recovery.missing_token_flags,
        },
    )
    .expect("generated package schema binds grammar");
    if let Some(insertion_terminal) = package.recovery.insertion_terminal {
        binding = binding
            .with_recovery_policy(GeneratedRecoveryPolicy {
                insertion_terminal,
                synchronization_terminals: package.recovery.synchronization_terminals.to_vec(),
                report_sync_token_as_unexpected: package.recovery.report_sync_token_as_unexpected,
                general_insertion: package.recovery.general_insertion,
            })
            .expect("generated package recovery policy binds grammar terminals");
    }
    binding = binding.with_flattened_sequence_kinds(package.recovery.flattened_sequence_kinds);
    binding = binding
        .with_automatic_semicolon(automatic_semicolon)
        .expect("generated package ASI policy binds declared grammar terminals");
    validate_entry_binding(&table, &binding, spec)
        .expect("generated artifact binding must validate against its table/schema");
    GeneratedArtifacts {
        terminal_ids,
        terminal_map,
        table,
        fused,
        binding,
        spec,
    }
}

pub(crate) fn build_package_spec(
    base: &'static LanguageSpec,
    package: &'static PackageData,
) -> &'static LanguageSpec {
    let mut node_kinds = base.node_kinds.to_vec();
    node_kinds.extend_from_slice(package.extra_node_kinds);
    let node_kinds: &'static [crate::engine::schema::NodeKindSpec] =
        Box::leak(node_kinds.into_boxed_slice());
    let mut token_kinds = base.token_kinds.to_vec();
    token_kinds.extend_from_slice(package.extra_token_kinds);
    let token_kinds: &'static [crate::engine::schema::TokenKindSpec] =
        Box::leak(token_kinds.into_boxed_slice());
    let unsupported: &'static [&'static str] =
        Box::leak(package.unsupported.to_vec().into_boxed_slice());
    Box::leak(Box::new(LanguageSpec {
        id: package.id,
        name: package.name,
        schema_version: base.schema_version,
        grammar_schema_version: base.grammar_schema_version,
        node_schema_version: base.node_schema_version,
        outline_projection_version: base.outline_projection_version,
        facts_schema_version: base.facts_schema_version,
        frontend_contract_version: base.frontend_contract_version,
        root_kind: base.root_kind,
        error_kind: base.error_kind,
        node_kinds,
        fields: base.fields,
        token_kinds,
        projection_cuts: base.projection_cuts,
        capabilities: base.capabilities,
        unsupported,
    }))
}

fn terminal_ids(grammar: &GrammarMetadata<'static>) -> HashMap<&'static str, TerminalId> {
    let mut ids = HashMap::with_capacity(grammar.terminals.len());
    for (index, name) in grammar.terminals.iter().enumerate() {
        if let Ok(terminal) = TerminalId::try_from(index) {
            ids.insert(*name, terminal);
        }
    }
    ids
}
