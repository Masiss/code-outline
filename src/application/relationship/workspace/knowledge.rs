//! Incremental workspace knowledge: path-key lookup, bounded resolution scope
//! and content-addressed check report reuse over bounded snapshots.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::application::checks::{CheckLimits, CheckReport, WorkspaceExports};
use crate::language::Language;

use super::super::path_index::{
    exact_relative_candidates, has_exact_relative_resolution, languages_compatible,
    path_index_keys, specifier_lookup_keys,
};
use super::super::resolution::typed_receiver_type_name;
use super::super::resolve::import_resolves_to;
use super::super::resolve::parent_dir;
use super::super::types::{RelationshipEvidence, RelationshipSnapshot};
use super::Cached;

const MAX_CACHED_CHECKS: usize = 64;

struct CachedCheck {
    signature: u64,
    report: CheckReport,
}

struct FileIndexes {
    usage_names: Vec<String>,
    import_keys: Vec<String>,
}

#[derive(Default)]
pub(super) struct WorkspaceKnowledge {
    path_keys: BTreeMap<String, BTreeSet<String>>,
    usage_names: BTreeMap<String, BTreeSet<String>>,
    import_keys: BTreeMap<String, BTreeSet<String>>,
    file_indexes: BTreeMap<String, FileIndexes>,
    /// Observable cross-file interface fingerprint per cached file; body-only
    /// edits that preserve this fingerprint reuse dependent check reports.
    interface_fingerprints: BTreeMap<String, u64>,
    pub(super) exports: WorkspaceExports,
    check_cache: BTreeMap<String, CachedCheck>,
    cache_hits: u64,
    cache_misses: u64,
}

impl WorkspaceKnowledge {
    fn add_usage_and_import_indexes(
        &mut self,
        path: &str,
        language: Language,
        snapshot: &RelationshipSnapshot,
    ) {
        let mut usage_names = BTreeSet::new();
        for usage in &snapshot.usages {
            if Self::usage_is_cross_file_candidate(snapshot, usage) {
                usage_names.insert(usage.name.clone());
            }
        }
        let mut import_keys = BTreeSet::new();
        for specifier in snapshot
            .imports
            .iter()
            .map(|import| import.specifier.as_str())
            .chain(
                snapshot
                    .exports
                    .iter()
                    .filter_map(|export| export.specifier.as_deref()),
            )
        {
            for key in specifier_lookup_keys(path, specifier, language) {
                import_keys.insert(key);
            }
        }
        let usage_names: Vec<String> = usage_names.into_iter().collect();
        let import_keys: Vec<String> = import_keys.into_iter().collect();
        for name in &usage_names {
            self.usage_names
                .entry(name.clone())
                .or_default()
                .insert(path.to_owned());
        }
        for key in &import_keys {
            self.import_keys
                .entry(key.clone())
                .or_default()
                .insert(path.to_owned());
        }
        self.file_indexes.insert(
            path.to_owned(),
            FileIndexes {
                usage_names,
                import_keys,
            },
        );
    }

    fn remove_usage_and_import_indexes(&mut self, path: &str) {
        let Some(file) = self.file_indexes.remove(path) else {
            return;
        };
        for name in file.usage_names {
            if let Some(paths) = self.usage_names.get_mut(&name) {
                paths.remove(path);
                if paths.is_empty() {
                    self.usage_names.remove(&name);
                }
            }
        }
        for key in file.import_keys {
            if let Some(paths) = self.import_keys.get_mut(&key) {
                paths.remove(path);
                if paths.is_empty() {
                    self.import_keys.remove(&key);
                }
            }
        }
    }

    pub(super) fn replace_file(
        &mut self,
        path: &str,
        language: Language,
        snapshot: &RelationshipSnapshot,
    ) {
        for key in path_index_keys(path) {
            self.path_keys
                .entry(key)
                .or_default()
                .insert(path.to_owned());
        }
        self.remove_usage_and_import_indexes(path);
        self.add_usage_and_import_indexes(path, language, snapshot);
        self.refresh_exports(path, snapshot);
    }

