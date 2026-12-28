//! Incremental relationship update apply/rollback and exported edit helpers.

use crate::application::relationship::extract;
use crate::application::relationship::types::*;
use crate::engine::source::Edit;
use crate::language::Language;
use crate::outline::ParseResult;

use super::super::{Cached, RelationshipWorkspace};
use super::helpers::{full_token, minimal_edit};
use super::patch_snapshot;

#[allow(clippy::too_many_arguments)]
pub(in crate::application::relationship) fn try_upsert(
    workspace: &mut RelationshipWorkspace,
    path: &str,
    language: Language,
    revision: u64,
    before_source: &str,
    before_parsed: &ParseResult,
    after_source: &str,
    after_parsed: &ParseResult,
    source_fingerprint: u64,
    source_identity: crate::application::source_identity::SourceIdentity,
) -> Option<RelationshipUpdate> {
    let cached = workspace.snapshots.get(path)?;
    if cached.language != language {
        return None;
    }
    if before_source.len() > workspace.limits.max_source_bytes
        || after_source.len() > workspace.limits.max_source_bytes
    {
        return None;
    }
    let edit = minimal_edit(before_source, after_source)?;
    let previous_revision = cached.revision;
    let previous_identity = cached.source_identity;
    let previous_bytes = cached.snapshot.retained_bytes();
    let cached = workspace
        .snapshots
        .remove(path)
        .expect("cached snapshot checked");
    let mut snapshot = cached.snapshot;
    let restore_old = |workspace: &mut RelationshipWorkspace| {
        let restored = extract::snapshot(before_source, language, before_parsed, workspace.limits);
        workspace.snapshots.insert(
            path.to_owned(),
            Cached {
                language,
                revision: previous_revision,
                source_identity: previous_identity,
                snapshot: restored,
            },
        );
    };
    let outcome = patch_snapshot(
        &mut snapshot,
        language,
        before_source,
        &edit,
        after_source,
        workspace.limits,
        false,
    );
    let Some((delta, recomputed, changed_names)) = outcome else {
        drop(snapshot);
        restore_old(workspace);
        return None;
    };
    let validation = if edit.start < edit.end
        && edit.end - edit.start == edit.replacement.len() as u32
        && !edit.replacement.contains('\n')
        && !before_source[edit.start as usize..edit.end as usize].contains('\n')
    {
        extract::declarations_match_parsed_after_token_edit(
            &snapshot,
            after_source,
            language,
            after_parsed,
            edit.start,
            edit.end,
        )
    } else {
        extract::declarations_match_parsed(&snapshot, after_source, language, after_parsed)
    };
    if !validation || snapshot.coverage.parse_uncertain != !after_parsed.diagnostics.is_empty() {
        drop(snapshot);
        restore_old(workspace);
        return None;
    }
    snapshot.source_fingerprint = source_fingerprint;
    let after_bytes = snapshot.retained_bytes();
    let projected = workspace
        .retained_bytes
        .saturating_sub(previous_bytes)
        .saturating_add(after_bytes);
    if projected > workspace.limits.max_retained_bytes {
        drop(snapshot);
        restore_old(workspace);
        return None;
    }
    let (cross_file_affected, cross_file_truncated) = super::super::impact::cross_file_affected(
        &workspace.knowledge,
        &workspace.snapshots,
        path,
        &snapshot,
        &delta,
        &[],
        workspace.limits,
    );
    let cached_other_files = workspace.snapshots.len();
    workspace.retained_bytes = projected;
    if !changed_names.is_empty() {
        workspace.knowledge.refresh_file_names(
            path,
            &snapshot,
            &changed_names.iter().map(String::as_str).collect::<Vec<_>>(),
        );
    }
    workspace.knowledge.refresh_exports(path, &snapshot);
    workspace.snapshots.insert(
        path.to_owned(),
        Cached {
            language,
            revision,
            source_identity,
            snapshot,
        },
    );
    Some(RelationshipUpdate {
        path: path.to_owned(),
        revision,
        changed: true,
        recomputed,
        delta,
        cross_file_affected,
        cross_file_truncated,
        cached_other_files,
    })
}

