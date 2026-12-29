//! Lexical lookahead helpers for the shared declaration lexer.

use crate::engine::schema::TokenKindId;

pub(crate) struct ScanItemConfig<'a> {
    pub(crate) collect_cuts: bool,
    pub(crate) cut_markers: &'a [&'a str],
    pub(crate) standalone_kind: Option<TokenKindId>,
    pub(crate) aggregate_tail_enabled: bool,
    pub(crate) macro_style_items: bool,
}

/// Consume a preprocessor directive starting at `start`, including backslash
/// continuations. Returns the end offset and whether this is an alternate
/// branch directive (`else`/`elif`).
pub(super) fn directive_end(source: &str, start: usize) -> (usize, bool) {
    let bytes = source.as_bytes();
    let mut p = start + 1;
    while p < bytes.len() && matches!(bytes[p], b' ' | b'\t') {
        p += 1;
    }
    let name_start = p;
    while p < bytes.len() && bytes[p].is_ascii_alphabetic() {
        p += 1;
    }
    let directive = &source[name_start..p];
    let skip_alternate = matches!(directive, "else" | "elif");
    let mut pos = start;
    loop {
        let line_start = pos;
        let mut block_comment = false;
        while pos < bytes.len() {
            if block_comment {
                if bytes.get(pos) == Some(&b'*') && bytes.get(pos + 1) == Some(&b'/') {
                    block_comment = false;
                    pos += 2;
                } else {
                    pos += 1;
                }
                continue;
            }
            if bytes.get(pos) == Some(&b'/') && bytes.get(pos + 1) == Some(&b'*') {
                block_comment = true;
                pos += 2;
                continue;
            }
            if matches!(bytes.get(pos), Some(b'\n' | b'\r')) {
                break;
            }
            pos += 1;
        }
        let continued = block_comment || {
            let mut trimmed = pos;
            while trimmed > line_start && matches!(bytes[trimmed - 1], b' ' | b'\t') {
                trimmed -= 1;
            }
            trimmed > line_start && bytes[trimmed - 1] == b'\\'
        };
        if !continued {
            break;
        }
        if bytes.get(pos) == Some(&b'\r') {
            pos += 1;
        }
        if bytes.get(pos) == Some(&b'\n') {
            pos += 1;
        } else {
            break;
        }
    }
    (pos, skip_alternate)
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

/// Skip a preprocessor alternate branch through its matching `#endif`.
pub(crate) fn skip_alternate_branch(source: &str, mut pos: usize) -> usize {
    let bytes = source.as_bytes();
    let mut depth = 1i32;
    while pos < bytes.len() && depth > 0 {
        if bytes[pos] == b'\r' {
            pos += 1;
            if bytes.get(pos) == Some(&b'\n') {
                pos += 1;
            }
            continue;
        }
        if bytes[pos] == b'\n' {
            pos += 1;
            continue;
        }
        let line_start = pos;
        while pos < bytes.len() && !matches!(bytes[pos], b'\n' | b'\r') {
            pos += 1;
        }
        let line = &source[line_start..pos];
        let trimmed = line.trim_start_matches([' ', '\t']);
        if let Some(rest) = trimmed.strip_prefix('#') {
            let rest = rest.trim_start_matches([' ', '\t']);
            let end = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
            let word = &rest[..end];
            if matches!(word, "if" | "ifdef" | "ifndef") {
                depth += 1;
            } else if word == "endif" {
                depth -= 1;
            }
        }
    }
    pos
}

/// End offset after a C/C++ `__attribute__((...))` trivia group.
pub(super) fn attribute_group_end(source: &str, word_end: usize) -> usize {
    let bytes = source.as_bytes();
    let mut pos = word_end;
    while pos < bytes.len() && matches!(bytes[pos], b' ' | b'\t' | b'\r' | b'\n') {
        pos += 1;
    }
    if bytes.get(pos) != Some(&b'(') {
        return word_end;
    }
    let mut depth = 0i32;
    while pos < bytes.len() {
        match bytes[pos] {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return pos + 1;
                }
            }
            b'"' | b'\'' => {
                let quote = bytes[pos];
                pos += 1;
                while pos < bytes.len() && bytes[pos] != quote {
                    pos += if bytes[pos] == b'\\' { 2 } else { 1 };
                }
            }
            _ => {}
        }
        pos += 1;
    }
    word_end
}

/// Fold `macroname(args)` into one identifier token when immediately followed
/// by another `(` (C function-name macro decoration).
pub(super) fn fold_function_macro_end(source: &str, ident_end: usize) -> usize {
    let bytes = source.as_bytes();
    if bytes.get(ident_end) != Some(&b'(') {
        return ident_end;
    }
    let mut scan = ident_end + 1;
    let mut depth = 1i32;
    while scan < bytes.len() && depth > 0 {
        match bytes[scan] {
            b'(' => depth += 1,
            b')' => depth -= 1,
            _ => {}
        }
        scan += 1;
    }
    if depth == 0 && bytes.get(scan) == Some(&b'(') {
        scan
    } else {
        ident_end
    }
}