    fn usage_is_cross_file_candidate(
        snapshot: &RelationshipSnapshot,
        usage: &super::super::types::RelationshipUsage,
    ) -> bool {
        if usage.target.is_some()
            || matches!(
                usage.evidence,
                RelationshipEvidence::SyntaxFact
                    | RelationshipEvidence::QualifiedCandidate
                    | RelationshipEvidence::LocalBinding
            )
        {
            return false;
        }
        if usage.form.is_qualified() && usage.evidence != RelationshipEvidence::ImportedCandidate {
            return usage.evidence == RelationshipEvidence::Unresolved
                && typed_receiver_type_name(snapshot, usage).is_some();
        }
        true
    }

    pub(super) fn refresh_file_names(
        &mut self,
        path: &str,
        snapshot: &RelationshipSnapshot,
        changed_names: &[&str],
    ) {
        if changed_names.is_empty() {
            return;
        }
        let mut wanted: BTreeSet<&str> = BTreeSet::new();
        for name in changed_names {
            wanted.insert(*name);
        }
        let mut eligible: BTreeSet<&str> = BTreeSet::new();
        for usage in &snapshot.usages {
            if wanted.contains(usage.name.as_str())
                && Self::usage_is_cross_file_candidate(snapshot, usage)
            {
                eligible.insert(usage.name.as_str());
            }
        }
        let Some(file) = self.file_indexes.get_mut(path) else {
            return;
        };
        for name in wanted {
            let now = eligible.contains(name);
            let position = file
                .usage_names
                .binary_search_by(|item| item.as_str().cmp(name));
            match (position, now) {
                (Ok(index), false) => {
                    file.usage_names.remove(index);
                    if let Some(paths) = self.usage_names.get_mut(name) {
                        paths.remove(path);
                        if paths.is_empty() {
                            self.usage_names.remove(name);
                        }
                    }
                }
                (Err(index), true) => {
                    file.usage_names.insert(index, name.to_owned());
                    self.usage_names
                        .entry(name.to_owned())
                        .or_default()
                        .insert(path.to_owned());
                }
                _ => {}
            }
        }
        self.refresh_exports(path, snapshot);
    }

    pub(super) fn refresh_exports(&mut self, path: &str, snapshot: &RelationshipSnapshot) {
        self.exports.replace(path, snapshot);
        self.interface_fingerprints.insert(
            path.to_owned(),
            super::super::summary::interface_fingerprint(snapshot),
        );
    }

    pub(super) fn dependent_paths(
        &self,
        path: &str,
        snapshots: &BTreeMap<String, Cached>,
    ) -> Vec<String> {
        let Some(target) = snapshots.get(path) else {
            return Vec::new();
        };
        let mut candidates = BTreeSet::new();
        for key in path_index_keys(path) {
            if let Some(paths) = self.import_keys.get(&key) {
                candidates.extend(paths.iter().cloned());
            }
        }
        candidates.remove(path);
        candidates
            .into_iter()
            .filter(|candidate| {
                let Some(cached) = snapshots.get(candidate) else {
                    return false;
                };
                if !languages_compatible(cached.language, target.language) {
                    return false;
                }
                cached
                    .snapshot
                    .imports
                    .iter()
                    .map(|import| import.specifier.as_str())
                    .chain(
                        cached
                            .snapshot
                            .exports
                            .iter()
                            .filter_map(|export| export.specifier.as_deref()),
                    )
                    .any(|specifier| {
                        import_resolves_to(candidate, specifier, cached.language, path)
                    })
            })
            .collect()
    }

    pub(super) fn cross_file_candidates(&self, path: &str, names: &[(&str, bool)]) -> Vec<String> {
        let mut candidates = BTreeSet::new();
        for (name, _) in names {
            if let Some(paths) = self.usage_names.get(*name) {
                candidates.extend(paths.iter().cloned());
            }
        }
        for key in path_index_keys(path) {
            if let Some(paths) = self.import_keys.get(&key) {
                candidates.extend(paths.iter().cloned());
            }
        }
        candidates.remove(path);
        candidates.into_iter().collect()
    }

