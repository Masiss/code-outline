//! Conservative callable contract extraction (primitive parameter/return
//! categories) from declaration signatures.

use crate::application::relationship::types::TypeKind;
use crate::application::types::{AppSymbolKind, ByteRange};
use crate::language::Language;

use super::super::token::{Token, TokenKind, TokenSlice, tokenize};

#[derive(Clone, Debug, Default)]
pub(in crate::application::relationship) struct CallableTypeInfo {
    pub return_type: TypeKind,
    pub parameter_types: Vec<TypeKind>,
}

pub(in crate::application::relationship) fn callable_type_info(
    source: &str,
    language: Language,
    kind: AppSymbolKind,
    name_range: ByteRange,
    signature_range: ByteRange,
    method_like: bool,
) -> CallableTypeInfo {
    if kind != AppSymbolKind::Function {
        return CallableTypeInfo::default();
    }
    let signature_start = signature_range.start as usize;
    let signature_end = signature_range.end as usize;
    let Some(signature) = source.get(signature_start..signature_end) else {
        return CallableTypeInfo::default();
    };
    let local_name_end = name_range
        .end
        .saturating_sub(signature_range.start)
        .min(signature.len() as u32);
    let local_name_start = name_range
        .start
        .saturating_sub(signature_range.start)
        .min(signature.len() as u32);
    let profile = match language {
        Language::Vue | Language::Svelte => Language::TypeScript,
        other => other,
    };
    let stream = tokenize(signature, profile);
    let tokens = stream.view();
    let Some(open) = tokens.iter().position(|token| {
        token.kind == TokenKind::Punct
            && token.text(signature) == "("
            && token.start >= local_name_end
    }) else {
        return CallableTypeInfo::default();
    };
    let Some(close) = matching_close(tokens, signature, open) else {
        return CallableTypeInfo::default();
    };
    let segments = parameter_segments(tokens, signature, language, open, close);
    let mut parameter_types = Vec::new();
    let c_void_parameter = matches!(language, Language::C | Language::Cpp)
        && segments.len() == 1
        && segment_texts(segments[0], signature)
            .iter()
            .copied()
            .eq(["void"]);
    if !(language == Language::C && segments.is_empty()) && !c_void_parameter {
        let mut first = true;
        for segment in segments {
            let texts = segment_texts(segment, signature);
            let is_first = first;
            first = false;
            if is_implicit_parameter(language, method_like, is_first, &texts) {
                continue;
            }
            parameter_types.push(parameter_type(language, segment, signature, &texts));
        }
    }
    let return_type = return_type(
        source,
        language,
        tokens,
        signature,
        open,
        close,
        local_name_start,
    );
    CallableTypeInfo {
        return_type,
        parameter_types,
    }
}

fn matching_close(tokens: TokenSlice<'_>, source: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, token) in tokens.iter().enumerate().skip(open) {
        if token.kind != TokenKind::Punct {
            continue;
        }
        match token.text(source) {
            "(" => depth += 1,
            ")" => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(offset);
                }
            }
            _ => {}
        }
    }
    None
}

fn parameter_segments<'a>(
    tokens: TokenSlice<'a>,
    source: &str,
    language: Language,
    open: usize,
    close: usize,
) -> Vec<TokenSlice<'a>> {
    let inside = tokens.slice(open + 1..close);
    let track_angle = matches!(
        language,
        Language::C
            | Language::Cpp
            | Language::Java
            | Language::CSharp
            | Language::Rust
            | Language::TypeScript
            | Language::Vue
            | Language::Svelte
    );
    let mut segments = Vec::new();
    let mut start = 0usize;
    let mut round = 0usize;
    let mut square = 0usize;
    let mut curly = 0usize;
    let mut angle = 0usize;
    for (index, token) in inside.iter().enumerate() {
        if token.kind != TokenKind::Punct {
            continue;
        }
        match token.text(source) {
            "(" => round += 1,
            ")" => round = round.saturating_sub(1),
            "[" => square += 1,
            "]" => square = square.saturating_sub(1),
            "{" => curly += 1,
            "}" => curly = curly.saturating_sub(1),
            "<" if track_angle => angle += 1,
            ">" if track_angle => angle = angle.saturating_sub(1),
            "," if round == 0 && square == 0 && curly == 0 && angle == 0 => {
                if start < index {
                    segments.push(inside.slice(start..index));
                }
                start = index + 1;
            }
            _ => {}
        }
    }
    if start < inside.len() {
        segments.push(inside.slice(start..));
    }
    segments
}

