//! Declaration metadata helpers for relationship extraction.

use crate::application::types::{AppSymbolKind, ByteRange};
use crate::language::Language;
use crate::outline::ParseResult;

use super::super::decl_ref::DeclarationRef;
use super::super::types::SymbolVisibility;

#[derive(Clone, Debug)]
pub(super) enum Candidates {
    One(usize),
    Many(Vec<usize>),
}

impl Candidates {
    pub(super) fn push(&mut self, index: usize) {
        match self {
            Self::One(existing) => {
                let existing = *existing;
                *self = Self::Many(vec![existing, index]);
            }
            Self::Many(indices) => indices.push(index),
        }
    }

    pub(super) fn as_slice(&self) -> &[usize] {
        match self {
            Self::One(index) => std::slice::from_ref(index),
            Self::Many(indices) => indices,
        }
    }
}

pub(super) fn chain_key<D: DeclarationRef>(
    source: &str,
    declarations: &[D],
    index: usize,
) -> String {
    format!(
        "{}\u{1e}{}",
        declaration_chain(source, declarations, index).join("\u{1f}"),
        declarations[index].name(source)
    )
}

fn declaration_prefix(source: &str, name_start: u32) -> &str {
    let name_start = name_start as usize;
    let prefix_start = source[..name_start]
        .rfind(['\n', '\r'])
        .map_or(0, |index| index + 1);
    let line_prefix = &source[prefix_start..name_start];
    let segment_start = line_prefix
        .rfind([';', '{', '}'])
        .map_or(0, |index| index + 1);
    line_prefix[segment_start..].trim_end()
}

fn prefix_contains(prefix: &str, word: &str) -> bool {
    prefix
        .split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '_' || ch == '$'))
        .any(|part| part == word)
}

pub(in crate::application::relationship) fn declaration_exported(
    source: &str,
    language: Language,
    name: &str,
    _range_start: u32,
    name_start: u32,
    top_level: bool,
) -> bool {
    let prefix = declaration_prefix(source, name_start);
    let contains = |word: &str| prefix_contains(prefix, word);
    match language {
        Language::Python => top_level,
        Language::Go => name.chars().next().is_some_and(|ch| ch.is_uppercase()),
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte => {
            contains("export")
        }
        Language::Rust => contains("pub"),
        Language::Java | Language::CSharp => contains("public"),
        Language::C | Language::Cpp => {
            top_level && contains("public")
                || top_level && !contains("static") && !contains("private")
        }
    }
}

pub(in crate::application::relationship) fn declaration_visibility(
    source: &str,
    language: Language,
    name: &str,
    top_level: bool,
    exported: bool,
    name_start: u32,
) -> SymbolVisibility {
    let prefix = declaration_prefix(source, name_start);
    let contains = |word: &str| prefix_contains(prefix, word);
    match language {
        Language::Python => {
            if name.starts_with("__") && !name.ends_with("__") {
                SymbolVisibility::Private
            } else if name.starts_with('_') && !name.starts_with("__") {
                SymbolVisibility::Protected
            } else {
                SymbolVisibility::Public
            }
        }
        Language::Go => {
            if name.chars().next().is_some_and(|ch| ch.is_uppercase()) {
                SymbolVisibility::Public
            } else {
                SymbolVisibility::Package
            }
        }
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte => {
            if name.starts_with('#') || contains("private") {
                SymbolVisibility::Private
            } else if contains("protected") {
                SymbolVisibility::Protected
            } else if exported || contains("public") {
                SymbolVisibility::Public
            } else if top_level {
                SymbolVisibility::Local
            } else {
                SymbolVisibility::Public
            }
        }
        Language::Rust => {
            if contains("pub") {
                if prefix.contains("pub(") || prefix.contains("pub (") {
                    SymbolVisibility::Package
                } else {
                    SymbolVisibility::Public
                }
            } else {
                SymbolVisibility::Private
            }
        }
        Language::Java => {
            if contains("public") {
                SymbolVisibility::Public
            } else if contains("protected") {
                SymbolVisibility::Protected
            } else if contains("private") {
                SymbolVisibility::Private
            } else {
                SymbolVisibility::Package
            }
        }
        Language::CSharp => {
            if contains("public") {
                SymbolVisibility::Public
            } else if contains("protected") {
                SymbolVisibility::Protected
            } else if contains("private") {
                SymbolVisibility::Private
            } else if contains("internal") || top_level {
                SymbolVisibility::Package
            } else {
                SymbolVisibility::Private
            }
        }
        Language::C | Language::Cpp => {
            if contains("private") {
                SymbolVisibility::Private
            } else if contains("protected") {
                SymbolVisibility::Protected
            } else if contains("public") {
                SymbolVisibility::Public
            } else if contains("static") {
                SymbolVisibility::Local
            } else if top_level {
                SymbolVisibility::Public
            } else {
                SymbolVisibility::Unknown
            }
        }
    }
}

