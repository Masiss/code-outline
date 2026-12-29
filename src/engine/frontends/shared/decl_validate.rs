//! Shared conditional-directive validation helpers for C/C++ token diagnostics.

use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind};
use crate::engine::lex::LosslessToken;

fn directive_keyword(text: &str) -> Option<&str> {
    let rest = text.trim_start().strip_prefix('#')?.trim_start();
    let end = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
    (end > 0).then_some(&rest[..end])
}

/// Flag standalone `@` punctuation outside strings/comments/directives.
/// This is never valid C/C++ syntax and would otherwise be accepted by the
/// bounded token-group item grammar as Complete.
pub(crate) fn invalid_at_token_diagnostics(
    source: &str,
    tokens: &[LosslessToken],
) -> Vec<CoreDiagnostic> {
    let mut diagnostics = Vec::new();
    let mut conditional_depth = 0i32;
    for token in tokens {
        if token.kind == super::decl_common::TOK_DIRECTIVE {
            let text = source
                .get(token.span.start as usize..token.span.end as usize)
                .unwrap_or("");
            match directive_keyword(text) {
                Some("if" | "ifdef" | "ifndef") => conditional_depth += 1,
                Some("endif") => conditional_depth = (conditional_depth - 1).max(0),
                // Alternate-branch directives consume through their matching
                // `#endif` token in the lexer, so they close the conditional.
                Some("else" | "elif" | "elifdef" | "elifndef") => {
                    conditional_depth = (conditional_depth - 1).max(0);
                }
                _ => {}
            }
            continue;
        }
        if !token.is_trivia() && token.text(source) == "@" && conditional_depth == 0 {
            diagnostics.push(CoreDiagnostic::new(
                DiagnosticKind::UnexpectedToken,
                token.span,
            ));
        }
    }
    diagnostics
}
