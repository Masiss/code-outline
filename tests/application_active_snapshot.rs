#![cfg(feature = "application")]

use code_outline::application::{
    RelationshipChangeKind, RelationshipIndex, RelationshipLimits, RelationshipUpdateContext,
    RelationshipWorkspace,
};
use code_outline::{Language, parse_outline};

fn apply_edit(source: &str, needle: &str, replacement: &str) -> String {
    let start = source.find(needle).expect("needle present");
    assert!(replacement.is_empty() || needle.len() == replacement.len());
    let mut next = source.to_owned();
    next.replace_range(start..start + needle.len(), replacement);
    next
}

fn run_sequence(
    path: &str,
    language: Language,
    initial: &str,
    edits: &[(&str, &str)],
    names: &[&str],
) {
    let limits = RelationshipLimits {
        max_workspace_files: 8,
        max_retained_bytes: 8 * 1024 * 1024,
        ..RelationshipLimits::default()
    };
    let mut source = initial.to_owned();
    let mut parsed = parse_outline(&source, language).unwrap();
    let mut compact = RelationshipIndex::new(limits);
    let mut full = RelationshipWorkspace::new(limits);
    compact
        .upsert_active_parsed(
            path,
            language,
            1,
            &source,
            &parsed,
            RelationshipUpdateContext {
                before: None,
                source_provider: &|_| None,
            },
        )
        .unwrap();
    full.upsert_parsed(path, language, 1, &source, &parsed)
        .unwrap();
    for (step, (needle, replacement)) in edits.iter().enumerate() {
        let next = apply_edit(&source, needle, replacement);
        let next_parsed = parse_outline(&next, language).unwrap();
        let revision = step as u64 + 2;
        let compact_update = compact
            .upsert_active_parsed(
                path,
                language,
                revision,
                &next,
                &next_parsed,
                RelationshipUpdateContext {
                    before: Some((&source, &parsed)),
                    source_provider: &|_| None,
                },
            )
            .unwrap();
        let full_update = full
            .upsert_parsed(path, language, revision, &next, &next_parsed)
            .unwrap();
        assert_eq!(
            compact_update.delta, full_update.delta,
            "delta mismatch at {language:?} step {step} {needle:?}->{replacement:?}"
        );
        assert_eq!(compact_update.changed, full_update.changed);
        assert_eq!(compact_update.recomputed, full_update.recomputed);
        if step == 0 {
            assert!(compact_update.delta.changes.iter().any(|change| {
                change.kind == RelationshipChangeKind::Renamed && change.name == "alpha"
            }));
        }
        let mut fresh = RelationshipIndex::new(limits);
        fresh
            .index_snapshot_parsed(path, language, revision, &next, &next_parsed)
            .unwrap();
        for name in names {
            assert_eq!(
                compact.files_using_name(name, 8),
                fresh.files_using_name(name, 8),
                "membership mismatch for {name:?} at {language:?} step {step}"
            );
        }
        assert_eq!(compact.file_count(), fresh.file_count());
        assert_eq!(compact.name_count(), fresh.name_count());
        source = next;
        parsed = next_parsed;
    }
}

#[test]
fn compact_active_snapshot_matches_full_snapshot_for_javascript_edit_sequence() {
    let initial = "export function alpha(value) { return value + 1; }\nexport const result = alpha(1) + shared;\n";
    run_sequence(
        "src/a.js",
        Language::JavaScript,
        initial,
        &[
            ("alpha", "omega"),
            ("alpha", "gamma"),
            ("omega", "delta"),
            ("+ 1", "+ 2"),
            ("export const result = gamma(1) + shared;\n", ""),
        ],
        &[
            "alpha", "omega", "gamma", "delta", "value", "result", "shared",
        ],
    );
}

#[test]
fn compact_active_snapshot_matches_full_snapshot_for_python_edit_sequence() {
    let initial = "def alpha(value):\n    return value + 1\nresult = alpha(1)\nhelper = shared\n";
    run_sequence(
        "src/a.py",
        Language::Python,
        initial,
        &[
            ("alpha", "omega"),
            ("alpha", "gamma"),
            ("omega", "delta"),
            ("+ 1", "+ 2"),
            ("result = gamma(1)\n", ""),
        ],
        &[
            "alpha", "omega", "gamma", "delta", "value", "result", "helper", "shared",
        ],
    );
}
