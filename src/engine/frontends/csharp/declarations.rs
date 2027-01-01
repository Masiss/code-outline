//! C# declaration-fact lowering over the generated declaration subset.

use super::lexer::MODIFIERS;
use crate::engine::budget::ParseBudget;
use crate::engine::facts::{DeclarationFact, DeclarationFactKind, DeclarationLowering};
use crate::engine::frontends::shared::decl_header::syntax_header_tokens;
use crate::engine::frontends::shared::decl_tokens::modifier_start;
use crate::engine::frontends::shared::decl_tokens::{
    SyntaxToken, braced_body_tokens, callable_name, declaration_fact, enum_member_facts,
    enum_member_name_spans, last_identifier_before, name_after_keyword, record_component_facts,
    record_component_name_spans, signature_end, syntax_tokens,
};
use crate::engine::schema::LanguageSpec;
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;

pub(super) struct CSharpDeclarationLowering;

pub(super) static CSHARP_DECLARATION_LOWERING: CSharpDeclarationLowering =
    CSharpDeclarationLowering;

fn push(
    out: &mut Vec<DeclarationFact>,
    kind: DeclarationFactKind,
    name: Span,
    range: Span,
    signature: Span,
    parent: Option<u32>,
) {
    out.push(declaration_fact(kind, name, range, signature, parent));
}

fn header_tokens<'a>(tokens: &'a [SyntaxToken<'a>]) -> &'a [SyntaxToken<'a>] {
    let mut paren = 0i32;
    let mut bracket = 0i32;
    for (index, token) in tokens.iter().enumerate() {
        match token.text {
            "(" => paren += 1,
            ")" => paren = (paren - 1).max(0),
            "[" => bracket += 1,
            "]" => bracket = (bracket - 1).max(0),
            "{" | "=>" if paren == 0 && bracket == 0 => return &tokens[..index],
            _ => {}
        }
    }
    tokens
}

fn walk(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    parent: Option<u32>,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let kind = spec.node_name(node.kind)?;
    let start = modifier_start(source, base, MODIFIERS);
    let range = Span::new(start, base.saturating_add(node.width));
    let tokens = syntax_tokens(spec, source, node, base);
    let header = header_tokens(&tokens);
    match kind {
        "namespace_declaration" => {
            let keyword = header.iter().position(|token| token.text == "namespace")?;
            let path_tokens: Vec<_> = header[keyword + 1..]
                .iter()
                .copied()
                .take_while(|token| !matches!(token.text, "{" | ";"))
                .collect();
            let index = if let (Some(first), Some(last)) = (path_tokens.first(), path_tokens.last())
            {
                let index = out.len() as u32;
                let sig_end = signature_end(header, range.end);
                push(
                    out,
                    DeclarationFactKind::Module,
                    Span::new(first.span.start, last.span.end),
                    range,
                    Span::new(start, sig_end),
                    parent,
                );
                Some(index)
            } else {
                None
            };
            descend(spec, source, node, base, index.or(parent), out)
        }
        "class_declaration"
        | "struct_declaration"
        | "interface_declaration"
        | "enum_declaration"
        | "record_declaration" => {
            let keyword = kind.split('_').next().unwrap_or("class");
            let name = name_after_keyword(header, &[keyword]);
            let index = name.map(|token| {
                let index = out.len() as u32;
                let fact_kind = match kind {
                    "interface_declaration" => DeclarationFactKind::Interface,
                    "enum_declaration" => DeclarationFactKind::Enum,
                    _ => DeclarationFactKind::Class,
                };
                let sig_end = signature_end(header, range.end);
                push(
                    out,
                    fact_kind,
                    token.span,
                    range,
                    Span::new(start, sig_end),
                    parent,
                );
                index
            });
            if kind == "enum_declaration" {
                if let Some(body) = braced_body_tokens(&tokens) {
                    enum_member_facts(body, index.or(parent), false, out);
                }
                Some(())
            } else {
                if kind == "record_declaration"
                    && let Some(index) = index
                {
                    record_component_facts(header, Some(index), out);
                }
                descend(spec, source, node, base, index.or(parent), out)
            }
        }
        "method_declaration" => {
            if let Some(name) = callable_name(header) {
                let sig_end = signature_end(header, range.end);
                push(
                    out,
                    DeclarationFactKind::Function,
                    name.span,
                    range,
                    Span::new(start, sig_end),
                    parent,
                );
            }
            Some(())
        }
        "property_declaration" | "field_declaration" => {
            let stop = if kind == "field_declaration" {
                header
                    .iter()
                    .position(|token| matches!(token.text, "=" | ";"))
                    .unwrap_or(header.len())
            } else {
                header.len()
            };
            let name_header = &header[..stop];
            if let Some(name) = last_identifier_before(name_header, &[]) {
                push(
                    out,
                    DeclarationFactKind::Value,
                    name.span,
                    range,
                    range,
                    parent,
                );
            }
            Some(())
        }
        "delegate_declaration" => {
            if let Some(name) = callable_name(header) {
                let sig_end = signature_end(header, range.end);
                push(
                    out,
                    DeclarationFactKind::Class,
                    name.span,
                    range,
                    Span::new(start, sig_end),
                    parent,
                );
            }
            Some(())
        }
        "using_directive" | "block" => Some(()),
        _ => descend(spec, source, node, base, parent, out),
    }
}

fn descend(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    parent: Option<u32>,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let mut offset = base;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Node { node: child, .. } => {
                walk(spec, source, child, offset, parent, out)?;
                offset += child.width;
            }
            GreenChild::Token(token) => offset += token.width,
        }
    }
    Some(())
}