    pub(super) fn remove_path(&mut self, path: &str) {
        for key in path_index_keys(path) {
            if let Some(paths) = self.path_keys.get_mut(&key) {
                paths.remove(path);
                if paths.is_empty() {
                    self.path_keys.remove(&key);
                }
            }
        }
        self.remove_usage_and_import_indexes(path);
        self.exports.remove(path);
        self.interface_fingerprints.remove(path);
        self.check_cache.remove(path);
    }

    pub(super) fn clear(&mut self) {
        self.path_keys.clear();
        self.usage_names.clear();
        self.import_keys.clear();
        self.file_indexes.clear();
        self.interface_fingerprints.clear();
        self.exports.clear();
        self.check_cache.clear();
    }

    fn match_candidate(
        &self,
        consumer_path: &str,
        language: Language,
        specifier: &str,
        candidate: &str,
        snapshots: &BTreeMap<String, Cached>,
    ) -> Option<String> {
        if candidate == consumer_path {
            return None;
        }
        let cached = snapshots.get(candidate)?;
        if !languages_compatible(language, cached.language)
            || !import_resolves_to(consumer_path, specifier, language, candidate)
        {
            return None;
        }
        Some(candidate.to_owned())
    }

    fn resolve_import_paths(
        &self,
        consumer_path: &str,
        language: Language,
        specifier: &str,
        snapshots: &BTreeMap<String, Cached>,
    ) -> Vec<String> {
        if has_exact_relative_resolution(specifier, language)
            && let Some(candidates) = exact_relative_candidates(consumer_path, specifier, language)
        {
            return candidates
                .iter()
                .filter_map(|candidate| {
                    self.match_candidate(consumer_path, language, specifier, candidate, snapshots)
                })
                .collect();
        }
        let mut paths = BTreeSet::new();
        for key in specifier_lookup_keys(consumer_path, specifier, language) {
            let Some(candidates) = self.path_keys.get(&key) else {
                continue;
            };
            for candidate in candidates {
                if let Some(matched) =
                    self.match_candidate(consumer_path, language, specifier, candidate, snapshots)
                {
                    paths.insert(matched);
                }
            }
        }
        paths.into_iter().collect()
    }

    fn enqueue_specifiers(
        &self,
        queue: &mut VecDeque<String>,
        consumer_path: &str,
        language: Language,
        snapshot: &crate::application::relationship::RelationshipSnapshot,
        snapshots: &BTreeMap<String, Cached>,
    ) {
        for import in &snapshot.imports {
            for target in
                self.resolve_import_paths(consumer_path, language, &import.specifier, snapshots)
            {
                queue.push_back(target);
            }
        }
        for export in &snapshot.exports {
            if let Some(specifier) = export.specifier.as_deref() {
                for target in
                    self.resolve_import_paths(consumer_path, language, specifier, snapshots)
                {
                    queue.push_back(target);
                }
            }
        }
    }

    /// Bounded target scope for checking `path`: its transitive import/export
    /// dependency closure plus same-directory peers used by missing-import
    /// discovery. Avoids handing every workspace snapshot to resolution.
    pub(super) fn scoped_target_paths(
        &self,
        path: &str,
        snapshot: &crate::application::relationship::RelationshipSnapshot,
        snapshots: &BTreeMap<String, Cached>,
    ) -> Vec<String> {
        let Some(own) = snapshots.get(path) else {
            return Vec::new();
        };
        let mut included = BTreeSet::new();
        let mut queue = VecDeque::new();
        self.enqueue_specifiers(&mut queue, path, own.language, snapshot, snapshots);
        while let Some(target) = queue.pop_front() {
            if target == path || !included.insert(target.clone()) {
                continue;
            }
            if let Some(cached) = snapshots.get(&target) {
                self.enqueue_specifiers(
                    &mut queue,
                    &target,
                    cached.language,
                    &cached.snapshot,
                    snapshots,
                );
            }
        }
        if matches!(
            own.language,
            Language::Java | Language::CSharp | Language::Go
        ) {
            let directory = parent_dir(path);
            for (other, cached) in snapshots {
                if other != path
                    && cached.language == own.language
                    && parent_dir(other) == directory
                {
                    included.insert(other.clone());
                }
            }
        }
        included.remove(path);
        included.into_iter().collect()
    }

