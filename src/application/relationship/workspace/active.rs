//! Active bounded workspace updates with conservative trivia-tail reuse.

use crate::application::source_identity::{SourceIdentity, VerifiedSource};
use crate::language::Language;

use super::super::RelationshipUpdateContext;
use super::super::types::{RelationshipError, RelationshipUpdate};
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
        self.upsert_active_parsed_verified(
            path,
            language,
            revision,
            VerifiedSource::new(source),
            None,
            parsed,
            context,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert_active_parsed_verified(
        &mut self,
        path: &str,
        language: Language,
        revision: u64,
        source: VerifiedSource<'_>,
        before_identity: Option<SourceIdentity>,
        parsed: &crate::outline::ParseResult,
        context: RelationshipUpdateContext<'_>,
    ) -> Result<RelationshipUpdate, RelationshipError> {
        let text = source.as_str();
        let RelationshipUpdateContext {
            before,
            source_provider: _,
        } = context;
        validate_path(path)?;
        if text.len() > self.limits.max_source_bytes {
            return Err(RelationshipError::SourceTooLarge);
        }
        let new_fingerprint = super::super::types::fnv1a(text);
        if self.snapshots.get(path).is_some_and(|cached| {
            cached.language == language
                && cached.source_identity == source.identity()
                && cached.snapshot.source_fingerprint == new_fingerprint
        }) {
            return self.upsert_parsed_verified(path, language, revision, source, parsed);
        }
        if self.snapshots.len() >= self.limits.max_workspace_files
            && !self.snapshots.contains_key(path)
        {
            return Err(RelationshipError::FileLimit);
        }
        let old_matches = before.is_some_and(|(old_source, _)| {
            self.snapshots.get(path).is_some_and(|cached| {
                if cached.language != language {
                    return false;
                }
                match before_identity {
                    Some(identity) => cached.source_identity == identity,
                    None => cached.source_identity == SourceIdentity::from_source(old_source),
                }
            })
        });
        if let (Some((old_source, old_parsed)), Some(_cached)) = (before, self.snapshots.get(path))
            && old_matches
            && let Some(update) = super::incremental::try_upsert(
                self,
                path,
                language,
                revision,
                old_source,
                old_parsed,
                text,
                parsed,
                new_fingerprint,
                source.identity(),
            )
        {
            return Ok(update);
        }
        self.upsert_parsed_verified(path, language, revision, source, parsed)
    }
}
