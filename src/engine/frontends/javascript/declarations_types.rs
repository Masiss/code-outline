//! Bounded JS/TS function, enum, alias and namespace/declare declaration
//! lowering over flattened Core token streams.

use super::declarations::trim_end;
use super::declarations_stream::{
    BodyKind, body_stream, node_stream, note_doc_token, scan_js_header,
};
use crate::engine::facts::{DeclarationFact, DeclarationFactKind};
use crate::engine::schema::LanguageSpec;
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;

pub(super) fn lower_function_declaration(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    start: u32,
    parent: Option<u32>,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let mut stream = node_stream(spec, source, node, base)?;
    let mut token = stream.bump()?;
    if stream.text(token) == "async" {
        token = stream.bump()?;
    }
    if stream.text(token) != "function" {
        return None;
    }
    if let Some(next) = stream.peek()
        && stream.text(next) == "*"
    {
        stream.bump()?;
    }
    let name_token = stream.bump()?;
    if name_token.kind != BodyKind::Ident {
        return Some(());
    }
    let (range_end, signature_end) = scan_js_header(&mut stream)?;
    let mut fact = super::declarations::declaration_fact(
        DeclarationFactKind::Function,
        name_token.span,
        Span::new(start, range_end),
        Span::new(start, signature_end.max(name_token.span.end)),
    );
    fact.parent = parent;
    out.push(fact);
    Some(())
}

