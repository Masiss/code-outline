//! Conservative symbol, binding and call-target resolution over bounded
//! relationship facts. Resolution is intentionally syntactic: it reports a
//! target only when scope, import/export and container evidence is unique.

use crate::application::types::{AppSymbolKind, ByteRange};
use crate::language::Language;

use super::resolve::import_resolves_to;
use super::types::{
    BindingKind, CallableSignature, RelationshipEvidence, RelationshipSnapshot, SymbolVisibility,
};

mod export;
mod heritage;
mod lookup;
mod typed;

use lookup::{
    resolve_binding, resolve_import_symbol, resolve_qualified_symbol, same_file_unqualified,
};

/// One immutable relationship source visible to resolution.
#[derive(Clone, Copy, Debug)]
pub struct SymbolSource<'a> {
    pub path: &'a str,
    pub language: Language,
    pub snapshot: &'a RelationshipSnapshot,
}

/// A uniquely resolved declaration with syntax-derived visibility and
/// callable shape.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResolvedSymbol {
    pub path: String,
    pub declaration: u32,
    pub name: String,
    pub kind: AppSymbolKind,
    pub range: ByteRange,
    pub name_range: ByteRange,
    pub parent: Option<u32>,
    pub visibility: SymbolVisibility,
    pub signature: Option<CallableSignature>,
    pub evidence: RelationshipEvidence,
    pub coverage_uncertain: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ResolvedCallTarget {
    LocalBinding {
        binding: u32,
        name: String,
        kind: BindingKind,
        signature: Option<CallableSignature>,
        range: ByteRange,
    },
    Symbol(ResolvedSymbol),
    /// Multiple callable declarations with the same name (language overloads
    /// or duplicate signatures) that must be checked as one candidate set.
    Overloads(Vec<ResolvedSymbol>),
    Ambiguous,
    Unresolved,
}

pub(crate) fn compatible_languages(left: Language, right: Language) -> bool {
    if left == right {
        return true;
    }
    let left_js = matches!(
        left,
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
    );
    let right_js = matches!(
        right,
        Language::JavaScript | Language::TypeScript | Language::Vue | Language::Svelte
    );
    left_js && right_js
        || matches!(
            (left, right),
            (Language::C, Language::Cpp) | (Language::Cpp, Language::C)
        )
}

pub(super) enum Lookup {
    One(usize),
    Many,
    None,
}

impl Lookup {
    fn from_indices(indices: &[usize]) -> Self {
        match indices {
            [] => Self::None,
            [one] => Self::One(*one),
            _ => Self::Many,
        }
    }
}

fn source_uncertain(snapshot: &RelationshipSnapshot) -> bool {
    snapshot.coverage.truncated() || snapshot.coverage.parse_uncertain
}

pub(super) fn make_symbol(
    source: &SymbolSource<'_>,
    index: usize,
    evidence: RelationshipEvidence,
) -> Option<ResolvedSymbol> {
    let declaration = source.snapshot.declarations.get(index)?;
    Some(ResolvedSymbol {
        path: source.path.to_owned(),
        declaration: u32::try_from(index).unwrap_or(u32::MAX),
        name: declaration.name.clone(),
        kind: declaration.kind,
        range: declaration.range,
        name_range: declaration.name_range,
        parent: declaration.parent,
        visibility: declaration.visibility,
        signature: declaration.signature,
        evidence,
        coverage_uncertain: source_uncertain(source.snapshot),
    })
}

pub(super) fn overloads_from_indices(
    source: &SymbolSource<'_>,
    indices: &[usize],
    evidence: RelationshipEvidence,
) -> Option<ResolvedCallTarget> {
    if indices.len() < 2 {
        return None;
    }
    let mut symbols = Vec::with_capacity(indices.len());
    for &index in indices {
        if source.snapshot.declarations.get(index)?.kind != AppSymbolKind::Function {
            return None;
        }
        symbols.push(make_symbol(source, index, evidence)?);
    }
    Some(ResolvedCallTarget::Overloads(symbols))
}

pub(super) fn resolved_sources<'a>(
    consumer_path: &str,
    language: Language,
    specifier: &str,
    sources: &'a [SymbolSource<'a>],
) -> Vec<&'a SymbolSource<'a>> {
    sources
        .iter()
        .filter(|source| {
            source.path != consumer_path
                && compatible_languages(language, source.language)
                && import_resolves_to(consumer_path, specifier, language, source.path)
        })
        .collect()
}

