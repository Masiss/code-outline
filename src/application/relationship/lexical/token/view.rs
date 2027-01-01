//! Borrowed runtime lossless-token view and TokenSlice/TokenStream storage.

use crate::engine::lex::LosslessToken;
use crate::language::Language;

use super::{Token, TokenKind, tokenize};

/// Cheap, copyable view over a token sequence: either the existing owned
/// relationship scanner storage or a borrowed canonical runtime lossless-token
/// view (coarse direct index without a second owned token Vec).
#[derive(Clone, Copy)]
pub(in crate::application::relationship) enum TokenSlice<'a> {
    Owned(&'a [Token]),
    Borrowed {
        view: &'a BorrowedTokenView<'a>,
        start: usize,
        end: usize,
    },
}

impl<'a> TokenSlice<'a> {
    pub(in crate::application::relationship) fn len(self) -> usize {
        match self {
            Self::Owned(tokens) => tokens.len(),
            Self::Borrowed { start, end, .. } => end.saturating_sub(start),
        }
    }

    pub(in crate::application::relationship) fn is_empty(self) -> bool {
        self.len() == 0
    }

    pub(in crate::application::relationship) fn get(self, index: usize) -> Option<Token> {
        if index >= self.len() {
            return None;
        }
        match self {
            Self::Owned(tokens) => tokens.get(index).copied(),
            Self::Borrowed { view, start, .. } => view.get(start + index),
        }
    }

    pub(in crate::application::relationship) fn at(self, index: usize) -> Token {
        self.get(index).expect("token index out of bounds")
    }

    pub(in crate::application::relationship) fn kind_at(self, index: usize) -> TokenKind {
        match self {
            Self::Owned(tokens) => tokens[index].kind,
            Self::Borrowed { view, start, .. } => view
                .kind_at(start + index)
                .expect("token index out of bounds"),
        }
    }

    pub(in crate::application::relationship) fn slice<R: std::ops::RangeBounds<usize>>(
        self,
        range: R,
    ) -> Self {
        use std::ops::Bound;
        let start = match range.start_bound() {
            Bound::Included(index) => *index,
            Bound::Excluded(index) => index.saturating_add(1),
            Bound::Unbounded => 0,
        };
        let end = match range.end_bound() {
            Bound::Included(index) => Some(index.saturating_add(1)),
            Bound::Excluded(index) => Some(*index),
            Bound::Unbounded => None,
        };
        let len = self.len();
        let end = end.unwrap_or(len);
        assert!(start <= end && end <= len, "token slice out of bounds");
        match self {
            Self::Owned(tokens) => Self::Owned(&tokens[start..end]),
            Self::Borrowed {
                view, start: base, ..
            } => Self::Borrowed {
                view,
                start: base + start,
                end: base + end,
            },
        }
    }

    pub(in crate::application::relationship) fn iter(self) -> TokenSliceIter<'a> {
        match self {
            Self::Owned(tokens) => TokenSliceIter::Owned(tokens.iter()),
            Self::Borrowed { view, start, end } => TokenSliceIter::Borrowed {
                view,
                next: start,
                end,
            },
        }
    }

    pub(in crate::application::relationship) fn partition_point(
        self,
        mut predicate: impl FnMut(&Token) -> bool,
    ) -> usize {
        let mut low = 0usize;
        let mut high = self.len();
        while low < high {
            let mid = low + (high - low) / 2;
            let token = self.at(mid);
            if predicate(&token) {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        low
    }
}

pub(in crate::application::relationship) enum TokenSliceIter<'a> {
    Owned(std::slice::Iter<'a, Token>),
    Borrowed {
        view: &'a BorrowedTokenView<'a>,
        next: usize,
        end: usize,
    },
}

impl Iterator for TokenSliceIter<'_> {
    type Item = Token;

    fn next(&mut self) -> Option<Token> {
        match self {
            Self::Owned(iter) => iter.next().copied(),
            Self::Borrowed { view, next, end } => {
                if *next >= *end {
                    return None;
                }
                let token = view.get(*next);
                *next += 1;
                token
            }
        }
    }

    fn nth(&mut self, n: usize) -> Option<Token> {
        match self {
            Self::Owned(iter) => iter.nth(n).copied(),
            Self::Borrowed { view, next, end } => {
                let skip = n.checked_add(1)?;
                let target = next.checked_add(skip)?;
                if target > *end {
                    *next = *end;
                    return None;
                }
                *next = target;
                view.get(target - 1)
            }
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = match self {
            Self::Owned(iter) => iter.len(),
            Self::Borrowed { next, end, .. } => end.saturating_sub(*next),
        };
        (remaining, Some(remaining))
    }
}

impl ExactSizeIterator for TokenSliceIter<'_> {}

pub(in crate::application::relationship) struct TokenStream<'a> {
    storage: TokenStorage<'a>,
}

