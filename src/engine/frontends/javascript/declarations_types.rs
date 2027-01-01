//! Bounded JS/TS function, enum, alias and namespace/declare declaration
//! lowering over flattened Core token streams.

use super::declarations::trim_end;
use super::declarations_classes::lower_member;
use super::declarations_stream::{
    BodyKind, body_stream, node_stream, note_doc_token, scan_js_header, skip_balanced_braces,
};
use crate::engine::facts::{DeclarationFact, DeclarationFactKind};
use crate::engine::schema::LanguageSpec;
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;

fn try_lower_simple_function_declaration(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    start: u32,
    parent: Option<u32>,
    out: &mut Vec<DeclarationFact>,
) -> Option<Option<()>> {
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
                let span = Span::new(offset, offset.saturating_add(child_node.width));
                if field_name == "name" && child_name == "identifier" {
                    name = Some(span);
                } else if field_name == "body" && child_name == "statement_block" {
                    body_start = Some(span.start);
                }
                offset = span.end;
            }
            GreenChild::Token(token) => offset = offset.saturating_add(token.width),
        }
    }
    let body_start = body_start?;
    if let Some(name) = name {
        let range_end = base.saturating_add(node.width);
        let signature_end = trim_end(source, body_start).max(name.end);
        let mut fact = super::declarations::declaration_fact(
            DeclarationFactKind::Function,
            name,
            Span::new(start, range_end),
            Span::new(start, signature_end),
        );
        fact.parent = parent;
        out.push(fact);
        let function_index = u32::try_from(out.len() - 1).ok()?;
        lower_typed_child_members(spec, source, node, base, function_index, out)?;
    }
    Some(Some(()))
}

pub(super) fn lower_function_declaration(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    start: u32,
    parent: Option<u32>,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    if let Some(result) =
        try_lower_simple_function_declaration(spec, source, node, base, start, parent, out)
    {
        return result;
    }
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
    let function_index = u32::try_from(out.len() - 1).ok()?;
    lower_typed_child_members(spec, source, node, base, function_index, out)?;
    Some(())
}

pub(super) fn lower_typed_child_members(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    parent: u32,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let mut offset = base;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Node {
                node: typed_child, ..
            } => {
                if matches!(
                    spec.node_name(typed_child.kind),
                    Some("type_annotation" | "formal_parameters" | "type_parameters")
                ) {
                    lower_nested_type_literals(spec, source, typed_child, offset, parent, out)?;
                }
                offset = offset.saturating_add(typed_child.width);
            }
            GreenChild::Token(token) => offset = offset.saturating_add(token.width),
        }
    }
    Some(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn lower_module_statement(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    start: u32,
    parent: Option<u32>,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let mut stream = node_stream(spec, source, node, base)?;
    let first = stream.bump()?;
    let first_text = stream.text(first);
    if !matches!(first_text, "module" | "namespace") {
        return None;
    }
    let mut header_end = first.span.end;
    let mut name_span: Option<Span> = None;
    let mut simple_object_header = true;
    let mut last_header_text = String::new();
    let delimiter = loop {
        let Some(token) = stream.peek() else {
            break None;
        };
        let text = stream.text(token);
        if matches!(text, "{" | ";" | "}") {
            break Some(token);
        }
        match token.kind {
            BodyKind::Ident | BodyKind::Literal => {
                name_span = Some(match name_span {
                    Some(current) => Span::new(current.start, token.span.end),
                    None => token.span,
                });
                if !matches!(token.kind, BodyKind::Ident) {
                    simple_object_header = false;
                }
            }
            BodyKind::Punct if text == "." || text == "=" => {}
            _ => simple_object_header = false,
        }
        last_header_text.clear();
        last_header_text.push_str(text);
        header_end = token.span.end;
        stream.bump()?;
    };
    let name = name_span?;
    let (range_end, signature_end, opens_scope) = match delimiter {
        None => {
            let node_end = base.saturating_add(node.width);
            let trailing = source.get(node_end as usize..).unwrap_or("");
            if !trailing.trim().is_empty() {
                return None;
            }
            (header_end.max(name.end), header_end.max(name.end), false)
        }
        Some(delimiter) => match stream.text(delimiter) {
            "{" => {
                if !simple_object_header || last_header_text != "=" {
                    return None;
                }
                let open_start = delimiter.span.start;
                let close_end = skip_balanced_braces(&mut stream)?;
                (close_end, trim_end(source, open_start).max(name.end), true)
            }
            ";" => {
                stream.bump()?;
                (delimiter.span.end, header_end.max(name.end), false)
            }
            "}" => (header_end.max(name.end), header_end.max(name.end), false),
            _ => return None,
        },
    };
    let mut fact = super::declarations::declaration_fact(
        DeclarationFactKind::Module,
        name,
        Span::new(start, range_end.max(start)),
        Span::new(start, signature_end.max(start)),
    );
    fact.parent = parent;
    fact.opens_scope = opens_scope;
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
    let alias_index = u32::try_from(out.len()).ok()?;
    out.push(DeclarationFact {
        kind: DeclarationFactKind::Alias,
        name,
        range,
        signature: range,
        parent,
        opens_scope: false,
        documentation: None,
    });
    lower_nested_type_literals(spec, source, node, base, alias_index, out)?;
    Some(())
}

pub(super) fn lower_nested_type_literals(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    parent: u32,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    if spec.node_name(node.kind) == Some("type_literal") {
        return lower_type_literal_members(spec, source, node, base, parent, out);
    }
    let mut offset = base;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Node { node: nested, .. } => {
                lower_nested_type_literals(spec, source, nested, offset, parent, out)?;
                offset = offset.saturating_add(nested.width);
            }
            GreenChild::Token(token) => offset = offset.saturating_add(token.width),
        }
    }
    Some(())
}

