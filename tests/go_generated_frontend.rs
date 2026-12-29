#![cfg(feature = "grammar-dev")]

//! Third-language (Go) integration evidence for the M4 language-package and
//! unified generated execution paths.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::frontends::go;
use code_outline::engine::lex::LosslessToken;
use code_outline::engine::lex_incremental::LexDocument;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::engine::tree::{GreenChild, GreenNode};
use std::sync::Arc;

fn frontend() -> &'static dyn Frontend {
    go::frontend()
}

#[derive(Clone, Copy)]
struct CanonicalGo;

impl Frontend for CanonicalGo {
    fn spec(&self) -> &'static code_outline::engine::schema::LanguageSpec {
        frontend().spec()
    }

    fn tokenize(&self, source: &str) -> code_outline::engine::lex::LexedSource {
        frontend().tokenize(source)
    }

    fn supports_plan(&self, plan: ParsePlan) -> bool {
        frontend().supports_plan(plan)
    }

    fn parse_top_item(
        &self,
        source: &str,
        tokens: &[LosslessToken],
        start: usize,
        plan: ParsePlan,
        budget: &mut code_outline::engine::budget::ParseBudget,
    ) -> Result<code_outline::engine::frontend::ItemParse, &'static str> {
        frontend().parse_top_item(source, tokens, start, plan, budget)
    }
}

fn collect_nodes(node: &Arc<GreenNode>, base: u32, out: &mut Vec<(u16, u32, u32)>) {
    out.push((node.kind, base, node.width));
    let mut offset = base;
    for child in node.children.as_slice() {
        if let GreenChild::Node { node, .. } = child {
            collect_nodes(node, offset, out);
        }
        offset += child.width();
    }
}

fn first_diff(left: &str, right: &str) -> String {
    let mut left_lines = left.lines();
    let mut right_lines = right.lines();
    let mut index = 1usize;
    loop {
        match (left_lines.next(), right_lines.next()) {
            (Some(a), Some(b)) if a == b => index += 1,
            (a, b) => {
                return format!(
                    "first difference at dump line {index}:\nleft:  {:?}\nright: {:?}",
                    a.unwrap_or("<end>"),
                    b.unwrap_or("<end>")
                );
            }
        }
    }
}

