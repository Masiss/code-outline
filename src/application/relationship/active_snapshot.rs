//! Compact one-document relationship snapshot used by the scale index for
//! incremental same-document edits. Names are not stored: declarations and
//! usages already carry exact source spans, so name text is derived from the
//! current source when needed. This keeps edit semantics identical while
//! removing repeated strings and wide per-fact structs from retained state.

use crate::application::types::{AppSymbolKind, ByteRange};
use crate::engine::source::Edit;
use crate::language::Language;
use crate::outline::ParseResult;

use super::extract::{declaration_exported, declaration_member, declaration_visibility};
use super::types::{
    RelationshipCoverage, RelationshipDelta, RelationshipEvidence, RelationshipLimits,
    RelationshipSnapshot, SymbolVisibility, UsageForm,
};
use super::workspace::incremental::TokenEditSnapshot;

const NONE: u32 = u32::MAX;

fn source_text(source: &str, range: ByteRange) -> Option<&str> {
    source.get(range.start as usize..range.end as usize)
}

fn option_u32(value: u32) -> Option<u32> {
    (value != NONE).then_some(value)
}

#[derive(Clone, Copy, Debug)]
pub(in crate::application::relationship) struct ActiveDeclaration {
    pub(super) kind: AppSymbolKind,
    pub(super) name_range: ByteRange,
    pub(super) range: ByteRange,
    pub(super) signature_range: ByteRange,
    pub(super) parent: u32,
    pub(super) member: bool,
    pub(super) exported: bool,
    pub(super) visibility: SymbolVisibility,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::application::relationship) struct ActiveUsage {
    pub(super) range: ByteRange,
    pub(super) target: u32,
    pub(super) enclosing: u32,
    pub(super) form: UsageForm,
    pub(super) evidence: RelationshipEvidence,
    pub(super) has_qualifier: bool,
}

#[derive(Clone, Copy, Debug)]
pub(in crate::application::relationship) struct ActiveBinding {
    pub(super) range: ByteRange,
}

pub(super) struct ActiveSnapshot {
    pub(super) source_bytes: u32,
    pub(super) source_fingerprint: u64,
    pub(super) coverage: RelationshipCoverage,
    pub(super) declarations: Vec<ActiveDeclaration>,
    pub(super) usages: Vec<ActiveUsage>,
    pub(super) bindings: Vec<ActiveBinding>,
    pub(super) imports: Vec<ByteRange>,
    pub(super) exports: Vec<ByteRange>,
}

impl ActiveDeclaration {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::application::relationship) fn new(
        kind: AppSymbolKind,
        name_range: ByteRange,
        range: ByteRange,
        signature_range: ByteRange,
        parent: Option<u32>,
        member: bool,
        exported: bool,
        visibility: SymbolVisibility,
    ) -> Self {
        Self {
            kind,
            name_range,
            range,
            signature_range,
            parent: parent.unwrap_or(NONE),
            member,
            exported,
            visibility,
        }
    }
}

impl super::decl_ref::DeclarationRef for ActiveDeclaration {
    fn name_range(&self) -> ByteRange {
        self.name_range
    }
    fn range(&self) -> ByteRange {
        self.range
    }
    fn signature_range(&self) -> ByteRange {
        self.signature_range
    }
    fn parent(&self) -> Option<u32> {
        option_u32(self.parent)
    }
    fn member(&self) -> bool {
        self.member
    }
    fn set_parent(&mut self, parent: Option<u32>) {
        self.parent = parent.unwrap_or(NONE);
    }
    fn name<'a>(&'a self, source: &'a str) -> &'a str {
        source_text(source, self.name_range).unwrap_or("")
    }
}

impl ActiveUsage {
    pub(in crate::application::relationship) fn new(
        range: ByteRange,
        target: Option<u32>,
        enclosing: Option<u32>,
        form: UsageForm,
        evidence: RelationshipEvidence,
        has_qualifier: bool,
    ) -> Self {
        Self {
            range,
            target: target.unwrap_or(NONE),
            enclosing: enclosing.unwrap_or(NONE),
            form,
            evidence,
            has_qualifier,
        }
    }

    pub(in crate::application::relationship) fn range(&self) -> ByteRange {
        self.range
    }

    pub(in crate::application::relationship) fn form(&self) -> UsageForm {
        self.form
    }

    pub(in crate::application::relationship) fn evidence(&self) -> RelationshipEvidence {
        self.evidence
    }

