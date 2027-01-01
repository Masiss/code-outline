#![cfg(feature = "grammar-dev")]

//! Second-language proof for the core generated-document path. The support
//! module owns an independent `tiny-calc` language spec, lexer, grammar
//! binding and node kinds without importing JavaScript frontend code. This
//! test verifies the shared core `parse_generated_document` API across clean,
//! recovered, prefix-resume and canonical-fallback paths.

#[path = "support/tiny_second_language.rs"]
mod tiny_language;

use code_outline::engine::budget::{ParseBudget, ParseLimits};
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::lex::LexedSource;
use code_outline::engine::registry::FrontendRegistry;
use code_outline::engine::schema::{Capabilities, LanguageSpec};
use tiny_language::{CanonicalTiny, SPEC, TinyFrontend, green_trees_equal, lex};

#[test]
fn second_language_inherits_clean_and_recovered_document_fast_path() {
    let sources = [
        ("a + 1;\nb + 2;\n", Some(ParseStatus::Complete)),
        (
            "  // head\nx + y + 42;\n\nz;\n",
            Some(ParseStatus::Complete),
        ),
        ("one;\n", Some(ParseStatus::Complete)),
        ("  \n// only trivia\n", None),
        ("a + ;\nb + 2;\n", Some(ParseStatus::Recovered)),
        ("a + b +;\nc + 1;\n", Some(ParseStatus::Recovered)),
        (
            "a + ;\n// middle\nb + ;\nc + 3;\n",
            Some(ParseStatus::Recovered),
        ),
        ("a + 1;\nb + ;\n", Some(ParseStatus::Recovered)),
        ("a + b +", None),
        ("a + 1;\nb +", Some(ParseStatus::Complete)),
    ];
    for (source, expected_direct_status) in sources {
        let tokens = lex(source).tokens;
        let mut direct_budget = ParseBudget::new(ParseLimits::default(), source.len());
        let direct = TinyFrontend
            .parse_document(source, &tokens, ParsePlan::FullSyntax, &mut direct_budget)
            .map(Result::unwrap);
        assert_eq!(
            direct.as_ref().map(|document| document.status),
            expected_direct_status,
            "direct generated-document path usage for {source:?}"
        );
        let fast = parse(
            &TinyFrontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap_or_else(|error| panic!("source {source:?}: {error:?}"));
        let canonical = parse(
            &CanonicalTiny(TinyFrontend),
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_eq!(fast.status, canonical.status, "{source:?}");
        assert_eq!(fast.diagnostics, canonical.diagnostics, "{source:?}");
        assert!(
            green_trees_equal(&fast.tree.root, &canonical.tree.root),
            "{source:?}"
        );
        fast.tree.validate_lossless(source).unwrap();
        fast.tree.validate_schema(&SPEC).unwrap();
        assert_eq!(fast.work.tokens, canonical.work.tokens, "{source:?}");
        assert_eq!(
            fast.work.reparsed_tokens, canonical.work.reparsed_tokens,
            "{source:?}"
        );
        assert_eq!(
            fast.work.bytes_reparsed, canonical.work.bytes_reparsed,
            "{source:?}"
        );
        if fast.status == code_outline::engine::diagnostics::ParseStatus::Complete {
            assert!(
                fast.work.nodes <= canonical.work.nodes,
                "{source:?}: fast nodes {} canonical {}",
                fast.work.nodes,
                canonical.work.nodes
            );
        }
    }
}

static EXTERNAL_TINY: TinyFrontend = TinyFrontend;

static INVALID_SPEC: LanguageSpec = LanguageSpec {
    id: std::borrow::Cow::Borrowed(""),
    name: std::borrow::Cow::Borrowed("invalid"),
    schema_version: 1,
    grammar_schema_version: 1,
    node_schema_version: 1,
    outline_projection_version: 0,
    facts_schema_version: 0,
    frontend_contract_version: 1,
    root_kind: 1,
    error_kind: 2,
    node_kinds: std::borrow::Cow::Borrowed(&[]),
    fields: std::borrow::Cow::Borrowed(&[]),
    token_kinds: std::borrow::Cow::Borrowed(&[]),
    projection_cuts: std::borrow::Cow::Borrowed(&[]),
    capabilities: Capabilities {
        full_syntax: false,
        surface_syntax: false,
        incremental: false,
        queries: false,
        recovery: false,
        outline_projection: false,
        facts_projection: false,
    },
    unsupported: std::borrow::Cow::Borrowed(&[]),
};

struct InvalidExternalFrontend;

static INVALID_FRONTEND: InvalidExternalFrontend = InvalidExternalFrontend;

impl Frontend for InvalidExternalFrontend {
    fn spec(&self) -> &LanguageSpec {
        &INVALID_SPEC
    }
    fn tokenize(&self, _source: &str) -> LexedSource {
        LexedSource {
            tokens: Vec::new(),
            diagnostics: Vec::new(),
        }
    }
    fn parse_top_item(
        &self,
        _source: &str,
        _tokens: &[code_outline::engine::lex::LosslessToken],
        _start: usize,
        _plan: ParsePlan,
        _budget: &mut ParseBudget,
    ) -> Result<code_outline::engine::frontend::ItemParse, &'static str> {
        Err("invalid external frontend should never parse")
    }
}

#[test]
fn independent_external_frontend_registers_validates_and_keeps_builtins_intact() {
    let mut registry = FrontendRegistry::default();
    registry
        .register(&EXTERNAL_TINY)
        .expect("independent out-of-tree frontend registers");
    assert!(registry.find("tiny-calc").is_some());
    assert!(registry.ids().contains(&"tiny-calc"));
    assert!(registry.register(&EXTERNAL_TINY).is_err());
    assert!(FrontendRegistry::builtins().find("tiny-calc").is_none());

    let error = registry
        .register(&INVALID_FRONTEND)
        .expect_err("invalid package spec must be rejected");
    assert!(
        error.contains("must not be empty") || error.contains("invalid frontend spec"),
        "{error}"
    );
    assert!(registry.find("tiny-calc").is_some());

    let result = parse(
        &EXTERNAL_TINY,
        "a + 1;\n",
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("registered frontend parses through shared driver");
    assert_eq!(result.status, ParseStatus::Complete);
    result.tree.validate_lossless("a + 1;\n").unwrap();
    result.tree.validate_schema(&SPEC).unwrap();
}