enum TokenStorage<'a> {
    Owned(Vec<Token>),
    Borrowed(BorrowedTokenView<'a>),
}

impl<'a> TokenStream<'a> {
    pub(super) fn owned(tokens: Vec<Token>) -> Self {
        Self {
            storage: TokenStorage::Owned(tokens),
        }
    }

    pub(in crate::application::relationship) fn view(&self) -> TokenSlice<'_> {
        match &self.storage {
            TokenStorage::Owned(tokens) => TokenSlice::Owned(tokens),
            TokenStorage::Borrowed(view) => TokenSlice::Borrowed {
                view,
                start: 0,
                end: view.len(),
            },
        }
    }
}

pub(in crate::application::relationship) struct BorrowedTokenView<'a> {
    source: &'a str,
    lossless: &'a [LosslessToken],
    direct: Vec<u32>,
    count: usize,
}

const MAX_DIRECT_RUNTIME_TOKENS: usize = 1 << 23;
const MAX_DIRECT_VARIANTS: u32 = 31;

impl<'a> BorrowedTokenView<'a> {
    fn new(source: &'a str, language: Language, lossless: &'a [LosslessToken]) -> Option<Self> {
        if !matches!(
            language,
            Language::JavaScript | Language::TypeScript | Language::Python
        ) {
            return None;
        }
        let frontend = crate::engine::registry::frontend_for_language(language)?;
        let specs = frontend.spec().token_kinds.as_ref();
        let max_id = specs
            .iter()
            .map(|spec| usize::from(spec.id))
            .max()
            .unwrap_or(0)
            + 1;
        let mut kind_map: Vec<Option<TokenKind>> = vec![None; max_id];
        let mut reject_embedded = vec![false; max_id];
        let mut string_kind = vec![false; max_id];
        for spec in specs {
            let id = usize::from(spec.id);
            let kind = match spec.name.as_ref() {
                "ident" | "keyword" => Some(TokenKind::Ident),
                "number" => Some(TokenKind::Number),
                "string" | "template" | "regex" | "jsx" | "char" | "rune" => {
                    Some(TokenKind::String)
                }
                "punct" => Some(TokenKind::Punct),
                "directive" => Some(TokenKind::Directive),
                _ => None,
            };
            if let Some(slot) = kind_map.get_mut(id) {
                *slot = kind;
            }
            if matches!(spec.name.as_ref(), "template" | "regex" | "jsx")
                && let Some(slot) = reject_embedded.get_mut(id)
            {
                *slot = true;
            }
            if spec.name == "string"
                && let Some(slot) = string_kind.get_mut(id)
            {
                *slot = true;
            }
        }
        let is_js_like = matches!(language, Language::JavaScript | Language::TypeScript);
        if language == Language::Python {
            let bytes = source.as_bytes();
            if bytes
                .windows(2)
                .any(|pair| pair == b"\\\n" || pair == b"\\\r")
                || source.contains("::")
            {
                return None;
            }
        }
        let bytes = source.as_bytes();
        if lossless.len() > MAX_DIRECT_RUNTIME_TOKENS {
            return None;
        }
        let mut direct: Vec<u32> = Vec::new();
        let mut line_break = true;
        for (runtime_index, item) in lossless.iter().enumerate() {
            let mapped = kind_map.get(usize::from(item.kind)).copied().flatten();
            if item.is_trivia() || item.width() == 0 {
                let text = item.text(source);
                if text.bytes().any(|byte| byte == b'\n' || byte == b'\r') {
                    line_break = true;
                }
                continue;
            }
            if item.is_error()
                || item.is_missing()
                || mapped.is_none()
                || (is_js_like
                    && reject_embedded
                        .get(usize::from(item.kind))
                        .copied()
                        .unwrap_or(false))
            {
                return None;
            }
            if language == Language::Python
                && string_kind
                    .get(usize::from(item.kind))
                    .copied()
                    .unwrap_or(false)
            {
                let text = item.text(source);
                let lower = text.as_bytes();
                if lower
                    .first()
                    .is_some_and(|byte| matches!(byte, b'f' | b'F' | b't' | b'T'))
                    || (lower
                        .get(1)
                        .is_some_and(|byte| matches!(byte, b'f' | b'F' | b't' | b'T'))
                        && lower
                            .first()
                            .is_some_and(|byte| matches!(byte, b'r' | b'R' | b'b' | b'B')))
                {
                    return None;
                }
            }
            let kind = mapped?;
            let kind_code = match kind {
                TokenKind::Punct => 0u32,
                TokenKind::Ident => 1u32,
                TokenKind::Number => 2u32,
                TokenKind::String => 3u32,
                TokenKind::Directive => 4u32,
            };
            let start = item.span.start as usize;
            let end = item.span.end as usize;
            if end > bytes.len() || start >= end {
                return None;
            }
            let mut variants = 1u32;
            if kind == TokenKind::Ident
                && is_js_like
                && bytes.get(start) == Some(&b'#')
                && end > start + 1
            {
                variants = 2;
            } else if kind == TokenKind::Punct && end - start > 1 {
                let mut count = 1u32;
                let mut cursor = start;
                while cursor < end {
                    let width = punct_width_runtime(bytes, cursor).min(end - cursor).max(1);
                    cursor += width;
                    if cursor < end {
                        count = count.checked_add(1)?;
                    }
                }
                variants = count;
            }
            if variants > MAX_DIRECT_VARIANTS {
                return None;
            }
            let runtime_bits = (runtime_index as u32) << 9;
            for variant in 0..variants {
                let encoded_variant = if variants == 1 { 0 } else { variant + 1 };
                let encoded = runtime_bits
                    | (u32::from(line_break) << 8)
                    | (encoded_variant << 3)
                    | kind_code;
                direct.push(encoded);
                line_break = false;
            }
        }
        direct.shrink_to_fit();
        let count = direct.len();
        Some(Self {
            source,
            lossless,
            direct,
            count,
        })
    }