    pub(super) fn cached_report(&mut self, path: &str, signature: u64) -> Option<CheckReport> {
        let report = self
            .check_cache
            .get(path)
            .filter(|cached| cached.signature == signature)
            .map(|cached| cached.report.clone());
        if report.is_some() {
            self.cache_hits = self.cache_hits.saturating_add(1);
        } else {
            self.cache_misses = self.cache_misses.saturating_add(1);
        }
        report
    }

    #[must_use]
    pub(super) fn cache_hits(&self) -> u64 {
        self.cache_hits
    }

    #[must_use]
    pub(super) fn cache_misses(&self) -> u64 {
        self.cache_misses
    }

    pub(super) fn store_report(&mut self, path: &str, signature: u64, report: CheckReport) {
        if !self.check_cache.contains_key(path) && self.check_cache.len() >= MAX_CACHED_CHECKS {
            let oldest = self.check_cache.keys().next().cloned();
            if let Some(oldest) = oldest {
                self.check_cache.remove(&oldest);
            }
        }
        self.check_cache
            .insert(path.to_owned(), CachedCheck { signature, report });
    }

    #[must_use]
    pub(super) fn cached_check_count(&self) -> usize {
        self.check_cache.len()
    }

    #[must_use]
    pub(super) fn check_signature(
        &self,
        path: &str,
        language: Language,
        snapshot: &crate::application::relationship::RelationshipSnapshot,
        target_paths: &[String],
        snapshots: &BTreeMap<String, Cached>,
        limits: CheckLimits,
    ) -> u64 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        mix_bytes(&mut hash, path.as_bytes());
        mix_u64(&mut hash, limits.max_findings as u64);
        mix_u64(&mut hash, self.exports.directory_fingerprint(path));
        mix_snapshot(&mut hash, language, snapshot);
        for target_path in target_paths {
            let Some(target) = snapshots.get(target_path) else {
                continue;
            };
            mix_bytes(&mut hash, target_path.as_bytes());
            // Use the cached observable interface fingerprint so body/usage-only
            // edits in a dependency reuse dependent reports while every fact a
            // cross-file consumer can observe still invalidates the signature.
            if let Some(fingerprint) = self.interface_fingerprints.get(target_path) {
                mix_u64(&mut hash, 1);
                mix_u64(&mut hash, *fingerprint);
                mix_u64(&mut hash, target.language as u64);
            } else {
                mix_u64(&mut hash, 0);
                mix_snapshot(&mut hash, target.language, &target.snapshot);
            }
        }
        hash
    }
}

fn mix_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    *hash ^= 0xff;
    *hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
}

fn mix_u64(hash: &mut u64, value: u64) {
    mix_bytes(hash, &value.to_le_bytes());
}

fn mix_snapshot(
    hash: &mut u64,
    language: Language,
    snapshot: &crate::application::relationship::RelationshipSnapshot,
) {
    mix_bytes(hash, snapshot.language_id.as_bytes());
    mix_u64(hash, snapshot.source_bytes as u64);
    mix_u64(hash, snapshot.source_fingerprint);
    mix_bytes(hash, &[u8::from(snapshot.coverage.lexical_usages)]);
    mix_bytes(
        hash,
        &[u8::from(snapshot.coverage.declarations_truncated)
            | (u8::from(snapshot.coverage.usages_truncated) << 1)
            | (u8::from(snapshot.coverage.imports_truncated) << 2)
            | (u8::from(snapshot.coverage.exports_truncated) << 3)
            | (u8::from(snapshot.coverage.bindings_truncated) << 4)
            | (u8::from(snapshot.coverage.semantics_truncated) << 5)
            | (u8::from(snapshot.coverage.parse_uncertain) << 6)],
    );
    let _ = language;
    mix_u64(hash, snapshot.declarations.len() as u64);
    mix_u64(hash, snapshot.usages.len() as u64);
    mix_u64(hash, snapshot.imports.len() as u64);
    mix_u64(hash, snapshot.exports.len() as u64);
    mix_u64(hash, snapshot.bindings.len() as u64);
    mix_u64(hash, u64::from(snapshot.semantics.is_some()));
}
