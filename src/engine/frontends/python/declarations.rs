//! Frontend-owned Python declaration lowering from validated Core item trees.
//! Produces neutral declaration facts compatible with the legacy outline
//! projection (kind/name/range/signature/parent/documentation) without
//! importing legacy modules. Rejects the rare same-line header-comment legacy
//! quirk so callers can fall back to the legacy parser.

use crate::engine::budget::ParseBudget;
use crate::engine::facts::{DeclarationFact, DeclarationFactKind, DeclarationLowering};
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;

fn line_indent(source: &str, pos: usize) -> usize {
    let bytes = source.as_bytes();
    let start = bytes[..pos.min(bytes.len())]
        .iter()
        .rposition(|&byte| byte == b'\n')
        .map_or(0, |line| line + 1);
    let mut indent = 0usize;
    for &byte in &bytes[start..pos.min(bytes.len())] {
        match byte {
            b' ' => indent += 1,
            b'\t' => indent += 4,
            _ => break,
        }
    }
    indent
}

fn line_indent_of_line(source: &str, line_start: usize) -> usize {
    let bytes = source.as_bytes();
    let mut indent = 0usize;
    for &byte in &bytes[line_start.min(bytes.len())..] {
        match byte {
            b' ' => indent += 1,
            b'\t' => indent += 4,
            _ => break,
        }
    }
    indent
}

fn trim_trailing(source: &str, base: u32, end: u32, body_indent: usize, inline_suite: bool) -> u32 {
    let mut end = end;
    loop {
        while end > base && source.as_bytes()[(end - 1) as usize].is_ascii_whitespace() {
            end -= 1;
        }
        let line_start = source.as_bytes()[..end as usize]
            .iter()
            .rposition(|&byte| byte == b'\n')
            .map_or(0, |line| line + 1);
        let line = &source[line_start..end as usize];
        if line.trim_start().starts_with('#')
            && line_indent_of_line(source, line_start) < body_indent
        {
            end = line_start as u32;
            continue;
        }
        break;
    }
    if inline_suite {
        return end;
    }
    // Legacy Python items include trailing indented comments in the body
    // range even when the Core tree attaches them outside the block child.
    let mut scan = end as usize;
    loop {
        while scan < source.len() && source.as_bytes()[scan].is_ascii_whitespace() {
            scan += 1;
        }
        if scan >= source.len() || source.as_bytes()[scan] != b'#' {
            break;
        }
        let comment_start = scan;
        let line_start = source.as_bytes()[..comment_start]
            .iter()
            .rposition(|&byte| byte == b'\n')
            .map_or(0, |line| line + 1);
        let indent = line_indent_of_line(source, line_start);
        if indent < body_indent {
            break;
        }
        let mut line_end = comment_start;
        while line_end < source.len()
            && source.as_bytes()[line_end] != b'\n'
            && source.as_bytes()[line_end] != b'\r'
        {
            line_end += 1;
        }
        end = end.max(line_end as u32);
        scan = line_end;
    }
    end
}

fn string_documentation(
    frontend_spec: &crate::engine::schema::LanguageSpec,
    node: &GreenNode,
    base: u32,
) -> Option<Span> {
    let mut scan = base;
    let mut block_and_start = None;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Node { field, node }
                if frontend_spec.field_name(*field) == Some("body")
                    && frontend_spec.node_name(node.kind) == Some("block") =>
            {
                block_and_start = Some((node, scan));
                break;
            }
            GreenChild::Node { node, .. } => scan = scan.saturating_add(node.width),
            GreenChild::Token(token) => scan = scan.saturating_add(token.width),
        }
    }
    let (block, mut offset) = block_and_start?;
    for child in block.children.as_slice() {
        match child {
            GreenChild::Token(token) => {
                let is_trivia = frontend_spec
                    .token_kinds
                    .iter()
                    .find(|spec| spec.id == token.kind)
                    .is_some_and(|spec| spec.is_trivia)
                    || token.width == 0;
                offset += token.width;
                if !is_trivia {
                    return None;
                }
            }
            GreenChild::Node {
                node: statement, ..
            } => {
                let span = Span::new(offset, offset.saturating_add(statement.width));
                if frontend_spec.node_name(statement.kind) == Some("expression_statement") {
                    for inner in statement.children.as_slice() {
                        if let GreenChild::Node { node: expr, .. } = inner {
                            if frontend_spec.node_name(expr.kind) == Some("string") {
                                return Some(Span::new(
                                    span.start,
                                    span.start.saturating_add(expr.width),
                                ));
                            }
                            return None;
                        }
                    }
                }
                return None;
            }
        }
    }
    None
}