    pub(in crate::application::relationship) fn mark_local_binding(&mut self) {
        self.target = NONE;
        self.evidence = RelationshipEvidence::LocalBinding;
    }
}

impl ActiveBinding {
    pub(in crate::application::relationship) fn from_range(range: ByteRange) -> Self {
        Self { range }
    }
}

impl ActiveSnapshot {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::application::relationship) fn from_columns(
        source_bytes: u32,
        source_fingerprint: u64,
        coverage: RelationshipCoverage,
        declarations: Vec<ActiveDeclaration>,
        usages: Vec<ActiveUsage>,
        bindings: Vec<ActiveBinding>,
        imports: Vec<ByteRange>,
        exports: Vec<ByteRange>,
    ) -> Self {
        Self {
            source_bytes,
            source_fingerprint,
            coverage,
            declarations,
            usages,
            bindings,
            imports,
            exports,
        }
    }

    pub(super) fn usage_count(&self) -> usize {
        self.usages.len()
    }

    /// Deterministic logical retained-byte estimate for the compact active
    /// cache, including vector capacity and boxed binding names.
    pub(super) fn retained_bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            .saturating_add(
                self.declarations
                    .capacity()
                    .saturating_mul(std::mem::size_of::<ActiveDeclaration>()),
            )
            .saturating_add(
                self.usages
                    .capacity()
                    .saturating_mul(std::mem::size_of::<ActiveUsage>()),
            )
            .saturating_add(
                self.bindings
                    .capacity()
                    .saturating_mul(std::mem::size_of::<ActiveBinding>()),
            )
            .saturating_add(
                self.imports
                    .capacity()
                    .saturating_mul(std::mem::size_of::<ByteRange>()),
            )
            .saturating_add(
                self.exports
                    .capacity()
                    .saturating_mul(std::mem::size_of::<ByteRange>()),
            )
    }

    pub(super) fn declarations_len(&self) -> usize {
        self.declarations.len()
    }

    pub(super) fn declaration_name<'s>(&self, index: usize, source: &'s str) -> Option<&'s str> {
        let declaration = self.declarations.get(index)?;
        source_text(source, declaration.name_range)
    }
    /// Convert a full snapshot into compact form, reusing the caller's ability
    /// to validate that every fact name is derivable from its source span.
    /// Destructures the full snapshot so completed columns can be freed before
    /// the next compact column is grown, bounding conversion peak memory.
    pub(super) fn from_snapshot(snapshot: RelationshipSnapshot, source: &str) -> Option<Self> {
        let RelationshipSnapshot {
            language_id: _,
            source_bytes,
            source_fingerprint,
            declarations,
            usages,
            imports,
            exports,
            bindings,
            semantics: _,
            coverage,
        } = snapshot;

        let mut active_declarations = Vec::with_capacity(declarations.len());
        for declaration in declarations {
            if source_text(source, declaration.name_range) != Some(declaration.name.as_str()) {
                return None;
            }
            active_declarations.push(ActiveDeclaration {
                kind: declaration.kind,
                name_range: declaration.name_range,
                range: declaration.range,
                signature_range: declaration.signature_range,
                parent: declaration.parent.unwrap_or(NONE),
                member: declaration.member,
                exported: declaration.exported,
                visibility: declaration.visibility,
            });
        }

        let mut active_usages = Vec::with_capacity(usages.len());
        for usage in usages {
            if source_text(source, usage.range) != Some(usage.name.as_str()) {
                return None;
            }
            active_usages.push(ActiveUsage {
                range: usage.range,
                target: usage.target.unwrap_or(NONE),
                enclosing: usage.enclosing.unwrap_or(NONE),
                form: usage.form,
                evidence: usage.evidence,
                has_qualifier: !usage.qualifier.is_empty(),
            });
        }

        let active_bindings = bindings
            .into_iter()
            .map(|binding| ActiveBinding {
                range: binding.range,
            })
            .collect();
        let active_imports = imports.into_iter().map(|import| import.range).collect();
        let active_exports = exports.into_iter().map(|export| export.range).collect();

        Some(Self {
            source_bytes,
            source_fingerprint,
            coverage,
            declarations: active_declarations,
            usages: active_usages,
            bindings: active_bindings,
            imports: active_imports,
            exports: active_exports,
        })
    }

    pub(super) fn has_remote_eligible_usage(&self, name: &str, source: &str) -> bool {
        self.usages.iter().any(|usage| {
            source_text(source, usage.range) == Some(name)
                && usage.target == NONE
                && (!usage.form.is_qualified()
                    || usage.evidence == RelationshipEvidence::ImportedCandidate)
                && !matches!(
                    usage.evidence,
                    RelationshipEvidence::SyntaxFact
                        | RelationshipEvidence::QualifiedCandidate
                        | RelationshipEvidence::LocalBinding
                )
        })
    }

    /// Compact equivalent of `declarations_match_parsed` for conservative
    /// active-update validation.
    pub(super) fn declarations_match_parsed(
        &self,
        source: &str,
        language: Language,
        parsed: &ParseResult,
    ) -> bool {
        if self.coverage.declarations_truncated
            || self.declarations.len() != parsed.declarations.len()
        {
            return false;
        }
        for (declaration, parsed_declaration) in self.declarations.iter().zip(&parsed.declarations)
        {
            let Some(name) = parsed_declaration.name.text(source) else {
                return false;
            };
            let name_range = ByteRange {
                start: parsed_declaration.name.start(),
                end: parsed_declaration.name.end(),
            };
            let range = ByteRange {
                start: parsed_declaration.range.start(),
                end: parsed_declaration.range.end(),
            };
            let signature_range = ByteRange {
                start: parsed_declaration.signature.start(),
                end: parsed_declaration.signature.end(),
            };
            let member = declaration_member(
                source,
                language,
                parsed_declaration,
                parsed,
                name_range.start,
            );
            let top_level = parsed_declaration.parent_scope.is_none() && !member;
            let exported = declaration_exported(
                source,
                language,
                name,
                range.start,
                name_range.start,
                top_level,
            );
            let visibility = declaration_visibility(
                source,
                language,
                name,
                top_level,
                exported,
                name_range.start,
            );
            if source_text(source, declaration.name_range) != Some(name)
                || declaration.kind != AppSymbolKind::from(parsed_declaration.kind)
                || declaration.name_range != name_range
                || declaration.range != range
                || declaration.signature_range != signature_range
                || declaration.member != member
                || declaration.exported != exported
                || declaration.visibility != visibility
            {
                return false;
            }
        }
        true
    }

    /// Same-length token edits use the shared relationship patcher; edits it
    /// does not own return `None` so the caller falls back to full extraction.
    pub(super) fn patch_token_edit(
        &mut self,
        language: Language,
        before_source: &str,
        edit: &Edit,
        after_source: &str,
        limits: RelationshipLimits,
    ) -> Option<(RelationshipDelta, bool, Vec<String>)> {
        if edit.start == edit.end || edit.replacement.is_empty() {
            return None;
        }
        super::workspace::incremental::token_edit(
            self,
            language,
            before_source,
            edit,
            after_source,
            limits,
        )
    }
}