fn segment_tokens(segment: TokenSlice<'_>) -> Vec<Token> {
    segment
        .iter()
        .filter(|token| matches!(token.kind, TokenKind::Ident | TokenKind::Punct))
        .collect()
}

fn segment_texts<'a>(segment: TokenSlice<'_>, source: &'a str) -> Vec<&'a str> {
    segment
        .iter()
        .filter(|token| matches!(token.kind, TokenKind::Ident | TokenKind::Punct))
        .map(|token| token.text(source))
        .collect()
}

fn is_implicit_parameter(
    language: Language,
    method_like: bool,
    first: bool,
    texts: &[&str],
) -> bool {
    if language == Language::Python
        && texts.len() == 1
        && matches!(texts.first().copied(), Some("*" | "/"))
    {
        return true;
    }
    if first
        && language == Language::Rust
        && texts.contains(&"self")
        && (method_like || texts.contains(&"&"))
    {
        return true;
    }
    if first
        && language == Language::Python
        && method_like
        && matches!(texts.first().copied(), Some("self" | "cls"))
    {
        return true;
    }
    if first
        && matches!(
            language,
            Language::TypeScript | Language::Vue | Language::Svelte
        )
        && texts.first().copied() == Some("this")
    {
        return true;
    }
    first && language == Language::CSharp && texts.first().copied() == Some("this") && method_like
}

fn top_level_index(tokens: TokenSlice<'_>, source: &str, needle: &str) -> Option<usize> {
    let mut round = 0usize;
    let mut square = 0usize;
    let mut curly = 0usize;
    let mut angle = 0usize;
    for (index, token) in tokens.iter().enumerate() {
        if token.kind != TokenKind::Punct {
            continue;
        }
        match token.text(source) {
            "(" => round += 1,
            ")" => round = round.saturating_sub(1),
            "[" => square += 1,
            "]" => square = square.saturating_sub(1),
            "{" => curly += 1,
            "}" => curly = curly.saturating_sub(1),
            "<" => angle += 1,
            ">" => angle = angle.saturating_sub(1),
            text if text == needle && round == 0 && square == 0 && curly == 0 && angle == 0 => {
                return Some(index);
            }
            _ => {}
        }
    }
    None
}

fn parameter_type(
    language: Language,
    segment: TokenSlice<'_>,
    source: &str,
    texts: &[&str],
) -> TypeKind {
    let tokens_vec = segment_tokens(segment);
    let tokens = TokenSlice::Owned(&tokens_vec);
    if tokens.is_empty() {
        return TypeKind::Unknown;
    }
    match language {
        Language::TypeScript
        | Language::Vue
        | Language::Svelte
        | Language::Python
        | Language::Rust => {
            let Some(colon) = top_level_index(tokens, source, ":") else {
                return TypeKind::Unknown;
            };
            let after = tokens.slice(colon + 1..);
            let end = top_level_index(after, source, "=").unwrap_or(after.len());
            classify_type_tokens(language, after.slice(..end), source)
        }
        Language::Go => {
            let Some(name_index) = tokens
                .iter()
                .position(|token| token.kind == TokenKind::Ident)
            else {
                return TypeKind::Unknown;
            };
            classify_type_tokens(language, tokens.slice(name_index + 1..), source)
        }
        Language::Java | Language::CSharp | Language::C | Language::Cpp => {
            let Some(name_index) = tokens
                .iter()
                .enumerate()
                .filter(|(_, token)| token.kind == TokenKind::Ident)
                .map(|(index, _)| index)
                .last()
            else {
                return TypeKind::Unknown;
            };
            let _ = texts;
            classify_type_tokens(language, tokens.slice(..name_index), source)
        }
        Language::JavaScript => TypeKind::Unknown,
    }
}

