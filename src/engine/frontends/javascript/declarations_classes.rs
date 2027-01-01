//! Bounded JS/TS class and interface declaration lowering over Core trees and
//! flattened member token streams.

use super::declarations::{significant_children, trim_end};
use super::declarations_stream::{
    BodyKind, is_modifier_word, modifier_context, node_stream, note_doc_token, parse_callable_tail,
    parse_field_tail, skip_angles, skip_balanced_braces, skip_member_statement,
};
use crate::engine::facts::{DeclarationFact, DeclarationFactKind};
use crate::engine::schema::LanguageSpec;
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;

pub(super) fn lower_class(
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
    let class_index = u32::try_from(out.len()).ok()?;
    out.push(DeclarationFact {
        kind: DeclarationFactKind::Class,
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
            GreenChild::Node { node: member, .. } => {
                let member_start = body_offset;
                if spec.node_name(member.kind) == Some("decorator") {
                    pending_doc = None;
                    body_offset = member_start.saturating_add(member.width);
                    continue;
                }
                let before = out.len();
                lower_member(
                    spec,
                    source,
                    member,
                    member_start,
                    Some(class_index),
                    pending_doc,
                    out,
                )?;
                if out.len() > before {
                    pending_doc = None;
                }
                body_offset = member_start.saturating_add(member.width);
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

fn extend_trailing_inline_comments(source: &str, mut end: u32) -> u32 {
    let bytes = source.as_bytes();
    loop {
        let mut cursor = end as usize;
        while cursor < bytes.len() && matches!(bytes[cursor], b' ' | b'\t') {
            cursor += 1;
        }
        if bytes.get(cursor) == Some(&b'/') && bytes.get(cursor + 1) == Some(&b'/') {
            while cursor < bytes.len() && !matches!(bytes[cursor], b'\n' | b'\r') {
                cursor += 1;
            }
            end = cursor as u32;
        } else if bytes.get(cursor) == Some(&b'/') && bytes.get(cursor + 1) == Some(&b'*') {
            let Some(close) = source.get(cursor + 2..).and_then(|rest| rest.find("*/")) else {
                return end;
            };
            end = (cursor + 2 + close + 2) as u32;
        } else {
            return end;
        }
    }
}

pub(super) fn lower_member(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    parent: Option<u32>,
    documentation: Option<Span>,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let kind_name = spec.node_name(node.kind)?;
    let mut offset = base;
    let mut name: Option<Span> = None;
    let mut direct_name: Option<Span> = None;
    let mut has_parameters = false;
    let mut body_start: Option<u32> = None;
    let mut type_end: Option<u32> = None;
    let mut value: Option<(&GreenNode, u32)> = None;
    let mut trailing_semicolon: Option<u32> = None;
    match kind_name {
        "method_definition" | "field_definition" => {}
        _ => return None,
    }
    let mut last_significant: Option<(&str, Span)> = None;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Node {
                field,
                node: child_node,
            } => {
                let field_name = spec.field_name(*field).unwrap_or("");
                let child_name = spec.node_name(child_node.kind).unwrap_or("");
                let span = Span::new(offset, offset.saturating_add(child_node.width));
                match kind_name {
                    "method_definition" => {
                        if field_name == "name" || field_name == "key" {
                            if !matches!(child_name, "identifier" | "array" | "string" | "number") {
                                return None;
                            }
                            name = Some(span);
                        } else if field_name == "parameters" || child_name == "formal_parameters" {
                            has_parameters = true;
                        } else if field_name == "body" {
                            if child_name != "statement_block" {
                                return None;
                            }
                            body_start = Some(span.start);
                        } else if field_name == "type" || child_name == "type_annotation" {
                            type_end = Some(span.end);
                        }
                    }
                    "field_definition" => {
                        if field_name == "name" {
                            if child_name != "identifier" {
                                return None;
                            }
                            name = Some(span);
                        } else if field_name == "type" || child_name == "type_annotation" {
                            type_end = Some(span.end);
                        } else if field_name == "value" {
                            value = Some((child_node, span.start));
                        }
                    }
                    _ => {}
                }
                offset = span.end;
                let _ = last_significant;
            }
            GreenChild::Token(token) => {
                let span = Span::new(offset, offset.saturating_add(token.width));
                offset = span.end;
                if !token.is_trivia() && token.width > 0 {
                    let text = source
                        .get(span.start as usize..span.end as usize)
                        .unwrap_or("");
                    last_significant = Some((text, span));
                    if text == ";" {
                        trailing_semicolon = Some(span.start);
                    }
                    if matches!(
                        spec.token_name(token.kind),
                        Some("ident" | "string" | "number")
                    ) {
                        direct_name = Some(span);
                    }
                }
            }
        }
    }
    let name = name.or(direct_name)?;
    let node_range_end = base.saturating_add(node.width);
    let range_end = if kind_name == "field_definition" {
        extend_trailing_inline_comments(source, node_range_end)
    } else {
        node_range_end
    };
    let range = Span::new(base, range_end);
    if kind_name == "method_definition" && !has_parameters && body_start.is_none() {
        let signature_end = type_end.unwrap_or(name.end);
        out.push(DeclarationFact {
            kind: DeclarationFactKind::Value,
            name,
            range,
            signature: Span::new(base, signature_end.max(name.end)),
            parent,
            opens_scope: false,
            documentation,
        });
        let member_index = u32::try_from(out.len() - 1).ok()?;
        super::declarations_types::lower_typed_child_members(
            spec,
            source,
            node,
            base,
            member_index,
            out,
        )?;
        return Some(());
    }
    match kind_name {
        "method_definition" => {
            let signature_end = if let Some(body_start) = body_start {
                trim_end(source, body_start)
            } else {
                let limit = trailing_semicolon.unwrap_or(range_end);
                if let Some(type_end) = type_end {
                    trim_end(source, type_end.max(limit.min(type_end)))
                } else {
                    let end = last_significant.map_or(limit, |(_, span)| span.end);
                    trim_end(source, end.min(limit).max(name.end))
                }
            }
            .max(name.end);
            out.push(DeclarationFact {
                kind: DeclarationFactKind::Function,
                name,
                range,
                signature: Span::new(base, signature_end),
                parent,
                opens_scope: false,
                documentation,
            });
            let member_index = u32::try_from(out.len() - 1).ok()?;
            super::declarations_types::lower_typed_child_members(
                spec,
                source,
                node,
                base,
                member_index,
                out,
            )?;
            Some(())
        }
        "field_definition" => {
            let (kind, signature_end) = match value {
                Some((value_node, value_start)) => {
                    let value_kind = spec.node_name(value_node.kind).unwrap_or("");
                    match value_kind {
                        "arrow_function" => {
                            let items = significant_children(value_node, value_start);
                            let arrow_end = items
                                .iter()
                                .find(|item| item.text(source) == Some("=>"))
                                .map(|item| item.span.end)?;
                            (DeclarationFactKind::Function, arrow_end)
                        }
                        "function_expression" => (DeclarationFactKind::Function, name.end),
                        "class_expression" => {
                            let signature = type_end.unwrap_or(name.end);
                            (DeclarationFactKind::Value, signature)
                        }
                        _ => (DeclarationFactKind::Value, type_end.unwrap_or(name.end)),
                    }
                }
                None => (DeclarationFactKind::Value, type_end.unwrap_or(name.end)),
            };
            out.push(DeclarationFact {
                kind,
                name,
                range,
                signature: Span::new(base, signature_end.max(name.end)),
                parent,
                opens_scope: false,
                documentation,
            });
            let member_index = u32::try_from(out.len() - 1).ok()?;
            super::declarations_types::lower_typed_child_members(
                spec,
                source,
                node,
                base,
                member_index,
                out,
            )?;
            Some(())
        }
        _ => None,
    }
}

pub(super) fn lower_object_methods(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    lower_nested_object_methods(spec, source, node, base, out)
}

fn lower_nested_object_methods(
    spec: &LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let node_kind = spec.node_name(node.kind)?;
    let mut offset = base;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Node { node: nested, .. } => {
                let start = offset;
                let end = start.saturating_add(nested.width);
                if node_kind == "object" && spec.node_name(nested.kind) == Some("method_definition")
                {
                    let parent = out
                        .iter()
                        .enumerate()
                        .filter(|(_, fact)| fact.range.start <= start && fact.range.end >= end)
                        .min_by_key(|(_, fact)| fact.range.end.saturating_sub(fact.range.start))
                        .and_then(|(index, _)| u32::try_from(index).ok());
                    let _ = lower_member(spec, source, nested, start, parent, None, out);
                }
                lower_nested_object_methods(spec, source, nested, start, out)?;
                offset = end;
            }
            GreenChild::Token(token) => offset = offset.saturating_add(token.width),
        }
    }
    Some(())
}

