//! Conservative symbol, binding and call-target resolution over bounded
//! relationship facts. Resolution is intentionally syntactic: it reports a
//! target only when scope, import/export and container evidence is unique.

use crate::application::types::{AppSymbolKind, ByteRange};
use crate::language::Language;

use super::resolve::import_resolves_to;
use super::types::{
    BindingKind, CallableSignature, RelationshipEvidence, RelationshipImportKind,
    RelationshipSnapshot, SymbolVisibility,
};

mod export;
mod heritage;
mod typed;

use export::{ExportLookup, find_exported_symbol};
use typed::resolve_typed_receiver;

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

fn resolve_binding(
    snapshot: &RelationshipSnapshot,
    usage: &super::types::RelationshipUsage,
) -> Option<(
    u32,
    String,
    BindingKind,
    Option<CallableSignature>,
    ByteRange,
)> {
    if usage.form.is_qualified() {
        return None;
    }
    binding_named_in_scope(snapshot, &usage.name, usage.range).map(|index| {
        let binding = &snapshot.bindings[index];
        (
            u32::try_from(index).unwrap_or(u32::MAX),
            binding.name.clone(),
            binding.kind,
            binding.callable,
            binding.range,
        )
    })
}

fn same_file_unqualified(
    snapshot: &RelationshipSnapshot,
    language: Language,
    usage: &super::types::RelationshipUsage,
) -> Lookup {
    let mut indices = declarations_named(snapshot, &usage.name);
    let allows_unqualified_method =
        matches!(language, Language::Java | Language::CSharp | Language::Cpp);
    let mut filtered_member = false;
    if !allows_unqualified_method {
        indices.retain(|index| {
            let member = is_member_declaration(snapshot, *index);
            if member {
                filtered_member = true;
            }
            !member
        });
        if filtered_member && indices.len() == 1 {
            // The call may have been a receiver expression whose qualifier was
            // lost (for example `(expr).method()`); do not retarget it to an
            // unrelated free function with the same name.
            return Lookup::Many;
        }
    }
    if indices.len() > 1 && usage.form.is_call() {
        let callable: Vec<usize> = indices
            .iter()
            .copied()
            .filter(|index| {
                matches!(
                    snapshot.declarations[*index].kind,
                    AppSymbolKind::Function | AppSymbolKind::Class
                )
            })
            .collect();
        if !callable.is_empty() {
            indices = callable;
        }
    }
    Lookup::from_indices(&indices)
}

fn same_file_qualified(
    snapshot: &RelationshipSnapshot,
    usage: &super::types::RelationshipUsage,
) -> Lookup {
    let Some(qualifier) = usage.qualifier.last() else {
        return Lookup::None;
    };
    let mut indices = Vec::new();
    if matches!(qualifier.as_str(), "self" | "this" | "Self") {
        let Some(enclosing) = usage.enclosing.map(|index| index as usize) else {
            return Lookup::None;
        };
        let ancestors = ancestor_indices(snapshot, enclosing);
        let class_index = std::iter::once(enclosing).chain(ancestors).find(|index| {
            snapshot
                .declarations
                .get(*index)
                .is_some_and(|declaration| {
                    matches!(
                        declaration.kind,
                        AppSymbolKind::Class | AppSymbolKind::Interface | AppSymbolKind::Enum
                    )
                })
        });
        let Some(class_index) = class_index else {
            return Lookup::None;
        };
        for (index, declaration) in snapshot.declarations.iter().enumerate() {
            if declaration.name == usage.name && declaration.parent == Some(class_index as u32) {
                indices.push(index);
            }
        }
    } else {
        for (index, declaration) in snapshot.declarations.iter().enumerate() {
            if declaration.name != usage.name {
                continue;
            }
            let ancestors = ancestor_indices(snapshot, index);
            if ancestors.iter().any(|ancestor| {
                snapshot
                    .declarations
                    .get(*ancestor)
                    .is_some_and(|parent| parent.name == *qualifier)
            }) {
                indices.push(index);
            }
        }
    }
    Lookup::from_indices(&indices)
}

fn same_file_qualified_member(
    snapshot: &RelationshipSnapshot,
    usage: &super::types::RelationshipUsage,
    index: usize,
) -> bool {
    let Some(qualifier) = usage.qualifier.last() else {
        return false;
    };
    if matches!(qualifier.as_str(), "self" | "this" | "Self") {
        return usage
            .enclosing
            .and_then(|enclosing| {
                ancestor_indices(snapshot, enclosing as usize)
                    .into_iter()
                    .chain(std::iter::once(enclosing as usize))
                    .find(|candidate| {
                        snapshot
                            .declarations
                            .get(*candidate)
                            .is_some_and(|declaration| {
                                matches!(
                                    declaration.kind,
                                    AppSymbolKind::Class
                                        | AppSymbolKind::Interface
                                        | AppSymbolKind::Enum
                                )
                            })
                    })
            })
            .is_some_and(|class_index| {
                snapshot.declarations[index].parent == Some(class_index as u32)
            });
    }
    ancestor_indices(snapshot, index).iter().any(|ancestor| {
        snapshot
            .declarations
            .get(*ancestor)
            .is_some_and(|parent| parent.name == *qualifier)
    })
}

