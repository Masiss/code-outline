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
    pub(super) lex: LexDocument,
    pub(super) items: Vec<ItemRange>,
    pub(super) declaration_facts: Option<Vec<DeclarationFact>>,
    pub(super) work: WorkCounters,
}

pub(super) enum Reject {
    NotClean,
}

type CleanItems = (Vec<ItemRange>, WorkCounters, Option<Vec<DeclarationFact>>);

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
        .parse_top_item(source, tokens, index, plan, budget)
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
    let tree = CoreTree::new(Arc::clone(&parsed.node));
    if !collect_opaque_regions(&tree).is_empty() {
        return Err(Reject::NotClean);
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
    let mut budget = ParseBudget::new_with_cancel(limits, source.len(), cancel.cloned());
    budget.inspect(source.len() as u64);
    budget.record_lex_bytes(source.len() as u64);
    let mut items = Vec::new();
    let mut declaration_facts: Option<Vec<DeclarationFact>> = lowering.map(|_| Vec::new());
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
                    let base = u32::try_from(collected.len()).ok();
                    for mut fact in item_facts {
                        if let Some(parent) = fact.parent {
                            let Some(shifted) = base.and_then(|base| base.checked_add(parent))
                            else {
                                declaration_facts = None;
                                break;
                            };
                            fact.parent = Some(shifted);
                        }
                        collected.push(fact);
                    }
                }
                None => declaration_facts = None,
            }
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
    Ok((items, budget.counters(), declaration_facts))
}

pub(super) fn build_summary(
    frontend: &'static dyn Frontend,
    source: Arc<str>,
    plan: ParsePlan,
    limits: ParseLimits,
    cancel: Option<&CancelToken>,
    collect_facts: bool,
) -> Result<SummaryState, Reject> {
    let source_text = source.as_ref();
    if !frontend.document_regions(source_text).is_empty() {
        return Err(Reject::NotClean);
    }
    let lex = frontend.tokenize_document(source_text);
    validate_lossless_tokens(source_text, &lex.lexed.tokens).map_err(|_| Reject::NotClean)?;
    if !lex.lexed.diagnostics.is_empty() {
        return Err(Reject::NotClean);
    }
    let lowering = (collect_facts && plan == ParsePlan::FullSyntax)
        .then(|| frontend.declaration_lowering())
        .flatten();
    let (items, work, declaration_facts) = parse_clean_items(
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
    Ok(SummaryState {
        source,
        lex,
        items,
        declaration_facts,
        work,
    })
}
