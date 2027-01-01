//! C++ declaration-fact lowering over the generated declaration subset.

use super::lexer::CPPLexerLanguage;
use crate::engine::budget::ParseBudget;
use crate::engine::facts::{DeclarationFact, DeclarationFactKind, DeclarationLowering};
use crate::engine::frontends::decl_common::DeclLexerLanguage;
use crate::engine::frontends::shared::decl_header::syntax_header_tokens;
use crate::engine::frontends::shared::decl_tokens::modifier_start;
use crate::engine::frontends::shared::decl_tokens::{
    SyntaxToken, braced_body_tokens, callable_name, declaration_fact,
    declarator_names as shared_declarator_names, enum_member_facts, enum_member_name_spans,
    header_before_body, header_signature_end, name_after_keyword, syntax_tokens,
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
    out.push(declaration_fact(
        kind,
        name,
        Span::new(start, range_end),
        Span::new(start, signature_end_offset.max(start)),
        parent,
    ));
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
                if let Some(body) = braced_body_tokens(&tokens) {
                    enum_member_facts(body, index.or(parent), false, out);
                }
                Some(())
            } else {
                descend(spec, source, node, base, index.or(parent), out)
            }
        }
        "function_definition" => {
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
            // A conditional branch chain nests function_definition nodes that
            // share the innermost body; lower each alternate header too.
            descend(spec, source, node, base, parent, out)
        }
        "function_declaration" => {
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
            for name in shared_declarator_names(names_header) {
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

pub(super) fn node_name_spans(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
) -> Vec<Span> {
    let Some(kind) = spec.node_name(node.kind) else {
        return Vec::new();
    };
    let tokens = if kind == "enum_specifier" {
        syntax_tokens(spec, source, node, base)
    } else {
        syntax_header_tokens(spec, source, node, base)
    };
    let header = header_before_body(&tokens);
    match kind {
        "namespace_definition" => namespace_name(header).into_iter().collect(),
        "struct_specifier" | "union_specifier" | "class_specifier" | "enum_specifier" => {
            let keyword = kind.split('_').next().unwrap_or("class");
            let mut spans: Vec<Span> = name_after_keyword(header, &[keyword])
                .map(|token| token.span)
                .into_iter()
                .collect();
            if kind == "enum_specifier"
                && let Some(body) = braced_body_tokens(&tokens)
            {
                spans.extend(enum_member_name_spans(body, false));
            }
            spans
        }
        "function_definition" | "function_declaration" => callable_name(header)
            .map(|token| token.span)
            .into_iter()
            .collect(),
        "using_declaration" => name_after_keyword(header, &["using"])
            .map(|token| token.span)
            .into_iter()
            .collect(),
        "declaration" => {
            let stop = tokens
                .iter()
                .position(|token| matches!(token.text, "=" | ";"));
            let names_header = stop.map_or(tokens.as_slice(), |end| &tokens[..end]);
            shared_declarator_names(names_header)
                .into_iter()
                .map(|name| name.span)
                .collect()
        }
        _ => Vec::new(),
    }
}

impl DeclarationLowering for CppDeclarationLowering {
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
        walk(spec, source, node, base, None, None, &mut out)?;
        Some(out)
    }
}
