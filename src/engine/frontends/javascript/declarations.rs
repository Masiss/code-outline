//! Frontend-owned JavaScript/TypeScript declaration lowering for a strictly
//! bounded clean item subset (functions, variables, classes/interfaces and
//! members, enums, aliases, namespaces/declare wrappers and export wrappers).
//! Unsupported forms return `None` so callers fall back to the legacy outline
//! parser; no legacy imports are used.

use crate::engine::budget::ParseBudget;
use crate::engine::facts::{DeclarationFact, DeclarationFactKind, DeclarationLowering};
use crate::engine::schema::LanguageSpec;
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;

pub(super) fn trim_end(source: &str, mut end: u32) -> u32 {
    while end > 0 && source.as_bytes()[(end - 1) as usize].is_ascii_whitespace() {
        end -= 1;
    }
    end
}

pub(super) fn declaration_fact(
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

pub(super) struct PatternItem<'a> {
    token: Option<crate::engine::tree::GreenToken>,
    node: Option<&'a GreenNode>,
    pub(super) span: Span,
}

impl PatternItem<'_> {
    pub(super) fn text<'a>(&self, source: &'a str) -> Option<&'a str> {
        let _token = self.token?;
        source.get(self.span.start as usize..self.span.end as usize)
    }
}

pub(super) fn significant_children<'a>(node: &'a GreenNode, base: u32) -> Vec<PatternItem<'a>> {
    let mut items = Vec::new();
    let mut offset = base;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Node {
                node: child_node, ..
            } => {
                let span = Span::new(offset, offset.saturating_add(child_node.width));
                items.push(PatternItem {
                    token: None,
                    node: Some(child_node),
                    span,
                });
                offset = span.end;
            }
            GreenChild::Token(token) => {
                let span = Span::new(offset, offset.saturating_add(token.width));
                offset = span.end;
                if !token.is_trivia() && token.width > 0 {
                    items.push(PatternItem {
                        token: Some(*token),
                        node: None,
                        span,
                    });
                }
            }
        }
    }
    items
}

fn collect_target(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    out: &mut Vec<Span>,
) -> Option<()> {
    let kind = spec.node_name(node.kind)?;
    match kind {
        "identifier" => {
            out.push(Span::new(base, base.saturating_add(node.width)));
            Some(())
        }
        "object_pattern" | "array_pattern" => {
            collect_pattern_bindings(spec, source, node, base, out)
        }
        "spread_element" => {
            let mut offset = base;
            for child in node.children.as_slice() {
                match child {
                    GreenChild::Node { node: inner, .. } => {
                        let span = Span::new(offset, offset.saturating_add(inner.width));
                        collect_target(spec, source, inner, span.start, out)?;
                        offset = span.end;
                    }
                    GreenChild::Token(token) => offset = offset.saturating_add(token.width),
                }
            }
            Some(())
        }
        _ => None,
    }
}

