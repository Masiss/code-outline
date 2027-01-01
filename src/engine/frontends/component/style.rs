//! Structured, lossless style-region parsing for Vue/Svelte CSS-family
//! dialects (CSS, SCSS/LESS brace syntax). This parser models rules,
//! selectors, nested blocks, declarations and at-rules without claiming
//! semantic CSS completeness; indented-only syntax remains recovery-gated.

use super::style_lexer::{CSS_WHITESPACE, TOKEN_KINDS, tokenize_style};
use crate::engine::budget::ParseBudget;
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind, ParseStatus};
use crate::engine::frontend::{Frontend, ItemParse, ParsePlan};
use crate::engine::lex::LosslessToken;
use crate::engine::schema::{
    Capabilities, FieldSpec, LanguageSpec, NodeFlags, NodeKindId, NodeKindSpec,
};
use crate::engine::tree::{GreenChild, GreenNode, GreenToken};
use crate::span::Span;
use std::sync::Arc;

const CSS_STYLESHEET: NodeKindId = 1;
const CSS_ERROR: NodeKindId = 2;
const CSS_SEQUENCE: NodeKindId = 3;
const CSS_RULE: NodeKindId = 4;
const CSS_SELECTOR: NodeKindId = 5;
const CSS_BLOCK: NodeKindId = 6;
const CSS_DECLARATION: NodeKindId = 7;
const CSS_AT_RULE: NodeKindId = 8;

static NODE_KINDS: [NodeKindSpec; 8] = [
    n(CSS_STYLESHEET, "css_stylesheet"),
    n(CSS_ERROR, "error"),
    n(CSS_SEQUENCE, "style_sequence"),
    n(CSS_RULE, "style_rule"),
    n(CSS_SELECTOR, "style_selector"),
    n(CSS_BLOCK, "style_block"),
    n(CSS_DECLARATION, "style_declaration"),
    n(CSS_AT_RULE, "style_at_rule"),
];

static FIELDS: [FieldSpec; 0] = [];

pub(crate) static SPEC: LanguageSpec = LanguageSpec {
    id: std::borrow::Cow::Borrowed("css"),
    name: std::borrow::Cow::Borrowed("CSS style region"),
    schema_version: 1,
    grammar_schema_version: 1,
    node_schema_version: 1,
    outline_projection_version: 1,
    facts_schema_version: 0,
    frontend_contract_version: 1,
    root_kind: CSS_STYLESHEET,
    error_kind: CSS_ERROR,
    node_kinds: std::borrow::Cow::Borrowed(&NODE_KINDS),
    fields: std::borrow::Cow::Borrowed(&FIELDS),
    token_kinds: std::borrow::Cow::Borrowed(&TOKEN_KINDS),
    projection_cuts: std::borrow::Cow::Borrowed(&[]),
    capabilities: Capabilities {
        full_syntax: true,
        surface_syntax: true,
        incremental: false,
        queries: true,
        recovery: true,
        outline_projection: true,
        facts_projection: false,
    },
    unsupported: std::borrow::Cow::Borrowed(&[
        std::borrow::Cow::Borrowed("semantic_css_and_framework_compiler_completeness"),
        std::borrow::Cow::Borrowed("indented_sass_syntax"),
    ]),
};

const fn n(id: NodeKindId, name: &'static str) -> NodeKindSpec {
    NodeKindSpec {
        id,
        name: std::borrow::Cow::Borrowed(name),
    }
}

fn token_child(token: LosslessToken) -> GreenChild {
    GreenChild::Token(GreenToken::new(token.kind, token.width(), token.flags))
}

fn child_width(child: &GreenChild) -> u32 {
    match child {
        GreenChild::Node { node, .. } => node.width,
        GreenChild::Token(token) => token.width,
    }
}