pub(super) fn patch_edit(
    snapshot: &mut ActiveSnapshot,
    language: Language,
    before_source: &str,
    edit: &Edit,
    after_source: &str,
    limits: RelationshipLimits,
) -> Option<(RelationshipDelta, bool, Vec<String>)> {
    if edit.start == edit.end || edit.replacement.is_empty() {
        super::active_snapshot_lines::patch_line_edit(
            snapshot,
            language,
            before_source,
            edit,
            after_source,
            limits,
        )
    } else {
        snapshot.patch_token_edit(language, before_source, edit, after_source, limits)
    }
}

#[cfg(test)]
impl ActiveSnapshot {
    pub(in crate::application::relationship) fn matches_full_lexical(
        &self,
        source: &str,
        full: &RelationshipSnapshot,
    ) -> bool {
        if self.source_bytes != full.source_bytes
            || self.source_fingerprint
                != crate::application::source_identity::SourceIdentity::from_source(source)
                    .fingerprint()
            || self.coverage != full.coverage
            || self.declarations.len() != full.declarations.len()
            || self.usages.len() != full.usages.len()
            || self.bindings.len() != full.bindings.len()
            || self.imports.len() != full.imports.len()
            || self.exports.len() != full.exports.len()
        {
            return false;
        }
        for (compact, full) in self.declarations.iter().zip(&full.declarations) {
            if source_text(source, compact.name_range) != Some(full.name.as_str())
                || compact.kind != full.kind
                || compact.name_range != full.name_range
                || compact.range != full.range
                || compact.signature_range != full.signature_range
                || option_u32(compact.parent) != full.parent
                || compact.member != full.member
                || compact.exported != full.exported
                || compact.visibility != full.visibility
            {
                return false;
            }
        }
        for (compact, full) in self.usages.iter().zip(&full.usages) {
            if source_text(source, compact.range) != Some(full.name.as_str())
                || compact.range != full.range
                || option_u32(compact.target) != full.target
                || option_u32(compact.enclosing) != full.enclosing
                || compact.form != full.form
                || compact.evidence != full.evidence
                || compact.has_qualifier != !full.qualifier.is_empty()
            {
                return false;
            }
        }
        for (compact, full) in self.bindings.iter().zip(&full.bindings) {
            if source_text(source, compact.range) != Some(full.name.as_str())
                || compact.range != full.range
            {
                return false;
            }
        }
        self.imports
            .iter()
            .zip(&full.imports)
            .all(|(range, full)| *range == full.range)
            && self
                .exports
                .iter()
                .zip(&full.exports)
                .all(|(range, full)| *range == full.range)
    }
}

