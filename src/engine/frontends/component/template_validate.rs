//! Vue template directive adjacency validation over the parsed markup tree.

use super::tokens::{
    TOK_CLOSE_TAG, TOK_COMMENT, TOK_OPEN_TAG, TOK_TEMPLATE_CONTENT, TOK_WHITESPACE,
};
use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind};
use crate::engine::schema::TokenFlags;
use crate::engine::tree::GreenChild;
use crate::span::Span;

fn has_directive(text: &str, name: &str) -> bool {
    let bytes = text.as_bytes();
    let needle = name.as_bytes();
    let mut index = 0usize;
    while index + needle.len() <= bytes.len() {
        if &bytes[index..index + needle.len()] == needle {
            let before_ok = index == 0 || matches!(bytes[index - 1], b' ' | b'\t' | b'\r' | b'\n');
            let after = index + needle.len();
            let after_ok = bytes.get(after).is_none_or(|byte| {
                matches!(*byte, b' ' | b'\t' | b'\r' | b'\n' | b'=' | b'>' | b'/')
            });
            if before_ok && after_ok {
                return true;
            }
        }
        index += 1;
    }
    false
}

fn tag_condition(text: &str) -> (bool, bool) {
    let else_if = has_directive(text, "v-else-if");
    let plain_else = !else_if && has_directive(text, "v-else");
    let if_directive = has_directive(text, "v-if");
    (else_if || plain_else, if_directive || else_if)
}

fn validate_children(
    children: &[GreenChild],
    source: &str,
    base: usize,
    diagnostics: &mut Vec<CoreDiagnostic>,
) {
    let mut offset = base;
    let mut last_conditional = false;
    for child in children {
        match child {
            GreenChild::Token(token) => {
                offset = offset.saturating_add(token.width as usize);
                if token.kind == TOK_WHITESPACE
                    || token.kind == TOK_COMMENT
                    || token.flags.contains(TokenFlags::TRIVIA)
                {
                    continue;
                }
                if token.kind == TOK_TEMPLATE_CONTENT || token.kind == TOK_CLOSE_TAG {
                    last_conditional = false;
                }
            }
            GreenChild::Node { node, .. } => {
                let width = node.width as usize;
                let mut open_text = "";
                let mut child_offset = offset;
                for grandchild in node.children.as_slice() {
                    if let GreenChild::Token(token) = grandchild {
                        if token.kind == TOK_OPEN_TAG {
                            let text = source
                                .get(
                                    child_offset..child_offset.saturating_add(token.width as usize),
                                )
                                .unwrap_or("");
                            open_text = text;
                            break;
                        }
                        child_offset = child_offset.saturating_add(token.width as usize);
                    } else {
                        break;
                    }
                }
                let (is_else, makes_conditional) = tag_condition(open_text);
                if is_else && !last_conditional {
                    diagnostics.push(CoreDiagnostic::new(
                        DiagnosticKind::UnexpectedToken,
                        Span::new(offset as u32, (offset + width).min(source.len()) as u32),
                    ));
                }
                validate_children(node.children.as_slice(), source, offset, diagnostics);
                last_conditional = makes_conditional;
                offset = offset.saturating_add(width);
            }
        }
    }
}

pub(super) fn validate_vue_directives(
    root: &[GreenChild],
    source: &str,
    base: usize,
    diagnostics: &mut Vec<CoreDiagnostic>,
    recovered: &mut bool,
) {
    let before = diagnostics.len();
    validate_children(root, source, base, diagnostics);
    if diagnostics.len() > before {
        *recovered = true;
    }
}
