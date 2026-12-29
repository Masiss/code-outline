//! Rust declaration-fact classification over the generated schema.

use crate::engine::facts::{DeclarationFact, DeclarationFactKind, DeclarationLowering};
use crate::engine::frontends::shared::decl_lowering::{
    SchemaDeclarationLowering, SchemaDeclarationRules,
};
use crate::engine::frontends::shared::decl_tokens::{
    SyntaxToken, braced_body_tokens, declaration_fact, header_before_body, signature_end,
    split_top_level, syntax_tokens,
};
use crate::engine::schema::LanguageSpec;
use crate::engine::tree::GreenNode;
use crate::span::Span;

use super::lexer::RustLexer;

struct RustDeclarationRules;

static RUST_DECLARATION_LOWERING: SchemaDeclarationLowering<RustDeclarationRules> =
    SchemaDeclarationLowering::new(RustDeclarationRules);

pub(crate) fn lowering() -> &'static dyn DeclarationLowering {
    &RUST_DECLARATION_LOWERING
}

impl SchemaDeclarationRules for RustDeclarationRules {
    fn classify(
        &self,
        spec: &LanguageSpec,
        _source: &str,
        node: &GreenNode,
        _base: u32,
    ) -> Option<DeclarationFactKind> {
        let kind = spec.node_name(node.kind)?;
        Some(match kind {
            "function_item" | "function_signature" => DeclarationFactKind::Function,
            "struct_item" => DeclarationFactKind::Class,
            "enum_item" => DeclarationFactKind::Enum,
            "trait_item" => DeclarationFactKind::Interface,
            "type_item" => DeclarationFactKind::Alias,
            "const_item" | "static_item" => DeclarationFactKind::Value,
            "mod_item" => DeclarationFactKind::Module,
            _ => return None,
        })
    }

    fn descend_classified(&self, kind: DeclarationFactKind) -> bool {
        matches!(
            kind,
            DeclarationFactKind::Class
                | DeclarationFactKind::Interface
                | DeclarationFactKind::Enum
                | DeclarationFactKind::Module
        )
    }

    fn descend(&self, _spec: &LanguageSpec, _node: &GreenNode) -> bool {
        true
    }

    fn declaration_range_start(
        &self,
        _spec: &LanguageSpec,
        source: &str,
        _node: &GreenNode,
        base: u32,
    ) -> u32 {
        rust_modifier_start(source, base)
    }

    fn scope_signature_end(
        &self,
        spec: &LanguageSpec,
        source: &str,
        node: &GreenNode,
        base: u32,
    ) -> Option<u32> {
        let tokens = syntax_tokens(spec, source, node, base);
        let header = header_before_body(&tokens);
        Some(signature_end(header, base.saturating_add(node.width)))
    }

    fn member_facts(
        &self,
        spec: &LanguageSpec,
        source: &str,
        node: &GreenNode,
        base: u32,
        parent: Option<u32>,
        out: &mut Vec<DeclarationFact>,
    ) {
        let Some(parent) = parent else {
            return;
        };
        let Some(kind) = spec.node_name(node.kind) else {
            return;
        };
        let tokens = syntax_tokens(spec, source, node, base);
        let Some(body) = braced_body_tokens(&tokens) else {
            return;
        };
        match kind {
            "struct_item" => emit_rust_fields(source, body, Some(parent), out),
            "enum_item" => emit_rust_variants(source, body, parent, out),
            _ => {}
        }
    }

