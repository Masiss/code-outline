//! Frontend-owned JavaScript/TypeScript declaration lowering for a strictly
//! bounded clean item subset (top-level function/variable declarations and
//! export wrappers around them). Unsupported forms return `None` so callers
//! fall back to the legacy outline parser; no legacy imports are used.

use crate::engine::facts::{DeclarationFact, DeclarationFactKind, DeclarationLowering};
use crate::engine::schema::LanguageSpec;
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;

fn trim_end(source: &str, mut end: u32) -> u32 {
    while end > 0 && source.as_bytes()[(end - 1) as usize].is_ascii_whitespace() {
        end -= 1;
    }
    end
}

fn declaration_fact(
    kind: DeclarationFactKind,
    name: Span,
    range: Span,
    signature: Span,
) -> DeclarationFact {
    DeclarationFact {
        kind,
        name,
        range,
        signature,
        parent: None,
        opens_scope: false,
        documentation: None,
    }
}

fn lower_function(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    start: u32,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let mut offset = base;
    let mut name: Option<Span> = None;
    let mut body_start: Option<u32> = None;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Node {
                field,
                node: child_node,
            } => {
                let field_name = spec.field_name(*field).unwrap_or("");
                let child_name = spec.node_name(child_node.kind).unwrap_or("");
                if field_name == "name" && child_name == "identifier" {
                    name = Some(Span::new(offset, offset.saturating_add(child_node.width)));
                }
                if field_name == "body" && child_name == "statement_block" {
                    body_start = Some(offset);
                }
                offset = offset.saturating_add(child_node.width);
            }
            GreenChild::Token(token) => offset = offset.saturating_add(token.width),
        }
    }
    let body_start = body_start?;
    if let Some(name) = name {
        let range_end = base.saturating_add(node.width);
        let signature_end = trim_end(source, body_start).max(start);
        out.push(declaration_fact(
            DeclarationFactKind::Function,
            name,
            Span::new(start, range_end),
            Span::new(start, signature_end),
        ));
    }
    Some(())
}

fn lower_variable(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    start: u32,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let mut offset = base;
    let mut declarators = Vec::new();
    for child in node.children.as_slice() {
        match child {
            GreenChild::Node {
                node: child_node, ..
            } => {
                let child_name = spec.node_name(child_node.kind).unwrap_or("");
                if child_name == "variable_declarator" {
                    declarators.push((child_node, offset));
                } else if child_name == "type_annotation" || child_name == "type_parameters" {
                    return None;
                }
                offset = offset.saturating_add(child_node.width);
            }
            GreenChild::Token(token) => offset = offset.saturating_add(token.width),
        }
    }
    if declarators.len() != 1 {
        return None;
    }
    let (declarator, decl_base) = declarators[0];
    let mut decl_offset = decl_base;
    let mut name: Option<Span> = None;
    for child in declarator.children.as_slice() {
        match child {
            GreenChild::Node {
                field,
                node: child_node,
            } => {
                let field_name = spec.field_name(*field).unwrap_or("");
                let child_name = spec.node_name(child_node.kind).unwrap_or("");
                let span = Span::new(decl_offset, decl_offset.saturating_add(child_node.width));
                if field_name == "name" {
                    if child_name != "identifier" {
                        return None;
                    }
                    name = Some(span);
                } else if field_name == "type"
                    || child_name == "type_annotation"
                    || (field_name == "value"
                        && matches!(
                            child_name,
                            "arrow_function" | "function_expression" | "class_expression"
                        ))
                {
                    return None;
                }
                decl_offset = span.end;
            }
            GreenChild::Token(token) => decl_offset = decl_offset.saturating_add(token.width),
        }
    }
    let name = name?;
    let range_end = base.saturating_add(node.width);
    // Legacy multiline initializer continuation heuristics are avoided here.
    if source
        .as_bytes()
        .get(base as usize..range_end as usize)
        .is_some_and(|bytes| bytes.contains(&b'\n') || bytes.contains(&b'\r'))
    {
        return None;
    }
    let keyword = source.get(base as usize..).unwrap_or("");
    if !(keyword.starts_with("const") || keyword.starts_with("let") || keyword.starts_with("var")) {
        return None;
    }
    out.push(declaration_fact(
        DeclarationFactKind::Value,
        name,
        Span::new(start, range_end),
        Span::new(start, name.end),
    ));
    Some(())
}

fn lower_root(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let kind_name = spec.node_name(node.kind)?;
    match kind_name {
        "import_statement" => Some(()),
        "function_declaration" => lower_function(spec, source, node, base, base, out),
        "variable_declaration" => lower_variable(spec, source, node, base, base, out),
        "export_statement" => {
            let mut offset = base;
            let mut child_decl: Option<(&GreenNode, u32, &str)> = None;
            for child in node.children.as_slice() {
                match child {
                    GreenChild::Node {
                        node: child_node, ..
                    } => {
                        let child_kind = spec.node_name(child_node.kind)?;
                        if child_decl.is_some() {
                            return None;
                        }
                        child_decl = Some((child_node, offset, child_kind));
                        offset = offset.saturating_add(child_node.width);
                    }
                    GreenChild::Token(token) => offset = offset.saturating_add(token.width),
                }
            }
            let (child, child_base, child_kind) = child_decl?;
            match child_kind {
                "function_declaration" => {
                    lower_function(spec, source, child, child_base, base, out)
                }
                "variable_declaration" => {
                    lower_variable(spec, source, child, child_base, base, out)
                }
                _ => None,
            }
        }
        _ => None,
    }
}

pub(super) fn item_declaration_facts(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
) -> Option<Vec<DeclarationFact>> {
    let mut facts = Vec::new();
    lower_root(spec, source, node, base, &mut facts)?;
    Some(facts)
}

pub(super) struct JsDeclarationLowering;

pub(super) static JS_DECLARATION_LOWERING: JsDeclarationLowering = JsDeclarationLowering;

impl DeclarationLowering for JsDeclarationLowering {
    fn item_declaration_facts(
        &self,
        spec: &LanguageSpec,
        source: &str,
        node: &GreenNode,
        base: u32,
    ) -> Option<Vec<DeclarationFact>> {
        item_declaration_facts(spec, source, node, base)
    }
}
