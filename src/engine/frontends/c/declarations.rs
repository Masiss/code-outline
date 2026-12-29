//! C declaration-fact lowering over the generated declaration subset.

use super::lexer::CLexerLanguage;
use crate::engine::facts::{DeclarationFact, DeclarationFactKind, DeclarationLowering};
use crate::engine::frontends::decl_common::DeclLexerLanguage;
use crate::engine::frontends::shared::decl_tokens::modifier_start;
use crate::engine::frontends::shared::decl_tokens::{
    braced_body_tokens, callable_name, declaration_fact,
    declarator_names as shared_declarator_names, enum_member_facts, enum_member_name_spans,
    header_before_body, name_after_keyword, signature_end, syntax_tokens,
};
use crate::engine::schema::LanguageSpec;
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;

pub(super) struct CDeclarationLowering;

pub(super) static C_DECLARATION_LOWERING: CDeclarationLowering = CDeclarationLowering;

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

fn previous_statement_has_typedef(source: &str, base: u32) -> bool {
    let before = &source[..(base as usize).min(source.len())];
    let start = before.rfind([';', '}', '{']).map_or(0, |index| index + 1);
    before[start..]
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .any(|word| word == "typedef")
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
        <CLexerLanguage as DeclLexerLanguage>::MODIFIERS,
    );
    let range = Span::new(start, base.saturating_add(node.width));
    let tokens = syntax_tokens(spec, source, node, base);
    let header = header_before_body(&tokens);
    match kind {
        "function_definition" | "function_declaration" | "macro_call" => {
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
        "struct_specifier" | "union_specifier" | "enum_specifier" => {
            let keyword = kind.split('_').next().unwrap_or("struct");
            let name = name_after_keyword(header, &[keyword]);
            let index = name.map(|token| {
                let fact_kind = if kind == "enum_specifier" {
                    DeclarationFactKind::Enum
                } else {
                    DeclarationFactKind::Class
                };
                let sig_end = signature_end(header, range.end);
                let index = out.len() as u32;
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
            if kind == "enum_specifier" {
                if let Some(body) = braced_body_tokens(&tokens) {
                    enum_member_facts(body, index.or(parent), false, out);
                }
                Some(())
            } else {
                descend(spec, source, node, base, index.or(parent), out)
            }
        }
        "declaration" => {
            let stop = tokens
                .iter()
                .position(|token| matches!(token.text, "=" | ";"));
            let names_header = stop.map_or(tokens.as_slice(), |end| &tokens[..end]);
            let fact_kind = if previous_statement_has_typedef(source, base) {
                DeclarationFactKind::Alias
            } else {
                DeclarationFactKind::Value
            };
            for name in shared_declarator_names(names_header) {
                push(out, fact_kind, name.span, range, range, parent);
            }
            Some(())
        }
        "translation_unit" => descend(spec, source, node, base, parent, out),
        "generated_statements" | "items" | "block" => {
            if kind == "block" {
                Some(())
            } else {
                descend(spec, source, node, base, parent, out)
            }
        }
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
    let tokens = syntax_tokens(spec, source, node, base);
    let header = header_before_body(&tokens);
    match kind {
        "function_definition" | "function_declaration" | "macro_call" => callable_name(header)
            .map(|token| token.span)
            .into_iter()
            .collect(),
        "struct_specifier" | "union_specifier" | "enum_specifier" => {
            let keyword = kind.split('_').next().unwrap_or("struct");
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

impl DeclarationLowering for CDeclarationLowering {
    fn item_declaration_facts(
        &self,
        spec: &LanguageSpec,
        source: &str,
        node: &GreenNode,
        base: u32,
        _leading_documentation: Option<Span>,
    ) -> Option<Vec<DeclarationFact>> {
        let mut out = Vec::new();
        walk(spec, source, node, base, None, &mut out)?;
        Some(out)
    }
}