pub(super) fn lower_enum(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    start: u32,
    parent: Option<u32>,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let mut offset = base;
    let mut name: Option<Span> = None;
    let mut body: Option<(&GreenNode, u32)> = None;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Node {
                field,
                node: child_node,
            } => {
                let field_name = spec.field_name(*field).unwrap_or("");
                let child_name = spec.node_name(child_node.kind).unwrap_or("");
                let span = Span::new(offset, offset.saturating_add(child_node.width));
                if field_name == "name" {
                    if child_name != "identifier" {
                        return None;
                    }
                    name = Some(span);
                } else if field_name == "body" && child_name == "class_body" {
                    body = Some((child_node, span.start));
                }
                offset = span.end;
            }
            GreenChild::Token(token) => offset = offset.saturating_add(token.width),
        }
    }
    let Some(name) = name else {
        return Some(());
    };
    let (body_node, body_start) = body?;
    let range_end = base.saturating_add(node.width);
    let signature_end = trim_end(source, body_start).max(name.end);
    let enum_index = u32::try_from(out.len()).ok()?;
    out.push(DeclarationFact {
        kind: DeclarationFactKind::Enum,
        name,
        range: Span::new(start, range_end),
        signature: Span::new(start, signature_end),
        parent,
        opens_scope: true,
        documentation: None,
    });
    let mut stream = body_stream(spec, source, body_node, body_start)?;
    let open = stream.bump()?;
    if stream.text(open) != "{" {
        return None;
    }
    loop {
        let token = stream.peek()?;
        let text = stream.text(token);
        if text == "}" {
            stream.bump()?;
            break;
        }
        if text == "," {
            stream.bump()?;
            continue;
        }
        if !matches!(token.kind, BodyKind::Ident | BodyKind::Literal) {
            stream.bump()?;
            continue;
        }
        let documentation = stream.take_pending_doc();
        let name_token = stream.bump()?;
        let mut parens = 0usize;
        let mut brackets = 0usize;
        let mut braces = 0usize;
        let mut end = name_token.span.end;
        loop {
            let next = stream.peek()?;
            let next_text = stream.text(next);
            if parens == 0 && brackets == 0 && braces == 0 && matches!(next_text, "," | "}") {
                break;
            }
            stream.bump()?;
            match next_text.as_bytes().first().copied() {
                Some(b'(') => parens += 1,
                Some(b')') => parens = parens.saturating_sub(1),
                Some(b'[') => brackets += 1,
                Some(b']') => brackets = brackets.saturating_sub(1),
                Some(b'{') => braces += 1,
                Some(b'}') => braces = braces.saturating_sub(1),
                _ => {}
            }
            end = next.span.end;
        }
        out.push(DeclarationFact {
            kind: DeclarationFactKind::Value,
            name: name_token.span,
            range: Span::new(name_token.span.start, end),
            signature: Span::new(name_token.span.start, end),
            parent: Some(enum_index),
            opens_scope: false,
            documentation,
        });
        if let Some(next) = stream.peek()
            && stream.text(next) == ","
        {
            stream.bump()?;
        }
    }
    Some(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn lower_alias(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    start: u32,
    parent: Option<u32>,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let mut offset = base;
    let mut name: Option<Span> = None;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Node {
                field,
                node: child_node,
            } => {
                let field_name = spec.field_name(*field).unwrap_or("");
                let child_name = spec.node_name(child_node.kind).unwrap_or("");
                let span = Span::new(offset, offset.saturating_add(child_node.width));
                if field_name == "name" {
                    if child_name != "identifier" {
                        return None;
                    }
                    name = Some(span);
                }
                offset = span.end;
            }
            GreenChild::Token(token) => offset = offset.saturating_add(token.width),
        }
    }
    let Some(name) = name else {
        return Some(());
    };
    let _ = source;
    let end = base.saturating_add(node.width);
    let range = Span::new(start, end);
    out.push(DeclarationFact {
        kind: DeclarationFactKind::Alias,
        name,
        range,
        signature: range,
        parent,
        opens_scope: false,
        documentation: None,
    });
    Some(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn lower_namespace(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    start: u32,
    parent: Option<u32>,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let mut offset = base;
    let mut child_decls: Vec<(&GreenNode, u32, &str)> = Vec::new();
    let mut name: Option<Span> = None;
    let mut body: Option<(&GreenNode, u32)> = None;
    let mut name_node_span: Option<Span> = None;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Node {
                field,
                node: child_node,
            } => {
                let field_name = spec.field_name(*field).unwrap_or("");
                let child_name = spec.node_name(child_node.kind).unwrap_or("");
                let span = Span::new(offset, offset.saturating_add(child_node.width));
                if field_name == "name" && child_name == "identifier" {
                    name = Some(span);
                    name_node_span = Some(span);
                } else if field_name == "body" && child_name == "statement_block" {
                    body = Some((child_node, span.start));
                } else {
                    child_decls.push((child_node, span.start, child_name));
                }
                offset = span.end;
            }
            GreenChild::Token(token) => {
                let span = Span::new(offset, offset.saturating_add(token.width));
                offset = span.end;
                if let Some(current) = name_node_span.as_mut()
                    && span.start >= current.end
                    && body.is_none()
                    && let Some("ident" | "string") = spec.token_name(token.kind)
                {
                    current.end = current.end.max(span.end);
                    name = Some(*current);
                }
            }
        }
    }
    if child_decls.len() == 1 && body.is_none() {
        let (child, child_base, _) = child_decls[0];
        return super::declarations::lower_item_with_doc(
            spec, source, child, child_base, start, parent, None, out,
        );
    }
    if !child_decls.is_empty() || name.is_none() || body.is_none() {
        return None;
    }
    let name = name?;
    let (body_node, body_start) = body?;
    let range_end = base.saturating_add(node.width);
    let signature_end = trim_end(source, body_start).max(name.end);
    let module_index = u32::try_from(out.len()).ok()?;
    out.push(DeclarationFact {
        kind: DeclarationFactKind::Module,
        name,
        range: Span::new(start, range_end),
        signature: Span::new(start, signature_end),
        parent,
        opens_scope: true,
        documentation: None,
    });
    let mut body_offset = body_start;
    let mut pending_doc: Option<Span> = None;
    for child in body_node.children.as_slice() {
        match child {
            GreenChild::Node { node: nested, .. } => {
                let before = out.len();
                let documentation = pending_doc.take();
                super::declarations::lower_item_with_doc(
                    spec,
                    source,
                    nested,
                    body_offset,
                    body_offset,
                    Some(module_index),
                    documentation,
                    out,
                )?;
                if out.len() > before {
                    pending_doc = None;
                }
                body_offset = body_offset.saturating_add(nested.width);
            }
            GreenChild::Token(token) => {
                let span = Span::new(body_offset, body_offset.saturating_add(token.width));
                note_doc_token(spec, *token, span, &mut pending_doc);
                body_offset = span.end;
            }
        }
    }
    Some(())
}
