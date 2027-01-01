//! Bounded lowering for local variable declarations in top-level control
//! blocks. Callable bodies remain owned by their existing lowering boundary.

use crate::engine::facts::DeclarationFact;
use crate::engine::schema::LanguageSpec;
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;

pub(super) fn lower_control_block_variables(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    visit(spec, source, node, base, false, out)
}

fn visit(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    in_control_scope: bool,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let kind = spec.node_name(node.kind)?;
    if matches!(
        kind,
        "function_declaration" | "function_expression" | "arrow_function" | "method_definition"
    ) {
        return Some(());
    }

    let in_control_scope = in_control_scope
        || matches!(
            kind,
            "if_statement"
                | "for_statement"
                | "while_statement"
                | "do_statement"
                | "switch_statement"
                | "try_statement"
                | "catch_clause"
                | "case_clause"
                | "statement_block"
        );
    if in_control_scope && kind == "variable_declaration" {
        let end = base.checked_add(node.width)?;
        if out.iter().any(|fact| fact.range == Span::new(base, end)) {
            return Some(());
        }
        let parent = out
            .iter()
            .enumerate()
            .filter(|(_, fact)| fact.range.start <= base && fact.range.end >= end)
            .min_by_key(|(_, fact)| fact.range.end.saturating_sub(fact.range.start))
            .and_then(|(index, _)| u32::try_from(index).ok());
        let mut nested = Vec::new();
        if super::declarations::lower_variable(spec, source, node, base, base, None, &mut nested)
            .is_some()
        {
            let offset = u32::try_from(out.len()).ok()?;
            for fact in &mut nested {
                fact.parent = match fact.parent {
                    Some(local_parent) => Some(offset.checked_add(local_parent)?),
                    None => parent,
                };
            }
            out.extend(nested);
        }
        return Some(());
    }

    let mut offset = base;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Node { node: nested, .. } => {
                visit(spec, source, nested, offset, in_control_scope, out)?;
                offset = offset.checked_add(nested.width)?;
            }
            GreenChild::Token(token) => offset = offset.checked_add(token.width)?,
        }
    }
    Some(())
}
