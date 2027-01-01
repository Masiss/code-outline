use code_outline::engine::budget::ParseLimits;
use code_outline::engine::frontend::{ParsePlan, parse};
use code_outline::engine::registry::find;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;

#[test]
fn changed_ranges_cover_structural_edits_in_updated_source_coordinates() {
    let frontend = find("javascript").expect("JavaScript frontend");
    let source = "// café\nconst first = 1;\nconst last = 3;\n";
    let old = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("old parse");
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .expect("session");

    let insert_at = source.find("const last").expect("insertion point") as u32;
    let insertion = "const middle = 2;\n";
    let edit = Edit::new(insert_at, insert_at, insertion);
    let updated_source = edit.apply(source).expect("apply source edit");
    let updated = session.apply_edit(edit).expect("incremental parse");
    let ranges = old.tree.changed_ranges(&updated.tree);
    let fresh = parse(
        frontend,
        &updated_source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh parse");

    assert_eq!(ranges, old.tree.changed_ranges(&fresh.tree));
    assert!(!ranges.is_empty());
    assert!(ranges.iter().any(|range| {
        range.start <= insert_at
            && range.end >= insert_at + insertion.len() as u32
            && updated_source
                .get(range.start as usize..range.end as usize)
                .is_some_and(|text| text.contains("const middle"))
    }));
    assert!(ranges.iter().all(|range| {
        range.end as usize <= updated_source.len()
            && updated_source
                .get(range.start as usize..range.end as usize)
                .is_some()
    }));
}

#[test]
fn changed_ranges_are_empty_when_green_structure_is_unchanged() {
    let frontend = find("javascript").expect("JavaScript frontend");
    let source = "function f() { return 1; }\n";
    let old = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("old parse");
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .expect("session");

    let at = source.find("return 1").expect("literal") as u32 + 7;
    let updated_source = Edit::new(at, at + 1, "2")
        .apply(source)
        .expect("apply source edit");
    let updated = session
        .apply_edit(Edit::new(at, at + 1, "2"))
        .expect("parse invariant edit");
    let fresh = parse(
        frontend,
        &updated_source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh parse");
    assert_eq!(updated.work.bytes_reparsed, 0);
    assert_eq!(updated.status, fresh.status);
    assert_eq!(updated.diagnostics, fresh.diagnostics);
    assert_eq!(updated.tree.structural_dump(), fresh.tree.structural_dump());
    assert!(old.tree.changed_ranges(&updated.tree).is_empty());
}

#[test]
fn parse_sensitive_keyword_edit_reparses_and_matches_fresh() {
    let frontend = find("javascript").expect("JavaScript frontend");
    let source = "function f() { return xx; }\n";
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .expect("session");
    let at = source.find("xx;").expect("identifier") as u32;
    let updated_source = Edit::new(at, at + 2, "if")
        .apply(source)
        .expect("apply source edit");
    let updated = session
        .apply_edit(Edit::new(at, at + 2, "if"))
        .expect("structural keyword edit");
    let fresh = parse(
        frontend,
        &updated_source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh parse");

    assert!(updated.work.bytes_reparsed > 0);
    assert_eq!(updated.status, fresh.status);
    assert_eq!(updated.diagnostics, fresh.diagnostics);
    assert_eq!(updated.tree.structural_dump(), fresh.tree.structural_dump());
}

#[test]
fn python_parse_invariant_literal_edit_reuses_tree() {
    let frontend = find("python").expect("Python frontend");
    let source = "value = 123\n";
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .expect("session");
    let at = source.find("123").expect("literal") as u32;
    let updated_source = Edit::new(at, at + 3, "456")
        .apply(source)
        .expect("apply source edit");
    let updated = session
        .apply_edit(Edit::new(at, at + 3, "456"))
        .expect("parse invariant edit");
    let fresh = parse(
        frontend,
        &updated_source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("fresh parse");

    assert_eq!(updated.work.bytes_reparsed, 0);
    assert_eq!(updated.status, fresh.status);
    assert_eq!(updated.diagnostics, fresh.diagnostics);
    assert_eq!(updated.tree.structural_dump(), fresh.tree.structural_dump());
    assert!(session.lexed_tokens().iter().all(|token| {
        updated_source
            .get(token.span.start as usize..token.span.end as usize)
            .is_some()
    }));
}
