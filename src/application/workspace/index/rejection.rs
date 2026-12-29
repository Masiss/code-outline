//! Rejection bookkeeping for the workspace declaration index.

use super::*;

impl WorkspaceIndex {
    pub(super) fn install_rejected(
        &mut self,
        path: WorkspacePath,
        id: u64,
        language: Language,
        revision: FileRevision,
        workspace_revision: WorkspaceRevision,
        reason: IndexRejection,
    ) -> Result<(), WorkspaceError> {
        let projected = self.projected_retained_bytes(&path, None, "");
        let previous_symbols = self.files.get(&path).map_or(0, |entry| entry.symbols.len());
        let was_rejected = self
            .files
            .get(&path)
            .is_some_and(|entry| matches!(entry.state, FileState::Rejected(_)));
        let previous_uncertain = self.files.get(&path).is_some_and(|entry| {
            matches!(entry.state, FileState::Indexed) && entry.coverage_uncertain
        });
        self.remove_name_refs(&path);
        let entry = FileEntry {
            id,
            language,
            revision,
            source_identity: 0,
            symbols: Symbols::empty(),
            name_arena: Box::from(""),
            state: FileState::Rejected(reason),
            coverage_uncertain: false,
        };
        self.files.insert(path, entry);
        if !was_rejected {
            self.rejected_files = self.rejected_files.saturating_add(1);
        }
        self.retained_bytes = projected;
        self.declarations = self.declarations.saturating_sub(previous_symbols);
        self.uncertain_files = self
            .uncertain_files
            .saturating_sub(usize::from(previous_uncertain));
        self.revision = workspace_revision;
        Ok(())
    }
}