pub(super) fn lower_interface(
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
    let interface_index = u32::try_from(out.len()).ok()?;
    out.push(DeclarationFact {
        kind: DeclarationFactKind::Interface,
        name,
        range: Span::new(start, range_end),
        signature: Span::new(start, signature_end),
        parent,
        opens_scope: true,
        documentation: None,
    });
    let mut stream = node_stream(spec, source, body_node, body_start)?;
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
        if text == ";" || text == "," {
            stream.bump()?;
            continue;
        }
        let documentation = stream.take_pending_doc();
        let start_token = stream.peek()?;
        let member_start = start_token.span.start;
        loop {
            let current = stream.peek()?;
            let word = stream.text(current);
            if current.kind == BodyKind::Ident
                && is_modifier_word(word)
                && modifier_context(&stream, word)
            {
                stream.bump()?;
                continue;
            }
            break;
        }
        let current = stream.peek()?;
        if stream.text(current) == "*" {
            stream.bump()?;
        }
        let current = stream.peek()?;
        if stream.text(current) == "{" {
            skip_balanced_braces(&mut stream)?;
            continue;
        }
        if stream.text(current) == "[" {
            let bracket_start = current.span.start;
            let mut depth = 0usize;
            let bracket_end;
            loop {
                let token = stream.bump()?;
                let text = stream.text(token);
                for byte in text.bytes() {
                    if byte == b'[' {
                        depth += 1;
                    } else if byte == b']' {
                        depth = depth.saturating_sub(1);
                    }
                }
                if depth == 0 {
                    bracket_end = token.span.end;
                    break;
                }
            }
            let next = stream.peek()?;
            let next_text = stream.text(next);
            if next_text == "(" || next_text == "<" {
                if next_text == "<" {
                    skip_angles(&mut stream)?;
                }
                let (range_end, sig_end) = parse_callable_tail(
                    &mut stream,
                    member_start,
                    Span::new(bracket_start, bracket_end),
                )?;
                out.push(DeclarationFact {
                    kind: DeclarationFactKind::Function,
                    name: Span::new(bracket_start, bracket_end),
                    range: Span::new(member_start, range_end),
                    signature: Span::new(member_start, sig_end),
                    parent: Some(interface_index),
                    opens_scope: false,
                    documentation,
                });
            } else {
                skip_member_statement(&mut stream)?;
            }
            continue;
        }
        let name_token = current;
        if !matches!(name_token.kind, BodyKind::Ident | BodyKind::Literal) {
            skip_member_statement(&mut stream)?;
            continue;
        }
        if name_token.kind == BodyKind::Literal {
            let next = stream.peek_ahead(1)?;
            if !matches!(stream.text(next), ":" | "?" | "!" | "(" | "<" | "=" | ";") {
                skip_member_statement(&mut stream)?;
                continue;
            }
        }
        stream.bump()?;
        loop {
            let next = stream.peek()?;
            if matches!(stream.text(next), "?" | "!") {
                stream.bump()?;
            } else {
                break;
            }
        }
        if let Some(next) = stream.peek()
            && stream.text(next) == "<"
        {
            skip_angles(&mut stream)?;
        }
        let next = stream.peek()?;
        let next_text = stream.text(next);
        if next_text == "(" {
            let (range_end, sig_end) =
                parse_callable_tail(&mut stream, member_start, name_token.span)?;
            out.push(DeclarationFact {
                kind: DeclarationFactKind::Function,
                name: name_token.span,
                range: Span::new(member_start, range_end),
                signature: Span::new(member_start, sig_end),
                parent: Some(interface_index),
                opens_scope: false,
                documentation,
            });
        } else if matches!(next_text, "=" | ":" | ";") {
            let (range_end, sig_end) =
                parse_field_tail(&mut stream, member_start, name_token.span)?;
            out.push(DeclarationFact {
                kind: DeclarationFactKind::Value,
                name: name_token.span,
                range: Span::new(member_start, range_end),
                signature: Span::new(member_start, sig_end),
                parent: Some(interface_index),
                opens_scope: false,
                documentation,
            });
        } else if next_text == "}" {
            let end = next.span.start;
            out.push(DeclarationFact {
                kind: DeclarationFactKind::Value,
                name: name_token.span,
                range: Span::new(member_start, end),
                signature: Span::new(member_start, end),
                parent: Some(interface_index),
                opens_scope: false,
                documentation,
            });
        } else {
            skip_member_statement(&mut stream)?;
        }
    }
    Some(())
}
