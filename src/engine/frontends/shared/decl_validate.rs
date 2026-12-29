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

/// Flag unbalanced `[`/`]` tokens in syntax positions. Generated declaration
/// grammars model bracket interiors as balanced token groups and otherwise do
/// not diagnose a missing closing bracket.
pub(crate) fn unmatched_bracket_diagnostics(
    source: &str,
    tokens: &[crate::engine::lex::LosslessToken],
) -> Vec<crate::engine::diagnostics::CoreDiagnostic> {
    use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind};
    let mut stack = Vec::new();
    let mut diagnostics = Vec::new();
    for token in tokens.iter().filter(|token| !token.is_trivia()) {
        match token.text(source) {
            "[" => stack.push(token.span),
            "]" if stack.pop().is_none() => diagnostics.push(CoreDiagnostic::new(
                DiagnosticKind::UnexpectedToken,
                token.span,
            )),
            _ => {}
        }
    }
    for span in stack {
        diagnostics.push(CoreDiagnostic::new(DiagnosticKind::UnclosedDelimiter, span));
    }
    diagnostics
}

fn is_call_like_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first == '_' || first.is_alphabetic())
        || !chars.all(|ch| ch == '_' || ch.is_alphanumeric())
    {
        return false;
    }
    !matches!(
        text,
        "if" | "while"
            | "for"
            | "switch"
            | "catch"
            | "return"
            | "sizeof"
            | "alignof"
            | "_Alignof"
            | "_Generic"
            | "_Static_assert"
            | "static_assert"
            | "typeof"
            | "__typeof__"
            | "decltype"
            | "noexcept"
            | "constexpr"
            | "when"
    )
}

pub(crate) fn trailing_operator_diagnostics(
    source: &str,
    tokens: &[crate::engine::lex::LosslessToken],
    allow_macro_arguments: bool,
) -> Vec<crate::engine::diagnostics::CoreDiagnostic> {
    use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind};
    let is_syntax = |token: &crate::engine::lex::LosslessToken| {
        !token.is_trivia() || token.kind == super::decl_common::TOK_MODIFIER
    };
    let is_operator = |text: &str| {
        matches!(
            text,
            "+" | "-"
                | "*"
                | "/"
                | "%"
                | "&"
                | "|"
                | "^"
                | "="
                | "=="
                | "!="
                | "&&"
                | "||"
                | "+="
                | "-="
                | "*="
                | "/="
                | "%="
                | "&="
                | "|="
                | "^="
                | "<<="
                | ">>="
        )
    };
    let postfix_double =
        |left: &crate::engine::lex::LosslessToken,
         before_left: Option<&crate::engine::lex::LosslessToken>| {
            let text = left.text(source);
            matches!(text, "+" | "-")
                && before_left.is_some_and(|before| {
                    before.text(source) == text && before.span.end == left.span.start
                })
        };
    let mut diagnostics = Vec::new();
    let mut macro_stack: Vec<bool> = Vec::new();
    let mut macro_depth = 0usize;
    let mut previous: Option<&crate::engine::lex::LosslessToken> = None;
    let mut before_previous: Option<&crate::engine::lex::LosslessToken> = None;
    let mut previous_in_macro = false;
    let mut last_syntax: Option<&crate::engine::lex::LosslessToken> = None;
    for (raw_index, token) in tokens.iter().enumerate() {
        if !is_syntax(token) {
            continue;
        }
        let right = token.text(source);
        let current_in_macro = macro_depth > 0;
        if let Some(left_token) = previous {
            let left = left_token.text(source);
            let pointer_like = matches!(left, "*" | "&");
            let lambda_capture_default = left == "=" && matches!(right, "]" | ",");
            let scope_colon_pair = right == ":"
                && tokens
                    .iter()
                    .skip(raw_index + 1)
                    .find(|next| is_syntax(next))
                    .is_some_and(|next| {
                        next.text(source) == ":" && next.span.start == token.span.end
                    });
            let missing_rhs = !pointer_like
                && !lambda_capture_default
                && !scope_colon_pair
                && matches!(right, "}" | ")" | "]" | "," | ";" | ":");
            if is_operator(left)
                && missing_rhs
                && !previous_in_macro
                && !postfix_double(left_token, before_previous)
            {
                diagnostics.push(CoreDiagnostic::new(
                    DiagnosticKind::UnexpectedToken,
                    left_token.span,
                ));
            }
        }
        if allow_macro_arguments {
            match right {
                "(" => {
                    let is_macro = previous
                        .is_some_and(|previous| is_call_like_identifier(previous.text(source)));
                    macro_stack.push(is_macro);
                    if is_macro {
                        macro_depth += 1;
                    }
                }
                ")" if macro_stack.pop() == Some(true) => {
                    macro_depth = macro_depth.saturating_sub(1);
                }
                _ => {}
            }
        }
        before_previous = previous;
        previous = Some(token);
        previous_in_macro = current_in_macro;
        last_syntax = Some(token);
    }
    if let Some(last) = last_syntax {
        let text = last.text(source);
        if is_operator(text)
            && !previous_in_macro
            && !matches!(text, "*" | "&")
            && !postfix_double(last, before_previous)
        {
            diagnostics.push(CoreDiagnostic::new(
                DiagnosticKind::UnexpectedToken,
                last.span,
            ));
        }
    }
    diagnostics
}