    fn finalize_facts(&self, spec: &LanguageSpec, source: &str, facts: &mut [DeclarationFact]) {
        let lexed = RustLexer::tokenize(source);
        let tokens: Vec<SyntaxToken<'_>> = lexed
            .tokens
            .iter()
            .filter(|token| {
                !token.is_missing()
                    && !spec.is_trivia_token(token.kind)
                    && token.kind != crate::engine::schema::TOKEN_ERROR
            })
            .filter_map(|token| {
                let text = source.get(token.span.start as usize..token.span.end as usize)?;
                (!text.is_empty()).then_some(SyntaxToken {
                    text,
                    span: token.span,
                    kind: token.kind,
                    is_identifier: spec.token_name(token.kind) == Some("ident"),
                })
            })
            .collect();
        let mut index = 0usize;
        while index < tokens.len() {
            if tokens[index].text != "impl" {
                index += 1;
                continue;
            }
            let Some(open) = tokens[index + 1..]
                .iter()
                .position(|token| token.text == "{")
                .map(|offset| index + 1 + offset)
            else {
                break;
            };
            let target = rust_impl_target(&tokens[index..open]);
            let Some(target) = target else {
                index = open + 1;
                continue;
            };
            let target_index = facts.iter().position(|fact| {
                matches!(
                    fact.kind,
                    DeclarationFactKind::Class
                        | DeclarationFactKind::Interface
                        | DeclarationFactKind::Enum
                ) && source.get(fact.name.start as usize..fact.name.end as usize) == Some(target)
            });
            let open_span = tokens[open].span;
            let mut depth = 1i32;
            let mut close = open + 1;
            while close < tokens.len() {
                match tokens[close].text {
                    "{" => depth += 1,
                    "}" => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                close += 1;
            }
            if let (Some(target_index), Some(close_token)) = (
                target_index.and_then(|index| u32::try_from(index).ok()),
                tokens.get(close),
            ) && depth == 0
            {
                for fact in facts.iter_mut() {
                    if fact.kind == DeclarationFactKind::Function
                        && fact.parent.is_none()
                        && fact.range.start > open_span.end
                        && fact.range.end <= close_token.span.start
                    {
                        fact.parent = Some(target_index);
                    }
                }
            }
            index = close + 1;
        }
    }
}

fn rust_member_start(source: &str, start: u32) -> u32 {
    let bytes = source.as_bytes();
    let mut pos = (start as usize).min(bytes.len());
    let mut best = pos;
    loop {
        while pos > 0 && matches!(bytes[pos - 1], b' ' | b'\t') {
            pos -= 1;
        }
        if pos == 0 || matches!(bytes[pos - 1], b'\n' | b'\r') {
            break;
        }
        let end = pos;
        if bytes[pos - 1] == b')' {
            let mut open = pos - 1;
            let mut found = None;
            while open > 0 {
                if bytes[open - 1] == b'(' {
                    found = Some(open - 1);
                    break;
                }
                if matches!(bytes[open - 1], b'\n' | b'\r') {
                    break;
                }
                open -= 1;
            }
            let Some(open) = found else {
                break;
            };
            let mut word_start = open;
            while word_start > 0 && matches!(bytes[word_start - 1], b' ' | b'\t') {
                word_start -= 1;
            }
            let word_end = word_start;
            while word_start > 0
                && (bytes[word_start - 1].is_ascii_alphanumeric() || bytes[word_start - 1] == b'_')
            {
                word_start -= 1;
            }
            if &source[word_start..word_end] == "pub" {
                best = word_start;
                pos = word_start;
                continue;
            }
            break;
        }
        while pos > 0 && (bytes[pos - 1].is_ascii_alphanumeric() || bytes[pos - 1] == b'_') {
            pos -= 1;
        }
        if pos == end {
            break;
        }
        if matches!(&source[pos..end], "pub" | "mut" | "ref" | "move") {
            best = pos;
        } else {
            break;
        }
    }
    u32::try_from(best).unwrap_or(start)
}

fn emit_rust_fields(
    source: &str,
    tokens: &[SyntaxToken<'_>],
    parent: Option<u32>,
    out: &mut Vec<DeclarationFact>,
) {
    for segment in split_top_level(tokens, ",") {
        let Some(colon) = segment.iter().position(|token| token.text == ":") else {
            continue;
        };
        let Some(name) = segment[..colon]
            .iter()
            .rev()
            .find(|token| token.is_identifier)
            .copied()
        else {
            continue;
        };
        let Some(range) = segment.first().zip(segment.last()).map(|(first, last)| {
            Span::new(rust_member_start(source, first.span.start), last.span.end)
        }) else {
            continue;
        };
        out.push(declaration_fact(
            DeclarationFactKind::Value,
            name.span,
            range,
            range,
            parent,
        ));
    }
}

fn emit_rust_variants(
    source: &str,
    tokens: &[SyntaxToken<'_>],
    parent: u32,
    out: &mut Vec<DeclarationFact>,
) {
    for segment in split_top_level(tokens, ",") {
        let Some((name_index, name)) = segment
            .iter()
            .enumerate()
            .find(|(_, token)| token.is_identifier)
            .map(|(index, token)| (index, *token))
        else {
            continue;
        };
        let Some(last) = segment.last() else {
            continue;
        };
        let range = Span::new(rust_member_start(source, name.span.start), last.span.end);
        let variant_index = u32::try_from(out.len()).unwrap_or(u32::MAX);
        out.push(declaration_fact(
            DeclarationFactKind::Value,
            name.span,
            range,
            range,
            Some(parent),
        ));
        if let Some(inner) = braced_body_tokens(&segment[name_index..]) {
            emit_rust_fields(source, inner, Some(variant_index), out);
        }
    }
}

fn rust_impl_target<'a>(header: &[SyntaxToken<'a>]) -> Option<&'a str> {
    let impl_index = header.iter().position(|token| token.text == "impl")?;
    let mut index = impl_index + 1;
    skip_angle_group(header, &mut index);
    let mut angle = 0i32;
    let mut for_index = None;
    for (offset, token) in header[index..].iter().enumerate() {
        match token.text {
            "<" => angle += 1,
            ">" => angle = (angle - 1).max(0),
            "for" if angle == 0 => {
                for_index = Some(index + offset + 1);
                break;
            }
            _ => {}
        }
    }
    let mut target_index = if let Some(after_for) = for_index {
        let mut target = after_for;
        skip_angle_group(header, &mut target);
        target
    } else {
        index
    };
    skip_angle_group(header, &mut target_index);
    header[target_index..]
        .iter()
        .find(|token| token.is_identifier)
        .map(|token| token.text)
}

