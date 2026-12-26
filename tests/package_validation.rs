#![cfg(feature = "grammar-dev")]

//! Adversarial validation tests for declarative language-package metadata.

use code_outline::engine::frontends::{javascript, python};
use code_outline::engine::grammar::codegen::resolve_package;
use code_outline::engine::grammar::research::e1_models::{
    E1Language, JS_PACKAGE_SOURCE, PYTHON_PACKAGE_SOURCE, model_grammar_annotated,
};

fn resolve_js(manifest: &str) -> Result<(), Vec<String>> {
    let (grammar, annotations) = model_grammar_annotated(E1Language::JsSubset);
    resolve_package(
        manifest,
        &grammar,
        &annotations,
        javascript::frontend().spec(),
    )
    .map(|_| ())
}

fn resolve_python(manifest: &str) -> Result<(), Vec<String>> {
    let (grammar, annotations) = model_grammar_annotated(E1Language::PythonSubset);
    resolve_package(manifest, &grammar, &annotations, python::frontend().spec()).map(|_| ())
}

#[test]
fn package_resolver_rejects_reserved_schema_extension_ids() {
    let reserved_node = JS_PACKAGE_SOURCE.replace("extra-node 62 ", "extra-node 0 ");
    let errors = resolve_js(&reserved_node).expect_err("node kind id 0 must be rejected");
    assert!(
        errors.iter().any(|error| error.contains("extra-node id 0")),
        "missing reserved-node error: {errors:?}"
    );

    let reserved_token = format!("{PYTHON_PACKAGE_SOURCE}\nextra-token 5 hidden syntax\n");
    let errors = resolve_python(&reserved_token).expect_err("reserved token id must be rejected");
    assert!(
        errors
            .iter()
            .any(|error| error.contains("reserved token id")),
        "missing reserved-token error: {errors:?}"
    );
}

#[test]
fn package_resolver_rejects_incoherent_recovery_policy() {
    let no_sync: String = JS_PACKAGE_SOURCE
        .lines()
        .filter(|line| !line.starts_with("recovery sync "))
        .collect::<Vec<_>>()
        .join("\n");
    let errors = resolve_js(&no_sync).expect_err("insertion without sync must be rejected");
    assert!(
        errors
            .iter()
            .any(|error| error.contains("requires at least one sync terminal")),
        "missing missing-sync error: {errors:?}"
    );

    let no_insertion: String = JS_PACKAGE_SOURCE
        .lines()
        .filter(|line| !line.starts_with("recovery insertion "))
        .collect::<Vec<_>>()
        .join("\n");
    let errors =
        resolve_js(&no_insertion).expect_err("recovery options without insertion must be rejected");
    assert!(
        errors
            .iter()
            .any(|error| error.contains("require an insertion terminal")),
        "missing missing-insertion error: {errors:?}"
    );
}

#[test]
fn package_resolver_rejects_invalid_references_and_manifest_syntax() {
    let unknown_entry = JS_PACKAGE_SOURCE.replace("entry program", "entry missing_entry");
    let errors = resolve_js(&unknown_entry).expect_err("unknown entry kind must be rejected");
    assert!(
        errors
            .iter()
            .any(|error| error.contains("unknown node kind")),
        "missing unknown-entry error: {errors:?}"
    );

    let unknown_flattened = format!("{JS_PACKAGE_SOURCE}\nflattened missing_sequence\n");
    let errors =
        resolve_js(&unknown_flattened).expect_err("unknown flattened kind must be rejected");
    assert!(
        errors
            .iter()
            .any(|error| error.contains("unknown node kind")),
        "missing unknown-flattened error: {errors:?}"
    );

    let duplicate_terminal = format!("{JS_PACKAGE_SOURCE}\nterminal IDENT kind ident\n");
    assert!(
        resolve_js(&duplicate_terminal).is_err(),
        "duplicate terminal declaration must be rejected"
    );
    let unknown_recovery = format!("{JS_PACKAGE_SOURCE}\nrecovery mystery true\n");
    assert!(
        resolve_js(&unknown_recovery).is_err(),
        "unknown recovery key must be rejected"
    );
}

#[test]
fn package_resolver_requires_coherent_automatic_semicolon_metadata() {
    let no_base = JS_PACKAGE_SOURCE
        .lines()
        .filter(|line| !line.starts_with("automatic-semicolon"))
        .chain(std::iter::once(
            "automatic-semicolon-restricted-after RETURN",
        ))
        .collect::<Vec<_>>()
        .join("\n");
    let errors = resolve_js(&no_base).expect_err("ASI boundary metadata requires a terminator");
    assert!(
        errors
            .iter()
            .any(|error| error.contains("boundary metadata requires automatic-semicolon")),
        "missing missing-terminator error: {errors:?}"
    );

    let self_restricted = JS_PACKAGE_SOURCE.replace(
        "automatic-semicolon-restricted-after RETURN BREAK CONTINUE ASYNC",
        "automatic-semicolon-restricted-after RETURN BREAK CONTINUE ASYNC SEMI",
    );
    let errors =
        resolve_js(&self_restricted).expect_err("terminator cannot be classified as a boundary");
    assert!(
        errors
            .iter()
            .any(|error| error.contains("cannot be classified as a boundary")),
        "missing self-restriction error: {errors:?}"
    );

    let conflicting_non_terminating = JS_PACKAGE_SOURCE.replace(
        "automatic-semicolon-restricted-after RETURN BREAK CONTINUE ASYNC",
        "automatic-semicolon-restricted-after RETURN BREAK CONTINUE ASYNC ASSIGN",
    ) + "\nautomatic-semicolon-non-terminating-after ASSIGN\n";
    let errors = resolve_js(&conflicting_non_terminating)
        .expect_err("a token cannot be both restricted-after and non-terminating");
    assert!(
        errors
            .iter()
            .any(|error| error.contains("restricted-after and non-terminating")),
        "missing ASI classification conflict error: {errors:?}"
    );
}

#[test]
fn package_resolver_requires_every_syntax_token_kind_binding_or_fallback() {
    // A schema syntax token kind with neither a terminal binding nor a
    // fallback would be unmappable at parse time. Reject it while resolving
    // the package so lexer/schema additions cannot silently reach runtime.
    let unbound = format!("{JS_PACKAGE_SOURCE}\nextra-token 120 hidden syntax\n");
    let errors = resolve_js(&unbound).expect_err("unbound syntax token kind must fail");
    assert!(
        errors
            .iter()
            .any(|error| error.contains("syntax token kind 'hidden'")),
        "missing syntax token coverage error: {errors:?}"
    );

    // The same kind is accepted when a fallback binds it.
    let bound =
        format!("{JS_PACKAGE_SOURCE}\nextra-token 120 hidden syntax\nfallback hidden IDENT\n");
    resolve_js(&bound).expect("fallback binding satisfies token coverage");
}
