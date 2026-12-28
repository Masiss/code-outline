//! Clean item-summary parsing helpers for DiagnosticSession.

use std::sync::Arc;

use crate::engine::budget::{ParseBudget, ParseLimits, WorkCounters};
use crate::engine::cancel::CancelToken;
use crate::engine::diagnostics::ParseStatus;
use crate::engine::facts::{DeclarationFact, DeclarationLowering};
use crate::engine::frontend::{Frontend, ParsePlan};
use crate::engine::frontend_opaque::collect_opaque_regions;
use crate::engine::lex::validate_lossless_tokens;
use crate::engine::lex_incremental::LexDocument;
use crate::engine::schema::NodeFlags;
use crate::engine::tree::CoreTree;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct ItemRange {
    pub(super) start_tok: u32,
    pub(super) end_tok: u32,
}

#[derive(Clone, Debug)]
pub(super) struct SummaryState {
    pub(super) source: Arc<str>,
    pub(super) lex: Arc<LexDocument>,
    pub(super) items: Vec<ItemRange>,
    pub(super) declaration_facts: Option<Vec<DeclarationFact>>,
    pub(super) item_fact_counts: Option<Vec<u32>>,
    pub(super) work: WorkCounters,
}

pub(super) enum Reject {
    NotClean,
}

type CleanItems = (
    Vec<ItemRange>,
    WorkCounters,
    Option<Vec<DeclarationFact>>,
    Option<Vec<u32>>,
);

