//! Document-level item parser and region extraction for Vue/Svelte.

use super::lexer::{TagKind, tag_kind_of_open};
use super::tokens::{
    TOK_CLOSE_TAG, TOK_OPEN_TAG, TOK_SCRIPT_CONTENT, TOK_STYLE_CONTENT, TOK_TEMPLATE_CONTENT,
};
use super::{
    COMPONENT_ERROR, COMPONENT_SCRIPT_ELEMENT, COMPONENT_STYLE_ELEMENT, COMPONENT_TEMPLATE_ELEMENT,
    ComponentLanguage,
};
use crate::engine::budget::ParseBudget;
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind, ParseStatus};
use crate::engine::frontend::{Frontend, ItemParse};
use crate::engine::lex::{LexedSource, LosslessToken};
use crate::engine::lex_incremental::{IncrementalLex, LexDocument};
use crate::engine::parse_plan::ParsePlan;
use crate::engine::regions::{DocumentRegion, EmbeddedRegionKind};
use crate::engine::schema::{NodeFlags, TokenFlags};
use crate::engine::tree::{GreenChild, GreenNode, GreenToken};
use crate::span::Span;
use std::sync::Arc;

fn content_kind(tag: TagKind) -> u16 {
    match tag {
        TagKind::Script => TOK_SCRIPT_CONTENT,
        TagKind::Style => TOK_STYLE_CONTENT,
        TagKind::Template => TOK_TEMPLATE_CONTENT,
    }
}

fn element_kind(tag: TagKind) -> u16 {
    match tag {
        TagKind::Script => COMPONENT_SCRIPT_ELEMENT,
        TagKind::Style => COMPONENT_STYLE_ELEMENT,
        TagKind::Template => COMPONENT_TEMPLATE_ELEMENT,
    }
}

fn green_token(token: LosslessToken, plan: ParsePlan) -> GreenToken {
    let mut flags = token.flags;
    if plan != ParsePlan::FullSyntax && matches!(token.kind, TOK_SCRIPT_CONTENT | TOK_STYLE_CONTENT)
    {
        flags |= TokenFlags::OPAQUE;
    }
    GreenToken::new(token.kind, token.width(), flags)
}

fn node_from_tokens(
    kind: u16,
    tokens: &[LosslessToken],
    plan: ParsePlan,
    recovered: bool,
    opaque_node: bool,
) -> Arc<GreenNode> {
    let children: Vec<GreenChild> = tokens
        .iter()
        .copied()
        .map(|token| GreenChild::Token(green_token(token, plan)))
        .collect();
    let width = tokens
        .iter()
        .fold(0u32, |sum, token| sum.saturating_add(token.width()));
    let mut flags = if recovered {
        NodeFlags::RECOVERED
    } else {
        NodeFlags::NONE
    };
    if opaque_node {
        flags |= NodeFlags::OPAQUE;
    }
    Arc::new(GreenNode::new(
        kind,
        width,
        flags,
        children.into_boxed_slice(),
    ))
}

fn template_node(
    source: &str,
    span: Span,
    plan: ParsePlan,
    svelte: bool,
) -> (Arc<GreenNode>, Vec<CoreDiagnostic>, bool) {
    let parsed = super::template::parse_template(source, span, svelte);
    let width = parsed
        .children
        .iter()
        .fold(0u32, |sum, child| sum.saturating_add(child_width(child)));
    let flags = if parsed.recovered {
        NodeFlags::RECOVERED
    } else {
        NodeFlags::NONE
    };
    let _ = plan;
    (
        Arc::new(GreenNode::new(
            COMPONENT_TEMPLATE_ELEMENT,
            width,
            flags,
            parsed.children.into_boxed_slice(),
        )),
        parsed.diagnostics,
        parsed.recovered,
    )
}

fn child_width(child: &GreenChild) -> u32 {
    match child {
        GreenChild::Node { node, .. } => node.width,
        GreenChild::Token(token) => token.width,
    }
}

fn error_item(token: LosslessToken, plan: ParsePlan) -> ItemParse {
    let node = Arc::new(GreenNode::new(
        COMPONENT_ERROR,
        token.width(),
        NodeFlags::ERROR | NodeFlags::RECOVERED,
        vec![GreenChild::Token(green_token(token, plan))].into_boxed_slice(),
    ));
    ItemParse {
        node,
        next_token: 1,
        diagnostics: vec![CoreDiagnostic::new(
            DiagnosticKind::UnexpectedToken,
            token.span,
        )],
        ambiguity_forests: Vec::new(),
        status: ParseStatus::Recovered,
    }
}