fn resolve_import_symbol(
    path: &str,
    language: Language,
    snapshot: &RelationshipSnapshot,
    usage: &super::types::RelationshipUsage,
    sources: &[SymbolSource<'_>],
) -> ResolvedCallTarget {
    let import = snapshot.imports.iter().find(|import| {
        import.local_name.as_deref() == Some(usage.name.as_str())
            || (import.local_name.is_none()
                && import.imported_name.as_deref() == Some(usage.name.as_str()))
    });
    let Some(import) = import else {
        return ResolvedCallTarget::Unresolved;
    };
    let symbol_name = import
        .imported_name
        .as_deref()
        .unwrap_or(usage.name.as_str());
    let mut found: Vec<ResolvedSymbol> = Vec::new();
    for target in resolved_sources(path, language, &import.specifier, sources) {
        let mut visited = Vec::new();
        match find_exported_symbol(target, symbol_name, 6, &mut visited, sources) {
            ExportLookup::One(path, index) => {
                if let Some(source) = sources.iter().find(|source| source.path == path)
                    && let Some(symbol) =
                        make_symbol(source, index, RelationshipEvidence::ImportedCandidate)
                {
                    found.push(symbol);
                }
            }
            ExportLookup::Many => return ResolvedCallTarget::Ambiguous,
            ExportLookup::None => {}
        }
    }
    found.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then_with(|| left.declaration.cmp(&right.declaration))
    });
    found.dedup_by(|left, right| left.path == right.path && left.declaration == right.declaration);
    match found.len() {
        0 => ResolvedCallTarget::Unresolved,
        1 => ResolvedCallTarget::Symbol(found.remove(0)),
        _ => ResolvedCallTarget::Ambiguous,
    }
}

fn resolve_qualified_symbol(
    path: &str,
    language: Language,
    snapshot: &RelationshipSnapshot,
    usage: &super::types::RelationshipUsage,
    sources: &[SymbolSource<'_>],
) -> ResolvedCallTarget {
    let Some(first) = usage.qualifier.first() else {
        return ResolvedCallTarget::Unresolved;
    };
    if let Some(import) = snapshot.imports.iter().find(|import| {
        import.local_name.as_deref() == Some(first.as_str())
            && matches!(
                import.kind,
                RelationshipImportKind::Namespace
                    | RelationshipImportKind::WholeModule
                    | RelationshipImportKind::Named
            )
    }) {
        let mut found = Vec::new();
        for target in resolved_sources(path, language, &import.specifier, sources) {
            let mut visited = Vec::new();
            match find_exported_symbol(target, &usage.name, 6, &mut visited, sources) {
                ExportLookup::One(path, index) => {
                    if let Some(source) = sources.iter().find(|source| source.path == path)
                        && let Some(symbol) =
                            make_symbol(source, index, RelationshipEvidence::ImportedCandidate)
                    {
                        found.push(symbol);
                    }
                }
                ExportLookup::Many => return ResolvedCallTarget::Ambiguous,
                ExportLookup::None => {}
            }
        }
        if found.len() == 1 {
            return ResolvedCallTarget::Symbol(found.remove(0));
        }
        if found.len() > 1 {
            return ResolvedCallTarget::Ambiguous;
        }
    }
    match resolve_typed_receiver(path, language, snapshot, usage, sources) {
        ResolvedCallTarget::Unresolved => {}
        resolved => return resolved,
    }
    match same_file_qualified(snapshot, usage) {
        Lookup::One(index) => make_symbol(
            &SymbolSource {
                path,
                language,
                snapshot,
            },
            index,
            RelationshipEvidence::QualifiedCandidate,
        )
        .map_or(ResolvedCallTarget::Unresolved, ResolvedCallTarget::Symbol),
        Lookup::Many => overloads_from_indices(
            &SymbolSource {
                path,
                language,
                snapshot,
            },
            &declarations_named(snapshot, &usage.name)
                .into_iter()
                .filter(|index| {
                    snapshot.declarations[*index].kind == AppSymbolKind::Function
                        && same_file_qualified_member(snapshot, usage, *index)
                })
                .collect::<Vec<_>>(),
            RelationshipEvidence::QualifiedCandidate,
        )
        .unwrap_or(ResolvedCallTarget::Ambiguous),
        Lookup::None => ResolvedCallTarget::Unresolved,
    }
}

/// Resolve one usage to a local binding or a uniquely identified declaration.
#[must_use]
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