fn note_documentation_trivia(
    frontend: &'static dyn Frontend,
    token: crate::engine::lex::LosslessToken,
    pending: &mut Option<crate::span::Span>,
) {
    match frontend.spec().token_name(token.kind) {
        Some("doc_comment") => {
            let start = pending.map_or(token.span.start, |span| span.start);
            *pending = Some(crate::span::Span::new(start, token.span.end));
        }
        Some("comment") => *pending = None,
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn clean_item(
    frontend: &'static dyn Frontend,
    source: &str,
    tokens: &[crate::engine::lex::LosslessToken],
    index: usize,
    plan: ParsePlan,
    budget: &mut ParseBudget,
    lowering: Option<&'static dyn DeclarationLowering>,
    leading_documentation: Option<crate::span::Span>,
) -> Result<(ItemRange, usize, Option<Vec<DeclarationFact>>), Reject> {
    let previous_end = if index == 0 {
        0
    } else {
        tokens[index - 1].span.end
    };
    let parsed = frontend
        .parse_top_item_summary(source, tokens, index, plan, budget)
        .map_err(|_| Reject::NotClean)?;
    let next = parsed.next_token;
    if next <= index || next > tokens.len() {
        return Err(Reject::NotClean);
    }
    let expected_width = tokens[next - 1].span.end.saturating_sub(previous_end);
    if parsed.node.width != expected_width
        || parsed.status != ParseStatus::Complete
        || !parsed.diagnostics.is_empty()
        || !parsed.ambiguity_forests.is_empty()
        || parsed.node.flags.intersects(
            NodeFlags::ERROR
                | NodeFlags::RECOVERED
                | NodeFlags::OPAQUE
                | NodeFlags::PARTIAL
                | NodeFlags::CONTEXT_SENSITIVE,
        )
    {
        return Err(Reject::NotClean);
    }
    if frontend.may_produce_opaque_regions_with_tokens(plan, &tokens[index..next]) {
        let tree = CoreTree::new(Arc::clone(&parsed.node));
        if !collect_opaque_regions(&tree).is_empty() {
            return Err(Reject::NotClean);
        }
    }
    let facts = lowering.and_then(|lowering| {
        lowering.item_declaration_facts(
            frontend.spec(),
            source,
            &parsed.node,
            previous_end,
            leading_documentation,
        )
    });
    let item_tokens = (next - index) as u64;
    let item_bytes = tokens[next - 1].span.end.saturating_sub(previous_end);
    budget.record_reparsed_tokens(item_tokens);
    budget.record_reparsed_bytes(u64::from(item_bytes));
    Ok((
        ItemRange {
            start_tok: index as u32,
            end_tok: next as u32,
        },
        next,
        facts,
    ))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn parse_clean_items(
    frontend: &'static dyn Frontend,
    source: &str,
    tokens: &[crate::engine::lex::LosslessToken],
    start_index: usize,
    end_index: usize,
    plan: ParsePlan,
    limits: ParseLimits,
    cancel: Option<&CancelToken>,
    lowering: Option<&'static dyn DeclarationLowering>,
) -> Result<CleanItems, Reject> {
    if start_index > end_index || end_index > tokens.len() {
        return Err(Reject::NotClean);
    }
    let _event_buffer_scope = crate::engine::events::EventBufferPoolGuard::new();
    let mut budget = ParseBudget::new_with_cancel(limits, source.len(), cancel.cloned());
    budget.inspect(source.len() as u64);
    budget.record_lex_bytes(source.len() as u64);
    let mut items = Vec::new();
    let mut declaration_facts: Option<Vec<DeclarationFact>> = lowering.map(|_| Vec::new());
    let mut item_fact_counts: Option<Vec<u32>> = lowering.map(|_| Vec::new());
    let mut index = start_index;
    let mut pending_documentation: Option<crate::span::Span> = None;
    while index < end_index {
        while index < end_index
            && (tokens[index].is_trivia() || frontend.is_item_boundary_layout_token(tokens[index]))
        {
            if !budget.token(0) {
                return Err(Reject::NotClean);
            }
            if tokens[index].is_trivia() {
                note_documentation_trivia(frontend, tokens[index], &mut pending_documentation);
            } else {
                pending_documentation = None;
            }
            budget.record_reparsed_bytes(u64::from(tokens[index].width()));
            index += 1;
        }
        if budget.is_halted() {
            return Err(Reject::NotClean);
        }
        if index >= end_index {
            break;
        }
        let (item, next, facts) = clean_item(
            frontend,
            source,
            tokens,
            index,
            plan,
            &mut budget,
            lowering.filter(|_| declaration_facts.is_some()),
            pending_documentation,
        )?;
        if facts.as_ref().is_some_and(|facts| !facts.is_empty()) {
            pending_documentation = None;
        }
        if let Some(collected) = declaration_facts.as_mut() {
            match facts {
                Some(item_facts) => {
                    let count = u32::try_from(item_facts.len()).ok();
                    let base = u32::try_from(collected.len()).ok();
                    let mut ok = count.is_some();
                    for mut fact in item_facts {
                        if let Some(parent) = fact.parent {
                            let Some(shifted) = base.and_then(|base| base.checked_add(parent))
                            else {
                                ok = false;
                                break;
                            };
                            fact.parent = Some(shifted);
                        }
                        collected.push(fact);
                    }
                    if ok {
                        if let (Some(counts), Some(count)) = (item_fact_counts.as_mut(), count) {
                            counts.push(count);
                        }
                    } else {
                        declaration_facts = None;
                        item_fact_counts = None;
                    }
                }
                None => {
                    declaration_facts = None;
                    item_fact_counts = None;
                }
            }
        } else {
            item_fact_counts = None;
        }
        items.push(item);
        index = next;
        if budget.is_halted() {
            return Err(Reject::NotClean);
        }
    }
    while index < end_index
        && (tokens[index].is_trivia() || frontend.is_item_boundary_layout_token(tokens[index]))
    {
        if !budget.token(0) {
            return Err(Reject::NotClean);
        }
        budget.record_reparsed_bytes(u64::from(tokens[index].width()));
        index += 1;
    }
    if index != end_index || budget.is_halted() || budget.status() != ParseStatus::Complete {
        return Err(Reject::NotClean);
    }
    Ok((
        items,
        budget.counters(),
        declaration_facts,
        item_fact_counts,
    ))
}

pub(super) fn build_summary(
    frontend: &'static dyn Frontend,
    source: Arc<str>,
    plan: ParsePlan,
    limits: ParseLimits,
    cancel: Option<&CancelToken>,
    collect_facts: bool,
    precomputed_lex: Option<Arc<LexDocument>>,
) -> Result<SummaryState, Reject> {
    let source_text = source.as_ref();
    if !frontend.document_regions(source_text).is_empty() {
        return Err(Reject::NotClean);
    }
    let lex = precomputed_lex.unwrap_or_else(|| Arc::new(frontend.tokenize_document(source_text)));
    validate_lossless_tokens(source_text, &lex.lexed.tokens).map_err(|_| Reject::NotClean)?;
    if !lex.lexed.diagnostics.is_empty() {
        return Err(Reject::NotClean);
    }
    let lowering = (collect_facts && plan == ParsePlan::FullSyntax)
        .then(|| frontend.declaration_lowering())
        .flatten();
    let (items, work, mut declaration_facts, item_fact_counts) = parse_clean_items(
        frontend,
        source_text,
        &lex.lexed.tokens,
        0,
        lex.lexed.tokens.len(),
        plan,
        limits,
        cancel,
        lowering,
    )?;
    if let (Some(lowering), Some(facts)) = (lowering, declaration_facts.as_mut()) {
        lowering.finalize_facts(frontend.spec(), source_text, facts);
    }
    let has_facts = declaration_facts.is_some();
    Ok(SummaryState {
        source,
        lex,
        items,
        declaration_facts,
        item_fact_counts: if has_facts { item_fact_counts } else { None },
        work,
    })
}

fn shift_span(
    span: crate::span::Span,
    delta: i64,
    minimum_start: u32,
) -> Option<crate::span::Span> {
    if span.start < minimum_start {
        return None;
    }
    let map = |value: u32| -> Option<u32> {
        let mapped = i64::from(value) + delta;
        if mapped < 0 || mapped > i64::from(u32::MAX) {
            None
        } else {
            Some(mapped as u32)
        }
    };
    Some(crate::span::Span::new(map(span.start)?, map(span.end)?))
}

/// Merge retained declaration facts across an incremental summary edit.
/// Returns `(facts, per-item counts)` with `None` when any region is not
/// provably local (touch/ambiguity), so callers fall back to legacy parse.
#[allow(clippy::too_many_arguments)]
pub(super) fn merge_edit_declaration_facts(
    old_facts: Option<&[DeclarationFact]>,
    old_counts: Option<&[u32]>,
    old_item_count: usize,
    prefix_item_count: usize,
    suffix_old_item_indices: &[usize],
    middle_facts: Option<Vec<DeclarationFact>>,
    middle_counts: Option<Vec<u32>>,
    old_source_len: usize,
    new_source_len: usize,
    old_edit_end: u32,
) -> (Option<Vec<DeclarationFact>>, Option<Vec<u32>>) {
    let (Some(old_facts), Some(old_counts)) = (old_facts, old_counts) else {
        return (None, None);
    };
    if old_counts.len() != old_item_count
        || old_counts
            .iter()
            .map(|count| u64::from(*count))
            .sum::<u64>()
            != old_facts.len() as u64
    {
        return (None, None);
    }
    let Some(prefix_fact_end) = old_counts[..prefix_item_count]
        .iter()
        .try_fold(0usize, |total, count| {
            total.checked_add(usize::try_from(*count).ok()?)
        })
    else {
        return (None, None);
    };
    let old_suffix_item_start = suffix_old_item_indices
        .first()
        .copied()
        .unwrap_or(old_item_count);
    let Some(old_suffix_fact_start) = old_counts[..old_suffix_item_start]
        .iter()
        .try_fold(0usize, |total, count| {
            total.checked_add(usize::try_from(*count).ok()?)
        })
    else {
        return (None, None);
    };
    if prefix_fact_end > old_suffix_fact_start || old_suffix_fact_start > old_facts.len() {
        return (None, None);
    }
    let Some(middle_facts) = middle_facts else {
        return (None, None);
    };
    let Some(middle_counts) = middle_counts else {
        return (None, None);
    };
    let Some(middle_fact_len) = u32::try_from(middle_facts.len()).ok() else {
        return (None, None);
    };
    let mut new_facts = Vec::with_capacity(old_facts.len().saturating_add(middle_facts.len()));
    let prefix_fact_u32 = match u32::try_from(prefix_fact_end) {
        Ok(value) => value,
        Err(_) => return (None, None),
    };
    for fact in &old_facts[..prefix_fact_end] {
        if fact.parent.is_some_and(|parent| parent >= prefix_fact_u32) {
            return (None, None);
        }
    }
    new_facts.extend_from_slice(&old_facts[..prefix_fact_end]);
    for mut fact in middle_facts {
        if let Some(parent) = fact.parent {
            let Some(shifted) = prefix_fact_u32.checked_add(parent) else {
                return (None, None);
            };
            fact.parent = Some(shifted);
        }
        new_facts.push(fact);
    }
    let delta = new_source_len as i64 - old_source_len as i64;
    let old_suffix_base = match u32::try_from(old_suffix_fact_start) {
        Ok(value) => value,
        Err(_) => return (None, None),
    };
    let new_suffix_base = match prefix_fact_u32.checked_add(middle_fact_len) {
        Some(value) => value,
        None => return (None, None),
    };
    for fact in &old_facts[old_suffix_fact_start..] {
        let parent = if let Some(parent) = fact.parent {
            if parent < old_suffix_base {
                if parent >= prefix_fact_u32 {
                    return (None, None);
                }
                Some(parent)
            } else {
                let Some(shifted) = new_suffix_base.checked_add(parent - old_suffix_base) else {
                    return (None, None);
                };
                Some(shifted)
            }
        } else {
            None
        };
        let Some(name) = shift_span(fact.name, delta, old_edit_end) else {
            return (None, None);
        };
        let Some(range) = shift_span(fact.range, delta, old_edit_end) else {
            return (None, None);
        };
        let Some(signature) = shift_span(fact.signature, delta, old_edit_end) else {
            return (None, None);
        };
        let documentation = match fact.documentation {
            Some(span) => match shift_span(span, delta, old_edit_end) {
                Some(shifted) => Some(shifted),
                None => return (None, None),
            },
            None => None,
        };
        new_facts.push(DeclarationFact {
            kind: fact.kind,
            name,
            range,
            signature,
            parent,
            opens_scope: fact.opens_scope,
            documentation,
        });
    }
    let mut new_counts =
        Vec::with_capacity(prefix_item_count + middle_counts.len() + suffix_old_item_indices.len());
    new_counts.extend_from_slice(&old_counts[..prefix_item_count]);
    new_counts.extend(middle_counts);
    for index in suffix_old_item_indices {
        new_counts.push(old_counts[*index]);
    }
    (Some(new_facts), Some(new_counts))
}