pub(crate) fn parse_component_item(
    source: &str,
    tokens: &[LosslessToken],
    start: usize,
    plan: ParsePlan,
    _budget: &mut ParseBudget,
    svelte: bool,
) -> Result<ItemParse, &'static str> {
    let Some(first) = tokens.get(start).copied() else {
        return Err("component_item_missing");
    };
    if first.kind == TOK_TEMPLATE_CONTENT {
        let (node, diagnostics, recovered) = template_node(source, first.span, plan, svelte);
        return Ok(ItemParse {
            node,
            next_token: start + 1,
            diagnostics,
            ambiguity_forests: Vec::new(),
            status: if recovered {
                ParseStatus::Recovered
            } else {
                ParseStatus::Complete
            },
        });
    }
    if first.kind != TOK_OPEN_TAG {
        let mut error = error_item(first, plan);
        error.next_token = start + 1;
        return Ok(error);
    }
    let Some(tag) = tag_kind_of_open(source, first) else {
        let mut error = error_item(first, plan);
        error.next_token = start + 1;
        return Ok(error);
    };
    let mut consumed = vec![first];
    let mut index = start + 1;
    let mut recovered = false;
    let mut diagnostics = Vec::new();
    if let Some(content) = tokens.get(index).copied()
        && content.kind == content_kind(tag)
    {
        consumed.push(content);
        index += 1;
    }
    if let Some(close) = tokens.get(index).copied()
        && close.kind == TOK_CLOSE_TAG
    {
        consumed.push(close);
        index += 1;
    } else {
        recovered = true;
        diagnostics.push(CoreDiagnostic::new(
            DiagnosticKind::UnclosedDelimiter,
            first.span,
        ));
    }
    let mut node = node_from_tokens(element_kind(tag), &consumed, plan, recovered, false);
    if tag == TagKind::Template
        && let Some(content) = consumed
            .iter()
            .find(|token| token.kind == TOK_TEMPLATE_CONTENT)
    {
        let parsed = super::template::parse_template(source, content.span, svelte);
        let mut children = Vec::new();
        if let Some(open) = consumed.first().copied() {
            children.push(GreenChild::Token(green_token(open, plan)));
        }
        children.extend(parsed.children);
        if let Some(close) = consumed.last().copied().filter(|t| t.kind == TOK_CLOSE_TAG) {
            children.push(GreenChild::Token(green_token(close, plan)));
        }
        let width = children
            .iter()
            .fold(0u32, |sum, child| sum.saturating_add(child_width(child)));
        let any_recovered = recovered || parsed.recovered;
        let flags = if any_recovered {
            NodeFlags::RECOVERED
        } else {
            NodeFlags::NONE
        };
        recovered = any_recovered;
        diagnostics.extend(parsed.diagnostics);
        node = Arc::new(GreenNode::new(
            COMPONENT_TEMPLATE_ELEMENT,
            width,
            flags,
            children.into_boxed_slice(),
        ));
    }
    Ok(ItemParse {
        node,
        next_token: index,
        diagnostics,
        ambiguity_forests: Vec::new(),
        status: if recovered {
            ParseStatus::Recovered
        } else {
            ParseStatus::Complete
        },
    })
}

pub(super) fn script_language(open_text: &str) -> (Option<&'static str>, Option<&'static str>) {
    match attribute_value(open_text, "lang") {
        None => (Some("javascript"), None),
        Some(value) => match value.to_ascii_lowercase().as_str() {
            "" | "js" | "javascript" | "jsx" => (Some("javascript"), None),
            "ts" | "typescript" | "tsx" => (Some("typescript"), None),
            _ => (None, Some("unsupported_script_language")),
        },
    }
}

fn style_language(open_text: &str) -> (Option<&'static str>, Option<&'static str>) {
    match attribute_value(open_text, "lang") {
        None => (Some("css"), None),
        Some(value)
            if value.is_empty()
                || matches!(
                    value.to_ascii_lowercase().as_str(),
                    "css" | "scss" | "less" | "sass"
                ) =>
        {
            (Some("css"), None)
        }
        Some(_) => (None, Some("unsupported_style_language")),
    }
}

