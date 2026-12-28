//! Document-level validation recovery helpers shared by generated frontends.

use super::generated::GeneratedDocumentLanguage;
use crate::engine::budget::ParseBudget;
use crate::engine::diagnostics::ParseStatus;
use crate::engine::lex::LosslessToken;
use crate::engine::parse_plan::DocumentParse;
use crate::engine::tree::GreenChild;

/// Preserve an all-trivia document (for example a C translation unit that
/// contains only directives/comments) while surfacing lexical validation
/// diagnostics such as an unterminated directive or comment.
#[cfg(feature = "grammar-dev")]
pub(super) fn all_trivia_document<L: GeneratedDocumentLanguage>(
    language: &L,
    source: &str,
    tokens: &[LosslessToken],
    budget: &mut ParseBudget,
) -> Option<DocumentParse> {
    let validation = language.validation_diagnostics(source, tokens);
    if validation.is_empty() {
        return None;
    }
    if !budget.tokens(tokens.len() as u64) {
        return None;
    }
    let kept_diagnostics = super::generated::retained_diagnostics(&validation, budget);
    let children: Vec<GreenChild> = tokens
        .iter()
        .map(|token| {
            GreenChild::Token(crate::engine::tree::GreenToken::new(
                token.kind,
                token.width(),
                token.flags,
            ))
        })
        .collect();
    budget.record_reparsed_tokens(tokens.len() as u64);
    budget.record_reparsed_bytes(source.len() as u64);
    Some(DocumentParse {
        children,
        diagnostics: kept_diagnostics,
        ambiguity_forests: Vec::new(),
        status: ParseStatus::Recovered,
        resume_token: None,
    })
}
