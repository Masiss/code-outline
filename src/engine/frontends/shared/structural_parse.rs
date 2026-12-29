//! Shared structural statement/expression parser over flattened body tokens.

use super::structural::{StructuralKinds, StructuralLanguage};
use crate::engine::budget::StructuralBlockKey;
use crate::engine::schema::{NodeKindId, TokenFlags};

#[derive(Clone, Copy)]
pub(super) struct FlatToken<'a> {
    pub(super) kind: u16,
    pub(super) width: u32,
    pub(super) flags: TokenFlags,
    pub(super) text: &'a str,
}

#[derive(Clone, Debug)]
pub(super) struct Ast {
    pub kind: NodeKindId,
    pub start_flat: usize,
    pub end_flat: usize,
    pub children: Vec<Ast>,
}

pub(super) fn structural_block_key(flat: &[FlatToken<'_>]) -> StructuralBlockKey {
    let mut first = 0xcbf2_9ce4_8422_2325u64;
    let mut second = 0x9e37_79b9_7f4a_7c15u64;
    for token in flat {
        for byte in token
            .kind
            .to_le_bytes()
            .into_iter()
            .chain(token.width.to_le_bytes())
        {
            first ^= u64::from(byte);
            first = first.wrapping_mul(0x0000_0100_0000_01b3);
            second = second
                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                .wrapping_add(u64::from(byte));
        }
        for byte in token.flags.0.to_le_bytes() {
            first ^= u64::from(byte);
            first = first.wrapping_mul(0x0000_0100_0000_01b3);
            second = second
                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                .wrapping_add(u64::from(byte));
        }
        for byte in token.text.as_bytes() {
            first ^= u64::from(*byte);
            first = first.wrapping_mul(0x0000_0100_0000_01b3);
            second = second
                .wrapping_mul(0x9e37_79b9_7f4a_7c15)
                .wrapping_add(u64::from(*byte));
        }
    }
    StructuralBlockKey {
        tokens: u32::try_from(flat.len()).unwrap_or(u32::MAX),
        first,
        second,
    }
}

#[derive(Clone, Copy)]
pub(super) struct SyntaxAtom<'a> {
    pub(super) flat: usize,
    pub(super) text: &'a str,
    pub(super) kind: u16,
}

pub(super) struct StructuralParser<'a, 'l> {
    pub(super) syntax: Vec<SyntaxAtom<'a>>,
    pub(super) kinds: StructuralKinds,
    pub(super) language: &'l dyn StructuralLanguage,
}

const OPERATORS: &[&str] = &[
    ">>>=", "<<=", ">>=", "??=", "&&=", "||=", "===", "!==", "<=>", "...", "..=", "->*", ">>>",
    "++", "--", "&&", "||", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=",
    "<<", ">>", "??", "?.", "..", "->", "::", "=>", "+", "-", "*", "/", "%", "&", "|", "^", "!",
    "~", "=", "<", ">", "?", ":", ".", "(", ")", "[", "]", "{", "}", ";", ",",
];

impl<'a, 'l> StructuralParser<'a, 'l> {
    pub(super) fn new(
        _source: &'a str,
        flat: &[FlatToken<'a>],
        syntax_indices: &[usize],
        kinds: StructuralKinds,
        language: &'l dyn StructuralLanguage,
    ) -> Self {
        let syntax = syntax_indices
            .iter()
            .map(|&flat_index| SyntaxAtom {
                flat: flat_index,
                text: flat[flat_index].text,
                kind: flat[flat_index].kind,
            })
            .collect();
        Self {
            syntax,
            kinds,
            language,
        }
    }

    pub(super) fn text(&self, index: usize) -> Option<&'a str> {
        self.syntax.get(index).map(|atom| atom.text)
    }

    pub(super) fn ast(
        &self,
        kind: NodeKindId,
        start: usize,
        end: usize,
        children: Vec<Ast>,
    ) -> Ast {
        Ast {
            kind,
            start_flat: self.syntax[start].flat,
            end_flat: self.syntax[end].flat,
            children,
        }
    }

    pub(super) fn ast_from_flat(
        &self,
        kind: NodeKindId,
        start_flat: usize,
        end_flat: usize,
        children: Vec<Ast>,
    ) -> Ast {
        Ast {
            kind,
            start_flat,
            end_flat,
            children,
        }
    }

    fn is_op_text(text: &str) -> bool {
        text.chars().all(|ch| {
            !ch.is_alphanumeric() && ch != '_' && ch != '"' && ch != '\'' && !ch.is_whitespace()
        }) && !text.is_empty()
    }

    pub(super) fn operator_at(&self, pos: usize, hi: usize) -> Option<(&'static str, usize)> {
        if pos >= hi {
            return None;
        }
        let first = self.syntax[pos];
        if !Self::is_op_text(first.text) {
            return None;
        }
        let mut prefix = [0u8; 4];
        let mut prefix_len = 0usize;
        let mut lengths = [0usize; 4];
        let mut used = 0usize;
        let limit = hi.min(pos + 4);
        while pos + used < limit {
            let syntax = self.syntax[pos + used];
            if used > 0 {
                let prev = self.syntax[pos + used - 1];
                if syntax.flat != prev.flat + 1 || !Self::is_op_text(syntax.text) {
                    break;
                }
            }
            let bytes = syntax.text.as_bytes();
            lengths[used] = bytes.len();
            let copy = (prefix.len() - prefix_len).min(bytes.len());
            prefix[prefix_len..prefix_len + copy].copy_from_slice(&bytes[..copy]);
            prefix_len += copy;
            used += 1;
        }
        for operator in OPERATORS {
            let bytes = operator.as_bytes();
            if bytes.len() > prefix_len || &prefix[..bytes.len()] != bytes {
                continue;
            }
            let mut count = 0usize;
            let mut length = 0usize;
            while count < used && length < bytes.len() {
                length += lengths[count];
                count += 1;
            }
            if length == bytes.len() {
                return Some((operator, count));
            }
        }
        None
    }

    pub(super) fn find_matching(
        &self,
        open: usize,
        open_text: &str,
        close_text: &str,
    ) -> Option<usize> {
        let mut depth = 0i32;
        for pos in open..self.syntax.len() {
            let text = self.syntax[pos].text;
            if text == open_text {
                depth += 1;
            } else if text == close_text {
                depth -= 1;
                if depth == 0 {
                    return Some(pos);
                }
            }
        }
        None
    }
}