impl TokenEditSnapshot for ActiveSnapshot {
    fn declarations_len(&self) -> usize {
        self.declarations.len()
    }
    fn declaration_name<'a>(&'a self, index: usize, source: &'a str) -> Option<&'a str> {
        let declaration = self.declarations.get(index)?;
        source_text(source, declaration.name_range)
    }
    fn declaration_name_range(&self, index: usize) -> ByteRange {
        self.declarations[index].name_range
    }
    fn declaration_range(&self, index: usize) -> ByteRange {
        self.declarations[index].range
    }
    fn declaration_parent(&self, index: usize) -> Option<u32> {
        option_u32(self.declarations[index].parent)
    }
    fn declaration_member(&self, index: usize) -> bool {
        self.declarations[index].member
    }
    fn set_declaration_name(&mut self, _index: usize, _name: &str) {
        // Name text is derived from the updated declaration name span.
    }
    fn set_declaration_exported(&mut self, index: usize, exported: bool) {
        self.declarations[index].exported = exported;
    }
    fn set_declaration_visibility(&mut self, index: usize, visibility: SymbolVisibility) {
        self.declarations[index].visibility = visibility;
    }

    fn usages_len(&self) -> usize {
        self.usages.len()
    }
    fn usage_name<'a>(&'a self, index: usize, source: &'a str) -> Option<&'a str> {
        let usage = self.usages.get(index)?;
        source_text(source, usage.range)
    }
    fn usage_range(&self, index: usize) -> ByteRange {
        self.usages[index].range
    }
    fn usage_target(&self, index: usize) -> Option<u32> {
        option_u32(self.usages[index].target)
    }
    fn usage_enclosing(&self, index: usize) -> Option<u32> {
        option_u32(self.usages[index].enclosing)
    }
    fn usage_form(&self, index: usize) -> UsageForm {
        self.usages[index].form
    }
    fn usage_evidence(&self, index: usize) -> RelationshipEvidence {
        self.usages[index].evidence
    }
    fn usage_has_qualifier(&self, index: usize) -> bool {
        self.usages[index].has_qualifier
    }
    fn set_usage_name(&mut self, _index: usize, _name: &str) {
        // Name text is derived from the updated usage span.
    }
    fn set_usage_target(&mut self, index: usize, target: Option<u32>) {
        self.usages[index].target = target.unwrap_or(NONE);
    }
    fn set_usage_evidence(&mut self, index: usize, evidence: RelationshipEvidence) {
        self.usages[index].evidence = evidence;
    }

    fn bindings_len(&self) -> usize {
        self.bindings.len()
    }
    fn binding_name<'a>(&'a self, index: usize, source: &'a str) -> Option<&'a str> {
        let binding = self.bindings.get(index)?;
        source_text(source, binding.range)
    }
    fn binding_range(&self, index: usize) -> ByteRange {
        self.bindings[index].range
    }
    fn imports_len(&self) -> usize {
        self.imports.len()
    }
    fn import_range(&self, index: usize) -> ByteRange {
        self.imports[index]
    }
    fn exports_len(&self) -> usize {
        self.exports.len()
    }
    fn export_range(&self, index: usize) -> ByteRange {
        self.exports[index]
    }
    fn coverage(&self) -> RelationshipCoverage {
        self.coverage
    }
}
