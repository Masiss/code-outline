//! C declaration-fact lowering over the generated declaration subset.

use super::lexer::CLexerLanguage;
use crate::engine::facts::{DeclarationFact, DeclarationFactKind, DeclarationLowering};
use crate::engine::frontends::decl_common::DeclLexerLanguage;
use crate::engine::frontends::shared::decl_tokens::modifier_start;
use crate::engine::frontends::shared::decl_tokens::{
    SyntaxToken, callable_name, header_before_body, last_identifier_before, name_after_keyword,
    signature_end, syntax_tokens,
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
    out.push(DeclarationFact {
        kind,
        name,
        range,
        signature,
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

fn previous_statement_has_typedef(source: &str, base: u32) -> bool {
    let before = &source[..(base as usize).min(source.len())];
    let start = before.rfind([';', '}', '{']).map_or(0, |index| index + 1);
    before[start..]
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_'))
        .any(|word| word == "typedef")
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
            for name in declarator_names(names_header) {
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