/// Extract a simple HTML-style attribute value from an opening tag.
fn attribute_value<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let bytes = tag.as_bytes();
    let mut index = 0usize;
    while index + name.len() <= bytes.len() {
        if tag[index..].to_ascii_lowercase().starts_with(name) {
            let before_ok = index == 0 || bytes[index - 1].is_ascii_whitespace();
            let after = index + name.len();
            let mut cursor = after;
            while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
                cursor += 1;
            }
            if before_ok && bytes.get(cursor) == Some(&b'=') {
                cursor += 1;
                while bytes.get(cursor).is_some_and(u8::is_ascii_whitespace) {
                    cursor += 1;
                }
                let quote = bytes
                    .get(cursor)
                    .copied()
                    .filter(|b| *b == b'"' || *b == b'\'');
                if quote.is_some() {
                    cursor += 1;
                }
                let start = cursor;
                while let Some(byte) = bytes.get(cursor).copied() {
                    if let Some(quote) = quote {
                        if byte == quote {
                            break;
                        }
                    } else if byte.is_ascii_whitespace() || byte == b'>' {
                        break;
                    }
                    cursor += 1;
                }
                return tag.get(start..cursor);
            }
        }
        index += 1;
    }
    None
}

pub(crate) fn component_regions<K: ComponentLanguage>(source: &str) -> Vec<DocumentRegion> {
    let lexed = super::lexer::tokenize::<K>(source);
    let tokens = &lexed.tokens;
    let mut regions = Vec::new();
    let mut index = 0usize;
    while let Some(token) = tokens.get(index).copied() {
        if token.kind == TOK_TEMPLATE_CONTENT {
            regions.push(DocumentRegion {
                kind: EmbeddedRegionKind::Template,
                span: token.span,
                content_span: token.span,
                language_id: None,
                unsupported: None,
            });
            index += 1;
            continue;
        }
        if token.kind != TOK_OPEN_TAG {
            index += 1;
            continue;
        }
        let Some(tag) = tag_kind_of_open(source, token) else {
            index += 1;
            continue;
        };
        let open_text = token.text(source);
        let mut next = index + 1;
        let mut content_span = Span::new(token.span.end, token.span.end);
        let mut content_token = None;
        if let Some(content) = tokens.get(next).copied()
            && content.kind == content_kind(tag)
        {
            content_span = content.span;
            content_token = Some(content);
            next += 1;
        }
        let close = tokens
            .get(next)
            .copied()
            .filter(|t| t.kind == TOK_CLOSE_TAG);
        if close.is_some() {
            next += 1;
        }
        if content_token.is_none()
            && let Some(close) = close
        {
            content_span = Span::new(token.span.end, close.span.start);
        }
        let span_end = close.map_or_else(
            || content_token.map_or(token.span.end, |t| t.span.end),
            |c| c.span.end,
        );
        let span = Span::new(token.span.start, span_end);
        let (kind, language_id, unsupported) = match tag {
            TagKind::Script => {
                let (language, unsupported) = script_language(open_text);
                (EmbeddedRegionKind::Script, language, unsupported)
            }
            TagKind::Style => {
                let (language, unsupported) = style_language(open_text);
                (EmbeddedRegionKind::Style, language, unsupported)
            }
            TagKind::Template => (EmbeddedRegionKind::Template, None, None),
        };
        regions.push(DocumentRegion {
            kind,
            span,
            content_span,
            language_id,
            unsupported,
        });
        index = next;
    }
    regions
}

impl<K: ComponentLanguage> Frontend for super::ComponentFrontend<K> {
    fn spec(&self) -> &'static crate::engine::schema::LanguageSpec {
        K::SPEC
    }

    fn declaration_lowering(
        &self,
    ) -> Option<&'static dyn crate::engine::facts::DeclarationLowering> {
        Some(super::declarations::lowering())
    }

    fn tokenize(&self, source: &str) -> LexedSource {
        super::lexer::tokenize::<K>(source)
    }

    fn tokenize_document(&self, source: &str) -> LexDocument {
        crate::engine::lex_incremental::build_lex_document::<super::lexer::ComponentLexer<'_, K>>(
            source,
        )
        .unwrap_or_else(|_| LexDocument::without_checkpoints(super::lexer::tokenize::<K>(source)))
    }

    fn lex_incremental(
        &self,
        old_source: &str,
        old: &LexDocument,
        edit: &crate::engine::source::Edit,
        new_source: &str,
    ) -> Result<IncrementalLex, &'static str> {
        crate::engine::lex_incremental::incremental_lex_document::<
            super::lexer::ComponentLexer<'_, K>,
        >(old_source, old, edit, new_source)
    }

    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        parse_component_item(source, tokens, start, plan, budget, K::SVELTE)
    }

    fn supports_plan(&self, _plan: ParsePlan) -> bool {
        true
    }

    fn item_trees_are_trivia_normalized(&self) -> bool {
        true
    }

    fn document_regions(&self, source: &str) -> Vec<DocumentRegion> {
        component_regions::<K>(source)
    }
}
