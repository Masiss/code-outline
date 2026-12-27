//! Parsing/selection support for qualified workspace declaration lookup.

use crate::application::workspace::types::{QualifiedMatchKind, QualifiedSyntaxIssue};

use super::WorkspaceIndex;
use super::storage::{FileEntry, IndexRef, SymbolRef};

pub(super) fn push_bounded_ref(
    candidates: &mut Vec<(IndexRef, QualifiedMatchKind)>,
    reference: IndexRef,
    match_kind: QualifiedMatchKind,
    limit: usize,
    index: &WorkspaceIndex,
) {
    if limit == 0 {
        return;
    }
    let key = |reference: IndexRef| {
        (
            index.files.path_of_id(u64::from(reference.file_id)),
            reference.symbol_index,
        )
    };
    let new_key = key(reference);
    if candidates.len() == limit
        && candidates
            .last()
            .is_some_and(|(last, _)| key(*last) <= new_key)
    {
        return;
    }
    let position = candidates
        .binary_search_by(|(existing, _)| key(*existing).cmp(&new_key))
        .unwrap_or_else(|position| position);
    if position < limit {
        candidates.insert(position, (reference, match_kind));
        if candidates.len() > limit {
            candidates.pop();
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum QualifiedSeparator {
    DoubleColon,
    Dot,
}

pub(super) struct ParsedQuery<'a> {
    pub(super) qualified: bool,
    pub(super) separator: Option<QualifiedSeparator>,
    pub(super) segments: Vec<&'a str>,
    pub(super) issue: Option<QualifiedSyntaxIssue>,
}

impl<'a> ParsedQuery<'a> {
    pub(super) fn parse(name: &'a str) -> Self {
        let has_double_colon = name.contains("::");
        let has_dot = name.contains('.');
        if !has_double_colon && !has_dot {
            return Self {
                qualified: false,
                separator: None,
                segments: vec![name],
                issue: None,
            };
        }
        if has_double_colon && has_dot {
            return Self {
                qualified: true,
                separator: None,
                segments: Vec::new(),
                issue: Some(QualifiedSyntaxIssue::MixedSeparators),
            };
        }
        let (separator, segments): (QualifiedSeparator, Vec<&str>) = if has_double_colon {
            (
                QualifiedSeparator::DoubleColon,
                name.split("::").collect::<Vec<_>>(),
            )
        } else {
            (QualifiedSeparator::Dot, name.split('.').collect::<Vec<_>>())
        };
        let issue = if segments.iter().any(|segment| segment.is_empty()) {
            Some(QualifiedSyntaxIssue::EmptySegment)
        } else if segments.len() > 32 {
            Some(QualifiedSyntaxIssue::TooManySegments)
        } else {
            None
        };
        Self {
            qualified: true,
            separator: Some(separator),
            segments,
            issue,
        }
    }
}

pub(super) fn supports_qualified_separator(
    language: crate::language::Language,
    separator: QualifiedSeparator,
) -> bool {
    use crate::language::Language;
    matches!(
        (language, separator),
        (
            Language::Rust | Language::Cpp,
            QualifiedSeparator::DoubleColon
        ) | (
            Language::Python
                | Language::JavaScript
                | Language::TypeScript
                | Language::Java
                | Language::CSharp,
            QualifiedSeparator::Dot
        )
    )
}

pub(super) fn enclosing_chain_names(
    entry: &FileEntry,
    symbol: SymbolRef<'_>,
    max_depth: usize,
) -> (Vec<String>, bool) {
    let mut chain = Vec::new();
    let mut scope_index = symbol.parent_scope_index();
    let mut truncated = false;
    while let Some(index) = scope_index {
        if chain.len() >= max_depth {
            truncated = true;
            break;
        }
        let Some(parent) = entry.symbols.get(index as usize) else {
            break;
        };
        chain.push(parent.name(&entry.name_arena).to_owned());
        scope_index = parent.parent_scope_index();
    }
    chain.reverse();
    (chain, truncated)
}
