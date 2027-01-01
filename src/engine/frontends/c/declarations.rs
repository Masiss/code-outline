//! C declaration-fact lowering over the generated declaration subset.

use super::lexer::CLexerLanguage;
use crate::engine::budget::ParseBudget;
use crate::engine::facts::{DeclarationFact, DeclarationFactKind, DeclarationLowering};
use crate::engine::frontends::decl_common::DeclLexerLanguage;
use crate::engine::frontends::shared::decl_header::syntax_header_tokens;
use crate::engine::frontends::shared::decl_tokens::modifier_start;
use crate::engine::frontends::shared::decl_tokens::{
    SyntaxToken, braced_body_tokens, callable_name, declaration_fact,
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

/// Split aggregate tokens into the header before the body (`struct Foo`), the
/// body tokens between `{`/`}`, and the trailing declarator tokens after the
/// body (`} name, *alias;`). Generated C/C++ aggregate rules keep typedef and
/// field declarator names in the trailing token list rather than in `header`.
fn aggregate_parts<'a>(
    tokens: &'a [SyntaxToken<'a>],
) -> (
    &'a [SyntaxToken<'a>],
    Option<&'a [SyntaxToken<'a>]>,
    &'a [SyntaxToken<'a>],
) {
    let header = header_before_body(tokens);
    let open = header.len();
    if tokens.get(open).is_none_or(|token| token.text != "{") {
        return (header, None, &[]);
    }
    let mut depth = 1i32;
    for (index, token) in tokens.iter().enumerate().skip(open + 1) {
        match token.text {
            "{" => depth += 1,
            "}" => {
                depth -= 1;
                if depth == 0 {
                    return (header, Some(&tokens[open + 1..index]), &tokens[index + 1..]);
                }
            }
            _ => {}
        }
    }
    (header, Some(&tokens[open + 1..]), &[])
}

/// Declarator names in an aggregate's trailing token list, stopping before a
/// top-level initializer or statement terminator.
fn trailing_declarator_names<'a>(tokens: &'a [SyntaxToken<'a>]) -> Vec<SyntaxToken<'a>> {
    let mut paren = 0i32;
    let mut bracket = 0i32;
    let mut brace = 0i32;
    let mut end = tokens.len();
    for (index, token) in tokens.iter().enumerate() {
        match token.text {
            "(" if paren >= 0 => paren += 1,
            ")" => paren = (paren - 1).max(0),
            "[" => bracket += 1,
            "]" => bracket = (bracket - 1).max(0),
            "{" => brace += 1,
            "}" => brace = (brace - 1).max(0),
            "=" | ";" if paren == 0 && bracket == 0 && brace == 0 => {
                end = index;
                break;
            }
            _ => {}
        }
    }
    shared_declarator_names(&tokens[..end])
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
            let (aggregate_header, body, trailing_tokens) = aggregate_parts(&tokens);
            let tag = name_after_keyword(aggregate_header, &[keyword]);
            let declarators = trailing_declarator_names(trailing_tokens);
            let is_typedef = previous_statement_has_typedef(source, base);
            let fact_kind = if kind == "enum_specifier" {
                DeclarationFactKind::Enum
            } else {
                DeclarationFactKind::Class
            };
            // A named aggregate, or an anonymous typedef aggregate, owns a
            // container fact. Anonymous struct/union/enum declarations (for
            // example `struct { ... } field;`) stay transparent and expose
            // their trailing declarators as values under the enclosing scope.
            let container = tag.map(|token| (token.span, token)).or_else(|| {
                is_typedef
                    .then(|| declarators.first().map(|token| (token.span, *token)))
                    .flatten()
            });
            let mut consumed_first = false;
            let index = container.map(|(span, _token)| {
                consumed_first = tag.is_none();
                let sig_end = if tag.is_some() {
                    signature_end(aggregate_header, range.end)
                } else {
                    span.end
                };
                let index = out.len() as u32;
                push(
                    out,
                    fact_kind,
                    span,
                    range,
                    Span::new(start, sig_end.max(start)),
                    parent,
                );
                index
            });
            if kind == "enum_specifier" {
                if let Some(body) = body.or_else(|| braced_body_tokens(&tokens)) {
                    enum_member_facts(body, index.or(parent), false, out);
                }
            } else {
                descend(spec, source, node, base, index.or(parent), out)?;
            }
            let tag_text = tag.map(|token| token.text);
            for (position, token) in declarators.into_iter().enumerate() {
                if consumed_first && position == 0 {
                    continue;
                }
                if tag_text == Some(token.text) {
                    continue;
                }
                let alias_kind = if is_typedef {
                    DeclarationFactKind::Alias
                } else {
                    DeclarationFactKind::Value
                };
                push(out, alias_kind, token.span, range, range, parent);
            }
            Some(())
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
    let tokens = match kind {
        "struct_specifier" | "union_specifier" | "enum_specifier" => {
            syntax_tokens(spec, source, node, base)
        }
        _ => syntax_header_tokens(spec, source, node, base),
    };
    let header = header_before_body(&tokens);
    match kind {
        "function_definition" | "function_declaration" | "macro_call" => callable_name(header)
            .map(|token| token.span)
            .into_iter()
            .collect(),
        "struct_specifier" | "union_specifier" | "enum_specifier" => {
            let keyword = kind.split('_').next().unwrap_or("struct");
            let (aggregate_header, body, trailing_tokens) = aggregate_parts(&tokens);
            let tag = name_after_keyword(aggregate_header, &[keyword]);
            let tag_text = tag.map(|token| token.text);
            let mut spans: Vec<Span> = tag.map(|token| token.span).into_iter().collect();
            for token in trailing_declarator_names(trailing_tokens) {
                if tag_text != Some(token.text) {
                    spans.push(token.span);
                }
            }
            if kind == "enum_specifier"
                && let Some(body) = body.or_else(|| braced_body_tokens(&tokens))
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
        _budget: &mut ParseBudget,
    ) -> Option<Vec<DeclarationFact>> {
        let mut out = Vec::new();
        walk(spec, source, node, base, None, &mut out)?;
        Some(out)
    }
}