fn return_type(
    _source: &str,
    language: Language,
    tokens: TokenSlice<'_>,
    signature: &str,
    open: usize,
    close: usize,
    local_name_start: u32,
) -> TypeKind {
    let after = tokens.slice(close + 1..);
    match language {
        Language::TypeScript | Language::Vue | Language::Svelte | Language::JavaScript => {
            let Some(colon) = after
                .iter()
                .position(|token| token.kind == TokenKind::Punct && token.text(signature) == ":")
            else {
                return TypeKind::Unknown;
            };
            let rest = after.slice(colon + 1..);
            let end = rest
                .iter()
                .position(|token| {
                    token.kind == TokenKind::Punct
                        && matches!(token.text(signature), "{" | "=>" | ";")
                })
                .unwrap_or(rest.len());
            classify_type_tokens(language, rest.slice(..end), signature)
        }
        Language::Python => {
            let Some(arrow) = after
                .iter()
                .position(|token| token.kind == TokenKind::Punct && token.text(signature) == "->")
            else {
                return TypeKind::Unknown;
            };
            let rest = after.slice(arrow + 1..);
            let end = rest
                .iter()
                .position(|token| token.kind == TokenKind::Punct && token.text(signature) == ":")
                .unwrap_or(rest.len());
            classify_type_tokens(language, rest.slice(..end), signature)
        }
        Language::Rust => {
            let Some(arrow) = after
                .iter()
                .position(|token| token.kind == TokenKind::Punct && token.text(signature) == "->")
            else {
                return TypeKind::Void;
            };
            let rest = after.slice(arrow + 1..);
            let end = rest
                .iter()
                .position(|token| {
                    token.kind == TokenKind::Ident && token.text(signature) == "where"
                })
                .unwrap_or(rest.len());
            classify_type_tokens(language, rest.slice(..end), signature)
        }
        Language::Go => {
            let end = after
                .iter()
                .position(|token| token.kind == TokenKind::Punct && token.text(signature) == "{")
                .unwrap_or(after.len());
            let rest = after.slice(..end);
            if rest.is_empty() {
                return TypeKind::Void;
            }
            if rest
                .get(0)
                .is_some_and(|token| token.text(signature) == "(")
                && rest
                    .get(rest.len().saturating_sub(1))
                    .is_some_and(|token| token.text(signature) == ")")
            {
                let inner = rest.slice(1..rest.len() - 1);
                if inner.iter().any(|token| token.text(signature) == ",") {
                    return TypeKind::Unknown;
                }
                return classify_type_tokens(language, inner, signature);
            }
            classify_type_tokens(language, rest, signature)
        }
        Language::Java | Language::CSharp | Language::C | Language::Cpp => {
            let before: Vec<Token> = tokens
                .iter()
                .filter(|token| token.end <= local_name_start)
                .collect();
            let _ = open;
            let filtered: Vec<Token> = before
                .into_iter()
                .filter(|token| {
                    !(token.kind == TokenKind::Ident && is_type_modifier(token.text(signature)))
                })
                .collect();
            classify_type_tokens(language, TokenSlice::Owned(&filtered), signature)
        }
    }
}

pub(super) fn is_type_modifier(word: &str) -> bool {
    matches!(
        word,
        "public"
            | "private"
            | "protected"
            | "static"
            | "final"
            | "abstract"
            | "synchronized"
            | "native"
            | "default"
            | "strictfp"
            | "sealed"
            | "non-sealed"
            | "readonly"
            | "async"
            | "unsafe"
            | "new"
            | "partial"
            | "internal"
            | "virtual"
            | "override"
            | "extern"
            | "inline"
            | "constexpr"
            | "consteval"
            | "constinit"
            | "const"
            | "volatile"
            | "register"
            | "unsigned"
            | "signed"
            | "export"
    )
}

