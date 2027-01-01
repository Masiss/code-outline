#![cfg(feature = "grammar-dev")]

//! Generated JavaScript automatic-semicolon insertion and item-boundary tests.

use code_outline::engine::budget::ParseLimits;
use code_outline::engine::diagnostics::ParseStatus;
use code_outline::engine::frontend::{Frontend, ParsePlan, parse};
use code_outline::engine::frontends::javascript;
use code_outline::engine::session::IncrementalSession;
use code_outline::engine::source::Edit;
use code_outline::engine::tree::{GreenChild, GreenNode, lossless_yield};

fn js_generated() -> &'static dyn Frontend {
    javascript::generated::frontend()
}

fn assert_clean_sources(frontend: &dyn Frontend, sources: &[&str]) {
    for source in sources {
        let result = parse(
            frontend,
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap_or_else(|error| panic!("{source:?}: {error:?}"));
        assert_eq!(result.status, ParseStatus::Complete, "{source:?}");
        assert!(result.diagnostics.is_empty(), "{source:?}");
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(frontend.spec()).unwrap();
        assert_eq!(
            lossless_yield(&result.tree, source).as_deref(),
            Some(*source),
            "{source:?}"
        );
    }
}

fn nodes_of_kind(node: &GreenNode, kind: u16) -> Vec<&GreenNode> {
    let mut found = Vec::new();
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        if node.kind == kind {
            found.push(node);
        }
        for child in node.children.iter() {
            if let GreenChild::Node { node, .. } = child {
                pending.push(node);
            }
        }
    }
    found
}

fn green_trees_equal(left: &GreenNode, right: &GreenNode) -> bool {
    let mut pending = vec![(left, right)];
    while let Some((left, right)) = pending.pop() {
        if left.kind != right.kind
            || left.width != right.width
            || left.token_count != right.token_count
            || left.flags != right.flags
            || left.children.len() != right.children.len()
        {
            return false;
        }
        for (left_child, right_child) in left.children.iter().zip(right.children.iter()) {
            match (left_child, right_child) {
                (GreenChild::Token(left), GreenChild::Token(right)) if left == right => {}
                (
                    GreenChild::Node {
                        field: left_field,
                        node: left_node,
                    },
                    GreenChild::Node {
                        field: right_field,
                        node: right_node,
                    },
                ) if left_field == right_field => pending.push((left_node, right_node)),
                _ => return false,
            }
        }
    }
    true
}

fn green_tree_mismatch(left: &GreenNode, right: &GreenNode) -> String {
    let mut pending = vec![(left, right, String::from("root"))];
    while let Some((left, right, path)) = pending.pop() {
        if left.kind != right.kind
            || left.width != right.width
            || left.token_count != right.token_count
            || left.flags != right.flags
            || left.children.len() != right.children.len()
        {
            let describe = |node: &GreenNode| {
                node.children
                    .iter()
                    .map(|child| match child {
                        GreenChild::Token(token) => {
                            format!("T(k={},w={},f={:?})", token.kind, token.width, token.flags)
                        }
                        GreenChild::Node { field, node } => {
                            format!(
                                "N(f={field},k={},w={},c={})",
                                node.kind,
                                node.width,
                                node.children.len()
                            )
                        }
                    })
                    .collect::<Vec<_>>()
            };
            return format!(
                "{path}: left kind/width/tokens/flags/children={}/{}/{}/{:?}/{} {:?}; right={}/{}/{}/{:?}/{} {:?}",
                left.kind,
                left.width,
                left.token_count,
                left.flags,
                left.children.len(),
                describe(left),
                right.kind,
                right.width,
                right.token_count,
                right.flags,
                right.children.len(),
                describe(right),
            );
        }
        for (index, (left_child, right_child)) in
            left.children.iter().zip(right.children.iter()).enumerate()
        {
            let child_path = format!("{path}.{index}");
            match (left_child, right_child) {
                (GreenChild::Token(left_token), GreenChild::Token(right_token))
                    if left_token == right_token => {}
                (GreenChild::Token(left_token), GreenChild::Token(right_token)) => {
                    return format!("{child_path}: token {left_token:?} != {right_token:?}");
                }
                (
                    GreenChild::Node {
                        field: left_field,
                        node: left_node,
                    },
                    GreenChild::Node {
                        field: right_field,
                        node: right_node,
                    },
                ) => {
                    if left_field != right_field {
                        return format!("{child_path}: field {left_field} != {right_field}");
                    }
                    pending.push((left_node, right_node, child_path));
                }
                _ => return format!("{child_path}: child variants differ"),
            }
        }
    }
    String::from("trees differ without a reported node mismatch")
}