    fn len(&self) -> usize {
        self.count
    }

    fn kind_at(&self, index: usize) -> Option<TokenKind> {
        let encoded = *self.direct.get(index)?;
        match encoded & 0x7 {
            0 => Some(TokenKind::Punct),
            1 => Some(TokenKind::Ident),
            2 => Some(TokenKind::Number),
            3 => Some(TokenKind::String),
            4 => Some(TokenKind::Directive),
            _ => None,
        }
    }

    fn get(&self, index: usize) -> Option<Token> {
        let encoded = *self.direct.get(index)?;
        let runtime_index = (encoded >> 9) as usize;
        let variant = ((encoded >> 3) & 0x1f) as u8;
        let kind = match encoded & 0x7 {
            0 => TokenKind::Punct,
            1 => TokenKind::Ident,
            2 => TokenKind::Number,
            3 => TokenKind::String,
            4 => TokenKind::Directive,
            _ => return None,
        };
        let item = self.lossless.get(runtime_index)?;
        let start = item.span.start;
        let end = item.span.end;
        let (kind, start, end) = if variant == 0 {
            (kind, start, end)
        } else if kind == TokenKind::Ident
            && self.source.as_bytes().get(start as usize) == Some(&b'#')
        {
            match variant {
                1 => (TokenKind::Punct, start, start + 1),
                2 => (TokenKind::Ident, start + 1, end),
                _ => return None,
            }
        } else if kind == TokenKind::Punct {
            let bytes = self.source.as_bytes();
            let end_usize = end as usize;
            let mut cursor = start as usize;
            let mut remaining = variant;
            let mut found = None;
            while cursor < end_usize {
                let width = punct_width_runtime(bytes, cursor)
                    .min(end_usize - cursor)
                    .max(1);
                remaining = remaining.checked_sub(1)?;
                if remaining == 0 {
                    found = Some((cursor as u32, (cursor + width) as u32));
                    break;
                }
                cursor += width;
            }
            let (chunk_start, chunk_end) = found?;
            (TokenKind::Punct, chunk_start, chunk_end)
        } else {
            return None;
        };
        Some(Token {
            kind,
            flags: ((encoded >> 8) & 1) as u8,
            start,
            end,
        })
    }
}