fn leading_comment_documentation(
    source: &str,
    declaration_start: u32,
    indent: usize,
) -> Option<Span> {
    let bytes = source.as_bytes();
    let mut cursor = declaration_start as usize;
    let mut first_start: Option<u32> = None;
    let mut last_end: Option<u32> = None;
    loop {
        let mut end = cursor;
        while end > 0 && bytes[end - 1].is_ascii_whitespace() {
            end -= 1;
        }
        if end == 0 {
            break;
        }
        let line_start = bytes[..end]
            .iter()
            .rposition(|&byte| byte == b'\n')
            .map_or(0, |line| line + 1);
        let line = &source[line_start..end];
        let trimmed = line.trim_start_matches([' ', '\t']);
        if !trimmed.starts_with('#') {
            break;
        }
        let comment_indent = line_indent_of_line(source, line_start);
        if comment_indent < indent {
            break;
        }
        let hash_offset = line_start + (line.len() - trimmed.len());
        first_start = Some(hash_offset as u32);
        if last_end.is_none() {
            let mut line_end = end;
            let line_bytes = source.as_bytes();
            if line_end > line_start && line_bytes[line_end - 1] == b'\r' {
                line_end -= 1;
            }
            last_end = Some(line_end as u32);
        }
        cursor = line_start;
    }
    match (first_start, last_end) {
        (Some(start), Some(end)) => Some(Span::new(start, end)),
        _ => None,
    }
}

fn walk_item(
    spec: &crate::engine::schema::LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    parent: Option<u32>,
    allow_variables: bool,
    out: &mut Vec<DeclarationFact>,
) -> Option<()> {
    let kind_name = spec.node_name(node.kind)?;
    if kind_name == "decorated_definition" {
        let mut offset = base;
        for child in node.children.as_slice() {
            match child {
                GreenChild::Node { node: inner, .. } => {
                    let inner_name = spec.node_name(inner.kind)?;
                    if inner_name == "function_definition" || inner_name == "class_definition" {
                        let before = out.len();
                        walk_item(spec, source, inner, offset, parent, allow_variables, out)?;
                        if out.len() > before {
                            out[before].range.start = base;
                            if out[before].documentation.is_none() {
                                out[before].documentation = leading_comment_documentation(
                                    source,
                                    base,
                                    line_indent(source, base as usize),
                                );
                            }
                        }
                        return Some(());
                    }
                    offset += inner.width;
                }
                GreenChild::Token(token) => offset += token.width,
            }
        }
        return Some(());
    }
    if kind_name == "function_definition" || kind_name == "class_definition" {
        let mut offset = base;
        let mut name: Option<Span> = None;
        let mut colon_end: Option<u32> = None;
        let mut body: Option<(&GreenNode, u32)> = None;
        for child in node.children.as_slice() {
            match child {
                GreenChild::Node {
                    field,
                    node: child_node,
                } => {
                    let field_name = spec.field_name(*field).unwrap_or("");
                    if field_name == "name" && spec.node_name(child_node.kind) == Some("identifier")
                    {
                        name = Some(Span::new(offset, offset.saturating_add(child_node.width)));
                    }
                    if field_name == "body" {
                        body = Some((child_node, offset));
                    }
                    offset += child_node.width;
                }
                GreenChild::Token(token) => {
                    let end = offset.saturating_add(token.width);
                    if spec.token_name(token.kind) == Some("punct")
                        && source.get(offset as usize..end as usize) == Some(":")
                    {
                        colon_end = Some(end);
                    }
                    offset = end;
                }
            }
        }
        let colon_end = colon_end?;
        let line_end = source.as_bytes()[colon_end as usize..]
            .iter()
            .position(|&byte| byte == b'\n' || byte == b'\r')
            .map_or(source.len(), |offset| colon_end as usize + offset);
        if source[colon_end as usize..line_end].contains('#') {
            return None;
        }
        let name = name?;
        let body_start = body.map_or(base.saturating_add(node.width), |(_, start)| start);
        let body_indent = line_indent(source, body_start as usize);
        let inline_suite = !source[colon_end as usize..body_start as usize]
            .bytes()
            .any(|byte| byte == b'\n' || byte == b'\r');
        let range_end = trim_trailing(source, base, offset, body_indent, inline_suite);
        let kind = if kind_name == "function_definition" {
            DeclarationFactKind::Function
        } else {
            DeclarationFactKind::Class
        };
        let documentation = string_documentation(spec, node, base).or_else(|| {
            leading_comment_documentation(source, base, line_indent(source, base as usize))
        });
        let index = out.len() as u32;
        out.push(DeclarationFact {
            kind,
            name,
            range: Span::new(base, range_end),
            signature: Span::new(base, colon_end),
            parent,
            opens_scope: true,
            documentation,
        });
        if let Some((body_node, body_base)) = body {
            walk_item(
                spec,
                source,
                body_node,
                body_base,
                Some(index),
                kind_name == "class_definition",
                out,
            )?;
        }
        return Some(());
    }
    if kind_name == "assignment" {
        if allow_variables {
            let mut names = Vec::new();
            assignment_targets(spec, source, node, base, &mut names)?;
            let range = Span::new(base, base.saturating_add(node.width));
            for name in names {
                out.push(DeclarationFact {
                    kind: DeclarationFactKind::Value,
                    name,
                    range,
                    signature: range,
                    parent,
                    opens_scope: false,
                    documentation: None,
                });
            }
        }
        return Some(());
    }
    let mut offset = base;
    for child in node.children.as_slice() {
        match child {
            GreenChild::Node {
                node: child_node, ..
            } => {
                walk_item(
                    spec,
                    source,
                    child_node,
                    offset,
                    parent,
                    allow_variables,
                    out,
                )?;
                offset += child_node.width;
            }
            GreenChild::Token(token) => offset += token.width,
        }
    }
    Some(())
}

