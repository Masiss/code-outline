//! Token ABI shared by the canonical lexical engine adapters and grammars.

use crate::analysis::types::DiagnosticFact;
use crate::scan;
use crate::span::Span;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TokenKind {
    Ident,
    Number,
    String,
    Template,
    Regex,
    Jsx,
    Punct,
    Eof,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    pub line_break_before: bool,
}

#[derive(Clone, Debug, Default)]
pub struct LexOutput {
    pub tokens: Vec<Token>,
    pub diagnostics: Vec<DiagnosticFact>,
}

impl Token {
    #[must_use]
    pub fn text(self, source: &str) -> &str {
        source
            .get(self.span.start as usize..self.span.end as usize)
            .unwrap_or("")
    }
}

/// Return byte spans of `${...}` expression interiors inside a template token.
#[must_use]
pub fn template_interpolations(source: &str, span: Span) -> Vec<Span> {
    scan::template_interpolation_spans(source, span.start as usize, span.end as usize)
        .into_iter()
        .map(|(start, end)| {
            Span::new(
                u32::try_from(start).unwrap_or(u32::MAX),
                u32::try_from(end).unwrap_or(u32::MAX),
            )
        })
        .collect()
}
