#![cfg(all(feature = "application", feature = "grammar-dev"))]

use code_outline::Language;
use code_outline::engine::query::{Pattern, SyntaxQuery};

#[test]
fn embedded_diagnostics_and_queries_map_for_vue_and_svelte() {
    use code_outline::application::{AppDiagnosticKind, mixed_diagnostics, mixed_queries};
    use code_outline::engine::budget::ParseLimits;
    use code_outline::engine::frontend::ParsePlan;
    use code_outline::engine::mixed::parse_mixed;
    use code_outline::engine::registry::frontend_for_language;

    for (language, id, source) in [
        (
            Language::Vue,
            "javascript",
            "<script>\nfunction localVue() { return 1; }\n</script>\n<template><p /></template>\n<style lang=\"stylus\">.x { color: red; }</style>\n",
        ),
        (
            Language::Svelte,
            "javascript",
            "<script>\nfunction localSvelte() { return 1; }\n</script>\n<p>{localSvelte()}</p>\n<style lang=\"stylus\">.x { color: red; }</style>\n",
        ),
    ] {
        let frontend = frontend_for_language(language).expect("grammar-dev component frontend");
        let mixed = parse_mixed(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        let captures = mixed_queries(
            &mixed,
            &SyntaxQuery::single(Pattern::any_node().with_capture("node")),
            id,
        );
        assert!(!captures.is_empty());
        assert!(
            captures
                .iter()
                .all(|capture| capture.original_range.is_some())
        );
        assert!(captures.iter().any(|capture| {
            capture
                .original_range
                .and_then(|range| source.get(range.start as usize..range.end as usize))
                .is_some_and(|text| {
                    text.contains(if language == Language::Vue {
                        "localVue"
                    } else {
                        "localSvelte"
                    })
                })
        }));

        let malformed = source.replace("return 1;", "return (;");
        let mixed = parse_mixed(
            frontend,
            &malformed,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        let diagnostics = mixed_diagnostics(&mixed);
        let parser_diagnostics: Vec<_> = diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.unsupported.is_none())
            .collect();
        assert!(!parser_diagnostics.is_empty());
        assert!(parser_diagnostics.iter().all(|diagnostic| {
            diagnostic.original_range.is_some() && diagnostic.kind != AppDiagnosticKind::Unsupported
        }));
        assert!(diagnostics.iter().all(|diagnostic| {
            diagnostic.unsupported.is_none() || diagnostic.kind == AppDiagnosticKind::Unsupported
        }));
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.unsupported.is_some() && diagnostic.kind == AppDiagnosticKind::Unsupported
        }));
    }
}