fn punct_width_runtime(bytes: &[u8], index: usize) -> usize {
    let pair = bytes.get(index..index + 2);
    let multi = matches!(
        pair,
        Some(b"::")
            | Some(b"->")
            | Some(b"=>")
            | Some(b":=")
            | Some(b"==")
            | Some(b"!=")
            | Some(b"<=")
            | Some(b">=")
            | Some(b"&&")
            | Some(b"||")
            | Some(b"??")
            | Some(b"?.")
            | Some(b"..")
            | Some(b"++")
            | Some(b"--")
            | Some(b"+=")
            | Some(b"-=")
            | Some(b"*=")
            | Some(b"/=")
    );
    if multi { 2 } else { 1 }
}

pub(in crate::application::relationship) fn tokenize_with_runtime_tokens<'a>(
    source: &'a str,
    language: Language,
    runtime_tokens: Option<&'a [LosslessToken]>,
) -> TokenStream<'a> {
    if let Some(lossless) = runtime_tokens
        && let Some(view) = BorrowedTokenView::new(source, language, lossless)
    {
        return TokenStream {
            storage: TokenStorage::Borrowed(view),
        };
    }
    tokenize(source, language)
}

#[cfg(test)]
mod borrowed_view_tests {
    use super::*;

    fn assert_view_matches(source: &str, language: Language) {
        let frontend = crate::engine::registry::frontend_for_language(language).unwrap();
        let lexed = frontend.tokenize(source);
        let view = BorrowedTokenView::new(source, language, &lexed.tokens).expect("borrowed view");
        let slice = TokenSlice::Borrowed {
            view: &view,
            start: 0,
            end: view.len(),
        };
        let scanner = tokenize(source, language);
        let scanner_tokens = scanner.view();
        assert_eq!(slice.len(), scanner_tokens.len());
        for index in 0..slice.len() {
            let left = scanner_tokens.at(index);
            let right = slice.at(index);
            assert_eq!(left.kind, right.kind, "kind at {index}");
            assert_eq!(left.flags, right.flags, "flags at {index}");
            assert_eq!(left.start, right.start, "start at {index}");
            assert_eq!(left.end, right.end, "end at {index}");
        }
        assert_eq!(slice.iter().collect::<Vec<_>>().len(), scanner_tokens.len());
        let sub = slice.slice(1..slice.len().saturating_sub(1));
        assert_eq!(sub.len(), slice.len().saturating_sub(2));
    }

    #[test]
    fn borrowed_view_matches_scanner_and_falls_back_for_embedded_syntax() {
        assert_view_matches(
            "export function f(x) { return x + 1; }\nconst y = f(1);\n",
            Language::JavaScript,
        );
        assert_view_matches(
            "function g(a: number): number { return a * 2; }\n",
            Language::TypeScript,
        );
        assert_view_matches("def f(x):\n    y = x + 1\n    return y\n", Language::Python);
        for (source, language) in [
            ("const t = `a${x}b`;", Language::JavaScript),
            ("const e = <Widget x={1} />;", Language::JavaScript),
            ("const r = /a\\/b/g;", Language::JavaScript),
            ("def f(x):\n    return f\"{x}\"\n", Language::Python),
            ("x = 1\\\n    + 2\n", Language::Python),
        ] {
            let frontend = crate::engine::registry::frontend_for_language(language).unwrap();
            let lexed = frontend.tokenize(source);
            assert!(
                BorrowedTokenView::new(source, language, &lexed.tokens).is_none(),
                "expected fallback for {source:?}"
            );
        }
    }
}
