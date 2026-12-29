//! Header-only syntax token views for declaration names/signatures.
//!
//! Declaration lowering needs full token streams for enum members and C
//! aggregate trailing declarators, but structural name spans only inspect the
//! header before a body/initializer. Stopping traversal at the first top-level
//! `{`, `=>`, or `;` avoids flattening entire method/class bodies on every
//! transformed item.

use super::decl_tokens::SyntaxToken;
use crate::engine::schema::LanguageSpec;
use crate::engine::tree::{GreenChild, GreenNode};
use crate::span::Span;

pub(crate) fn syntax_header_tokens<'a>(
    spec: &LanguageSpec,
    source: &'a str,
    node: &GreenNode,
    base: u32,
) -> Vec<SyntaxToken<'a>> {
    let mut out = Vec::new();
    let mut offset = base;
    let mut paren = 0i32;
    let mut bracket = 0i32;
    collect_header(
        spec,
        source,
        node,
        &mut offset,
        &mut paren,
        &mut bracket,
        &mut out,
    );
    out
}

fn collect_header<'a>(
    spec: &LanguageSpec,
    source: &'a str,
    node: &GreenNode,
    offset: &mut u32,
    paren: &mut i32,
    bracket: &mut i32,
    out: &mut Vec<SyntaxToken<'a>>,
) -> bool {
    for child in node.children.as_slice() {
        match child {
            GreenChild::Token(token) => {
                let start = *offset;
                let end = start.saturating_add(token.width);
                *offset = end;
                if token.is_trivia()
                    || spec.is_trivia_token(token.kind)
                    || token.is_missing()
                    || token.kind == crate::engine::schema::TOKEN_ERROR
                {
                    continue;
                }
                let Some(text) = source.get(start as usize..end as usize) else {
                    continue;
                };
                if text.is_empty() {
                    continue;
                }
                match text {
                    "(" => *paren += 1,
                    ")" => *paren = (*paren - 1).max(0),
                    "[" => *bracket += 1,
                    "]" => *bracket = (*bracket - 1).max(0),
                    "{" | "=>" | ";" if *paren == 0 && *bracket == 0 => return true,
                    _ => {}
                }
                let is_identifier = spec.token_name(token.kind) == Some("ident");
                out.push(SyntaxToken {
                    text,
                    span: Span::new(start, end),
                    kind: token.kind,
                    is_identifier,
                });
            }
            GreenChild::Node { node: child, .. } => {
                if collect_header(spec, source, child, offset, paren, bracket, out) {
                    return true;
                }
            }
        }
    }
    false
}