pub(super) fn line_start(source: &str, offset: u32) -> usize {
    source[..offset as usize]
        .rfind(['\n', '\r'])
        .map_or(0, |index| index + 1)
}

fn indentation(source: &str, line_start: usize) -> usize {
    source[line_start..]
        .chars()
        .take_while(|ch| *ch == ' ' || *ch == '\t')
        .count()
}

pub(super) fn python_class_line_start(source: &str, name_start: u32) -> Option<usize> {
    let current_line = line_start(source, name_start);
    let indent = indentation(source, current_line);
    if indent == 0 {
        return None;
    }
    let mut cursor = current_line;
    while cursor > 0 {
        let previous_end = cursor.saturating_sub(1);
        let previous_start = line_start(source, previous_end as u32);
        let line = source[previous_start..previous_end].trim_end();
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            cursor = previous_start;
            continue;
        }
        let line_indent = line.len() - trimmed.len();
        if line_indent < indent {
            let is_class = trimmed.starts_with("class ")
                || trimmed.starts_with("class\t")
                || trimmed.starts_with("class(")
                || trimmed == "class";
            return if is_class { Some(previous_start) } else { None };
        }
        cursor = previous_start;
    }
    None
}

fn go_method_prefix(source: &str, name_start: u32) -> bool {
    let start = line_start(source, name_start);
    let prefix = source[start..name_start as usize].trim_start();
    prefix
        .strip_prefix("func")
        .map(str::trim_start)
        .is_some_and(|rest| rest.starts_with('('))
}

pub(in crate::application::relationship) fn declaration_member(
    source: &str,
    language: Language,
    declaration: &crate::outline::Declaration,
    parsed: &ParseResult,
    name_start: u32,
) -> bool {
    if let Some(parent) = declaration.parent_scope
        && parsed
            .declarations
            .get(parent.index() as usize)
            .is_some_and(|parent| {
                matches!(
                    AppSymbolKind::from(parent.kind),
                    AppSymbolKind::Class | AppSymbolKind::Interface | AppSymbolKind::Enum
                )
            })
    {
        return true;
    }
    match language {
        Language::Python => python_class_line_start(source, name_start).is_some(),
        Language::Go => go_method_prefix(source, name_start),
        _ => false,
    }
}

pub(super) fn signature_digest(source: &str, signature: ByteRange, name: ByteRange) -> (u64, u32) {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let start = signature.start as usize;
    let end = signature.end as usize;
    let name_start = name.start as usize;
    let name_end = name.end as usize;
    let mut len = 0usize;
    let update = |part: &str, hash: &mut u64, len: &mut usize| {
        for byte in part.as_bytes() {
            if byte.is_ascii_whitespace() {
                continue;
            }
            *hash ^= u64::from(*byte);
            *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            *len = len.saturating_add(1);
        }
    };
    if name_start >= start && name_end <= end {
        if let (Some(left), Some(right)) =
            (source.get(start..name_start), source.get(name_end..end))
        {
            update(left, &mut hash, &mut len);
            update(right, &mut hash, &mut len);
        }
    } else if let Some(text) = source.get(start..end) {
        update(text, &mut hash, &mut len);
    }
    (hash, u32::try_from(len).unwrap_or(u32::MAX))
}

pub(super) fn declaration_chain<D: DeclarationRef>(
    source: &str,
    declarations: &[D],
    index: usize,
) -> Vec<String> {
    let mut chain = Vec::new();
    let mut current = declarations.get(index).and_then(DeclarationRef::parent);
    while let Some(parent) = current {
        let Some(declaration) = declarations.get(parent as usize) else {
            break;
        };
        chain.push(declaration.name(source).to_owned());
        current = declaration.parent();
    }
    chain.reverse();
    chain
}

pub(in crate::application::relationship) fn lexical_supported(language: Language) -> bool {
    matches!(
        language,
        Language::Rust
            | Language::JavaScript
            | Language::TypeScript
            | Language::Python
            | Language::Go
            | Language::Java
            | Language::CSharp
            | Language::C
            | Language::Cpp
            | Language::Vue
            | Language::Svelte
    )
}
