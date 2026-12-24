//! Bounded on-demand live checks for scale-mode compact relationship indexes.
//! Full snapshots are reconstructed only for the edited file and bounded
//! resolved import targets, so retained memory stays unchanged.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::Arc;

use code_outline::application::{
    CheckLimits, CheckReport, CheckTarget, RelationshipIndex, RelationshipLimits,
    RelationshipSnapshot, check_file, detect_language, import_resolves_to, relationship_snapshot,
};
use code_outline::{Language, ParseResult, parse_outline};

use crate::workspace::DocumentState;

const MAX_SCALE_CHECK_FILES: usize = 9;
const MAX_SCALE_TARGETS: usize = 8;
const MAX_SCALE_CHECK_BYTES: usize = 2 * 1024 * 1024;

fn compatible_languages(left: Language, right: Language) -> bool {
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

fn collect_target_paths(
    snapshot: &RelationshipSnapshot,
    check_path: &str,
    language: Language,
    index: &RelationshipIndex,
    target_paths: &mut BTreeMap<String, Language>,
    truncated: &mut bool,
) {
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
        for (candidate_path, candidate_language) in index.paths() {
            if candidate_path == check_path
                || !compatible_languages(language, candidate_language)
                || target_paths.contains_key(candidate_path)
            {
                continue;
            }
            if import_resolves_to(check_path, specifier, language, candidate_path) {
                if target_paths.len() >= MAX_SCALE_TARGETS {
                    *truncated = true;
                    return;
                }
                target_paths.insert(candidate_path.to_owned(), candidate_language);
            }
        }
    }
}

pub(super) fn scale_checks(
    root: &Path,
    documents: &BTreeMap<String, DocumentState>,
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
    let mut reports = Vec::new();
    for check_path in check_paths {
        let Some(language) = index
            .language(&check_path)
            .or_else(|| detect_language(&check_path).ok())
        else {
            continue;
        };
        let (source, parsed) = if let Some(document) = documents.get(&check_path) {
            (document.source.to_string(), document.parsed.clone())
        } else {
            let Ok(source) = fs::read_to_string(root.join(&check_path)) else {
                continue;
            };
            (source, None)
        };
        let Some(snapshot) = snapshot_from_source(&source, language, parsed) else {
            reports.push(CheckReport {
                path: check_path,
                findings: Vec::new(),
                truncated: false,
                coverage_uncertain: true,
            });
            continue;
        };
        let mut target_paths: BTreeMap<String, Language> = BTreeMap::new();
        let mut target_truncated = false;
        collect_target_paths(
            &snapshot,
            &check_path,
            language,
            index,
            &mut target_paths,
            &mut target_truncated,
        );
        let mut target_snapshots: Vec<(String, Language, RelationshipSnapshot)> = Vec::new();
        let mut processed: BTreeSet<String> = BTreeSet::new();
        let mut skipped = false;
        loop {
            let next = target_paths
                .iter()
                .find(|(path, _)| !processed.contains(*path))
                .map(|(path, target_language)| (path.clone(), *target_language));
            let Some((target_path, target_language)) = next else {
                break;
            };
            processed.insert(target_path.clone());
            let target_source = if let Some(document) = documents.get(&target_path) {
                Some(document.source.to_string())
            } else {
                fs::read_to_string(root.join(&target_path)).ok()
            };
            let Some(target_source) = target_source else {
                skipped = true;
                continue;
            };
            let Some(target_snapshot) =
                snapshot_from_source(&target_source, target_language, None)
            else {
                skipped = true;
                continue;
            };
            collect_target_paths(
                &target_snapshot,
                &target_path,
                target_language,
                index,
                &mut target_paths,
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
                snapshot,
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
