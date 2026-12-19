use code_outline::engine::{
    api::{Engine, ParseRequest},
    budget::ParseLimits,
    diagnostics::{DiagnosticKind, ParseStatus},
    frontend::{CoreParseResult, EngineError, Frontend, ParsePlan, parse},
    lex::validate_lossless_tokens,
    query::{Pattern, SyntaxQuery, find_nodes, query},
    registry::FrontendRegistry,
    schema::{FieldId, NodeKindId, TokenFlags, validate_spec},
    source::{EngineSpan, validate_span},
    tree::{Cursor, WalkItem, lossless_yield},
};
use sprig_frontend::{SPRIG, spec::*};

fn full(source: &str) -> CoreParseResult {
    let result = parse(
        &SPRIG,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    result.tree.validate_schema(&SPEC).unwrap();
    result.tree.validate_lossless(source).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
    for entry in result.tree.walk() {
        validate_span(source, entry.span()).unwrap();
    }
    for diagnostic in &result.diagnostics {
        validate_span(source, diagnostic.span).unwrap();
    }
    result
}

#[test]
fn spec_and_owned_registry_validate_and_dispatch() {
    validate_spec(&SPEC).into_result().unwrap();
    let mut broken = SPEC;
    broken.error_kind = MODULE;
    assert!(!validate_spec(&broken).is_ok());
    let mut registry = FrontendRegistry::builtins();
    registry.register(&SPRIG).unwrap();
    assert!(registry.register(&SPRIG).is_err());
    assert!(registry.ids().windows(2).all(|ids| ids[0] < ids[1]));
    let frontend = registry.find(SPEC.id).unwrap();
    let result = parse(
        frontend,
        "let x = 2;",
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.language_id, SPEC.id);
    assert_eq!(result.status, ParseStatus::Complete);
}

#[test]
fn owned_registration_does_not_change_the_global_facade() {
    let mut registry = FrontendRegistry::default();
    registry.register(&SPRIG).unwrap();
    let request = ParseRequest {
        language_id: SPEC.id,
        source: "fn f() {}",
        ..Default::default()
    };
    assert_eq!(
        Engine::new().parse(&request).unwrap_err(),
        EngineError::UnknownLanguage(SPEC.id.into())
    );
}

#[test]
fn lossless_tokens_and_utf8_spans_match_the_original_lexer() {
    for source in [
        "",
        " # 🌱\r\n",
        "# 芽\r\nfn αύξηση(数) { let b = (数 + 2) * 4; if b { return b; } }\n",
    ] {
        let raw = SPRIG.tokenize(source);
        validate_lossless_tokens(source, &raw.tokens).unwrap();
        assert!(raw.diagnostics.is_empty());
        let result = full(source);
        assert_eq!(result.status, ParseStatus::Complete);
        assert!(result.diagnostics.is_empty());
        let leaves: Vec<_> = result
            .tree
            .walk()
            .filter_map(|entry| match entry {
                WalkItem::Token {
                    kind, span, flags, ..
                } => Some((kind, span, flags)),
                _ => None,
            })
            .collect();
        assert_eq!(
            leaves,
            raw.tokens
                .iter()
                .map(|t| (t.kind, t.span, t.flags))
                .collect::<Vec<_>>()
        );
        assert_eq!(
            leaves
                .iter()
                .map(|(_, span, _)| &source[span.start as usize..span.end as usize])
                .collect::<String>(),
            source
        );
    }
}

#[test]
fn recovery_preserves_errors_and_reaches_the_next_function() {
    let source = "let α = ; 💥 fn broken(t) { return (t; fn next() { return 5; }";
    let result = full(source);
    assert_eq!(result.status, ParseStatus::Recovered);
    let lex = result
        .diagnostics
        .iter()
        .find(|d| d.kind == DiagnosticKind::LexicalError)
        .unwrap();
    assert_eq!(
        &source[lex.span.start as usize..lex.span.end as usize],
        "💥"
    );
    assert!(
        result
            .diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::MissingToken && d.span.is_empty())
    );
    assert!(result.tree.walk().any(|entry| matches!(entry, WalkItem::Token { flags, span, .. } if flags.contains(TokenFlags::MISSING) && span.is_empty())));
    let captures = query(
        &result.tree,
        &SyntaxQuery::new(vec![Pattern::node(FUNCTION).with_capture("fn")]),
    );
    assert_eq!(captures.len(), 2);
    let last = captures[1].span;
    assert_eq!(
        &source[last.start as usize..last.end as usize],
        "fn next() { return 5; }"
    );
}

#[test]
fn query_and_walk_show_names_and_multiplication_precedence() {
    let source = "let coût = 1 + 2 * 3; fn f(量) { return 量; }";
    let result = full(source);
    let names = SyntaxQuery::new(vec![
        Pattern::node(NAME)
            .with_field(DECLARED_NAME)
            .with_capture("name"),
    ]);
    let spans: Vec<_> = query(&result.tree, &names)
        .into_iter()
        .map(|capture| capture.span)
        .collect();
    let text = |span: code_outline::engine::source::EngineSpan| {
        &source[span.start as usize..span.end as usize]
    };
    assert_eq!(
        spans.into_iter().map(text).collect::<Vec<_>>(),
        ["coût", "f"]
    );
    let products: Vec<_> = result
        .tree
        .walk()
        .filter_map(|entry| match entry {
            WalkItem::Node {
                kind: PRODUCT,
                span,
                ..
            } => Some(text(span)),
            _ => None,
        })
        .collect();
    assert_eq!(products, ["1", "2 * 3", "量"]);
}