fn collect_pattern_bindings(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    out: &mut Vec<Span>,
) -> Option<()> {
    let kind = spec.node_name(node.kind)?;
    let items = significant_children(node, base);
    let object = kind == "object_pattern";
    if !object && kind != "array_pattern" {
        return None;
    }
    let open = if object { "{" } else { "[" };
    let close = if object { "}" } else { "]" };
    if items.first().and_then(|item| item.text(source)) != Some(open) {
        return None;
    }
    let mut index = 1usize;
    while index < items.len() {
        let item = &items[index];
        if item.node.is_none() && item.token.is_none() {
            index += 1;
            continue;
        }
        if let Some(text) = item.text(source) {
            if text == close {
                return Some(());
            }
            if text == "," {
                index += 1;
                continue;
            }
            if text == "=" {
                return None;
            }
        }
        if let Some(child) = item.node {
            let child_kind = spec.node_name(child.kind)?;
            if object && child_kind != "spread_element" {
                return None;
            }
            if !object
                && child_kind != "spread_element"
                && child_kind != "identifier"
                && child_kind != "object_pattern"
                && child_kind != "array_pattern"
            {
                return None;
            }
            collect_target(spec, source, child, item.span.start, out)?;
            index += 1;
        } else {
            let text = item.text(source)?;
            if !text
                .bytes()
                .next()
                .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_' || byte == b'$')
            {
                return None;
            }
            // Object patterns use direct identifier tokens for shorthand keys;
            // a following ':' makes it a property key with a target value.
            let next = items.get(index + 1).and_then(|item| item.text(source));
            if object && next == Some(":") {
                index += 2;
                let target = items.get(index)?;
                if let Some(child) = target.node {
                    collect_target(spec, source, child, target.span.start, out)?;
                } else {
                    let target_text = target.text(source)?;
                    if !target_text.bytes().next().is_some_and(|byte| {
                        byte.is_ascii_alphabetic() || byte == b'_' || byte == b'$'
                    }) {
                        return None;
                    }
                    out.push(target.span);
                }
                index += 1;
            } else if object {
                out.push(item.span);
                index += 1;
            } else {
                return None;
            }
        }
        // Skip optional default initializer until the next top-level separator.
        if items.get(index).and_then(|item| item.text(source)) == Some("=") {
            index += 1;
            while index < items.len() {
                if let Some(text) = items[index].text(source)
                    && (text == "," || text == close)
                {
                    break;
                }
                index += 1;
            }
        }
        match items.get(index).and_then(|item| item.text(source)) {
            Some(",") => {
                index += 1;
            }
            Some(text) if text == close => {
                return Some(());
            }
            _ => return None,
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn lower_declarator(
    spec: &LanguageSpec,
    source: &str,
    declarator: &GreenNode,
    decl_base: u32,
    declaration_end: u32,
    is_last: bool,
    start: u32,
    parent: Option<u32>,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let mut offset = decl_base;
    let mut name_item: Option<(
        Option<&GreenNode>,
        Option<crate::engine::tree::GreenToken>,
        Span,
    )> = None;
    let mut value_node: Option<(&GreenNode, u32)> = None;
    let mut type_end: Option<u32> = None;
    let mut type_nodes = Vec::new();
    for child in declarator.children.as_slice() {
        match child {
            GreenChild::Node {
                field,
                node: child_node,
            } => {
                let field_name = spec.field_name(*field).unwrap_or("");
                let child_name = spec.node_name(child_node.kind).unwrap_or("");
                let span = Span::new(offset, offset.saturating_add(child_node.width));
                if field_name == "name" {
                    name_item = Some((Some(child_node), None, span));
                } else if field_name == "type" || child_name == "type_annotation" {
                    type_end = Some(span.end);
                    type_nodes.push((child_node, span.start));
                } else if field_name == "value" {
                    value_node = Some((child_node, span.start));
                }
                offset = span.end;
            }
            GreenChild::Token(token) => {
                let span = Span::new(offset, offset.saturating_add(token.width));
                offset = span.end;
                if token.kind != 0 && !token.is_trivia() && name_item.is_none() {
                    // Pattern shorthand pieces are handled through the name
                    // node; a direct non-trivia token before a name field is
                    // not a supported declarator shape.
                }
                let _ = span;
            }
        }
    }
    let (name_node, _name_token, name_span) = name_item?;
    let name_node = name_node?;
    let name_kind = spec.node_name(name_node.kind)?;
    let range_end = if is_last {
        declaration_end
    } else {
        decl_base.saturating_add(declarator.width)
    };
    if name_kind == "identifier" {
        let (kind, sig_end) = match value_node {
            Some((value, value_start)) => {
                let value_kind = spec.node_name(value.kind).unwrap_or("");
                match value_kind {
                    "arrow_function" => {
                        let items = significant_children(value, value_start);
                        let arrow_end = items
                            .iter()
                            .find(|item| item.text(source) == Some("=>"))
                            .map(|item| item.span.end)?;
                        (DeclarationFactKind::Function, arrow_end)
                    }
                    "function_expression" => (DeclarationFactKind::Function, name_span.end),
                    "class_expression" => (
                        DeclarationFactKind::Value,
                        type_end.unwrap_or(name_span.end),
                    ),
                    _ => (
                        DeclarationFactKind::Value,
                        type_end.unwrap_or(name_span.end),
                    ),
                }
            }
            None => (
                DeclarationFactKind::Value,
                type_end.unwrap_or(name_span.end),
            ),
        };
        let mut fact = declaration_fact(
            kind,
            name_span,
            Span::new(start, range_end),
            Span::new(start, sig_end.max(name_span.end)),
        );
        fact.parent = parent;
        out.push(fact);
        let declarator_index = u32::try_from(out.len() - 1).ok()?;
        for (type_node, type_base) in type_nodes {
            super::declarations_types::lower_nested_type_literals(
                spec,
                source,
                type_node,
                type_base,
                declarator_index,
                out,
            )?;
        }
        return Some(());
    }
    if name_kind == "object_pattern" || name_kind == "array_pattern" {
        let value_node = value_node?;
        let value_kind = spec.node_name(value_node.0.kind).unwrap_or("");
        if value_kind == "arrow_function"
            || value_kind == "function_expression"
            || value_kind == "class_expression"
        {
            return None;
        }
        let mut bindings = Vec::new();
        collect_pattern_bindings(spec, source, name_node, name_span.start, &mut bindings)?;
        if bindings.is_empty() {
            return None;
        }
        for binding in bindings {
            let mut fact = declaration_fact(
                DeclarationFactKind::Value,
                binding,
                Span::new(start, range_end),
                Span::new(start, type_end.unwrap_or(name_span.end)),
            );
            fact.parent = parent;
            out.push(fact);
        }
        return Some(());
    }
    None
}

pub(super) fn lower_variable(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    start: u32,
    parent: Option<u32>,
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
                    // Type annotations live on each declarator in Core trees;
                    // unexpected declaration-level annotations fall back.
                    return None;
                }
                offset = offset.saturating_add(child_node.width);
            }
            GreenChild::Token(token) => offset = offset.saturating_add(token.width),
        }
    }
    if declarators.is_empty() {
        return None;
    }
    let keyword = source.get(base as usize..).unwrap_or("");
    if !(keyword.starts_with("const") || keyword.starts_with("let") || keyword.starts_with("var")) {
        return None;
    }
    let declaration_end = base.saturating_add(node.width);
    let last = declarators.len() - 1;
    for (index, (declarator, decl_base)) in declarators.into_iter().enumerate() {
        lower_declarator(
            spec,
            source,
            declarator,
            decl_base,
            declaration_end,
            index == last,
            start,
            parent,
            out,
        )?;
    }
    Some(())
}

