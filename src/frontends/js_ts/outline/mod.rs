//! Compatibility adapter from the engine-owned JS/TS streaming declaration
//! projection to the legacy outline result types.

use crate::engine::frontends::javascript::outline_projection::{self, DeclarationProjection};
use crate::outline::{
    Declaration, Diagnostic, DiagnosticKind, ParseResult, ScopeId, SymbolKind, TextRange,
};
use crate::span::Span;

fn range(span: Span) -> TextRange {
    TextRange::from_usize(span.start as usize, span.end as usize)
}

fn kind(kind: crate::engine::facts::DeclarationFactKind) -> SymbolKind {
    use crate::engine::facts::DeclarationFactKind;
    match kind {
        DeclarationFactKind::Module => SymbolKind::Module,
        DeclarationFactKind::Class => SymbolKind::Class,
        DeclarationFactKind::Interface => SymbolKind::Interface,
        DeclarationFactKind::Enum => SymbolKind::Enum,
        DeclarationFactKind::Function => SymbolKind::Function,
        DeclarationFactKind::Value => SymbolKind::Value,
        DeclarationFactKind::Alias => SymbolKind::Alias,
    }
}

pub(crate) fn parse(source: &str) -> ParseResult {
    let DeclarationProjection { facts, diagnostics } = outline_projection::parse(source);
    let declarations = facts
        .into_iter()
        .enumerate()
        .map(|(index, fact)| Declaration {
            kind: kind(fact.kind),
            name: range(fact.name),
            range: range(fact.range),
            signature: range(fact.signature),
            parent_scope: fact.parent.map(ScopeId),
            own_scope: fact
                .opens_scope
                .then(|| ScopeId(u32::try_from(index).unwrap_or(u32::MAX))),
            documentation: fact.documentation.map(range),
        })
        .collect();
    ParseResult {
        declarations,
        documentation_fragments: Vec::new(),
        diagnostics: diagnostics
            .into_iter()
            .map(|span| Diagnostic {
                range: range(span),
                kind: DiagnosticKind::UnclosedDelimiter,
            })
            .collect(),
        coverage_uncertain: false,
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
