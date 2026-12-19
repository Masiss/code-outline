use crate::frontends::js_ts::lex::token::{Token, TokenKind};

pub(super) fn token_text_at<'a>(tokens: &[Token], source: &'a str, idx: usize) -> &'a str {
    tokens
        .get(idx)
        .map_or("", |t| &source[t.span.start as usize..t.span.end as usize])
}

pub(super) fn skip_group_tokens(
    tokens: &[Token],
    source: &str,
    start: usize,
    open: &str,
    close: &str,
) -> usize {
    let mut i = start;
    let mut depth = 0i32;
    let mut steps = 0usize;
    while i < tokens.len() && steps < 100_000 {
        let text = token_text_at(tokens, source, i);
        if text == open {
            depth += 1;
        } else if text == close {
            depth -= 1;
            if depth <= 0 {
                return i + 1;
            }
        }
        if tokens[i].kind == TokenKind::Eof {
            return i;
        }
        i += 1;
        steps += 1;
    }
    i
}

pub(super) fn skip_type_args_tokens(tokens: &[Token], source: &str, start: usize) -> Option<usize> {
    if token_text_at(tokens, source, start) != "<" {
        return None;
    }
    let mut i = start;
    let mut depth = 0i32;
    let mut steps = 0usize;
    while i < tokens.len() && steps < 512 {
        let token = tokens[i];
        if token.kind == TokenKind::Eof {
            return None;
        }
        if token.kind == TokenKind::Punct {
            match token_text_at(tokens, source, i) {
                "<" => depth += 1,
                ">" => depth -= 1,
                ">>" => depth -= 2,
                ">>>" => depth -= 3,
                _ => {}
            }
            if depth <= 0 {
                return if depth == 0 { Some(i + 1) } else { None };
            }
        }
        i += 1;
        steps += 1;
    }
    None
}