pub(in crate::application::relationship) fn minimal_edit_pub(
    before: &str,
    after: &str,
) -> Option<Edit> {
    minimal_edit(before, after)
}

pub(in crate::application::relationship) fn isolated_digits(
    source: &str,
    start: u32,
    end: u32,
) -> bool {
    let Some((token_start, token_end)) = full_token(source, start as usize, end as usize) else {
        return false;
    };
    if token_start >= token_end {
        return false;
    }
    let bytes = source.as_bytes();
    let quoted = |byte: Option<&u8>| matches!(byte, Some(b'"' | b'\'' | b'`'));
    if quoted(
        token_start
            .checked_sub(1)
            .and_then(|index| bytes.get(index)),
    ) || quoted(bytes.get(token_end))
    {
        return false;
    }
    bytes[token_start..token_end]
        .iter()
        .all(|byte| byte.is_ascii_digit() || *byte == b'.')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::relationship::{RelationshipLimits, RelationshipWorkspace};
    use crate::language::Language;
    use crate::outline::ParseResult;
    use crate::parse_outline;

    fn parsed(source: &str) -> ParseResult {
        parse_outline(source, Language::JavaScript).expect("outline")
    }

    #[test]
    fn incremental_patch_handles_multi_file_workspace_cross_file_impact() {
        let before = "function helper() { return 1; }\n";
        let after = "const added = 1;\nfunction helper() { return 1; }\n";
        let consumer = "function run() { return added(); }\n";
        let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
        workspace
            .upsert("src/lib.js", Language::JavaScript, 1, before)
            .unwrap();
        workspace
            .upsert("src/consumer.js", Language::JavaScript, 1, consumer)
            .unwrap();
        let before_parsed = parsed(before);
        let after_parsed = parsed(after);
        let update = try_upsert(
            &mut workspace,
            "src/lib.js",
            Language::JavaScript,
            2,
            before,
            &before_parsed,
            after,
            &after_parsed,
            fnv1a(after),
            crate::application::source_identity::SourceIdentity::from_source(after),
        )
        .expect("multi-file workspace must use certified incremental patch");
        assert_eq!(update.cached_other_files, 1);
        assert!(
            update
                .cross_file_affected
                .iter()
                .any(|usage| usage.path == "src/consumer.js"
                    && usage.name == "added"
                    && usage.change_kind == RelationshipChangeKind::Added),
            "{:?}",
            update.cross_file_affected
        );
        let mut fresh = RelationshipWorkspace::new(RelationshipLimits::default());
        fresh
            .upsert("src/lib.js", Language::JavaScript, 2, after)
            .unwrap();
        fresh
            .upsert("src/consumer.js", Language::JavaScript, 1, consumer)
            .unwrap();
        assert_eq!(
            workspace.snapshot("src/lib.js"),
            fresh.snapshot("src/lib.js")
        );
        assert_eq!(
            workspace.snapshot("src/consumer.js"),
            fresh.snapshot("src/consumer.js")
        );
    }

    #[test]
    fn partial_numeric_literal_edit_patches_without_full_rebuild() {
        let before = "function f() { return 26000; }\n";
        let after = "function f() { return 26001; }\n";
        let before_parsed = parsed(before);
        let after_parsed = parsed(after);
        let mut workspace = RelationshipWorkspace::new(RelationshipLimits::default());
        workspace
            .upsert("src/lib.js", Language::JavaScript, 1, before)
            .unwrap();
        let update = try_upsert(
            &mut workspace,
            "src/lib.js",
            Language::JavaScript,
            2,
            before,
            &before_parsed,
            after,
            &after_parsed,
            fnv1a(after),
            crate::application::source_identity::SourceIdentity::from_source(after),
        )
        .expect("partial numeric literal edit must use certified incremental patch");
        assert!(update.recomputed);
        let mut fresh = RelationshipWorkspace::new(RelationshipLimits::default());
        fresh
            .upsert("src/lib.js", Language::JavaScript, 2, after)
            .unwrap();
        assert_eq!(
            workspace.snapshot("src/lib.js"),
            fresh.snapshot("src/lib.js")
        );
        assert!(!isolated_digits("\"26000\"", 5, 6));
        assert!(!isolated_digits("name_26000", 8, 9));
        assert!(isolated_digits("return 26000;", 10, 11));
    }

    #[test]
    fn declaration_rename_certificate_requires_unqualified_dependency_closure() {
        let (language, before, after) = (
            Language::JavaScript,
            "export function alpha(x) { return x + 1; }\nconst v = alpha(1);\n",
            "export function gamma(x) { return x + 1; }\nconst v = gamma(1);\n",
        );
        // Two-token change is not a supported single rename shape.
        let before_parsed = parse_outline(before, language).unwrap();
        let edit = minimal_edit_pub(before, after).expect("minimal edit");
        let mut snapshot = extract::snapshot(
            before,
            language,
            &before_parsed,
            RelationshipLimits::default(),
        );
        let patched = patch_snapshot(
            &mut snapshot,
            language,
            before,
            &edit,
            after,
            RelationshipLimits::default(),
            false,
        );
        assert!(patched.is_none(), "multi-token edit must fall back");

        let declaration_before =
            "export function alpha(x) { return x + 1; }\nconst v = alpha(1);\n";
        let declaration_after = "export function gamma(x) { return x + 1; }\nconst v = alpha(1);\n";
        let before_parsed = parse_outline(declaration_before, language).unwrap();
        let after_parsed = parse_outline(declaration_after, language).unwrap();
        let edit = minimal_edit_pub(declaration_before, declaration_after).expect("minimal edit");
        let mut snapshot = extract::snapshot(
            declaration_before,
            language,
            &before_parsed,
            RelationshipLimits::default(),
        );
        let patched = patch_snapshot(
            &mut snapshot,
            language,
            declaration_before,
            &edit,
            declaration_after,
            RelationshipLimits::default(),
            false,
        )
        .expect("safe declaration rename patches");
        assert!(patched.1);
        let fresh = extract::snapshot(
            declaration_after,
            language,
            &after_parsed,
            RelationshipLimits::default(),
        );
        snapshot.source_fingerprint = fresh.source_fingerprint;
        assert_eq!(snapshot, fresh);

        let usage_before = "function f() { return shared_0 + shared_0; }\n";
        let usage_after = "function f() { return shared_1 + shared_0; }\n";
        let before_parsed = parse_outline(usage_before, language).unwrap();
        let after_parsed = parse_outline(usage_after, language).unwrap();
        let edit = minimal_edit_pub(usage_before, usage_after).expect("minimal edit");
        let mut snapshot = extract::snapshot(
            usage_before,
            language,
            &before_parsed,
            RelationshipLimits::default(),
        );
        patch_snapshot(
            &mut snapshot,
            language,
            usage_before,
            &edit,
            usage_after,
            RelationshipLimits::default(),
            false,
        )
        .expect("simple usage rename patches");
        let fresh = extract::snapshot(
            usage_after,
            language,
            &after_parsed,
            RelationshipLimits::default(),
        );
        snapshot.source_fingerprint = fresh.source_fingerprint;
        assert_eq!(snapshot, fresh);

        let cases = [
            (
                Language::JavaScript,
                "function f() { return alfa.one + beta; }\n",
                "function f() { return beta.one + beta; }\n",
            ),
            (
                Language::JavaScript,
                "function f() { return alfa; }\n",
                "function f() { return null; }\n",
            ),
            (
                Language::JavaScript,
                "function foo() { return 1; }\n",
                "function for() { return 1; }\n",
            ),
            (
                Language::JavaScript,
                "function alfa() {}\nfunction f() { return alfa.x; }\n",
                "function beta() {}\nfunction f() { return alfa.x; }\n",
            ),
        ];
        for (language, before, after) in cases {
            let before_parsed = parse_outline(before, language).unwrap();
            let edit = minimal_edit_pub(before, after).expect("minimal edit");
            let mut snapshot = extract::snapshot(
                before,
                language,
                &before_parsed,
                RelationshipLimits::default(),
            );
            let patched = patch_snapshot(
                &mut snapshot,
                language,
                before,
                &edit,
                after,
                RelationshipLimits::default(),
                false,
            );
            assert!(
                patched.is_none(),
                "unsafe identifier change must fall back: {before:?} -> {after:?}"
            );
        }
    }
}