pub(super) fn node_name_spans(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
) -> Vec<Span> {
    let Some(kind) = spec.node_name(node.kind) else {
        return Vec::new();
    };
    let tokens = if kind == "enum_declaration" {
        syntax_tokens(spec, source, node, base)
    } else {
        syntax_header_tokens(spec, source, node, base)
    };
    let header = header_tokens(&tokens);
    match kind {
        "namespace_declaration" => header
            .iter()
            .position(|token| token.text == "namespace")
            .and_then(|keyword| {
                let path: Vec<_> = header[keyword + 1..]
                    .iter()
                    .copied()
                    .take_while(|token| !matches!(token.text, "{" | ";"))
                    .collect();
                path.first()
                    .zip(path.last())
                    .map(|(first, last)| Span::new(first.span.start, last.span.end))
            })
            .into_iter()
            .collect(),
        "delegate_declaration" => callable_name(header)
            .map(|token| token.span)
            .into_iter()
            .collect(),
        "class_declaration"
        | "struct_declaration"
        | "interface_declaration"
        | "enum_declaration"
        | "record_declaration" => {
            let mut spans: Vec<Span> =
                name_after_keyword(header, &[kind.split('_').next().unwrap_or("class")])
                    .map(|token| token.span)
                    .into_iter()
                    .collect();
            if kind == "enum_declaration"
                && let Some(body) = braced_body_tokens(&tokens)
            {
                spans.extend(enum_member_name_spans(body, false));
            } else if kind == "record_declaration" {
                spans.extend(record_component_name_spans(header));
            }
            spans
        }
        "method_declaration" => callable_name(header)
            .map(|token| token.span)
            .into_iter()
            .collect(),
        "property_declaration" | "field_declaration" => {
            let stop = if kind == "field_declaration" {
                header
                    .iter()
                    .position(|token| matches!(token.text, "=" | ";"))
                    .unwrap_or(header.len())
            } else {
                header.len()
            };
            last_identifier_before(&header[..stop], &[])
                .map(|token| token.span)
                .into_iter()
                .collect()
        }
        _ => Vec::new(),
    }
}

impl DeclarationLowering for CSharpDeclarationLowering {
    fn item_declaration_facts(
        &self,
        spec: &LanguageSpec,
        source: &str,
        node: &GreenNode,
        base: u32,
        _leading_documentation: Option<Span>,
        _budget: &mut ParseBudget,
    ) -> Option<Vec<DeclarationFact>> {
        let mut out = Vec::new();
        walk(spec, source, node, base, None, &mut out)?;
        Some(out)
    }

    fn finalize_facts(&self, _spec: &LanguageSpec, source: &str, facts: &mut [DeclarationFact]) {
        for module_index in 0..facts.len() {
            if facts[module_index].kind != DeclarationFactKind::Module {
                continue;
            }
            let module_range = facts[module_index].range;
            let Some(range_text) =
                source.get(module_range.start as usize..module_range.end as usize)
            else {
                continue;
            };
            if !range_text.trim_end().ends_with(';') || range_text.contains('{') {
                continue;
            }
            for fact in facts.iter_mut().skip(module_index + 1) {
                if fact.parent.is_none() && fact.range.start >= module_range.end {
                    fact.parent = Some(module_index as u32);
                }
            }
        }
    }
}