fn lower_root(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    leading_documentation: Option<Span>,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    lower_item_with_doc(
        spec,
        source,
        node,
        base,
        base,
        None,
        leading_documentation,
        out,
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn lower_item_with_doc(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    start: u32,
    parent: Option<u32>,
    documentation: Option<Span>,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let before = out.len();
    lower_root_item(spec, source, node, base, start, parent, out)?;
    if let Some(documentation) = documentation
        && let Some(first) = out.get_mut(before)
        && first.documentation.is_none()
    {
        first.documentation = Some(documentation);
    }
    Some(())
}

fn lower_root_item(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    start: u32,
    parent: Option<u32>,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let kind_name = spec.node_name(node.kind)?;
    match kind_name {
        "function_declaration" => super::declarations_types::lower_function_declaration(
            spec, source, node, base, start, parent, out,
        ),
        "class_declaration" => {
            super::declarations_classes::lower_class(spec, source, node, base, start, parent, out)
        }
        "variable_declaration" => lower_variable(spec, source, node, base, start, parent, out),
        "interface_declaration" => super::declarations_classes::lower_interface(
            spec, source, node, base, start, parent, out,
        ),
        "type_alias_declaration" => {
            super::declarations_types::lower_alias(spec, source, node, base, start, parent, out)
        }
        "enum_declaration" => {
            super::declarations_types::lower_enum(spec, source, node, base, start, parent, out)
        }
        "namespace_declaration" => {
            super::declarations_types::lower_namespace(spec, source, node, base, start, parent, out)
        }
        "decorated_declaration" => {
            let mut offset = base;
            let mut declaration: Option<(&GreenNode, u32)> = None;
            for child in node.children.as_slice() {
                match child {
                    GreenChild::Node {
                        node: child_node, ..
                    } => {
                        let child_name = spec.node_name(child_node.kind)?;
                        if child_name != "decorator" {
                            if declaration.is_some() {
                                return None;
                            }
                            declaration = Some((child_node, offset));
                        }
                        offset = offset.saturating_add(child_node.width);
                    }
                    GreenChild::Token(token) => offset = offset.saturating_add(token.width),
                }
            }
            let Some((child, child_base)) = declaration else {
                return Some(());
            };
            lower_root_item(spec, source, child, child_base, child_base, parent, out)
        }
        "export_statement" => {
            let mut offset = base;
            let mut child_decl: Option<(&GreenNode, u32)> = None;
            for child in node.children.as_slice() {
                match child {
                    GreenChild::Node {
                        node: child_node, ..
                    } => {
                        if child_decl.is_some() {
                            return None;
                        }
                        child_decl = Some((child_node, offset));
                        offset = offset.saturating_add(child_node.width);
                    }
                    GreenChild::Token(token) => offset = offset.saturating_add(token.width),
                }
            }
            let Some((child, child_base)) = child_decl else {
                return Some(());
            };
            lower_root_item(spec, source, child, child_base, start, parent, out)
        }
        _ => {
            // Legacy outline treats a top-level statement whose first word is
            // `module`/`namespace` as a module declaration even when it is
            // actually `module.exports = ...`; lower simple module
            // assignments and fall back for complex block bodies.
            let rest = source.get(base as usize..).unwrap_or("");
            let head: String = rest
                .chars()
                .take_while(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '$'))
                .collect();
            if matches!(head.as_str(), "module" | "namespace") {
                if kind_name == "expression_statement" {
                    return super::declarations_types::lower_module_statement(
                        spec, source, node, base, start, parent, out,
                    );
                }
                return None;
            }
            Some(())
        }
    }
}

pub(super) fn item_declaration_facts(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    leading_documentation: Option<Span>,
) -> Option<Vec<DeclarationFact>> {
    let mut facts = Vec::new();
    lower_root(spec, source, node, base, leading_documentation, &mut facts)?;
    super::declarations_classes::lower_object_methods(spec, source, node, base, &mut facts)?;
    super::declarations_nested::lower_control_block_variables(
        spec, source, node, base, &mut facts,
    )?;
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
        leading_documentation: Option<Span>,
        _budget: &mut ParseBudget,
    ) -> Option<Vec<DeclarationFact>> {
        item_declaration_facts(spec, source, node, base, leading_documentation)
    }
}
