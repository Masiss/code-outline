//! Vue/Svelte declaration ownership: document nodes stay problem-owned;
//! embedded script blocks delegate declaration lowering to the existing
//! JavaScript/TypeScript Core frontend and remap spans into document offsets.

use crate::engine::budget::ParseBudget;
use crate::engine::facts::{DeclarationFact, DeclarationLowering};
use crate::engine::frontend::{Frontend, ParsePlan, parse};
use crate::engine::schema::LanguageSpec;
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;

pub(crate) struct ComponentDeclarationLowering;

static COMPONENT_DECLARATION_LOWERING: ComponentDeclarationLowering = ComponentDeclarationLowering;

pub(crate) fn lowering() -> &'static dyn DeclarationLowering {
    &COMPONENT_DECLARATION_LOWERING
}

fn lower_item_with_budget(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    budget: &mut ParseBudget,
) -> Option<Vec<DeclarationFact>> {
    if spec.node_name(node.kind) != Some("script_element") {
        return Some(Vec::new());
    }
    let mut open_text = None;
    let mut content = None;
    let mut offset = base;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Token(token) => {
                let span = Span::new(offset, offset.saturating_add(token.width));
                offset = span.end;
                let text = source.get(span.start as usize..span.end as usize);
                match spec.token_name(token.kind) {
                    Some("open_tag") => open_text = text,
                    Some("script_content") => content = Some(span),
                    _ => {}
                }
            }
            GreenChild::Node { node: child, .. } => offset = offset.saturating_add(child.width),
        }
    }
    let Some(content) = content else {
        return Some(Vec::new());
    };
    let Some(open_text) = open_text else {
        return Some(Vec::new());
    };
    let (language, unsupported) = crate::engine::regions::script_language(open_text);
    let Some(language) = language else {
        let _ = unsupported;
        return Some(Vec::new());
    };
    let frontend: &'static dyn Frontend = crate::engine::registry::find(language)?;
    let text = source.get(content.start as usize..content.end as usize)?;
    if text.trim().is_empty() {
        return Some(Vec::new());
    }

    let used = budget.counters();
    let diagnostic_count = u32::try_from(used.diagnostics_stored).unwrap_or(u32::MAX);
    let limits = crate::engine::api::remaining_limits(budget.limits(), &used, diagnostic_count);
    let result = parse(frontend, text, ParsePlan::FullSyntax, limits).ok()?;
    if !budget.merge_work(&result.work) || !result.status.is_success() {
        return None;
    }
    let facts = crate::engine::facts::declaration_facts_from_tree_with_budget(
        frontend,
        text,
        &result.tree,
        budget,
    )?;
    let mut shifted = Vec::with_capacity(facts.len());
    for fact in facts {
        shifted.push(shift_fact(fact, content.start)?);
    }
    Some(shifted)
}

fn shift(span: Span, delta: u32) -> Option<Span> {
    Some(Span::new(
        span.start.checked_add(delta)?,
        span.end.checked_add(delta)?,
    ))
}

fn shift_fact(mut fact: DeclarationFact, delta: u32) -> Option<DeclarationFact> {
    fact.name = shift(fact.name, delta)?;
    fact.range = shift(fact.range, delta)?;
    fact.signature = shift(fact.signature, delta)?;
    if let Some(documentation) = fact.documentation {
        fact.documentation = shift(documentation, delta);
    }
    Some(fact)
}

impl DeclarationLowering for ComponentDeclarationLowering {
    fn item_declaration_facts(
        &self,
        spec: &LanguageSpec,
        source: &str,
        node: &GreenNode,
        base: u32,
        _leading_documentation: Option<Span>,
        budget: &mut ParseBudget,
    ) -> Option<Vec<DeclarationFact>> {
        lower_item_with_budget(spec, source, node, base, budget)
    }
}