#[test]
fn generated_javascript_asi_is_parser_state_aware_and_lossless() {
    let valid_sources = [
        "const first = 1\nconst second = first + 1\n",
        "function value() {\n  return\n  42\n}\n",
        "let count = 0\ncount\n++count\n",
        "const chained = object\n  .field\n  (argument)\n  [0]\n  + 1\n",
        "const continued =\nvalue\n",
        "const continuedPrefix =\n++value\n",
        "let value = 0\n++value\n",
        "while (ready) { break\nlabel\n}\nwhile (ready) { continue\nlabel\n}\n",
        "if (ready) { run() }\n",
        "do { run() } while (ready)",
        "async function supported() {}\n",
        "import helper from \"pkg\"\nconst afterImport = helper\n",
        "consume(value)\nfinish()\n",
    ];
    assert_clean_sources(js_generated(), &valid_sources);

    let postfix_boundary = parse(
        js_generated(),
        "let count = 0\ncount\n++count\n",
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    let updates = nodes_of_kind(&postfix_boundary.tree.root, javascript::UPDATE_EXPRESSION);
    assert_eq!(updates.len(), 1);
    assert!(matches!(
        updates[0].children.first(),
        Some(GreenChild::Token(_))
    ));

    for source in [
        "function invalid() { throw\nnew Error('line break'); }\n",
        "function invalid() { throw }\n",
        "const invalid = (value)\n=> value\n",
        "const object = {} const next = 1\n",
        "let x =\nlet y = 2;\n",
    ] {
        let result = parse(
            js_generated(),
            source,
            ParsePlan::FullSyntax,
            ParseLimits::default(),
        )
        .unwrap();
        assert_ne!(result.status, ParseStatus::Complete, "{source:?}");
        result.tree.validate_lossless(source).unwrap();
        result.tree.validate_schema(js_generated().spec()).unwrap();
        assert_eq!(
            lossless_yield(&result.tree, source).as_deref(),
            Some(source),
            "{source:?}"
        );
    }

    let source = "const first = 1\nconst second = first + 1\nconsume(first)\nfinish()\n";
    let mut session = IncrementalSession::open(
        js_generated(),
        ParsePlan::Outline,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let fresh = parse(
        js_generated(),
        source,
        ParsePlan::Outline,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(session.status(), ParseStatus::Complete);
    session.tree().validate_lossless(source).unwrap();
    session
        .tree()
        .validate_schema(js_generated().spec())
        .unwrap();
    fresh.tree.validate_lossless(source).unwrap();
    fresh.tree.validate_schema(js_generated().spec()).unwrap();
    assert!(
        green_trees_equal(&session.tree().root, &fresh.tree.root),
        "{}",
        green_tree_mismatch(&session.tree().root, &fresh.tree.root)
    );

    let start = source.find("first + 1").unwrap() as u32;
    let updated = session
        .apply_edit(Edit::new(
            start,
            start + "first + 1".len() as u32,
            "first + 2",
        ))
        .unwrap();
    let fresh_updated = parse(
        js_generated(),
        session.source().as_ref(),
        ParsePlan::Outline,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(updated.status, ParseStatus::Complete);
    assert_eq!(fresh_updated.status, ParseStatus::Complete);
    assert_eq!(updated.diagnostics, fresh_updated.diagnostics);
    assert!(green_trees_equal(
        &updated.tree.root,
        &fresh_updated.tree.root
    ));
    updated
        .tree
        .validate_lossless(session.source().as_ref())
        .unwrap();
    updated.tree.validate_schema(js_generated().spec()).unwrap();
}

#[test]
fn generated_javascript_asi_splits_a_line_broken_prefix_update_after_an_expression() {
    let source = "let value = 0\n++value\n";
    let result = parse(
        js_generated(),
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .expect("parse source");
    assert_eq!(result.status, ParseStatus::Complete);
    assert!(result.diagnostics.is_empty());
    assert_eq!(
        nodes_of_kind(&result.tree.root, javascript::EXPRESSION_STATEMENT).len(),
        1,
        "the line-broken prefix update is a separate statement"
    );
    result.tree.validate_lossless(source).unwrap();
    result.tree.validate_schema(js_generated().spec()).unwrap();
    assert_eq!(
        lossless_yield(&result.tree, source).as_deref(),
        Some(source)
    );
}

#[test]
fn generated_javascript_recovered_edit_localizes_and_matches_fresh() {
    let frontend = js_generated();
    let source = "function broken() { return (1 +; }\nfunction healthy() { return 2; }\nconst value = healthy();\n";
    let before = parse(
        frontend,
        source,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(before.status, ParseStatus::Recovered);
    assert!(!before.diagnostics.is_empty());
    let mut session = IncrementalSession::open(
        frontend,
        ParsePlan::FullSyntax,
        source,
        ParseLimits::default(),
    )
    .unwrap();
    let at = source.find("2").unwrap() as u32;
    let edit = Edit::new(at, at + 1, "3");
    let after = edit.apply(source).unwrap();
    let result = session.apply_edit(edit).unwrap();
    let fresh = parse(
        frontend,
        &after,
        ParsePlan::FullSyntax,
        ParseLimits::default(),
    )
    .unwrap();
    assert_eq!(result.status, fresh.status);
    assert_eq!(result.diagnostics, fresh.diagnostics);
    assert_eq!(result.tree.structural_dump(), fresh.tree.structural_dump());
    result.tree.validate_lossless(&after).unwrap();
    result.tree.validate_schema(frontend.spec()).unwrap();
    assert_eq!(session.last_fallback_reason(), None);
    assert_eq!(result.work.incremental_fallbacks, 0);
    assert!(result.work.reused_bytes > 0, "{:?}", result.work);
    assert!(
        result.work.bytes_reparsed < after.len() as u64,
        "{:?} len={}",
        result.work,
        after.len()
    );
}
