//! Input preparation from bound generated-parser tokens into lossless terminal
//! and trivia buffers.

use super::coretree_binding::GrammarSchemaBinding;
use crate::engine::grammar::TerminalId;
use crate::engine::lex::LosslessToken;
use crate::engine::parser_support::GreenTrivia;
use crate::engine::schema::{LanguageSpec, TokenFlags, TokenKindId};
use crate::engine::tree::{GreenChild, GreenToken};

/// One raw token supplied to the generated parser. Trivia has `terminal: None`;
/// syntax tokens carry their generated terminal id.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BoundInputToken {
    pub terminal: Option<TerminalId>,
    pub token: LosslessToken,
}

pub(super) struct PreparedInput {
    pub(super) terminals: Vec<(TerminalId, LosslessToken)>,
    pub(super) trivia_before: Vec<PreparedTrivia>,
    pub(super) trailing_trivia: GreenTrivia,
    /// Number of syntax terminals in the validated prefix excluded from this
    /// prepared suffix (zero for a fresh full-entry parse).
    pub(super) terminal_offset: usize,
}

/// Compact leading-trivia slot stored per syntax token. Most tokens carry zero
/// or one trivia leaf, so the common representation is half the size of a
/// general `GreenTrivia` buffer; multi-leaf runs spill to one boxed vector.
#[derive(Clone, Debug, Default)]
pub(super) enum PreparedTrivia {
    #[default]
    Empty,
    One(GreenToken),
    /// Boxed only to keep the per-token enum compact; the vector carries the
    /// rare multi-leaf trivia run.
    #[allow(clippy::box_collection)]
    Many(Box<Vec<GreenChild>>),
}

impl PreparedTrivia {
    fn push_token(&mut self, token: GreenToken) {
        match self {
            Self::Empty => *self = Self::One(token),
            Self::One(previous) => {
                let previous = *previous;
                *self = Self::Many(Box::new(vec![
                    GreenChild::Token(previous),
                    GreenChild::Token(token),
                ]));
            }
            Self::Many(items) => items.push(GreenChild::Token(token)),
        }
    }

    pub(super) fn to_green(&self) -> GreenTrivia {
        match self {
            Self::Empty => GreenTrivia::Empty,
            Self::One(token) => GreenTrivia::One(GreenChild::Token(*token)),
            Self::Many(items) => GreenTrivia::Many((**items).clone()),
        }
    }

    fn into_green(self) -> GreenTrivia {
        match self {
            Self::Empty => GreenTrivia::Empty,
            Self::One(token) => GreenTrivia::One(GreenChild::Token(token)),
            Self::Many(items) => GreenTrivia::Many(*items),
        }
    }
}

pub(super) fn prepare_input_with_offset(
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
    source: &str,
    input: &[BoundInputToken],
    terminal_offset: usize,
) -> Result<PreparedInput, &'static str> {
    let syntax_count = input.iter().filter(|item| !item.token.is_trivia()).count();
    let mut terminals = Vec::with_capacity(syntax_count);
    let mut trivia_before = Vec::with_capacity(syntax_count);
    let mut pending_trivia = PreparedTrivia::Empty;
    for item in input {
        let token = item.token;
        if source
            .get(token.span.start as usize..token.span.end as usize)
            .is_none()
        {
            return Err("token_span_out_of_source");
        }
        if token.is_trivia() {
            if item.terminal.is_some() || !spec.is_trivia_token(token.kind) || token.is_missing() {
                return Err("invalid_trivia_token");
            }
            pending_trivia.push_token(GreenToken::new(token.kind, token.width(), token.flags));
            continue;
        }
        let terminal = item.terminal.ok_or("syntax_token_missing_terminal")?;
        let terminal_binding = binding
            .terminal(terminal)
            .ok_or("terminal_binding_missing")?;
        let binding_matches = terminal_binding.token_kind == token.kind
            && token.flags.contains(terminal_binding.flags);
        if (!binding_matches && !token.flags.contains(TokenFlags::ERROR)) || token.is_trivia() {
            return Err("terminal_token_mismatch");
        }
        trivia_before.push(std::mem::take(&mut pending_trivia));
        terminals.push((terminal, token));
    }
    Ok(PreparedInput {
        terminals,
        trivia_before,
        trailing_trivia: pending_trivia.into_green(),
        terminal_offset,
    })
}

/// Read-only prepared token view consumed by the shared CoreTree entry parser.
pub(super) trait PreparedView {
    fn terminal_len(&self) -> usize;
    fn terminal_offset(&self) -> usize;
    fn terminal_at(&self, index: usize) -> Option<(TerminalId, LosslessToken)>;
    fn leading_at(&self, index: usize) -> GreenTrivia;
    fn trailing(&self) -> &GreenTrivia;
    fn bound_terminals(&self) -> Option<&[(TerminalId, LosslessToken)]>;
}

