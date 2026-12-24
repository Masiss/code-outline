//! Primitive container/array annotation classification shared by contracts.

use crate::application::relationship::types::TypeKind;
use crate::language::Language;

use super::contract::{classify_type_word, is_type_modifier};

fn wrapped_element_are_array<'a>(language: Language, texts: &'a [&'a str]) -> Option<&'a str> {
    let is_array_wrapper = match language {
        Language::TypeScript | Language::Vue | Language::Svelte => {
            matches!(texts.first().copied(), Some("Array" | "ReadonlyArray"))
        }
        Language::Python => matches!(
            texts.first().copied(),
            Some("list" | "List" | "Sequence" | "MutableSequence" | "Iterable" | "set" | "Set")
        ),
        Language::Rust => matches!(texts.first().copied(), Some("Vec" | "vec")),
        Language::Java | Language::CSharp => matches!(
            texts.first().copied(),
            Some("List" | "ArrayList" | "IList" | "ICollection" | "Collection" | "Seq")
        ),
        Language::Cpp => matches!(texts.first().copied(), Some("vector" | "list" | "array")),
        _ => false,
    };
    if !is_array_wrapper {
        return None;
    }
    let open = texts.iter().position(|text| *text == "<" || *text == "[")?;
    let close = texts
        .iter()
        .rposition(|text| *text == ">" || *text == "]")?;
    if close <= open + 1 {
        return None;
    }
    texts.get(open + 1).copied()
}

fn classify_identifier_or_boxed(language: Language, word: &str) -> TypeKind {
    let direct = classify_type_word(language, word);
    if direct != TypeKind::Unknown {
        return direct;
    }
    match language {
        Language::Java => match word {
            "String" | "CharSequence" => TypeKind::String,
            "Integer" | "Long" | "Short" | "Byte" | "Float" | "Double" | "Number" => {
                TypeKind::Number
            }
            "Boolean" => TypeKind::Bool,
            _ => TypeKind::Unknown,
        },
        Language::CSharp => match word {
            "String" | "string" => TypeKind::String,
            "Int32" | "Int64" | "Double" | "Single" | "Decimal" | "Byte" | "Int16" => {
                TypeKind::Number
            }
            "Boolean" | "bool" => TypeKind::Bool,
            _ => TypeKind::Unknown,
        },
        _ => TypeKind::Unknown,
    }
}

pub(super) fn classify_container(language: Language, texts: &[&str]) -> Option<TypeKind> {
    if let Some(element) = wrapped_element_are_array(language, texts) {
        return Some(TypeKind::array_of(classify_identifier_or_boxed(
            language, element,
        )));
    }
    if matches!(
        language,
        Language::TypeScript | Language::Vue | Language::Svelte | Language::Java | Language::CSharp
    ) {
        let filtered: Vec<&str> = texts
            .iter()
            .copied()
            .filter(|word| !is_type_modifier(word))
            .collect();
        if filtered.len() == 3 && filtered[1] == "[" && filtered[2] == "]" {
            return Some(TypeKind::array_of(classify_identifier_or_boxed(
                language,
                filtered[0],
            )));
        }
    }
    if language == Language::Go && texts.len() == 3 && texts[0] == "[" && texts[1] == "]" {
        return Some(TypeKind::array_of(classify_identifier_or_boxed(
            language, texts[2],
        )));
    }
    if language == Language::Rust {
        let filtered: Vec<&str> = texts.iter().copied().filter(|word| *word != "&").collect();
        if filtered.len() == 4 && filtered[0] == "[" && filtered[1] != "]" && filtered[2] == ";" {
            return Some(TypeKind::array_of(classify_identifier_or_boxed(
                language,
                filtered[1],
            )));
        }
        if filtered.len() == 3 && filtered[0] == "[" && filtered[2] == "]" {
            return Some(TypeKind::array_of(classify_identifier_or_boxed(
                language,
                filtered[1],
            )));
        }
    }
    None
}