fn classify_type_tokens(language: Language, tokens: TokenSlice<'_>, source: &str) -> TypeKind {
    let texts: Vec<&str> = tokens
        .iter()
        .filter(|token| matches!(token.kind, TokenKind::Ident | TokenKind::Punct))
        .map(|token| token.text(source))
        .collect();
    if texts.is_empty() {
        return TypeKind::Unknown;
    }
    if let Some(container) = super::containers::classify_container(language, &texts) {
        return container;
    }
    if language == Language::Rust {
        return match texts.as_slice() {
            ["&", "str"] | ["str"] | ["String"] => TypeKind::String,
            ["(", ")"] => TypeKind::Void,
            [word] => classify_identifier(language, word),
            _ => TypeKind::Unknown,
        };
    }
    if texts.len() == 1 {
        return classify_identifier(language, texts[0]);
    }
    if matches!(
        language,
        Language::Java | Language::CSharp | Language::C | Language::Cpp
    ) {
        let filtered: Vec<&str> = texts
            .iter()
            .copied()
            .filter(|word| !is_type_modifier(word))
            .collect();
        if filtered.len() == 1 {
            return classify_identifier(language, filtered[0]);
        }
    }
    TypeKind::Unknown
}

pub(in crate::application::relationship) fn classify_type_word(
    language: Language,
    word: &str,
) -> TypeKind {
    classify_identifier(language, word)
}

fn classify_identifier(language: Language, word: &str) -> TypeKind {
    match language {
        Language::JavaScript => TypeKind::Unknown,
        Language::TypeScript | Language::Vue | Language::Svelte => match word {
            "string" => TypeKind::String,
            "number" => TypeKind::Number,
            "boolean" => TypeKind::Bool,
            "void" => TypeKind::Void,
            _ => TypeKind::Unknown,
        },
        Language::Python => match word {
            "str" => TypeKind::String,
            "int" | "float" => TypeKind::Number,
            "bool" => TypeKind::Bool,
            "None" => TypeKind::Void,
            _ => TypeKind::Unknown,
        },
        Language::Rust => match word {
            "String" | "str" => TypeKind::String,
            "bool" => TypeKind::Bool,
            "i8" | "i16" | "i32" | "i64" | "i128" | "isize" | "u8" | "u16" | "u32" | "u64"
            | "u128" | "usize" | "f32" | "f64" => TypeKind::Number,
            _ => TypeKind::Unknown,
        },
        Language::Go => match word {
            "string" => TypeKind::String,
            "bool" => TypeKind::Bool,
            "int" | "int8" | "int16" | "int32" | "int64" | "uint" | "uint8" | "uint16"
            | "uint32" | "uint64" | "uintptr" | "byte" | "rune" | "float32" | "float64" => {
                TypeKind::Number
            }
            _ => TypeKind::Unknown,
        },
        Language::Java => match word {
            "String" => TypeKind::String,
            "boolean" => TypeKind::Bool,
            "void" => TypeKind::Void,
            "byte" | "short" | "int" | "long" | "float" | "double" => TypeKind::Number,
            _ => TypeKind::Unknown,
        },
        Language::CSharp => match word {
            "string" | "String" => TypeKind::String,
            "bool" | "Boolean" => TypeKind::Bool,
            "void" => TypeKind::Void,
            "sbyte" | "byte" | "short" | "ushort" | "int" | "uint" | "long" | "ulong" | "float"
            | "double" | "decimal" => TypeKind::Number,
            _ => TypeKind::Unknown,
        },
        Language::C | Language::Cpp => match word {
            "string" | "String" => TypeKind::String,
            "bool" | "_Bool" => TypeKind::Bool,
            "void" => TypeKind::Void,
            "short" | "int" | "long" | "float" | "double" | "size_t" => TypeKind::Number,
            _ => TypeKind::Unknown,
        },
    }
}
