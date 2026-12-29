//! Incremental scale-relationship update for same-workspace edits.

use crate::application::source_identity::SourceIdentity;
use crate::language::Language;
use crate::outline::ParseResult;

use super::super::active_snapshot::ActiveSnapshot;
use super::super::extract;
use super::super::types::*;
use super::super::workspace::incremental;
use super::RelationshipIndex;
use super::storage::*;

impl RelationshipIndex {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn try_incremental_active(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        old_source: &str,
        old_parsed: &ParseResult,
        source: &str,
        source_identity: SourceIdentity,
        old_identity: Option<SourceIdentity>,
        parsed: &ParseResult,
    ) -> Option<RelationshipUpdate> {
        let cached = *self.files.get(path)?;
        let old_fingerprint = old_identity
            .unwrap_or_else(|| SourceIdentity::from_source(old_source))
            .fingerprint();
        if cached.language != language
            || cached.source_bytes as usize != old_source.len()
            || cached.source_fingerprint != old_fingerprint
        {
            return None;
        }
        let edit = incremental::minimal_edit_pub(old_source, source)?;
        let expected_matches = crate::application::incremental_outline_matches(
            language, old_source, old_parsed, &edit, source, parsed,
        );
        let declaration_name_edit = if !expected_matches
            && old_parsed.diagnostics.is_empty()
            && parsed.diagnostics.is_empty()
            && edit.start < edit.end
            && edit.end - edit.start == edit.replacement.len() as u32
            && !edit.replacement.contains('\n')
            && old_parsed.declarations.len() == parsed.declarations.len()
        {
            let mut overlaps = 0usize;
            let mut contained = false;
            for declaration in &old_parsed.declarations {
                let name = declaration.name;
                if name.start() < edit.end && name.end() > edit.start {
                    overlaps += 1;
                    if name.start() <= edit.start && edit.end <= name.end() {
                        contained = true;
                    }
                }
            }
            overlaps == 1 && contained
        } else {
            false
        };
        if !expected_matches && !declaration_name_edit {
            return None;
        }
        let cached_revision = cached.revision;
        // Same-shape numeric literal edit: remote names and usage counts are
        // unchanged and no full snapshot is needed.
        if old_parsed.declarations == parsed.declarations
            && cached.coverage_uncertain == old_parsed.is_coverage_uncertain()
            && old_parsed.is_coverage_uncertain() == parsed.is_coverage_uncertain()
            && !edit.replacement.contains('\n')
            && edit.end - edit.start == edit.replacement.len() as u32
            && edit.replacement.bytes().all(|byte| byte.is_ascii_digit())
            && !edit.replacement.is_empty()
        {
            let start = edit.start as usize;
            let end = edit.end as usize;
            let old_part = old_source.get(start..end)?;
            if old_part.bytes().all(|byte| byte.is_ascii_digit())
                && !old_part.is_empty()
                && incremental::isolated_digits(old_source, edit.start, edit.end)
                && !old_parsed.declarations.iter().any(|declaration| {
                    let name = declaration.name;
                    let signature = declaration.signature;
                    (edit.start < name.end() && edit.end > name.start())
                        || (edit.start < signature.end() && edit.end > signature.start())
                })
            {
                let lexical = extract::lexical_supported(language);
                let coverage_uncertain = !lexical || cached.coverage_uncertain;
                if let Some(cached) = self.files.get_mut(path) {
                    cached.revision = revision;
                    cached.source_bytes = u32::try_from(source.len()).unwrap_or(u32::MAX);
                    cached.source_fingerprint = source_identity.fingerprint();
                }
                if let Some((_, active_revision, snapshot)) = self.active.as_mut()
                    && *active_revision == cached_revision
                {
                    *active_revision = revision;
                    snapshot.source_bytes = u32::try_from(source.len()).unwrap_or(u32::MAX);
                    snapshot.source_fingerprint = source_identity.fingerprint();
                }
                return Some(RelationshipUpdate {
                    path: path.to_owned(),
                    revision,
                    changed: true,
                    recomputed: true,
                    delta: RelationshipDelta {
                        coverage_uncertain,
                        ..RelationshipDelta::default()
                    },
                    cross_file_affected: Vec::new(),
                    cross_file_truncated: false,
                    cached_other_files: self.files.len().saturating_sub(1),
                });
            }
        }
        let mut active_snapshot = match self.active.take() {
            Some((active_path, active_revision, snapshot))
                if active_path == path && active_revision == cached_revision =>
            {
                Some(snapshot)
            }
            _ => None,
        };
        let (delta, recomputed, changed_names, coverage_uncertain, changed_eligible) =
            if let Some(snapshot) = active_snapshot.as_mut() {
                let outcome = super::super::active_snapshot::patch_edit(
                    snapshot,
                    language,
                    old_source,
                    &edit,
                    source,
                    self.limits,
                );
                let Some(outcome) = outcome else {
                    self.active = active_snapshot
                        .take()
                        .map(|snapshot| (path.to_owned(), cached_revision, snapshot));
                    return None;
                };
                if !expected_matches
                    && (!snapshot.declarations_match_parsed(source, language, parsed)
                        || snapshot.coverage.parse_uncertain != parsed.is_coverage_uncertain())
                {
                    return None;
                }
                snapshot.source_bytes = u32::try_from(source.len()).unwrap_or(u32::MAX);
                snapshot.source_fingerprint = source_identity.fingerprint();
                let coverage_uncertain = snapshot.coverage.truncated();
                let changed_eligible: Vec<bool> = outcome
                    .2
                    .iter()
                    .map(|name| snapshot.has_remote_eligible_usage(name, source))
                    .collect();
                (
                    outcome.0,
                    outcome.1,
                    outcome.2,
                    coverage_uncertain,
                    changed_eligible,
                )
            } else {
                let mut snapshot =
                    extract::lexical_snapshot(old_source, language, old_parsed, self.limits);
                let outcome = incremental::patch_snapshot(
                    &mut snapshot,
                    language,
                    old_source,
                    &edit,
                    source,
                    self.limits,
                    false,
                );
                let (delta, recomputed, changed_names) = outcome?;
                if !expected_matches
                    && (!extract::declarations_match_parsed(&snapshot, source, language, parsed)
                        || snapshot.coverage.parse_uncertain != parsed.is_coverage_uncertain())
                {
                    return None;
                }
                snapshot.source_fingerprint = source_identity.fingerprint();
                let coverage_uncertain = snapshot.coverage.truncated();
                let changed_eligible = changed_names
                    .iter()
                    .map(|name| {
                        snapshot.usages.iter().any(|usage| {
                            usage.name == *name
                                && usage.target.is_none()
                                && (!usage.form.is_qualified()
                                    || usage.evidence == RelationshipEvidence::ImportedCandidate)
                                && !matches!(
                                    usage.evidence,
                                    RelationshipEvidence::SyntaxFact
                                        | RelationshipEvidence::QualifiedCandidate
                                        | RelationshipEvidence::LocalBinding
                                )
                        })
                    })
                    .collect();
                active_snapshot = ActiveSnapshot::from_snapshot(snapshot, source);
                (
                    delta,
                    recomputed,
                    changed_names,
                    coverage_uncertain,
                    changed_eligible,
                )
            };
        let old_ids: Vec<u32> = self.files.name_refs(&cached).to_vec();
        let mut remote_names: std::collections::BTreeSet<String> = old_ids
            .into_iter()
            .map(|id| self.names.name(id).to_owned())
            .collect();
        for (name, eligible) in changed_names.into_iter().zip(changed_eligible) {
            if eligible {
                remote_names.insert(name);
            } else {
                remote_names.remove(&name);
            }
        }
        let names: Vec<String> = remote_names.into_iter().collect();
        let usage_count = active_snapshot
            .as_ref()
            .map_or(cached.remote_usage_count as usize, |snapshot| {
                snapshot.usage_count()
            });
        replace_file(
            self,
            path,
            language,
            revision,
            source,
            &names,
            StoredMetadata {
                usage_count,
                coverage_uncertain,
                source_fingerprint: source_identity.fingerprint(),
            },
        )
        .ok()?;
        self.active = active_snapshot.and_then(|snapshot| {
            let active_bytes = path
                .len()
                .saturating_add(16)
                .saturating_add(snapshot.retained_bytes());
            if self.retained_bytes.saturating_add(active_bytes) <= self.limits.max_retained_bytes {
                Some((path.to_owned(), revision, snapshot))
            } else {
                None
            }
        });
        Some(RelationshipUpdate {
            path: path.to_owned(),
            revision,
            changed: true,
            recomputed,
            delta,
            cross_file_affected: Vec::new(),
            cross_file_truncated: false,
            cached_other_files: self.files.len().saturating_sub(1),
        })
    }
}
