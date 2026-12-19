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