impl PreparedView for PreparedInput {
    #[inline]
    fn terminal_len(&self) -> usize {
        self.terminals.len()
    }

    #[inline]
    fn terminal_offset(&self) -> usize {
        self.terminal_offset
    }

    #[inline]
    fn terminal_at(&self, index: usize) -> Option<(TerminalId, LosslessToken)> {
        self.terminals.get(index).copied()
    }

    #[inline]
    fn leading_at(&self, index: usize) -> GreenTrivia {
        self.trivia_before
            .get(index)
            .map_or(GreenTrivia::Empty, PreparedTrivia::to_green)
    }

    #[inline]
    fn trailing(&self) -> &GreenTrivia {
        &self.trailing_trivia
    }

    #[inline]
    fn bound_terminals(&self) -> Option<&[(TerminalId, LosslessToken)]> {
        Some(&self.terminals)
    }
}

/// Zero-copy prepared view for clean whole-document entries: syntax terminals
/// are stored as compact ids plus raw-token indices; lossless tokens and
/// leading trivia stay in the lexed slice and are converted only on shift.
pub(super) struct BorrowedMappedInput<'a> {
    tokens: &'a [LosslessToken],
    terminals: Vec<TerminalId>,
    raw_indices: Vec<u32>,
    cuts: &'a [(usize, usize)],
    synthetic_kind: TokenKindId,
    trailing: GreenTrivia,
}

fn trivia_from_tokens(tokens: &[LosslessToken]) -> GreenTrivia {
    match tokens {
        [] => GreenTrivia::Empty,
        [token] => GreenTrivia::One(GreenChild::Token(GreenToken::new(
            token.kind,
            token.width(),
            token.flags,
        ))),
        tokens => GreenTrivia::Many(
            tokens
                .iter()
                .map(|token| {
                    GreenChild::Token(GreenToken::new(token.kind, token.width(), token.flags))
                })
                .collect(),
        ),
    }
}

impl PreparedView for BorrowedMappedInput<'_> {
    #[inline]
    fn terminal_len(&self) -> usize {
        self.terminals.len()
    }

    #[inline]
    fn terminal_offset(&self) -> usize {
        0
    }

    #[inline]
    fn terminal_at(&self, index: usize) -> Option<(TerminalId, LosslessToken)> {
        let raw_index = *self.raw_indices.get(index)? as usize;
        Some((*self.terminals.get(index)?, *self.tokens.get(raw_index)?))
    }

    #[inline]
    fn leading_at(&self, index: usize) -> GreenTrivia {
        let Some(raw_index) = self.raw_indices.get(index).map(|index| *index as usize) else {
            return GreenTrivia::Empty;
        };
        let start = if index == 0 {
            0
        } else {
            self.raw_indices
                .get(index - 1)
                .map_or(0, |previous| *previous as usize + 1)
        };
        if self.cuts.is_empty() {
            trivia_from_tokens(self.tokens.get(start..raw_index).unwrap_or(&[]))
        } else {
            collapsed_trivia(
                self.tokens,
                self.cuts,
                self.synthetic_kind,
                start,
                raw_index,
            )
        }
    }

    #[inline]
    fn trailing(&self) -> &GreenTrivia {
        &self.trailing
    }

    #[inline]
    fn bound_terminals(&self) -> Option<&[(TerminalId, LosslessToken)]> {
        None
    }
}

fn collapsed_trivia(
    tokens: &[LosslessToken],
    cuts: &[(usize, usize)],
    synthetic_kind: TokenKindId,
    start_raw: usize,
    end_raw: usize,
) -> GreenTrivia {
    let end_raw = end_raw.min(tokens.len());
    if start_raw >= end_raw {
        return GreenTrivia::Empty;
    }
    let mut trivia = GreenTrivia::new();
    let mut cut_idx = cuts.partition_point(|&(_, end)| end <= start_raw);
    let mut cursor = start_raw;
    while cursor < end_raw {
        if cut_idx < cuts.len() {
            let (cut_start, cut_end) = cuts[cut_idx];
            if cut_start > cursor {
                let stop = cut_start.min(end_raw);
                for token in &tokens[cursor..stop] {
                    trivia.push(GreenChild::Token(GreenToken::new(
                        token.kind,
                        token.width(),
                        token.flags,
                    )));
                }
                cursor = stop;
                continue;
            }
            let cut_end = cut_end.min(end_raw);
            if cut_end > cursor {
                let first = cursor.max(cut_start);
                if first < cut_end && tokens[first].span.start < tokens[cut_end - 1].span.end {
                    let width = tokens[cut_end - 1].span.end - tokens[first].span.start;
                    trivia.push(GreenChild::Token(GreenToken::new(
                        synthetic_kind,
                        width,
                        TokenFlags::TRIVIA | TokenFlags::OPAQUE,
                    )));
                }
                cursor = cut_end;
            }
            cut_idx += 1;
            continue;
        }
        for token in &tokens[cursor..end_raw] {
            trivia.push(GreenChild::Token(GreenToken::new(
                token.kind,
                token.width(),
                token.flags,
            )));
        }
        cursor = end_raw;
    }
    trivia
}