fn node_from_children(kind: NodeKindId, children: Vec<GreenChild>, recovered: bool) -> GreenChild {
    let width = children
        .iter()
        .fold(0u32, |sum, child| sum.saturating_add(child_width(child)));
    let flags = if recovered {
        NodeFlags::RECOVERED
    } else {
        NodeFlags::NONE
    };
    GreenChild::Node {
        field: 0,
        node: Arc::new(GreenNode::new(
            kind,
            width,
            flags,
            children.into_boxed_slice(),
        )),
    }
}

struct StyleParser<'a> {
    source: &'a str,
    tokens: &'a [LosslessToken],
    diagnostics: Vec<CoreDiagnostic>,
    recovered: bool,
}

struct Prelude {
    children: Vec<GreenChild>,
    syntax_count: usize,
    has_colon: bool,
    first_text: Option<String>,
    first_span: Option<Span>,
}

impl Prelude {
    fn new() -> Self {
        Self {
            children: Vec::new(),
            syntax_count: 0,
            has_colon: false,
            first_text: None,
            first_span: None,
        }
    }

    fn push_trivia(&mut self, token: LosslessToken) {
        self.children.push(token_child(token));
    }

    fn push_syntax(&mut self, token: LosslessToken, text: &str) {
        if self.syntax_count == 0 {
            self.first_text = Some(text.to_owned());
            self.first_span = Some(token.span);
        }
        self.syntax_count += 1;
        if text == ":" {
            self.has_colon = true;
        }
        self.children.push(token_child(token));
    }

    fn take(&mut self) -> Vec<GreenChild> {
        self.syntax_count = 0;
        self.has_colon = false;
        self.first_text = None;
        self.first_span = None;
        std::mem::take(&mut self.children)
    }
}

impl<'a> StyleParser<'a> {
    fn text(&self, token: LosslessToken) -> &'a str {
        token.text(self.source)
    }

    fn parse_sequence(
        &mut self,
        index: &mut usize,
        end: usize,
        stop_at_rbrace: bool,
        in_block: bool,
    ) -> Vec<GreenChild> {
        let mut children = Vec::new();
        let mut prelude = Prelude::new();
        let mut paren = 0i32;
        let mut bracket = 0i32;
        while *index < end {
            let token = self.tokens[*index];
            let text = self.text(token);
            if token.is_trivia() {
                prelude.push_trivia(token);
                *index += 1;
                continue;
            }
            if text == "(" {
                paren += 1;
            } else if text == ")" {
                paren = (paren - 1).max(0);
            } else if text == "[" {
                bracket += 1;
            } else if text == "]" {
                bracket = (bracket - 1).max(0);
            }
            if paren == 0 && bracket == 0 && text == "}" {
                if stop_at_rbrace {
                    self.finish_pending(&mut children, &mut prelude, in_block, true, None);
                    return children;
                }
                self.recovered = true;
                self.diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::UnexpectedToken,
                    token.span,
                ));
                prelude.push_syntax(token, text);
                let error = node_from_children(CSS_ERROR, prelude.take(), true);
                children.push(error);
                *index += 1;
                continue;
            }
            if paren == 0 && bracket == 0 && (text == "{" || text == ";") {
                let opener = token;
                *index += 1;
                if text == ";" {
                    self.finish_pending(&mut children, &mut prelude, in_block, false, Some(opener));
                    continue;
                }
                let at_rule = prelude
                    .first_text
                    .as_deref()
                    .is_some_and(|text| text.starts_with('@'));
                let selector_tokens = prelude.take();
                let selector = node_from_children(CSS_SELECTOR, selector_tokens, false);
                let mut block_children = vec![token_child(opener)];
                let inner = self.parse_sequence(index, end, true, true);
                block_children.extend(inner);
                let closed = *index < end && self.text(self.tokens[*index]) == "}";
                if closed {
                    block_children.push(token_child(self.tokens[*index]));
                    *index += 1;
                } else {
                    self.recovered = true;
                    self.diagnostics.push(CoreDiagnostic::new(
                        DiagnosticKind::UnclosedDelimiter,
                        opener.span,
                    ));
                }
                let block = node_from_children(CSS_BLOCK, block_children, !closed);
                let kind = if at_rule { CSS_AT_RULE } else { CSS_RULE };
                children.push(node_from_children(kind, vec![selector, block], !closed));
                prelude = Prelude::new();
                continue;
            }
            prelude.push_syntax(token, text);
            *index += 1;
        }
        self.finish_pending(&mut children, &mut prelude, in_block, true, None);
        children
    }

    fn finish_pending(
        &mut self,
        children: &mut Vec<GreenChild>,
        prelude: &mut Prelude,
        in_block: bool,
        at_eof_or_close: bool,
        terminator: Option<LosslessToken>,
    ) {
        if prelude.syntax_count == 0 {
            let trivia = prelude.take();
            children.extend(trivia);
            return;
        }
        let first = prelude.first_text.clone().unwrap_or_default();
        let first_span = prelude.first_span.unwrap_or_else(|| Span::new(0, 0));
        let at_rule = first.starts_with('@');
        let variable = first.starts_with('$');
        let mixin_like = first.starts_with('.') || first.starts_with('#') || first.starts_with('&');
        let missing_token = (at_eof_or_close
            && terminator.is_none()
            && (!in_block || (!prelude.has_colon && !at_rule && !variable && !mixin_like)))
            || (terminator.is_some() && !prelude.has_colon && !at_rule && !variable && !mixin_like);
        let top_level_colon =
            !in_block && terminator.is_some() && prelude.has_colon && !variable && !at_rule;
        let recovered = missing_token || top_level_colon;
        if recovered {
            self.recovered = true;
            let kind = if missing_token {
                DiagnosticKind::MissingToken
            } else {
                DiagnosticKind::UnexpectedToken
            };
            self.diagnostics.push(CoreDiagnostic::new(kind, first_span));
        }
        let mut tokens = prelude.take();
        if let Some(terminator) = terminator {
            tokens.push(token_child(terminator));
        }
        let kind = if at_rule {
            CSS_AT_RULE
        } else {
            CSS_DECLARATION
        };
        children.push(node_from_children(kind, tokens, recovered));
    }
}