#[test]
fn cursor_traversal_and_find_helpers_agree_with_walk() {
    let source = "let x = 1 + 2 * 3; fn f(y) { return y; }";
    let result = full(source);
    fn collect(cursor: &mut Cursor<'_>, out: &mut Vec<(usize, NodeKindId, FieldId, EngineSpan)>) {
        if let (Some(kind), Some(span)) = (cursor.kind(), cursor.span()) {
            out.push((cursor.depth(), kind, cursor.field(), span));
        }
        if cursor.goto_first_child() {
            loop {
                collect(cursor, out);
                if !cursor.goto_next_sibling() {
                    break;
                }
            }
            assert!(cursor.goto_parent());
        }
    }

    let mut cursor = result.tree.cursor();
    let mut via_cursor = Vec::new();
    collect(&mut cursor, &mut via_cursor);
    let via_walk: Vec<_> = result
        .tree
        .walk()
        .filter_map(|entry| match entry {
            WalkItem::Node {
                depth,
                kind,
                field,
                span,
                ..
            } => Some((depth, kind, field, span)),
            WalkItem::Token { .. } => None,
        })
        .collect();
    assert_eq!(via_cursor, via_walk);
    assert_eq!(via_cursor.first().map(|(_, kind, ..)| *kind), Some(MODULE));

    let text = |span: EngineSpan| &source[span.start as usize..span.end as usize];
    let functions = find_nodes(&result.tree, FUNCTION);
    assert_eq!(functions.len(), 1);
    assert_eq!(text(functions[0]), "fn f(y) { return y; }");
    let declared: Vec<_> = via_cursor
        .iter()
        .filter(|(_, _, field, _)| *field == DECLARED_NAME)
        .map(|(_, _, _, span)| text(*span))
        .collect();
    assert_eq!(declared, ["x", "f"]);
}

#[test]
fn structural_dumps_and_diagnostics_are_deterministic() {
    for source in ["let a = 1 + 2 * 3;", "fn x() { return ; 💥"] {
        let a = full(source);
        let b = full(source);
        assert_eq!(a.tree.structural_dump(), b.tree.structural_dump());
        assert_eq!(a.diagnostics, b.diagnostics);
        assert_eq!(a.status, b.status);
        assert_eq!(a.work, b.work);
    }
    assert_ne!(
        full("let a=2+3;").tree.structural_dump(),
        full("let a=2*3;").tree.structural_dump()
    );
}

#[test]
fn unsupported_plans_and_source_limits_fail_explicitly() {
    for plan in [ParsePlan::Surface, ParsePlan::Outline] {
        assert_eq!(
            parse(&SPRIG, "", plan, ParseLimits::default()).unwrap_err(),
            EngineError::UnsupportedPlan(plan.name())
        );
    }
    let limits = ParseLimits {
        max_source_bytes: 1,
        ..Default::default()
    };
    assert_eq!(
        parse(&SPRIG, "λ", ParsePlan::FullSyntax, limits).unwrap_err(),
        EngineError::SourceTooLarge
    );
}

#[test]
fn resource_exhaustion_is_typed_and_preserves_the_remainder() {
    let source = "fn f(n) { if n { return (((n))); } } let z = ;";
    let defaults = ParseLimits::default();
    for (reason, limits) in [
        (
            "max_steps",
            ParseLimits {
                max_steps: 3,
                ..defaults
            },
        ),
        (
            "max_tokens",
            ParseLimits {
                max_tokens: 4,
                ..defaults
            },
        ),
        (
            "max_depth",
            ParseLimits {
                max_depth: 5,
                ..defaults
            },
        ),
        (
            "max_nodes",
            ParseLimits {
                max_nodes: 4,
                ..defaults
            },
        ),
        (
            "max_inspected_bytes",
            ParseLimits {
                max_inspected_bytes: 2,
                ..defaults
            },
        ),
        (
            "max_recovery_attempts",
            ParseLimits {
                max_recovery_attempts: 0,
                ..defaults
            },
        ),
    ] {
        let parsed = parse(&SPRIG, source, ParsePlan::FullSyntax, limits).unwrap();
        assert_eq!(parsed.status, ParseStatus::ResourceExceeded(reason));
        parsed.tree.validate_lossless(source).unwrap();
        parsed.tree.validate_schema(&SPEC).unwrap();
    }
    let limits = ParseLimits {
        max_diagnostics: 1,
        ..defaults
    };
    let parsed = parse(&SPRIG, "let x=; let y=;", ParsePlan::FullSyntax, limits).unwrap();
    assert_eq!(parsed.status, ParseStatus::Recovered);
    assert_eq!(parsed.diagnostics.len(), 1);
    assert_eq!(parsed.work.diagnostics_suppressed, 1);
}