fn declarations_named(snapshot: &RelationshipSnapshot, name: &str) -> Vec<usize> {
    snapshot
        .declarations
        .iter()
        .enumerate()
        .filter(|(_, declaration)| declaration.name == name)
        .map(|(index, _)| index)
        .collect()
}

pub(super) fn unique_declaration(snapshot: &RelationshipSnapshot, name: &str) -> Lookup {
    let indices = declarations_named(snapshot, name);
    Lookup::from_indices(&indices)
}

fn effective_parent(snapshot: &RelationshipSnapshot, index: usize) -> Option<usize> {
    let declaration = snapshot.declarations.get(index)?;
    if let Some(parent) = declaration.parent {
        let parent = parent as usize;
        if parent != index
            && snapshot
                .declarations
                .get(parent)
                .is_some_and(|parent_decl| {
                    parent_decl.range.start <= declaration.range.start
                        && parent_decl.range.end >= declaration.range.end
                })
        {
            return Some(parent);
        }
    }
    let mut best: Option<(usize, u32)> = None;
    for (candidate, other) in snapshot.declarations.iter().enumerate() {
        if candidate == index
            || other.range.start > declaration.range.start
            || other.range.end < declaration.range.end
            || (other.range.start == declaration.range.start
                && other.range.end == declaration.range.end)
        {
            continue;
        }
        let span = other.range.end.saturating_sub(other.range.start);
        if best.is_none_or(|(_, best_span)| span < best_span) {
            best = Some((candidate, span));
        }
    }
    best.map(|(index, _)| index)
}

pub(super) fn is_member_declaration(snapshot: &RelationshipSnapshot, index: usize) -> bool {
    if snapshot.declarations.get(index).is_some_and(|d| d.member) {
        return true;
    }
    let mut current = effective_parent(snapshot, index);
    while let Some(parent) = current {
        if snapshot
            .declarations
            .get(parent)
            .is_some_and(|declaration| {
                matches!(
                    declaration.kind,
                    AppSymbolKind::Class | AppSymbolKind::Interface | AppSymbolKind::Enum
                )
            })
        {
            return true;
        }
        current = effective_parent(snapshot, parent);
    }
    false
}

pub(super) fn ancestor_indices(snapshot: &RelationshipSnapshot, mut index: usize) -> Vec<usize> {
    let mut ancestors = Vec::new();
    while let Some(parent) = effective_parent(snapshot, index) {
        if parent >= snapshot.declarations.len() || ancestors.contains(&parent) {
            break;
        }
        ancestors.push(parent);
        index = parent;
    }
    ancestors
}

/// Base type name without generic arguments, pointer/reference markers, or
/// array suffix; used only for bounded lexical type matching.
pub(crate) fn base_type_name(type_name: &str) -> &str {
    let mut name = type_name.trim();
    name = name.trim_start_matches(['&', '*']);
    name = name.trim_start_matches("mut ").trim_start();
    if let Some(index) = name.find(['<', '[', '(', ' ']) {
        name = &name[..index];
    }
    name.trim_end_matches(['?', '!'])
}

/// Receiver type name for a single-qualifier usage whose qualifier resolves to
/// a local/parameter binding with an observed type annotation.
pub(crate) fn typed_receiver_type_name<'a>(
    snapshot: &'a RelationshipSnapshot,
    usage: &super::types::RelationshipUsage,
) -> Option<&'a str> {
    if usage.qualifier.len() != 1 {
        return None;
    }
    let qualifier = usage.qualifier.first()?;
    let binding = binding_named_in_scope(snapshot, qualifier, usage.range)?;
    snapshot.bindings[binding].type_name.as_deref()
}

/// Nearest enclosing class/interface/enum name for a declaration fact.
pub(crate) fn declaration_owner_type_name(
    snapshot: &RelationshipSnapshot,
    index: usize,
) -> Option<&str> {
    let is_type = |declaration: &super::types::RelationshipDeclaration| {
        matches!(
            declaration.kind,
            AppSymbolKind::Class | AppSymbolKind::Interface | AppSymbolKind::Enum
        )
    };
    let mut seen = 0usize;
    let mut current = snapshot
        .declarations
        .get(index)
        .and_then(|declaration| declaration.parent)
        .map(|parent| parent as usize);
    while let Some(ancestor) = current {
        if seen > snapshot.declarations.len() {
            break;
        }
        seen += 1;
        let declaration = snapshot.declarations.get(ancestor)?;
        if is_type(declaration) {
            return Some(declaration.name.as_str());
        }
        current = declaration.parent.map(|parent| parent as usize);
    }
    ancestor_indices(snapshot, index)
        .into_iter()
        .find_map(|ancestor| {
            let declaration = snapshot.declarations.get(ancestor)?;
            is_type(declaration).then_some(declaration.name.as_str())
        })
}