pub(super) fn skip_type_tokens_deep(
    tokens: &[Token],
    source: &str,
    start: usize,
    depth: usize,
) -> usize {
    if depth > 32 || start >= tokens.len() {
        return start;
    }
    let mut i = start;
    let mut steps = 0usize;
    while i < tokens.len() && steps < 2000 {
        steps += 1;
        if i > start
            && tokens[i].line_break_before
            && tokens.get(i - 1).is_some_and(|prev| {
                matches!(
                    prev.kind,
                    TokenKind::String | TokenKind::Number | TokenKind::Template
                ) || (prev.kind == TokenKind::Punct
                    && matches!(
                        token_text_at(tokens, source, i - 1),
                        ")" | "]" | "}" | ">" | ">>" | ">>>"
                    ))
                    || (prev.kind == TokenKind::Ident
                        && !matches!(
                            token_text_at(tokens, source, i - 1),
                            "keyof"
                                | "typeof"
                                | "readonly"
                                | "infer"
                                | "new"
                                | "abstract"
                                | "asserts"
                                | "extends"
                                | "is"
                                | "in"
                                | "of"
                                | "instanceof"
                                | "as"
                                | "satisfies"
                                | "unique"
                        ))
            })
            && tokens[i].kind == TokenKind::Ident
            && !matches!(
                token_text_at(tokens, source, i),
                "extends"
                    | "is"
                    | "in"
                    | "of"
                    | "instanceof"
                    | "keyof"
                    | "typeof"
                    | "infer"
                    | "readonly"
                    | "new"
                    | "abstract"
                    | "asserts"
                    | "satisfies"
                    | "as"
                    | "unique"
            )
        {
            return i;
        }
        if i > start
            && tokens[i].line_break_before
            && matches!(
                token_text_at(tokens, source, i),
                "export"
                    | "import"
                    | "const"
                    | "let"
                    | "var"
                    | "function"
                    | "class"
                    | "interface"
                    | "type"
                    | "enum"
                    | "namespace"
                    | "module"
                    | "declare"
                    | "abstract"
                    | "if"
                    | "for"
                    | "while"
                    | "do"
                    | "switch"
                    | "try"
                    | "return"
                    | "throw"
                    | "break"
                    | "continue"
                    | "debugger"
                    | "with"
            )
        {
            return i;
        }
        let before = i;
        loop {
            let text = token_text_at(tokens, source, i);
            if tokens.get(i).is_some_and(|t| t.kind == TokenKind::Ident)
                && matches!(
                    text,
                    "keyof"
                        | "readonly"
                        | "unique"
                        | "typeof"
                        | "infer"
                        | "new"
                        | "abstract"
                        | "asserts"
                )
            {
                i += 1;
            } else {
                break;
            }
        }
        if i >= tokens.len() || tokens[i].kind == TokenKind::Eof {
            return i;
        }
        let token = tokens[i];
        let text = token_text_at(tokens, source, i);
        let mut consumed = false;
        match token.kind {
            TokenKind::Ident | TokenKind::String | TokenKind::Number | TokenKind::Template => {
                if text == "import" && token_text_at(tokens, source, i + 1) == "(" {
                    i = skip_group_tokens(tokens, source, i + 1, "(", ")");
                } else {
                    i += 1;
                }
                consumed = true;
            }
            TokenKind::Punct => match text {
                "(" => {
                    let inner_first = token_text_at(tokens, source, i + 1);
                    i = skip_group_tokens(tokens, source, i, "(", ")");
                    let function_like = inner_first != "(";
                    if function_like && token_text_at(tokens, source, i) == "=>" {
                        i += 1;
                        i = skip_type_tokens_deep(tokens, source, i, depth + 1);
                    }
                    consumed = true;
                }
                "[" => {
                    i = skip_group_tokens(tokens, source, i, "[", "]");
                    consumed = true;
                }
                "{" => {
                    i = skip_group_tokens(tokens, source, i, "{", "}");
                    consumed = true;
                }
                "<" => {
                    if let Some(after) = skip_type_args_tokens(tokens, source, i) {
                        i = after;
                        if token_text_at(tokens, source, i) == "(" {
                            i = skip_group_tokens(tokens, source, i, "(", ")");
                            if token_text_at(tokens, source, i) == "=>" {
                                i += 1;
                                i = skip_type_tokens_deep(tokens, source, i, depth + 1);
                            }
                        }
                        consumed = true;
                    }
                }
                "-" | "+"
                    if tokens
                        .get(i + 1)
                        .is_some_and(|t| t.kind == TokenKind::Number) =>
                {
                    i += 2;
                    consumed = true;
                }
                _ => {}
            },
            _ => {}
        }
        if !consumed {
            return i;
        }
        loop {
            let text = token_text_at(tokens, source, i);
            if text == "<" && i > 0 && tokens[i - 1].span.end == tokens[i].span.start {
                if let Some(after) = skip_type_args_tokens(tokens, source, i) {
                    i = after;
                    continue;
                }
                break;
            } else if text == "[" {
                i = skip_group_tokens(tokens, source, i, "[", "]");
                continue;
            } else if text == "."
                && tokens
                    .get(i + 1)
                    .is_some_and(|t| t.kind == TokenKind::Ident)
            {
                i += 2;
                continue;
            }
            break;
        }
        if token_text_at(tokens, source, i) == "is" {
            i += 1;
            let next = skip_type_tokens_deep(tokens, source, i, depth + 1);
            if next > i {
                i = next;
            }
            continue;
        }
        if matches!(token_text_at(tokens, source, i), "|" | "&") {
            i += 1;
            let next = skip_type_tokens_deep(tokens, source, i, depth + 1);
            if next > i {
                i = next;
            }
            continue;
        }
        if token_text_at(tokens, source, i) == "extends" {
            i += 1;
            let constraint = skip_type_tokens_deep(tokens, source, i, depth + 1);
            if constraint > i {
                i = constraint;
            }
            if token_text_at(tokens, source, i) == "?" {
                i += 1;
                let when_true = skip_type_tokens_deep(tokens, source, i, depth + 1);
                if when_true > i {
                    i = when_true;
                }
                if token_text_at(tokens, source, i) == ":" {
                    i += 1;
                    let when_false = skip_type_tokens_deep(tokens, source, i, depth + 1);
                    if when_false > i {
                        i = when_false;
                    }
                }
            }
            continue;
        }
        if i == before {
            return i;
        }
        break;
    }
    i
}