/// End offset after a C/C++ backslash line continuation.
pub(super) fn line_continuation_end(source: &str, start: usize) -> usize {
    let bytes = source.as_bytes();
    let mut pos = start + 1;
    if bytes.get(pos) == Some(&b'\r') {
        pos += 1;
        if bytes.get(pos) == Some(&b'\n') {
            pos += 1;
        }
    } else if bytes.get(pos) == Some(&b'\n') {
        pos += 1;
    }
    pos
}

/// Validate preprocessor-only hazards that the declaration lexer treats as
/// opaque trivia: unmatched conditional directives at EOF, and comments or
/// string literals that begin inside directives and remain open at EOF.
/// Missing-operand validation shared by brace/semicolon generated grammars
/// whose item grammars model statement/expression bodies as balanced token
/// groups. Deliberately excludes `<`, `>`, shifts and arrows because those
/// appear in valid generic/template/arrow syntax; only unambiguously binary
/// operators whose right-hand operand is absent before a closer are flagged.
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
    let syntax: Vec<&crate::engine::lex::LosslessToken> = tokens
        .iter()
        .filter(|token| !token.is_trivia() || token.kind == super::decl_common::TOK_MODIFIER)
        .collect();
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
    let mut macro_argument = vec![false; syntax.len()];
    if allow_macro_arguments {
        let mut stack: Vec<bool> = Vec::new();
        let mut macro_depth = 0usize;
        for (index, token) in syntax.iter().enumerate() {
            macro_argument[index] = macro_depth > 0;
            match token.text(source) {
                "(" => {
                    let is_macro =
                        index > 0 && is_call_like_identifier(syntax[index - 1].text(source));
                    stack.push(is_macro);
                    if is_macro {
                        macro_depth += 1;
                    }
                }
                ")" if stack.pop() == Some(true) => {
                    macro_depth = macro_depth.saturating_sub(1);
                }
                _ => {}
            }
        }
    }
    let mut diagnostics = Vec::new();
    let postfix_double = |index: usize| {
        index > 0
            && matches!(syntax[index].text(source), "+" | "-")
            && syntax[index - 1].text(source) == syntax[index].text(source)
            && syntax[index - 1].span.end == syntax[index].span.start
    };
    for (index, window) in syntax.windows(2).enumerate() {
        let left = window[0].text(source);
        let right = window[1].text(source);
        let pointer_like = matches!(left, "*" | "&");
        let lambda_capture_default = left == "=" && matches!(right, "]" | ",");
        let scope_colon_pair = right == ":"
            && syntax.get(index + 2).is_some_and(|next| {
                next.text(source) == ":" && next.span.start == window[1].span.end
            });
        let missing_rhs = !pointer_like
            && !lambda_capture_default
            && !scope_colon_pair
            && matches!(right, "}" | ")" | "]" | "," | ";" | ":");
        if is_operator(left) && missing_rhs && !macro_argument[index] && !postfix_double(index) {
            diagnostics.push(CoreDiagnostic::new(
                DiagnosticKind::UnexpectedToken,
                window[0].span,
            ));
        }
    }
    if let Some(last) = syntax.last() {
        let index = syntax.len() - 1;
        if is_operator(last.text(source))
            && !macro_argument[index]
            && !matches!(last.text(source), "*" | "&")
            && !postfix_double(index)
        {
            diagnostics.push(CoreDiagnostic::new(
                DiagnosticKind::UnexpectedToken,
                last.span,
            ));
        }
    }
    diagnostics
}

/// Flag standalone `@` punctuation outside strings/comments/directives.
/// This is never valid C/C++ syntax and would otherwise be accepted by the
/// bounded token-group item grammar as Complete.
fn directive_keyword(text: &str) -> Option<&str> {
    let rest = text.trim_start().strip_prefix('#')?.trim_start();
    let end = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
    (end > 0).then_some(&rest[..end])
}

pub(crate) fn invalid_at_token_diagnostics(
    source: &str,
    tokens: &[crate::engine::lex::LosslessToken],
) -> Vec<crate::engine::diagnostics::CoreDiagnostic> {
    use crate::engine::diagnostics::{CoreDiagnostic, DiagnosticKind};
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
        let in_opaque = opaque.iter().any(|&(start, end)| start <= p && p < end);
        let continuation = directive_active;
        let directive_header = p < line_end && bytes[p] == b'#' && !in_opaque && !continuation;
        let in_directive = directive_header || (continuation && !in_opaque);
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
                        opaque.push((comment_start, scan));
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

pub(super) fn preceded_by_operator_word(source: &str, start: usize) -> bool {
    let bytes = source.as_bytes();
    let mut index = start;
    while index > 0 && bytes[index - 1].is_ascii_whitespace() {
        index -= 1;
    }
    let end = index;
    while index > 0 && (bytes[index - 1].is_ascii_alphanumeric() || bytes[index - 1] == b'_') {
        index -= 1;
    }
    &source[index..end] == "operator"
}

pub(super) fn at_line_start(source: &str, pos: usize) -> bool {
    let bytes = source.as_bytes();
    let mut index = pos;
    while index > 0 {
        let byte = bytes[index - 1];
        if byte == b'\n' || byte == b'\r' {
            break;
        }
        if !byte.is_ascii_whitespace() {
            return false;
        }
        index -= 1;
    }
    true
}