fn lower_type_literal_members(
    spec: &LanguageSpec,
    source: &str,
    body: &GreenNode,
    base: u32,
    parent: u32,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let mut offset = base;
    let mut pending_doc = None;
    for child in body.children.as_slice() {
        match child {
            GreenChild::Node { node: member, .. } => {
                let member_start = offset;
                let before = out.len();
                let mut lowered_member = false;
                if matches!(
                    spec.node_name(member.kind),
                    Some("field_definition" | "method_definition")
                ) {
                    lowered_member = lower_member(
                        spec,
                        source,
                        member,
                        member_start,
                        Some(parent),
                        pending_doc,
                        out,
                    )
                    .is_some();
                }
                if !lowered_member && out.len() == before {
                    lower_nested_type_literals(spec, source, member, member_start, parent, out)?;
                }
                if out.len() > before {
                    pending_doc = None;
                }
                offset = offset.saturating_add(member.width);
            }
            GreenChild::Token(token) => {
                let span = Span::new(offset, offset.saturating_add(token.width));
                note_doc_token(spec, *token, span, &mut pending_doc);
                offset = span.end;
            }
        }
    }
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
    let mut direct_string_name: Option<Span> = None;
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
                if body.is_none()
                    && matches!(spec.token_name(token.kind), Some("string"))
                    && direct_string_name.is_none()
                {
                    direct_string_name = Some(span);
                }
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
    if !child_decls.is_empty() || body.is_none() {
        return None;
    }
    let name = name.or(direct_string_name);
    let Some(name) = name else {
        // Ambient `declare global` blocks carry declarations without a module name.
        let (body_node, body_start) = body?;
        let mut body_offset = body_start;
        for child in body_node.children.as_slice() {
            match child {
                GreenChild::Node { node: nested, .. } => {
                    super::declarations::lower_item_with_doc(
                        spec,
                        source,
                        nested,
                        body_offset,
                        body_offset,
                        parent,
                        None,
                        out,
                    )?;
                    body_offset = body_offset.saturating_add(nested.width);
                }
                GreenChild::Token(token) => body_offset = body_offset.saturating_add(token.width),
            }
        }
        return Some(());
    };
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