struct SassLine {
    indent: usize,
    tokens: Vec<LosslessToken>,
    has_syntax: bool,
    has_colon: bool,
    first_text: Option<String>,
    indent_done: bool,
}

fn split_sass_lines(source: &str, tokens: &[LosslessToken], start: usize) -> Vec<SassLine> {
    let mut lines = Vec::new();
    let mut current = SassLine {
        indent: 0,
        tokens: Vec::new(),
        has_syntax: false,
        has_colon: false,
        first_text: None,
        indent_done: false,
    };
    let push_token = |line: &mut SassLine, token: LosslessToken, source: &str| {
        let text = token.text(source);
        if !line.indent_done
            && token.is_trivia()
            && let Some(last) = text.rsplit(['\n', '\r']).next()
        {
            let count = last
                .bytes()
                .take_while(|b| matches!(b, b' ' | b'\t'))
                .count();
            line.indent += count;
        }
        if !token.is_trivia() {
            line.has_syntax = true;
            if text == ":" {
                line.has_colon = true;
            }
            if line.first_text.is_none() {
                line.first_text = Some(text.to_owned());
            }
            line.indent_done = true;
        }
        line.tokens.push(token);
    };
    for token in &tokens[start..] {
        let span_start = token.span.start as usize;
        let span_end = token.span.end as usize;
        if token.kind == CSS_WHITESPACE && source[span_start..span_end].contains('\n') {
            let text = &source[span_start..span_end];
            let mut offset = 0usize;
            while let Some(relative) = text[offset..].find('\n') {
                let newline = offset + relative;
                let piece_end = span_start + newline + 1;
                let piece = LosslessToken::new(
                    token.kind,
                    Span::new((span_start + offset) as u32, piece_end as u32),
                    token.flags,
                );
                push_token(&mut current, piece, source);
                lines.push(std::mem::replace(
                    &mut current,
                    SassLine {
                        indent: 0,
                        tokens: Vec::new(),
                        has_syntax: false,
                        has_colon: false,
                        first_text: None,
                        indent_done: false,
                    },
                ));
                offset = newline + 1;
            }
            if offset < text.len() {
                let piece = LosslessToken::new(
                    token.kind,
                    Span::new((span_start + offset) as u32, span_end as u32),
                    token.flags,
                );
                push_token(&mut current, piece, source);
            }
        } else {
            push_token(&mut current, *token, source);
        }
    }
    if !current.tokens.is_empty() {
        lines.push(current);
    }
    lines
}