/// Validate and map clean lossless tokens without copying token metadata or
/// per-token trivia buffers into a second prepared-input representation.
pub(super) fn prepare_mapped_borrowed_input<'a, F>(
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
    source: &str,
    tokens: &'a [LosslessToken],
    terminal_for: F,
) -> Result<BorrowedMappedInput<'a>, &'static str>
where
    F: FnMut(LosslessToken) -> Option<TerminalId>,
{
    prepare_mapped_borrowed_input_with_cuts(
        binding,
        spec,
        source,
        tokens,
        terminal_for,
        &[],
        TokenKindId::default(),
    )
    .map(|(input, _)| input)
}

/// Validate and map clean tokens while replacing each sorted, non-overlapping
/// projection cut range with one synthetic opaque trivia span. Returns the
/// prepared view plus the collapsed token count for budget accounting.
#[allow(clippy::too_many_arguments)]
pub(super) fn prepare_mapped_borrowed_input_with_cuts<'a, F>(
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
    source: &str,
    tokens: &'a [LosslessToken],
    mut terminal_for: F,
    cuts: &'a [(usize, usize)],
    synthetic_kind: TokenKindId,
) -> Result<(BorrowedMappedInput<'a>, usize), &'static str>
where
    F: FnMut(LosslessToken) -> Option<TerminalId>,
{
    let mut terminals = Vec::new();
    let mut raw_indices = Vec::new();
    let mut collapsed_len = 0usize;
    let mut cut_idx = 0usize;
    let mut index = 0usize;
    while index < tokens.len() {
        if cut_idx < cuts.len() && cuts[cut_idx].0 == index {
            let (start, end) = cuts[cut_idx];
            let end = end.min(tokens.len()).max(start);
            if end > start {
                let span_start = tokens[start].span.start;
                let span_end = tokens[end - 1].span.end;
                if span_start < span_end {
                    collapsed_len += 1;
                }
                index = end;
            }
            cut_idx += 1;
            continue;
        }
        let token = tokens[index];
        collapsed_len += 1;
        if source
            .get(token.span.start as usize..token.span.end as usize)
            .is_none()
        {
            return Err("token_span_out_of_source");
        }
        if token.is_trivia() {
            if !spec.is_trivia_token(token.kind) || token.is_missing() {
                return Err("invalid_trivia_token");
            }
            index += 1;
            continue;
        }
        let terminal = terminal_for(token).ok_or("fast_token_unmapped")?;
        let terminal_binding = binding
            .terminal(terminal)
            .ok_or("terminal_binding_missing")?;
        let binding_matches = terminal_binding.token_kind == token.kind
            && token.flags.contains(terminal_binding.flags);
        if (!binding_matches && !token.flags.contains(TokenFlags::ERROR)) || token.is_trivia() {
            return Err("terminal_token_mismatch");
        }
        terminals.push(terminal);
        raw_indices.push(u32::try_from(index).map_err(|_| "token_index_overflow")?);
        index += 1;
    }
    let trailing_start = raw_indices.last().map_or(0, |last| *last as usize + 1);
    let trailing = if cuts.is_empty() {
        trivia_from_tokens(tokens.get(trailing_start..).unwrap_or(&[]))
    } else {
        collapsed_trivia(tokens, cuts, synthetic_kind, trailing_start, tokens.len())
    };
    Ok((
        BorrowedMappedInput {
            tokens,
            terminals,
            raw_indices,
            cuts,
            synthetic_kind,
            trailing,
        },
        collapsed_len,
    ))
}

pub(super) fn prepare_input(
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
    source: &str,
    input: &[BoundInputToken],
) -> Result<PreparedInput, &'static str> {
    prepare_input_with_offset(binding, spec, source, input, 0)
}

pub(super) fn prepare_input_suffix(
    binding: &GrammarSchemaBinding,
    spec: &LanguageSpec,
    source: &str,
    input: &[BoundInputToken],
    terminal_offset: usize,
) -> Result<PreparedInput, &'static str> {
    prepare_input_with_offset(binding, spec, source, input, terminal_offset)
}
