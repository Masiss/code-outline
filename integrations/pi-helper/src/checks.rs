//! Bounded on-demand live checks for scale-mode compact relationship indexes.
//! Full snapshots are reconstructed only for the edited file and bounded
//! resolved import targets, so retained memory stays unchanged.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs;
use std::path::Path;
use std::sync::Arc;

use code_outline::application::{
    ApplicationRuntime, CheckLimits, CheckReport, CheckTarget, RelationshipIndex,
    RelationshipLimits, RelationshipSnapshot, SourceBackedWorkspaceIndex, VerifiedSource,
    check_file, detect_language, relationship_snapshot,
};
use code_outline::{Language, ParseResult, parse_outline};

use crate::workspace::DocumentState;

const MAX_SCALE_CHECK_FILES: usize = 9;
const MAX_SCALE_TARGETS: usize = 8;
const MAX_SCALE_CHECK_BYTES: usize = 2 * 1024 * 1024;
const MAX_CACHED_SNAPSHOTS: usize = 16;
const MAX_CACHED_SNAPSHOT_BYTES: usize = 4 * 1024 * 1024;

struct ScaleSnapshots<'a> {
    root: &'a Path,
    documents: &'a BTreeMap<String, DocumentState>,
    runtime: &'a ApplicationRuntime,
    workspace: &'a mut SourceBackedWorkspaceIndex,
    cache: BTreeMap<String, Arc<RelationshipSnapshot>>,
    cached_bytes: usize,
}

impl ScaleSnapshots<'_> {
    fn snapshot_from_source(
        source: &str,
        language: Language,
        parsed: Option<Arc<ParseResult>>,
    ) -> Option<RelationshipSnapshot> {
        if source.len() > MAX_SCALE_CHECK_BYTES {
            return None;
        }
        let parsed = match parsed {
            Some(parsed) => parsed,
            None => Arc::new(parse_outline(source, language).ok()?),
        };
        Some(relationship_snapshot(
            source,
            language,
            &parsed,
            RelationshipLimits {
                max_source_bytes: MAX_SCALE_CHECK_BYTES,
                ..RelationshipLimits::default()
            },
        ))
    }

    fn get(&mut self, path: &str, language: Language) -> Option<Arc<RelationshipSnapshot>> {
        if let Some(snapshot) = self.cache.get(path) {
            return Some(Arc::clone(snapshot));
        }
        let (source, parsed) = if let Some(document) = self.documents.get(path) {
            let parsed = self
                .runtime
                .cached_outline_artifact(document.id, document.revision)
                .ok()
                .flatten();
            (document.source.clone(), parsed)
        } else {
            let source_text = fs::read_to_string(self.root.join(path)).ok()?;
            if source_text.len() > MAX_SCALE_CHECK_BYTES {
                return None;
            }
            let source: Arc<str> = Arc::from(source_text);
            let verified = VerifiedSource::new(&source);
            let mut parsed = self.workspace.cached_parsed_verified(path, verified);
            if parsed.is_none() {
                let generated = Arc::new(parse_outline(&source, language).ok()?);
                let _ = self.workspace.seed_parsed_verified(
                    path,
                    language,
                    verified,
                    Arc::clone(&source),
                    Arc::clone(&generated),
                );
                parsed = Some(generated);
            }
            (source, parsed)
        };
        let snapshot = Arc::new(Self::snapshot_from_source(
            &source,
            language,
            parsed,
        )?);
        let bytes = snapshot.retained_bytes();
        if self.cache.len() < MAX_CACHED_SNAPSHOTS
            && self.cached_bytes.saturating_add(bytes) <= MAX_CACHED_SNAPSHOT_BYTES
        {
            self.cached_bytes = self.cached_bytes.saturating_add(bytes);
            self.cache.insert(path.to_owned(), Arc::clone(&snapshot));
        }
        Some(snapshot)
    }
}

fn enqueue_specifiers(
    snapshot: &RelationshipSnapshot,
    consumer_path: &str,
    language: Language,
    index: &RelationshipIndex,
    target_paths: &mut BTreeMap<String, Language>,
    queue: &mut VecDeque<(String, Language)>,
    truncated: &mut bool,
) {
    if *truncated {
        return;
    }
    let specifiers = snapshot
        .imports
        .iter()
        .map(|import| import.specifier.as_str())
        .chain(
            snapshot
                .exports
                .iter()
                .filter_map(|export| export.specifier.as_deref()),
        );
    for specifier in specifiers {
        for (candidate, candidate_language) in
            index.resolve_import_targets(consumer_path, language, specifier)
        {
            if candidate == consumer_path || target_paths.contains_key(&candidate) {
                continue;
            }
            if target_paths.len() >= MAX_SCALE_TARGETS {
                *truncated = true;
                return;
            }
            target_paths.insert(candidate.clone(), candidate_language);
            queue.push_back((candidate, candidate_language));
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn scale_checks(
    root: &Path,
    documents: &BTreeMap<String, DocumentState>,
    runtime: &ApplicationRuntime,
    workspace: &mut SourceBackedWorkspaceIndex,
    index: &RelationshipIndex,
    primary: &str,
    affected_paths: &[String],
    limits: CheckLimits,
) -> Vec<CheckReport> {
    let mut check_paths = Vec::new();
    check_paths.push(primary.to_owned());
    for affected in affected_paths {
        if check_paths.len() >= MAX_SCALE_CHECK_FILES {
            break;
        }
        if affected != primary && !check_paths.iter().any(|path| path == affected) {
            check_paths.push(affected.clone());
        }
    }
    let mut snapshots = ScaleSnapshots {
        root,
        documents,
        runtime,
        workspace,
        cache: BTreeMap::new(),
        cached_bytes: 0,
    };
    let mut reports = Vec::new();
    for check_path in check_paths {
        let Some(language) = index
            .language(&check_path)
            .or_else(|| detect_language(&check_path).ok())
        else {
            continue;
        };
        let Some(snapshot) = snapshots.get(&check_path, language) else {
            reports.push(CheckReport {
                path: check_path,
                findings: Vec::new(),
                truncated: false,
                coverage_uncertain: true,
                cancelled: false,
            });
            continue;
        };
        let mut target_paths: BTreeMap<String, Language> = BTreeMap::new();
        let mut queue = VecDeque::new();
        let mut target_truncated = false;
        enqueue_specifiers(
            &snapshot,
            &check_path,
            language,
            index,
            &mut target_paths,
            &mut queue,
            &mut target_truncated,
        );
        let mut processed = BTreeSet::new();
        let mut target_snapshots: Vec<(String, Language, Arc<RelationshipSnapshot>)> = Vec::new();
        let mut skipped = false;
        while let Some((target_path, target_language)) = queue.pop_front() {
            if !processed.insert(target_path.clone()) {
                continue;
            }
            let Some(target_snapshot) = snapshots.get(&target_path, target_language) else {
                skipped = true;
                continue;
            };
            enqueue_specifiers(
                &target_snapshot,
                &target_path,
                target_language,
                index,
                &mut target_paths,
                &mut queue,
                &mut target_truncated,
            );
            target_snapshots.push((target_path, target_language, target_snapshot));
        }
        let skipped = skipped || target_truncated;
        let targets: Vec<CheckTarget<'_>> = target_snapshots
            .iter()
            .map(|(path, language, snapshot)| CheckTarget {
                path: path.as_str(),
                language: *language,
                snapshot: snapshot.as_ref(),
            })
            .collect();
        let mut report = check_file(&check_path, language, &snapshot, &targets, limits);
        if skipped {
            report.coverage_uncertain = true;
        }
        reports.push(report);
    }
    reports
}