#[test]
fn go_supported_fixture_parses_losslessly_in_all_plans() {
    let source = include_str!("fixtures/real_world/go_supported.go");
    let full = parse(
        frontend(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap_or_else(|error| panic!("FullSyntax: {error:?}"));
    assert_eq!(full.status, ParseStatus::Complete, "{:?}", full.diagnostics);
    assert!(full.diagnostics.is_empty(), "{:?}", full.diagnostics);
    full.tree.validate_lossless(source).unwrap();
    full.tree.validate_schema(frontend().spec()).unwrap();
    for plan in [ParsePlan::Surface, ParsePlan::Outline] {
        let result = parse(frontend(), source, plan, ParseLimits::default())
            .unwrap_or_else(|error| panic!("{plan:?}: {error:?}"));
        assert_eq!(
            result.status,
            ParseStatus::Complete,
            "{plan:?}: {:?}",
            result.diagnostics
        );
        assert!(
            result.diagnostics.is_empty(),
            "{plan:?}: {:?}",
            result.diagnostics
        );
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend().spec()).unwrap();
        assert!(
            result.tree.stats().opaque_nodes > full.tree.stats().opaque_nodes,
            "{plan:?} should collapse function bodies into opaque regions"
        );
    }
}

#[test]
fn go_document_fast_path_matches_canonical_item_path() {
    let supported = include_str!("fixtures/real_world/go_supported.go");
    let cases: [(&str, &str); 3] = [
        ("supported", supported),
        (
            "small",
            "package p\n\nfunc add(a int, b int) int {\n\treturn a + b\n}\n",
        ),
        (
            "recovered",
            "package p\n\nfunc broken(x int) int {\n\treturn x +\n}\n\nfunc after() int {\n\treturn 7\n}\n",
        ),
    ];
    for (name, source) in cases {
        let fast = parse(
            frontend(),
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        let canonical = parse(
            &CanonicalGo,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(fast.status, canonical.status, "{name}");
        assert_eq!(fast.diagnostics, canonical.diagnostics, "{name}");
        let fast_dump = fast.tree.structural_dump();
        let canonical_dump = canonical.tree.structural_dump();
        assert_eq!(
            fast_dump,
            canonical_dump,
            "{name}: generated document fast path diverged from canonical item path: {}",
            first_diff(&fast_dump, &canonical_dump)
        );
        fast.tree.validate_lossless(source).unwrap();
        fast.tree.validate_schema(frontend().spec()).unwrap();
    }
}

#[test]
fn go_incremental_session_matches_fresh_parse_across_plans() {
    let source = include_str!("fixtures/real_world/go_supported.go");
    for plan in [ParsePlan::FullSyntax, ParsePlan::Outline] {
        let mut session =
            IncrementalSession::open(frontend(), plan, source, ParseLimits::default()).unwrap();
        let steps: [(&str, &str, Option<&str>); 3] = [
            ("total := 0", "extra := 1\n\t", None),
            ("func add", "// leading comment\n", None),
            ("\"empty\"", "\"changed\"", Some("\"empty\"")),
        ];
        for (marker, replacement, remove) in steps {
            let new_source = session.source();
            let marker_offset = new_source.find(marker).unwrap();
            let edit = if let Some(remove) = remove {
                Edit::new(
                    marker_offset as u32,
                    (marker_offset + remove.len()) as u32,
                    replacement,
                )
            } else {
                Edit::new(marker_offset as u32, marker_offset as u32, replacement)
            };
            assert!(edit.validate(new_source.as_ref()).is_ok());
            let updated = session.apply_edit(edit).unwrap();
            assert_eq!(
                updated.status,
                ParseStatus::Complete,
                "{plan:?}: {:?}",
                updated.diagnostics
            );
            assert!(
                updated.diagnostics.is_empty(),
                "{plan:?}: {:?}",
                updated.diagnostics
            );
            let new_source = session.source();
            let fresh = parse(
                frontend(),
                new_source.as_ref(),
                plan,
                ParseLimits::default(),
            )
            .unwrap();
            let updated_dump = updated.tree.structural_dump();
            let fresh_dump = fresh.tree.structural_dump();
            assert_eq!(
                updated_dump,
                fresh_dump,
                "{plan:?}: incremental session tree diverged from fresh parse: {}",
                first_diff(&updated_dump, &fresh_dump)
            );
            updated.tree.validate_lossless(new_source.as_ref()).unwrap();
            updated.tree.validate_schema(frontend().spec()).unwrap();
            assert_eq!(session.last_fallback_reason(), None);
        }
    }
    let mut session = IncrementalSession::open(
        frontend(),
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let marker = "total += i";
    let marker_offset = source.find(marker).unwrap() as u32;
    let edit = Edit::new(
        marker_offset,
        marker_offset + marker.len() as u32,
        "total = total + i",
    );
    let updated = session.apply_edit(edit).unwrap();
    assert_eq!(updated.status, ParseStatus::Complete);
    let fresh = parse(
        frontend(),
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(updated.tree.structural_dump(), fresh.tree.structural_dump());
    let stats = session.incremental_state_stats();
    assert_eq!(
        stats.checkpoint_resumes, 0,
        "Go stateful session checkpoints are disabled: {stats:?}"
    );
}

#[test]
fn go_recovered_session_localizes_later_edit_across_synthetic_semicolons() {
    let source = "package p\n\nfunc check(v any) bool {\n\t_, ok := v.(interface{ takesFile() bool })\n\treturn ok\n}\n\nfunc beta() int {\n\ty := 2\n\treturn y\n}\n";
    let mut session = IncrementalSession::open(
        frontend(),
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    assert!(
        session.tree().root.token_count as usize > session.lexed_tokens().len(),
        "fixture must include zero-width generated tokens"
    );
    let func_offset = session.source().find("func").unwrap() as u32;
    let broken = session
        .apply_edit(Edit::new(func_offset, func_offset + 4, "qqqq"))
        .unwrap();
    assert_ne!(broken.status, ParseStatus::Complete);
    let fresh = parse(
        frontend(),
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(broken.tree.structural_dump(), fresh.tree.structural_dump());
    let offset = session.source().find("y := 2").unwrap() as u32;
    let updated = session
        .apply_edit(Edit::new(offset, offset + 1, "z"))
        .unwrap();
    assert_eq!(
        session.last_fallback_reason(),
        None,
        "recovered prefix reuse should stay on the localized path"
    );
    let fresh = parse(
        frontend(),
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(updated.status, fresh.status);
    assert_eq!(updated.diagnostics, fresh.diagnostics);
    assert_eq!(updated.tree.structural_dump(), fresh.tree.structural_dump());
    updated
        .tree
        .validate_lossless(session.source().as_ref())
        .unwrap();
    updated.tree.validate_schema(frontend().spec()).unwrap();

    let offset = session.source().find("return y").unwrap() as u32;
    let with_lex_error = session
        .apply_edit(Edit::new(offset, offset, "\n@@@\n"))
        .unwrap();
    assert_eq!(
        session.last_fallback_reason(),
        None,
        "localized recovery should admit region-local lexer diagnostics"
    );
    let fresh = parse(
        frontend(),
        session.source().as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(with_lex_error.status, fresh.status);
    assert_eq!(with_lex_error.diagnostics, fresh.diagnostics);
    assert_eq!(
        with_lex_error.tree.structural_dump(),
        fresh.tree.structural_dump()
    );
    with_lex_error
        .tree
        .validate_lossless(session.source().as_ref())
        .unwrap();
    with_lex_error
        .tree
        .validate_schema(frontend().spec())
        .unwrap();
}

#[test]
fn go_localized_recovered_edit_keeps_reused_tree_without_fresh_reparse() {
    let source = include_str!("fixtures/real_world/go_supported.go");
    let mut session = IncrementalSession::open(
        frontend(),
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let offset = source.find("items := []int").unwrap() as u32;
    let updated = session
        .apply_edit(Edit::new(offset, offset, "@@@\n"))
        .unwrap();
    assert_eq!(updated.status, ParseStatus::Recovered);
    let new_source = session.source();
    let fresh = parse(
        frontend(),
        new_source.as_ref(),
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(updated.status, fresh.status);
    assert_eq!(updated.diagnostics, fresh.diagnostics);
    assert_eq!(updated.tree.structural_dump(), fresh.tree.structural_dump());
    assert!(
        updated.work.reused_bytes > 0,
        "localized recovered result must not be discarded for a full fresh parse: {:?}",
        updated.work
    );
    assert!(
        updated.work.bytes_reparsed < new_source.len() as u64,
        "only the affected item region should be reparsed: {:?}",
        updated.work
    );
    updated.tree.validate_lossless(new_source.as_ref()).unwrap();
    updated.tree.validate_schema(frontend().spec()).unwrap();
}

#[test]
fn go_lexer_incremental_lexing_converges_and_matches_fresh_tokens() {
    let source = include_str!("fixtures/real_world/go_supported.go");
    let old_doc: LexDocument = frontend().tokenize_document(source);
    let edits = [
        Edit::new(
            source.find("total := 0").unwrap() as u32,
            source.find("total := 0").unwrap() as u32,
            "extra := 1\n\t",
        ),
        Edit::new(
            source.find("\"zero\"").unwrap() as u32,
            source.find("\"zero\"").unwrap() as u32 + 6,
            "\"raw`text\"",
        ),
        Edit::new(
            source.find("// Supported Go subset fixture.").unwrap() as u32,
            source.find("// Supported Go subset fixture.").unwrap() as u32 + 33,
            "/* block\ncomment */",
        ),
    ];
    let mut current = source.to_owned();
    let mut current_doc = old_doc;
    for edit in edits {
        let new_source = edit.apply(&current).unwrap();
        let incremental =
            match frontend().lex_incremental(&current, &current_doc, &edit, &new_source) {
                Ok(incremental) => incremental,
                Err(reason) => {
                    let fresh_doc = frontend().tokenize_document(&new_source);
                    let fresh_tokens = frontend().tokenize(&new_source).tokens;
                    assert_eq!(fresh_doc.lexed.tokens, fresh_tokens);
                    current = new_source;
                    current_doc = fresh_doc;
                    eprintln!("go incremental lexer fell back: {reason}");
                    continue;
                }
            };
        let fresh_tokens = frontend().tokenize(&new_source).tokens;
        assert_eq!(
            incremental.document.lexed.tokens, fresh_tokens,
            "incremental token stream diverged from fresh tokenization"
        );
        assert!(incremental.converged);
        current = new_source;
        current_doc = incremental.document;
    }
}

#[test]
fn go_recovery_keeps_later_declarations_and_lossless_spans() {
    let source = "package p\n\nfunc broken(x int) int {\n\treturn x +\n}\n\nfunc after() int {\n\treturn 7\n}\n";
    let result = parse(
        frontend(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_ne!(result.status, ParseStatus::Complete);
    assert!(!result.diagnostics.is_empty());
    result.tree.validate_lossless(source).unwrap();
    result.tree.validate_schema(frontend().spec()).unwrap();
    let mut nodes = Vec::new();
    collect_nodes(&result.tree.root, 0, &mut nodes);
    assert!(
        nodes.iter().any(|(kind, start, width)| {
            *kind == go::FUNCTION_DECLARATION
                && source
                    .get(*start as usize..(*start + *width) as usize)
                    .is_some_and(|text| text.starts_with("func after"))
        }),
        "later declaration should remain reachable after recovery; functions: {:?}",
        nodes
            .iter()
            .filter(|(kind, _, _)| *kind == go::FUNCTION_DECLARATION)
            .map(|(_, start, width)| source
                .get(*start as usize..(*start + *width) as usize)
                .unwrap_or("")
                .chars()
                .take(60)
                .collect::<String>())
            .collect::<Vec<_>>()
    );
}

#[test]
fn go_gap_fixture_is_lossless_and_explicit() {
    let source = include_str!("fixtures/real_world/go_gap.go");
    let result = parse(
        frontend(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_ne!(result.status, ParseStatus::Complete);
    result.tree.validate_lossless(source).unwrap();
    result.tree.validate_schema(frontend().spec()).unwrap();
}

#[test]
fn go_session_incremental_edit_preserves_conversion_ambiguity_policy() {
    let source = "package p\n\ntype Bisection struct{}\n\nvar _ interface{} = (*Bisection)(nil)\n";
    let limits = ParseLimits::default();
    let mut session =
        IncrementalSession::open(frontend(), ParsePlan::FullSyntax, source, limits).unwrap();
    assert_eq!(session.status(), ParseStatus::Complete);
    let inserted = "// leading edit\n";
    let edited = format!("{inserted}{source}");
    let result = session.apply_edit(Edit::new(0, 0, inserted)).unwrap();
    let fresh = parse(frontend(), &edited, ParsePlan::FullSyntax, limits).unwrap();
    assert_eq!(result.status, ParseStatus::Complete);
    assert_eq!(result.status, fresh.status);
    assert_eq!(result.diagnostics, fresh.diagnostics);
    assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
}