fn collect_binding_targets(
    spec: &crate::engine::schema::LanguageSpec,
    node: &GreenNode,
    base: u32,
    out: &mut Vec<Span>,
) -> Option<()> {
    let kind = spec.node_name(node.kind)?;
    match kind {
        "identifier" => {
            out.push(Span::new(base, base.saturating_add(node.width)));
            Some(())
        }
        // Attribute/subscript targets assign existing members, not new names.
        "attribute" | "subscript" => Some(()),
        "tuple" | "list" | "parenthesized_expression" => {
            let mut offset = base;
            for child in node.children.as_slice() {
                match child {
                    GreenChild::Node { node: inner, .. } => {
                        collect_binding_targets(spec, inner, offset, out)?;
                        offset += inner.width;
                    }
                    GreenChild::Token(token) => offset += token.width,
                }
            }
            Some(())
        }
        _ => None,
    }
}

fn next_significant_token_is_assignment(
    source: &str,
    children: &[GreenChild],
    start: usize,
    base: u32,
) -> bool {
    let mut offset = base;
    for (index, child) in children.iter().enumerate() {
        let width = match child {
            GreenChild::Node { node, .. } => node.width,
            GreenChild::Token(token) => token.width,
        };
        if index > start {
            if let GreenChild::Token(token) = child
                && (token.is_trivia() || token.width == 0)
            {
                offset += width;
                continue;
            }
            return match child {
                GreenChild::Token(token) => {
                    source.get(offset as usize..(offset + token.width) as usize) == Some("=")
                }
                GreenChild::Node { .. } => false,
            };
        }
        offset += width;
    }
    false
}

fn assignment_targets(
    spec: &crate::engine::schema::LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
    out: &mut Vec<Span>,
) -> Option<()> {
    let children = node.children.as_slice();
    let mut offset = base;
    for (index, child) in children.iter().enumerate() {
        if let GreenChild::Node {
            field,
            node: child_node,
        } = child
        {
            let field_name = spec.field_name(*field).unwrap_or("");
            let is_chained_target = field_name == "value"
                && next_significant_token_is_assignment(source, children, index, base);
            if field_name == "target" || is_chained_target {
                collect_binding_targets(spec, child_node, offset, out)?;
            }
        }
        offset += match child {
            GreenChild::Node {
                node: child_node, ..
            } => child_node.width,
            GreenChild::Token(token) => token.width,
        };
    }
    Some(())
}

/// Lower declaration facts from one clean, validated Python Core item tree
/// rooted at `base`. Returns `None` when legacy-fallback is required.
fn item_declaration_facts(
    spec: &crate::engine::schema::LanguageSpec,
    source: &str,
    node: &GreenNode,
    base: u32,
) -> Option<Vec<DeclarationFact>> {
    let mut facts = Vec::new();
    walk_item(spec, source, node, base, None, true, &mut facts)?;
    Some(facts)
}

pub(super) struct PythonDeclarationLowering;

pub(super) static PY_DECLARATION_LOWERING: PythonDeclarationLowering = PythonDeclarationLowering;

impl DeclarationLowering for PythonDeclarationLowering {
    fn item_declaration_facts(
        &self,
        spec: &crate::engine::schema::LanguageSpec,
        source: &str,
        node: &GreenNode,
        base: u32,
        _leading_documentation: Option<crate::span::Span>,
        _budget: &mut ParseBudget,
    ) -> Option<Vec<DeclarationFact>> {
        item_declaration_facts(spec, source, node, base)
    }
}
