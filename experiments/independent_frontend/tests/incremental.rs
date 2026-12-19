use code_outline::engine::{
    budget::ParseLimits,
    diagnostics::ParseStatus,
    frontend::{CoreParseResult, EngineError, Frontend, ParsePlan, parse},
    query::{Pattern, SyntaxQuery, query},
    registry::FrontendRegistry,
    session::IncrementalSession,
    source::{Edit, SourceError},
};
use sprig_frontend::{SPRIG, spec::*};

const PROGRAM: &str = "let λ = 23;\nfn square(n) { return n * n; }\nlet tail = 9;\n";

fn open(source: &str) -> IncrementalSession {
    let mut registry = FrontendRegistry::default();
    registry.register(&SPRIG).unwrap();
    IncrementalSession::open(
        registry.find(SPEC.id).unwrap(),
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap()
}

fn check_edit(session: &mut IncrementalSession, edit: Edit) -> CoreParseResult {
    let source = edit.apply(session.source()).unwrap();
    let revision = session.revision();
    let result = session.apply_edit(edit).unwrap();
    assert_eq!(session.source(), source);
    assert_eq!(session.revision(), revision + 1);
    assert_eq!(session.last_fallback_reason(), None, "{source:?}");
    let fresh = parse(
        &SPRIG,
        &source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    result.tree.validate_lossless(&source).unwrap();
    result.tree.validate_schema(&SPEC).unwrap();
    assert_eq!(
        result.tree.structural_dump(),
        fresh.tree.structural_dump(),
        "{source:?}"
    );
    assert_eq!(result.status, fresh.status, "{source:?}");
    assert_eq!(result.diagnostics, fresh.diagnostics, "{source:?}");
    assert_eq!(result.opaque_regions, fresh.opaque_regions);
    assert_eq!(result.source_map, fresh.source_map);
    let names = SyntaxQuery::new(vec![Pattern::token(IDENT).with_capture("id")]);
    assert_eq!(session.query(&names), query(&fresh.tree, &names));
    result
}

#[test]
fn sequential_edits_reuse_unaffected_items_and_recover_without_fallback() {
    let mut session = open(PROGRAM);
    let initial = session.snapshot();
    let original = initial.tree().structural_dump();
    let steps = [
        ("23", "1234", ParseStatus::Complete),
        ("square", "平方", ParseStatus::Complete),
        ("n * n", "n * ", ParseStatus::Recovered),
        ("n * ;", "n * (n + 1);", ParseStatus::Complete),
        ("let λ", "# 🌱\r\nlet λ", ParseStatus::Complete),
        ("}", "💥", ParseStatus::Recovered),
        ("💥", "}", ParseStatus::Complete),
        ("λ =", "λ1 =", ParseStatus::Complete),
        ("let tail = 9;\n", "", ParseStatus::Complete),
        ("", "let start = 0;\n", ParseStatus::Complete),
    ];
    for (index, (old, new, status)) in steps.into_iter().enumerate() {
        let start = session.source().find(old).unwrap();
        let edit = Edit::new(start as u32, (start + old.len()) as u32, new);
        let result = check_edit(&mut session, edit);
        assert_eq!(result.status, status);
        if index == 0 {
            assert!(session.last_lex_converged());
            assert!(result.work.bytes_lexed < session.source().len() as u64);
            assert!(result.work.reused_nodes > 0);
            assert!(result.work.reused_tokens > 0);
        }
    }
    assert_eq!(initial.source(), PROGRAM);
    assert_eq!(initial.tree().structural_dump(), original);
}

#[test]
fn invalid_utf8_edit_does_not_change_the_session() {
    let mut session = open(PROGRAM);
    let before = session.snapshot();
    let middle = PROGRAM.find('λ').unwrap() as u32 + 1;
    assert_eq!(
        session
            .apply_edit(Edit::new(middle, middle, "x"))
            .unwrap_err(),
        EngineError::InvalidEdit(SourceError::NotCharBoundary)
    );
    assert_eq!(session.revision(), before.revision);
    assert_eq!(session.source(), before.source());
    assert_eq!(
        session.tree().structural_dump(),
        before.tree().structural_dump()
    );
}

#[test]
fn boundary_edits_match_fresh_tokens_diagnostics_and_trees() {
    let source = "let α=1; # β\n💥 fn f(){return 3;}";
    let session = open(source);
    let doc = SPRIG.tokenize_document(source);
    for offset in (0..=source.len()).filter(|&i| source.is_char_boundary(i)) {
        let width = source[offset..].chars().next().map_or(0, char::len_utf8);
        for (remove, insert) in [(0, "δ"), (0, "#"), (0, "\n"), (width, ""), (width, "💡")] {
            let edit = Edit::new(offset as u32, (offset + remove) as u32, insert);
            let new = edit.apply(source).unwrap();
            let updated = SPRIG.lex_incremental(source, &doc, &edit, &new).unwrap();
            let fresh = SPRIG.tokenize(&new);
            assert_eq!(updated.document.lexed.tokens, fresh.tokens, "{new:?}");
            assert_eq!(
                updated.document.lexed.diagnostics, fresh.diagnostics,
                "{new:?}"
            );
            check_edit(&mut session.clone(), edit);
        }
    }
}
