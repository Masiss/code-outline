//! Replacement of an open document with a fresh source/session.

use super::*;

impl ApplicationRuntime {
    /// Replace the current source with a fresh parser session/outline.
    pub fn replace(
        &mut self,
        id: DocumentId,
        expected: DocumentRevision,
        source: impl Into<String>,
    ) -> Result<ApplicationSnapshot, ApplicationError> {
        let entry = self.entry(id)?;
        self.check_revision(id, expected, entry.revision)?;
        let revision = next_revision(id, entry.revision)?;
        let observed_revision = next_observed_revision(id, entry.observed_revision)?;
        let source = source.into();
        let old_len = entry.source().len();
        let requested_total = self
            .live_source_bytes
            .saturating_sub(old_len)
            .saturating_add(source.len());
        self.check_source_limits(source.len(), requested_total.saturating_sub(source.len()))?;
        if requested_total > self.limits.max_total_source_bytes {
            return Err(ApplicationError::TotalSourceByteLimit {
                requested: requested_total,
                limit: self.limits.max_total_source_bytes,
            });
        }
        let source = Arc::from(source.into_boxed_str());
        let backend = open_backend(
            entry.language,
            source,
            self.limits,
            None,
            self.retain_trees,
            false,
            None,
        )?;
        let new_len = backend_source_len(&backend);
        let declaration_facts = matches!(backend, Backend::Core(_));
        let entry = self.documents.get_mut(&id).expect("entry checked above");
        entry.backend = backend;
        entry.declaration_facts = declaration_facts;
        entry.revision = revision;
        entry.observed_revision = observed_revision;
        entry.observed_source_bytes = u32::try_from(new_len).unwrap_or(u32::MAX);
        entry.observed_is_current = true;
        *entry.outline_cache.borrow_mut() = None;
        self.live_source_bytes = self.live_source_bytes - old_len + new_len;
        self.snapshot(id)
    }
}