fn parse_sass_block(
    source: &str,
    lines: &[SassLine],
    index: &mut usize,
    min_indent: usize,
) -> Vec<GreenChild> {
    let mut children = Vec::new();
    while *index < lines.len() {
        let line = &lines[*index];
        if !line.has_syntax {
            children.extend(line.tokens.iter().copied().map(token_child));
            *index += 1;
            continue;
        }
        if line.indent < min_indent {
            break;
        }
        let line_indent = line.indent;
        let line_tokens: Vec<GreenChild> = line.tokens.iter().copied().map(token_child).collect();
        let has_colon = line.has_colon;
        let first = line.first_text.clone().unwrap_or_default();
        *index += 1;
        let mut next_syntax = *index;
        while next_syntax < lines.len() && !lines[next_syntax].has_syntax {
            next_syntax += 1;
        }
        let has_children = next_syntax < lines.len() && lines[next_syntax].indent > line_indent;
        let at_rule = first.starts_with('@');
        let _ = source;
        if has_children {
            let nested = parse_sass_block(source, lines, index, line_indent + 1);
            let selector = node_from_children(CSS_SELECTOR, line_tokens, false);
            let block = node_from_children(CSS_BLOCK, nested, false);
            let kind = if at_rule { CSS_AT_RULE } else { CSS_RULE };
            children.push(node_from_children(kind, vec![selector, block], false));
        } else {
            let kind = if at_rule {
                CSS_AT_RULE
            } else {
                CSS_DECLARATION
            };
            let _ = has_colon;
            children.push(node_from_children(kind, line_tokens, false));
        }
    }
    children
}

struct StyleFrontend;

impl Frontend for StyleFrontend {
    fn spec(&self) -> &LanguageSpec {
        &SPEC
    }

    fn tokenize(&self, source: &str) -> crate::engine::lex::LexedSource {
        tokenize_style(source)
    }

    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        _plan: ParsePlan,
        _budget: &mut ParseBudget,
    ) -> Result<ItemParse, &'static str> {
        let mut parser = StyleParser {
            source,
            tokens,
            diagnostics: Vec::new(),
            recovered: false,
        };
        let mut index = start;
        let indented_sass = !tokens[start..]
            .iter()
            .any(|token| !token.is_trivia() && matches!(token.text(source), "{" | ";"));
        let children = if indented_sass {
            let lines = split_sass_lines(source, tokens, start);
            let mut line_index = 0usize;
            parse_sass_block(source, &lines, &mut line_index, 0)
        } else {
            parser.parse_sequence(&mut index, tokens.len(), false, false)
        };
        let node = node_from_children(CSS_SEQUENCE, children, parser.recovered);
        let node = match node {
            GreenChild::Node { node, .. } => node,
            GreenChild::Token(token) => Arc::new(GreenNode::new(
                CSS_SEQUENCE,
                token.width,
                NodeFlags::NONE,
                vec![GreenChild::Token(token)].into_boxed_slice(),
            )),
        };
        Ok(ItemParse {
            node,
            next_token: tokens.len(),
            status: if parser.recovered || !parser.diagnostics.is_empty() {
                ParseStatus::Recovered
            } else {
                ParseStatus::Complete
            },
            diagnostics: parser.diagnostics,
            ambiguity_forests: Vec::new(),
        })
    }
}

pub fn frontend() -> &'static dyn Frontend {
    static FRONTEND: StyleFrontend = StyleFrontend;
    &FRONTEND
}
