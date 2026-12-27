//! Active bounded workspace updates with conservative trivia-tail reuse.

use crate::language::Language;

use super::super::RelationshipUpdateContext;
use super::super::types::{RelationshipDelta, RelationshipError, RelationshipUpdate, fnv1a};
use super::{RelationshipWorkspace, validate_path};

impl RelationshipWorkspace {
    /// Active update using pre-edit source/outline context. Tail-only trivia
    /// edits reuse existing semantic facts while refreshing fingerprints; all
    /// other edits delegate to full snapshot extraction.
    pub fn upsert_active_parsed(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: &str,
        parsed: &crate::outline::ParseResult,
        context: RelationshipUpdateContext<'_>,
    ) -> Result<RelationshipUpdate, RelationshipError> {
        let RelationshipUpdateContext {
            before,
            source_provider: _,
        } = context;
        validate_path(path)?;
        if source.len() > self.limits.max_source_bytes {
            return Err(RelationshipError::SourceTooLarge);
        }
        let new_fingerprint = super::super::types::fnv1a(source);
        if self.snapshots.get(path).is_some_and(|cached| {
            cached.language == language
                && cached.snapshot.source_bytes as usize == source.len()
                && cached.snapshot.source_fingerprint == new_fingerprint
        }) {
            return self.upsert_parsed(path, language, revision, source, parsed);
        }
        if self.snapshots.len() >= self.limits.max_workspace_files
            && !self.snapshots.contains_key(path)
        {
            return Err(RelationshipError::FileLimit);
        }
        let old_matches = before.is_some_and(|(old_source, _)| {
            self.snapshots.get(path).is_some_and(|cached| {
                cached.language == language && cached.snapshot.matches_source(old_source)
            })
        });
        // Byte-only trailing-trivia reuse is intentionally not performed:
        // identical declaration facts do not certify lexical context (Python
        // line continuations, JavaScript template expressions, etc.). Recompute
        // through a certified local patch or the full extractor instead.
        let reuse = false;
        let _ = old_matches;
        if reuse {
            let coverage_uncertain = !parsed.diagnostics.is_empty()
                || self
                    .snapshots
                    .get(path)
                    .is_none_or(|cached| cached.snapshot.coverage.truncated());
            let cached_other_files = self.snapshots.len().saturating_sub(1);
            if let Some(cached) = self.snapshots.get_mut(path) {
                cached.revision = revision;
                cached.snapshot.source_bytes = u32::try_from(source.len()).unwrap_or(u32::MAX);
                cached.snapshot.source_fingerprint = fnv1a(source);
                cached.snapshot.coverage.parse_uncertain = !parsed.diagnostics.is_empty();
            }
            return Ok(RelationshipUpdate {
                path: path.to_owned(),
                revision,
                changed: true,
                recomputed: false,
                delta: RelationshipDelta {
                    coverage_uncertain,
                    ..RelationshipDelta::default()
                },
                cross_file_affected: Vec::new(),
                cross_file_truncated: false,
                cached_other_files,
            });
        }
        if let (Some((old_source, old_parsed)), Some(_cached)) = (before, self.snapshots.get(path))
            && old_matches
            && let Some(update) = super::incremental::try_upsert(
                self,
                path,
                language,
                revision,
                old_source,
                old_parsed,
                source,
                parsed,
                new_fingerprint,
            )
        {
            return Ok(update);
        }
        self.upsert_parsed(path, language, revision, source, parsed)
    }
}
