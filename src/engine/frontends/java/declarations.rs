//! Java declaration-fact lowering over the generated declaration subset.
//! Names come from the typed header tokens already owned by Java grammar
//! nodes; bodies are never descended into.

use super::lexer::JAVALexerLanguage;
use crate::engine::budget::ParseBudget;
use crate::engine::facts::{DeclarationFact, DeclarationFactKind, DeclarationLowering};
use crate::engine::frontends::decl_common::DeclLexerLanguage;
use crate::engine::frontends::shared::decl_header::syntax_header_tokens;
use crate::engine::frontends::shared::decl_tokens::modifier_start;
use crate::engine::frontends::shared::decl_tokens::{
    SyntaxToken, braced_body_tokens, callable_name, declaration_fact, enum_member_facts,
    enum_member_name_spans, header_before_body, last_identifier_before, name_after_keyword,
    record_component_facts, record_component_name_spans, signature_end, syntax_tokens,
};
use crate::engine::schema::LanguageSpec;
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;

pub(super) struct JavaDeclarationLowering;

pub(super) static JAVA_DECLARATION_LOWERING: JavaDeclarationLowering = JavaDeclarationLowering;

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

fn scope_signature<'a>(
    spec: &LanguageSpec,
    source: &'a str,
    node: &GreenNode,
    base: u32,
) -> (Vec<SyntaxToken<'a>>, u32) {
    let tokens = syntax_tokens(spec, source, node, base);
    let header = header_before_body(&tokens);
    let end = signature_end(header, base.saturating_add(node.width));
    (tokens, end)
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
    let start = modifier_start(
        source,
        base,
        <JAVALexerLanguage as DeclLexerLanguage>::MODIFIERS,
    );
    let range = Span::new(start, base.saturating_add(node.width));
    match kind {
        "class_declaration"
        | "interface_declaration"
        | "enum_declaration"
        | "record_declaration" => {
            let (tokens, sig_end) = scope_signature(spec, source, node, base);
            let header = header_before_body(&tokens);
            let fact_kind = match kind {
                "interface_declaration" => DeclarationFactKind::Interface,
                "enum_declaration" => DeclarationFactKind::Enum,
                _ => DeclarationFactKind::Class,
            };
            let name = name_after_keyword(header, &[kind.split('_').next().unwrap_or("class")])
                .map(|token| token.span);
            let index = name.map(|name| {
                let index = out.len() as u32;
                push(
                    out,
                    fact_kind,
                    name,
                    range,
                    Span::new(start, sig_end),
                    parent,
                );
                index
            });
            if let Some(name) = name {
                let _ = name;
                if let Some(index) = index {
                    if kind == "enum_declaration"
                        && let Some(body) = braced_body_tokens(&tokens)
                    {
                        enum_member_facts(body, Some(index), true, out);
                    }
                    if kind == "record_declaration" {
                        record_component_facts(header, Some(index), out);
                    }
                }
                let mut offset = base;
                for child in node.children.as_slice() {
                    match child {
                        GreenChild::Node { node: child, .. } => {
                            walk(spec, source, child, offset, Some(index.unwrap_or(0)), out)?;
                            offset += child.width;
                        }
                        GreenChild::Token(token) => offset += token.width,
                    }
                }
            } else {
                descend_children(spec, source, node, base, parent, out)?;
            }
            Some(())
        }
        "method_declaration" => {
            let (tokens, sig_end) = scope_signature(spec, source, node, base);
            let header = header_before_body(&tokens);
            if let Some(name) = callable_name(header) {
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
        "field_declaration" => {
            let tokens = syntax_tokens(spec, source, node, base);
            let stop = tokens
                .iter()
                .position(|token| matches!(token.text, "=" | ";"));
            let header = stop.map_or(tokens.as_slice(), |end| &tokens[..end]);
            if let Some(name) = last_identifier_before(header, &[]) {
                let index = out.len() as u32;
                let _ = index;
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
        "package_declaration" | "import_declaration" | "module_declaration" | "block" => Some(()),
        _ => descend_children(spec, source, node, base, parent, out),
    }
}

fn descend_children(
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
    let header = header_before_body(&tokens);
    match kind {
        "class_declaration"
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
                spans.extend(enum_member_name_spans(body, true));
            } else if kind == "record_declaration" {
                spans.extend(record_component_name_spans(header));
            }
            spans
        }
        "method_declaration" => callable_name(header)
            .map(|token| token.span)
            .into_iter()
            .collect(),
        "field_declaration" => {
            let stop = tokens
                .iter()
                .position(|token| matches!(token.text, "=" | ";"));
            let field_header = stop.map_or(tokens.as_slice(), |end| &tokens[..end]);
            last_identifier_before(field_header, &[])
                .map(|token| token.span)
                .into_iter()
                .collect()
        }
        _ => Vec::new(),
    }
}

impl DeclarationLowering for JavaDeclarationLowering {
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
}