pub(super) fn binding_named_in_scope(
    snapshot: &RelationshipSnapshot,
    name: &str,
    usage_range: ByteRange,
) -> Option<usize> {
    let mut best: Option<(usize, u32)> = None;
    for (index, binding) in snapshot.bindings.iter().enumerate() {
        if binding.name != name
            || binding.range.start > usage_range.start
            || binding.scope_range.start > usage_range.start
            || binding.scope_range.end < usage_range.end
        {
            continue;
        }
        let span = binding
            .scope_range
            .end
            .saturating_sub(binding.scope_range.start);
        let better = best.is_none_or(|(best_index, best_span)| {
            span < best_span
                || (span == best_span
                    && snapshot.bindings[best_index].range.start < binding.range.start)
        });
        if better {
            best = Some((index, span));
        }
    }
    best.map(|(index, _)| index)
}

pub(crate) fn ancestor_indices_public(snapshot: &RelationshipSnapshot, index: usize) -> Vec<usize> {
    ancestor_indices(snapshot, index)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn type_member_locations_public(
    path: &str,
    language: Language,
    snapshot: &RelationshipSnapshot,
    type_name: &str,
    class_index: Option<usize>,
    member_name: &str,
    sources: &[SymbolSource<'_>],
) -> Vec<(String, usize)> {
    heritage::type_member_locations(
        path,
        language,
        snapshot,
        type_name,
        class_index,
        member_name,
        sources,
    )
}

pub(crate) fn resolve_heritage_type(
    path: &str,
    language: Language,
    snapshot: &RelationshipSnapshot,
    name: &str,
    sources: &[SymbolSource<'_>],
) -> Option<(String, usize)> {
    heritage::resolve_type_reference(path, language, snapshot, name, sources)
}

pub fn resolve_call_target(
    path: &str,
    language: Language,
    snapshot: &RelationshipSnapshot,
    usage_index: usize,
    sources: &[SymbolSource<'_>],
) -> ResolvedCallTarget {
    let Some(usage) = snapshot.usages.get(usage_index) else {
        return ResolvedCallTarget::Unresolved;
    };
    resolve_call_usage(path, language, snapshot, usage, sources)
}

/// Resolve an arbitrary usage-shaped expression against the bounded sources.
pub(crate) fn resolve_call_usage(
    path: &str,
    language: Language,
    snapshot: &RelationshipSnapshot,
    usage: &super::types::RelationshipUsage,
    sources: &[SymbolSource<'_>],
) -> ResolvedCallTarget {
    if usage.form.is_qualified() {
        return resolve_qualified_symbol(path, language, snapshot, usage, sources);
    }
    if let Some((binding, name, kind, signature, range)) = resolve_binding(snapshot, usage) {
        return ResolvedCallTarget::LocalBinding {
            binding,
            name,
            kind,
            signature,
            range,
        };
    }
    match same_file_unqualified(snapshot, language, usage) {
        Lookup::One(index) => {
            return make_symbol(
                &SymbolSource {
                    path,
                    language,
                    snapshot,
                },
                index,
                RelationshipEvidence::LexicalCandidate,
            )
            .map_or(ResolvedCallTarget::Unresolved, ResolvedCallTarget::Symbol);
        }
        Lookup::Many => {
            let callable: Vec<usize> = declarations_named(snapshot, &usage.name)
                .into_iter()
                .filter(|index| {
                    let declaration = &snapshot.declarations[*index];
                    declaration.kind == AppSymbolKind::Function
                        && (!is_member_declaration(snapshot, *index)
                            || matches!(
                                language,
                                Language::Java | Language::CSharp | Language::Cpp
                            ))
                })
                .collect();
            return overloads_from_indices(
                &SymbolSource {
                    path,
                    language,
                    snapshot,
                },
                &callable,
                RelationshipEvidence::LexicalCandidate,
            )
            .unwrap_or(ResolvedCallTarget::Ambiguous);
        }
        Lookup::None => {}
    }
    resolve_import_symbol(path, language, snapshot, usage, sources)
}