fn skip_angle_group(tokens: &[SyntaxToken<'_>], index: &mut usize) {
    if tokens.get(*index).is_none_or(|token| token.text != "<") {
        return;
    }
    let mut depth = 0i32;
    while *index < tokens.len() {
        match tokens[*index].text {
            "<" => depth += 1,
            ">" => {
                depth -= 1;
                if depth == 0 {
                    *index += 1;
                    break;
                }
            }
            _ => {}
        }
        *index += 1;
    }
}

/// Expand a generated Rust item's base over lexer-trivia visibility modifiers
/// (`pub`, `pub(crate)`, `pub(in path)`) on the same line, keeping outer
/// attributes excluded and matching the documented declaration range contract.
fn rust_modifier_start(source: &str, base: u32) -> u32 {
    let bytes = source.as_bytes();
    let mut cursor = (base as usize).min(bytes.len());
    let mut start = cursor;
    loop {
        let mut before = cursor;
        while before > 0 && matches!(bytes[before - 1], b' ' | b'\t') {
            before -= 1;
        }
        if before == 0 || before == cursor || matches!(bytes[before - 1], b'\n' | b'\r') {
            break;
        }
        if bytes[before - 1] == b')' {
            let mut depth = 1i32;
            let mut open = before - 1;
            while open > 0 {
                open -= 1;
                match bytes[open] {
                    b')' => depth += 1,
                    b'(' => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if depth != 0 {
                break;
            }
            let mut word_end = open;
            while word_end > 0
                && (bytes[word_end - 1].is_ascii_alphanumeric() || bytes[word_end - 1] == b'_')
            {
                word_end -= 1;
            }
            if source.get(word_end..open) != Some("pub") {
                break;
            }
            start = word_end;
            cursor = word_end;
            continue;
        }
        let mut word_start = before;
        while word_start > 0
            && (bytes[word_start - 1].is_ascii_alphanumeric() || bytes[word_start - 1] == b'_')
        {
            word_start -= 1;
        }
        if source.get(word_start..before) == Some("pub") {
            start = word_start;
            cursor = word_start;
            // Continue to allow `pub` chains separated by whitespace (e.g.
            // malformed double modifiers); normal items stop next iteration.
            continue;
        }
        break;
    }
    u32::try_from(start).unwrap_or(base)
}
