use super::{RelationshipError, RelationshipWorkspace};

impl RelationshipWorkspace {
    pub fn checks(
        &self,
        path: &str,
        limits: super::super::super::checks::CheckLimits,
    ) -> Result<super::super::super::checks::CheckReport, RelationshipError> {
        let cached = self
            .snapshots
            .get(path)
            .ok_or(RelationshipError::InvalidPath)?;
        let target_paths =
            self.knowledge
                .scoped_target_paths(path, &cached.snapshot, &self.snapshots);
        let targets: Vec<super::super::super::checks::CheckTarget<'_>> = target_paths
            .iter()
            .filter_map(|other| {
                let cached = self.snapshots.get(other)?;
                Some(super::super::super::checks::CheckTarget {
                    path: other.as_str(),
                    language: cached.language,
                    snapshot: &cached.snapshot,
                })
            })
            .collect();
        Ok(super::super::super::checks::check_file_with_exports(
            path,
            cached.language,
            &cached.snapshot,
            &targets,
            limits,
            &self.knowledge.exports,
        ))
    }

    /// Incremental check evaluation reusing a report while the own-file and
    /// dependency-scope content signatures remain unchanged.
    pub fn checks_cached(
        &mut self,
        path: &str,
        limits: super::super::super::checks::CheckLimits,
    ) -> Result<super::super::super::checks::CheckReport, RelationshipError> {
        let (language, target_paths, signature) = {
            let cached = self
                .snapshots
                .get(path)
                .ok_or(RelationshipError::InvalidPath)?;
            let target_paths =
                self.knowledge
                    .scoped_target_paths(path, &cached.snapshot, &self.snapshots);
            let signature = self.knowledge.check_signature(
                path,
                cached.language,
                &cached.snapshot,
                &target_paths,
                &self.snapshots,
                limits,
            );
            (cached.language, target_paths, signature)
        };
        if let Some(report) = self.knowledge.cached_report(path, signature) {
            return Ok(report);
        }
        let report = {
            let cached = self
                .snapshots
                .get(path)
                .ok_or(RelationshipError::InvalidPath)?;
            let targets: Vec<super::super::super::checks::CheckTarget<'_>> = target_paths
                .iter()
                .filter_map(|other| {
                    let target = self.snapshots.get(other)?;
                    Some(super::super::super::checks::CheckTarget {
                        path: other.as_str(),
                        language: target.language,
                        snapshot: &target.snapshot,
                    })
                })
                .collect();
            super::super::super::checks::check_file_with_exports(
                path,
                language,
                &cached.snapshot,
                &targets,
                limits,
                &self.knowledge.exports,
            )
        };
        self.knowledge.store_report(path, signature, report.clone());
        Ok(report)
    }

    #[must_use]
    pub fn cached_check_count(&self) -> usize {
        self.knowledge.cached_check_count()
    }

    #[must_use]
    pub fn check_cache_hits(&self) -> u64 {
        self.knowledge.cache_hits()
    }

    #[must_use]
    pub fn check_cache_misses(&self) -> u64 {
        self.knowledge.cache_misses()
    }

    /// Sorted workspace files whose imports/exports currently resolve to
    /// `path` (reverse dependency set) for incremental rechecking/invalidation.
    #[must_use]
    pub fn dependent_paths(&self, path: &str) -> Vec<String> {
        self.knowledge.dependent_paths(path, &self.snapshots)
    }
}
