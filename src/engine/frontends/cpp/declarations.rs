//! C++ declaration-fact lowering over the generated declaration subset.

use super::lexer::CPPLexerLanguage;
use crate::engine::facts::{DeclarationFact, DeclarationFactKind, DeclarationLowering};
use crate::engine::frontends::decl_common::DeclLexerLanguage;
use crate::engine::frontends::shared::decl_tokens::modifier_start;
use crate::engine::frontends::shared::decl_tokens::{
    SyntaxToken, callable_name, header_before_body, header_signature_end, last_identifier_before,
    name_after_keyword, syntax_tokens,
};
use crate::engine::schema::LanguageSpec;
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;

pub(super) struct CppDeclarationLowering;

pub(super) static CPP_DECLARATION_LOWERING: CppDeclarationLowering = CppDeclarationLowering;

fn push(
    out: &mut Vec<DeclarationFact>,
    kind: DeclarationFactKind,
    name: Span,
    start: u32,
    range_end: u32,
    signature_end_offset: u32,
    parent: Option<u32>,
) {
    out.push(DeclarationFact {
        kind,
        name,
        range: Span::new(start, range_end),
        signature: Span::new(start, signature_end_offset.max(start)),
        parent,
        opens_scope: matches!(
            kind,
            DeclarationFactKind::Function
                | DeclarationFactKind::Class
                | DeclarationFactKind::Interface
                | DeclarationFactKind::Enum
                | DeclarationFactKind::Module
        ),
        documentation: None,
    });
}

fn declarator_names<'a>(header: &[SyntaxToken<'a>]) -> Vec<SyntaxToken<'a>> {
    let mut names = Vec::new();
    let mut start = 0usize;
    let mut angle = 0i32;
    let mut bracket = 0i32;
    let mut paren = 0i32;
    for (index, token) in header.iter().enumerate() {
        match token.text {
            "<" => angle += 1,
            ">" => angle = (angle - 1).max(0),
            "[" => bracket += 1,
            "]" => bracket = (bracket - 1).max(0),
            "(" => paren += 1,
            ")" => paren = (paren - 1).max(0),
            "," if angle == 0 && bracket == 0 && paren == 0 => {
                if let Some(name) = last_identifier_before(&header[start..index], &[]) {
                    names.push(name);
                }
                start = index + 1;
            }
            _ => {}
        }
    }
    if let Some(name) = last_identifier_before(&header[start..], &[]) {
        names.push(name);
    }
    names
}

fn namespace_name(header: &[SyntaxToken<'_>]) -> Option<Span> {
    let keyword = header.iter().position(|token| token.text == "namespace")?;
    let path: Vec<_> = header[keyword + 1..]
        .iter()
        .copied()
        .take_while(|token| !matches!(token.text, "{" | "=" | ";"))
        .collect();
    let first = path.first()?;
    let last = path.last()?;
    Some(Span::new(first.span.start, last.span.end))
}

#[allow(clippy::too_many_arguments)]
fn walk(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    parent: Option<u32>,
    outer_start: Option<u32>,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let kind = spec.node_name(node.kind)?;
    let range_end = base.saturating_add(node.width);
    let start = outer_start.unwrap_or_else(|| {
        modifier_start(
            source,
            base,
            <CPPLexerLanguage as DeclLexerLanguage>::MODIFIERS,
        )
    });
    let tokens = syntax_tokens(spec, source, node, base);
    let header = header_before_body(&tokens);
    match kind {
        "namespace_definition" => {
            let index = namespace_name(header).map(|name| {
                let sig_end = header_signature_end(source, &tokens, range_end);
                let index = out.len() as u32;
                push(
                    out,
                    DeclarationFactKind::Module,
                    name,
                    start,
                    range_end,
                    sig_end,
                    parent,
                );
                index
            });
            descend(spec, source, node, base, index.or(parent), out)
        }
        "template_declaration" => {
            // The wrapped declaration carries the template prefix in its range
            // and signature; the template node itself is a neutral wrapper.
            descend_with_start(
                spec,
                source,
                node,
                base,
                parent,
                Some(outer_start.unwrap_or(base)),
                out,
            )
        }
        "struct_specifier" | "union_specifier" | "class_specifier" | "enum_specifier" => {
            let keyword = kind.split('_').next().unwrap_or("class");
            let name = name_after_keyword(header, &[keyword]);
            let index = name.map(|token| {
                let fact_kind = if kind == "enum_specifier" {
                    DeclarationFactKind::Enum
                } else {
                    DeclarationFactKind::Class
                };
                let sig_end = header_signature_end(source, &tokens, range_end);
                let index = out.len() as u32;
                push(
                    out, fact_kind, token.span, start, range_end, sig_end, parent,
                );
                index
            });
            if kind == "enum_specifier" {
                Some(())
            } else {
                descend(spec, source, node, base, index.or(parent), out)
            }
        }
        "function_definition" | "function_declaration" => {
            if let Some(name) = callable_name(header) {
                let sig_end = header_signature_end(source, &tokens, range_end);
                push(
                    out,
                    DeclarationFactKind::Function,
                    name.span,
                    start,
                    range_end,
                    sig_end,
                    parent,
                );
            }
            Some(())
        }
        "using_declaration" => {
            if let Some(name) = name_after_keyword(header, &["using"]) {
                let sig_end = header_signature_end(source, &tokens, range_end);
                push(
                    out,
                    DeclarationFactKind::Alias,
                    name.span,
                    start,
                    range_end,
                    sig_end,
                    parent,
                );
            }
            Some(())
        }
        "declaration" => {
            let stop = tokens
                .iter()
                .position(|token| matches!(token.text, "=" | ";"));
            let names_header = stop.map_or(tokens.as_slice(), |end| &tokens[..end]);
            for name in declarator_names(names_header) {
                push(
                    out,
                    DeclarationFactKind::Value,
                    name.span,
                    start,
                    range_end,
                    range_end,
                    parent,
                );
            }
            Some(())
        }
        "block" => Some(()),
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
    descend_with_start(spec, source, node, base, parent, None, out)
}

fn descend_with_start(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    parent: Option<u32>,
    outer_start: Option<u32>,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let mut offset = base;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Node { node: child, .. } => {
                walk(spec, source, child, offset, parent, outer_start, out)?;
                offset += child.width;
            }
            GreenChild::Token(token) => offset += token.width,
        }
    }
    Some(())
}

impl DeclarationLowering for CppDeclarationLowering {
    fn item_declaration_facts(
        &self,
        spec: &LanguageSpec,
        source: &str,
        node: &GreenNode,
        base: u32,
        _leading_documentation: Option<Span>,
    ) -> Option<Vec<DeclarationFact>> {
        let mut out = Vec::new();
        walk(spec, source, node, base, None, None, &mut out)?;
        Some(out)
    }
}