pub(crate) fn preprocessor_diagnostics(
    source: &str,
    tokens: &[crate::engine::lex::LosslessToken],
) -> Vec<crate::engine::diagnostics::CoreDiagnostic> {
    use super::decl_common::{TOK_CHAR, TOK_COMMENT, TOK_STRING};
    use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind};
    use crate::span::Span;
    let bytes = source.as_bytes();
    let mut opaque: Vec<(usize, usize)> = tokens
        .iter()
        .filter(|token| matches!(token.kind, TOK_STRING | TOK_CHAR | TOK_COMMENT))
        .map(|token| (token.span.start as usize, token.span.end as usize))
        .collect();
    if !opaque.is_sorted() {
        opaque.sort_unstable();
    }
    let in_opaque = |opaque: &[(usize, usize)], position: usize| {
        let index = opaque.partition_point(|&(_, end)| end <= position);
        opaque
            .get(index)
            .is_some_and(|&(start, end)| start <= position && position < end)
    };
    let mut diagnostics = Vec::new();
    let mut conditional_starts: Vec<usize> = Vec::new();
    let mut directive_active = false;
    let mut pos = 0usize;
    while pos <= bytes.len() {
        let line_start = pos;
        let mut line_end = pos;
        while line_end < bytes.len() && !matches!(bytes[line_end], b'\n' | b'\r') {
            line_end += 1;
        }
        let mut next = line_end;
        if next < bytes.len() {
            if bytes[next] == b'\r' {
                next += 1;
                if bytes.get(next) == Some(&b'\n') {
                    next += 1;
                }
            } else {
                next += 1;
            }
        }
        if line_start >= bytes.len() && line_start != 0 {
            break;
        }
        let mut p = line_start;
        while p < line_end && matches!(bytes[p], b' ' | b'\t') {
            p += 1;
        }
        let position_in_opaque = in_opaque(&opaque, p);
        let continuation = directive_active;
        let directive_header =
            p < line_end && bytes[p] == b'#' && !position_in_opaque && !continuation;
        let in_directive = directive_header || (continuation && !position_in_opaque);
        if in_directive {
            if directive_header {
                let mut q = p + 1;
                while q < line_end && matches!(bytes[q], b' ' | b'\t') {
                    q += 1;
                }
                let name_start = q;
                while q < line_end && bytes[q].is_ascii_alphabetic() {
                    q += 1;
                }
                let name = &source[name_start..q];
                if name.is_empty() {
                    // Numeric line markers (`# 1 "file"`) and null directives are
                    // allowed; nothing to validate here.
                } else if !matches!(
                    name,
                    "if" | "ifdef"
                        | "ifndef"
                        | "elif"
                        | "elifdef"
                        | "elifndef"
                        | "else"
                        | "endif"
                        | "define"
                        | "undef"
                        | "include"
                        | "include_next"
                        | "import"
                        | "line"
                        | "error"
                        | "warning"
                        | "pragma"
                        | "embed"
                        | "ident"
                        | "sccs"
                        | "assert"
                        | "unassert"
                ) {
                    diagnostics.push(CoreDiagnostic::new(
                        DiagnosticKind::UnexpectedToken,
                        Span::new(name_start as u32, q as u32),
                    ));
                }
                if matches!(name, "if" | "ifdef" | "ifndef") {
                    conditional_starts.push(line_start);
                } else if name == "endif" {
                    conditional_starts.pop();
                }
                if matches!(name, "include" | "include_next") {
                    let segment = &bytes[p..line_end];
                    if let Some(open) = segment.iter().position(|b| *b == b'<')
                        && !segment[open + 1..].contains(&b'>')
                    {
                        diagnostics.push(CoreDiagnostic::new(
                            DiagnosticKind::UnclosedDelimiter,
                            Span::new((p + open) as u32, line_end as u32),
                        ));
                    }
                }
            }
            let mut scan = p;
            while scan < line_end {
                let b = bytes[scan];
                if b == b'/' && bytes.get(scan + 1) == Some(&b'/') {
                    break;
                }
                if b == b'/' && bytes.get(scan + 1) == Some(&b'*') {
                    let comment_start = scan;
                    scan += 2;
                    let mut closed = false;
                    while scan < bytes.len() {
                        if bytes[scan] == b'*' && bytes.get(scan + 1) == Some(&b'/') {
                            scan += 2;
                            closed = true;
                            break;
                        }
                        scan += 1;
                    }
                    if !closed {
                        diagnostics.push(CoreDiagnostic::new(
                            DiagnosticKind::UnclosedDelimiter,
                            Span::new(comment_start as u32, scan as u32),
                        ));
                        let insert = opaque.partition_point(|&(start, _)| start < comment_start);
                        opaque.insert(insert, (comment_start, scan));
                    }
                    continue;
                }
                if b == b'"' || b == b'\'' {
                    let quote = b;
                    let quote_start = scan;
                    scan += 1;
                    let mut closed = false;
                    while scan < bytes.len() && scan < line_end {
                        if bytes[scan] == b'\\' {
                            scan = (scan + 2).min(bytes.len());
                            continue;
                        }
                        if bytes[scan] == quote {
                            scan += 1;
                            closed = true;
                            break;
                        }
                        scan += 1;
                    }
                    if !closed {
                        diagnostics.push(CoreDiagnostic::new(
                            DiagnosticKind::LexicalError,
                            Span::new(quote_start as u32, scan as u32),
                        ));
                    }
                    continue;
                }
                scan += 1;
            }
        }
        let mut trimmed_end = line_end;
        while trimmed_end > line_start && matches!(bytes[trimmed_end - 1], b' ' | b'\t') {
            trimmed_end -= 1;
        }
        directive_active =
            in_directive && trimmed_end > line_start && bytes[trimmed_end - 1] == b'\\';
        if next == line_start {
            break;
        }
        pos = next;
    }
    if let Some(&start) = conditional_starts.first() {
        diagnostics.push(CoreDiagnostic::new(
            DiagnosticKind::UnclosedDelimiter,
            Span::new(start as u32, source.len() as u32),
        ));
    }
    diagnostics
}
